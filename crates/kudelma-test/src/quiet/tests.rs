//! Tests for `assert_no_blocking`: a quiet region passes, and each kind of
//! blocking call fails. The failing cases need Linux's counters.

use super::{assert_no_blocking, can_check_blocking};
use std::panic::catch_unwind;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

/// Whether `region` makes `assert_no_blocking` panic.
fn blocks(region: impl FnOnce() + std::panic::UnwindSafe) -> bool {
    catch_unwind(|| assert_no_blocking(region)).is_err()
}

/// On Linux, where CI runs, the counters are readable, so the check is on.
/// Without this, a missing `/proc` would turn every check into a pass.
#[test]
fn linux_can_check() {
    assert_eq!(can_check_blocking(), cfg!(target_os = "linux"));
}

/// Arithmetic and memory on the stack pass, and the value comes back.
#[test]
fn a_quiet_region_passes_and_returns_its_value() {
    let sum = assert_no_blocking(|| (0..1000_u64).map(|n| n * n).sum::<u64>());
    assert_eq!(sum, 332_833_500);
}

/// Reading a file is a read system call.
#[test]
fn a_file_read_fails() {
    if !can_check_blocking() {
        return;
    }
    assert!(blocks(|| {
        let _ = std::fs::read("/proc/self/stat");
    }));
}

/// Writing to the console straight, past the test's capture, is a write
/// system call.
#[test]
fn a_console_write_fails() {
    if !can_check_blocking() {
        return;
    }
    assert!(blocks(|| {
        use std::io::Write;
        let _ = std::io::stderr().write_all(b"a console write, on purpose\n");
    }));
}

/// A sleep gives up the processor.
#[test]
fn a_sleep_fails() {
    if !can_check_blocking() {
        return;
    }
    assert!(blocks(|| std::thread::sleep(Duration::from_millis(5))));
}

/// Waiting for a lock that another thread holds gives up the processor.
#[test]
fn a_held_lock_fails() {
    if !can_check_blocking() {
        return;
    }
    let lock = Arc::new(Mutex::new(0_u32));
    let (held, holding) = mpsc::channel();
    let holder = {
        let lock = Arc::clone(&lock);
        std::thread::spawn(move || {
            let guard = lock.lock();
            let _ = held.send(());
            std::thread::sleep(Duration::from_millis(50));
            drop(guard);
        })
    };
    let _ = holding.recv();
    let waiter = Arc::clone(&lock);
    assert!(blocks(move || {
        let _ = waiter.lock().map(|mut value| *value += 1);
    }));
    let _ = holder.join();
}
