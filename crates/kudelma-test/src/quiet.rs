//! A runtime check that code on the audio path makes no blocking system call.
//!
//! `assert_no_alloc` catches allocation. This module catches the other half of
//! hard rule 1: reads, writes, sleeps, and waits on a lock another thread
//! holds. It reads the calling thread's counters from Linux's
//! `/proc/thread-self` before and after the region:
//!
//! - `syscr` and `syscw` in `io` count read and write system calls, so a file
//!   read, a console write, or a socket call shows up.
//! - `voluntary_ctxt_switches` in `status` counts the times the thread gave up
//!   the processor, so a sleep or a wait on a held lock shows up.
//! - `majflt` in `stat` counts page faults that had to read the disk. Such a
//!   fault also makes the thread wait, through no fault of the code under
//!   test, so a region with one is not failed for its waits. Reads and writes
//!   still count.
//!
//! It cannot see a lock that nobody else holds: taking a free `Mutex` makes no
//! system call. The `realtime-blocking` ast-grep rule bans locks in the engine
//! crates for that reason.
//!
//! Where the counters cannot be read (other systems, or a Linux without
//! `/proc`), the region runs unchecked, and [`can_check_blocking`] says so.
//! CI runs the tests on Linux, and this module's own tests fail there if the
//! counters are missing, so the check cannot switch itself off unseen.

/// The calling thread's counters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Counters {
    /// Read system calls (`syscr`).
    reads: u64,
    /// Write system calls (`syscw`).
    writes: u64,
    /// Times the thread gave up the processor (`voluntary_ctxt_switches`).
    waits: u64,
    /// Page faults that read the disk (`majflt`).
    faults: u64,
}

impl Counters {
    /// How much each counter grew from `earlier` to `self`.
    fn since(self, earlier: Self) -> Self {
        Self {
            reads: self.reads.saturating_sub(earlier.reads),
            writes: self.writes.saturating_sub(earlier.writes),
            waits: self.waits.saturating_sub(earlier.waits),
            faults: self.faults.saturating_sub(earlier.faults),
        }
    }
}

/// Reads the calling thread's counters, or `None` if a file or a field is
/// missing. Each call makes the same system calls (three opens and three
/// single reads into buffers on the stack), so the cost of reading cancels
/// out against an empty region.
#[cfg(target_os = "linux")]
fn counters() -> Option<Counters> {
    use std::io::Read;
    /// The text of one small `/proc` file, read with a single `read` call.
    fn read<'a>(path: &str, buffer: &'a mut [u8; 4096]) -> Option<&'a str> {
        let len = std::fs::File::open(path).and_then(|mut file| file.read(buffer)).ok()?;
        std::str::from_utf8(buffer.get(..len)?).ok()
    }
    /// The number after `name` on a line of a `/proc` file.
    fn field(text: &str, name: &str) -> Option<u64> {
        text.lines()
            .find_map(|line| line.strip_prefix(name))?
            .trim()
            .parse()
            .ok()
    }
    let mut io = [0; 4096];
    let mut status = [0; 4096];
    let mut stat = [0; 4096];
    let io = read("/proc/thread-self/io", &mut io)?;
    let status = read("/proc/thread-self/status", &mut status)?;
    let stat = read("/proc/thread-self/stat", &mut stat)?;
    // `stat` is one line; the fields after the command name's closing
    // parenthesis start with the state (field 3), so `majflt` (field 12) is
    // the tenth.
    let after_name = stat.rsplit_once(')')?.1;
    Some(Counters {
        reads: field(io, "syscr:")?,
        writes: field(io, "syscw:")?,
        waits: field(status, "voluntary_ctxt_switches:")?,
        faults: after_name.split_whitespace().nth(9)?.parse().ok()?,
    })
}

/// No counters on this system.
#[cfg(not(target_os = "linux"))]
fn counters() -> Option<Counters> {
    None
}

/// Whether this system can check a region: Linux, with the counters in
/// `/proc/thread-self` readable.
#[must_use]
pub fn can_check_blocking() -> bool {
    counters().is_some()
}

/// Runs `region` and panics if it made a read or write system call, slept, or
/// waited on another thread (hard rule 1). Returns what `region` returns.
///
/// Wrap audio-thread code in it, outside `assert_no_alloc`:
///
/// ```no_run
/// # fn process() {}
/// kudelma_test::assert_no_blocking(|| process());
/// ```
///
/// Where the counters cannot be read, the region runs unchecked
/// ([`can_check_blocking`]).
///
/// # Panics
///
/// Panics if the region blocked.
pub fn assert_no_blocking<T>(region: impl FnOnce() -> T) -> T {
    // Measure the cost of measuring: an empty region.
    let (Some(start), Some(empty)) = (counters(), counters()) else {
        return region();
    };
    let overhead = empty.since(start);
    let before = counters();
    let result = region();
    let (Some(before), Some(after)) = (before, counters()) else {
        return result;
    };
    let mut blocked = after.since(before).since(overhead);
    // A page fault that read the disk made the thread wait; the region's own
    // waits cannot be told apart from it, so only its reads and writes count.
    if blocked.faults > 0 {
        blocked.waits = 0;
    }
    assert!(
        blocked.reads == 0 && blocked.writes == 0 && blocked.waits == 0,
        "the audio path blocked: {} read calls, {} write calls, {} waits. \
         Why: a system call or a wait can miss the buffer's deadline, and the \
         user hears a dropout (CONTRIBUTING.md, Rules for audio code). \
         Fix: move I/O to the control thread and pass data with a lock-free \
         queue or an atomic.",
        blocked.reads,
        blocked.writes,
        blocked.waits,
    );
    result
}

#[cfg(test)]
mod tests;
