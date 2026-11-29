# One value change with the browser and a full matrix

On 2026-11-29, one value change took **119 ms** (criterion's estimate, 117.6 to 120.9 ms) with the module browser open over 1,000 entries and a full modulation matrix of 522 rows on show. The browser's first build took **152 ms** (145.4 to 159.4 ms), and 175 ms in the first window the process made. One value change made **2.66 million allocations** of 147 MiB in all. This is the benchmark the [UI layer specification](../design/ui-layer.md#acceptance-criteria) asks for in phase 3. It records the numbers and sets no limit.

## Machine and command

The release build ran on macOS 27.0.1, an Apple M1 Pro with 10 cores and 32 GB of memory, with Rust 1.100.0. Other agents were building on the same machine, and the load average was 3.5 to 5.3 at the end of the run, so the times are loose.

```sh
nice cargo bench -p loom-app --bench browser_matrix --features test-ui
```

The benchmark is `crates/loom-app/benches/browser_matrix.rs`. It needs no audio device, no window, no GPU, and no file outside the repository.

## The scene

Everything is generated, so the scene is the same on every machine:

- **The patch** is the one `--generate 300` builds: 298 modules in voices of a phase generator, a saw, a filter, and a gain.
- **A full modulation matrix** is one assignment from the first source the matrix's Add form offers to every target it offers, except that source's own module. The matrix has no row limit, so "full" means that every parameter that can take modulation is modulated once. Here that gives 522 rows. The matrix tab is on show.
- **The browser** gets 1,000 generated library entries, as the background read of a library folder would deliver them, and a search that matches only them, so its list holds exactly 1,000 rows. The library folder is set to a folder that does not exist, so no real library is read.

The run goes through the headless `Ui` harness: the app's own runtime and layout, with the typesetter the window uses. Nothing is painted and no GPU work is done, so those costs are not in these times.

## What each number is

| Number | What it measures | Result |
|---|---|---:|
| `browser_matrix/value_change` | Setting the first filter's cutoff as the control channel's `set` does (the inspector's value message, then the release), and laying out the frame that shows it. Two values take turns, so each change is real. The idle engine runs one block between changes, outside the timing. | 119 ms |
| `browser_matrix/first_build` | From opening the browser to its first laid out frame with 1,000 rows, in a fresh window with the full matrix each time. | 152 ms |
| First build, first window | The same, once, in the first window the process makes, before criterion runs. | 175 ms |
| Live heap: patch | Heap bytes left live after the generated patch opens in the harness. | 8.5 MiB |
| Live heap: matrix | Added by filling the matrix and showing its tab. | +75.4 MiB |
| Live heap: browser | Added by opening the browser over 1,000 entries. | +18.1 MiB |
| Allocations per change | Mean over 100 value changes. | 2,660,835 |
| Bytes per change | Mean bytes asked for by those allocations. | 147 MiB |
| Heap growth during a change | The most the live heap grew above its level before one change, over 100 changes. | 46.5 MiB |

Memory is read from a counting allocator the benchmark installs around the system allocator. It is portable and needs no dependency, but it counts only the heap: the binary, the stacks, and memory the GPU or the operating system holds are not in it. The figures are bytes asked for, not resident memory.

## What the numbers show

A value change costs about as much as building the whole browser, and almost all of it allocates. The likely cause, not yet profiled: the matrix panel's model builds a card for every row, and each card gets its own copy of every source label for its Source select (`App::matrix_panel_model` in `crates/loom-app/src/matrix/panel.rs`). With 522 rows and one source label per module output, that is hundreds of thousands of strings for each rebuild. The matrix rebuilds on a cutoff change, probably because each row shows its range text, which depends on the value. This benchmark is the place to check whether a fix helps.
