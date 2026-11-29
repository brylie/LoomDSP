# One value change with the browser and a full matrix

On 2026-11-29, one value change took **119 ms** (criterion's estimate, 117.6 to 120.9 ms) with the module browser open over 1,000 entries and a full modulation matrix of 522 rows on show. The browser's first build took **152 ms** (145.4 to 159.4 ms), and 175 ms in the first window the process made. One value change made **2.66 million allocations** of 147 MiB in all. This is the benchmark the [UI layer specification](../design/ui-layer.md#acceptance-criteria) asks for in phase 3. It records the numbers and sets no limit.

The same day, sharing the matrix's select options between its cards brought one value change to **54 ms** and **451,201 allocations**, and the first build to **61 ms**. What is left is mostly `loom-ui` laying out the whole matrix again. [Profile and fix](#profile-and-fix) has the details.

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

The tables above are from before the fix. Then a value change cost about as much as building the whole browser, and almost all of it allocated.

## Profile and fix

The profile is `sample <pid> 10` on the release benchmark binary while it ran `value_change`. The counts are inclusive samples on the main thread, 1 ms apart.

Before the fix, 5,464 samples were inside `Ui::set_value`:

| Where | Samples |
|---|---:|
| `Runtime::build_view` (the app's view, the panels built, the layout's element tree rebuilt) | 3,633 |
| `Panels::lay_out` (taffy places the window) | 1,762 |
| `String::clone`, from every part | 1,658 |
| `Layout::rebuild`, inside `build_view` | 1,431 |
| `App::view`, inside `build_view` | 1,324 |
| `matrix::panel::build`, the matrix's element tree | 554 |
| `App::matrix_panel_model` (cards) and `row_sources` | 488 and 438 |
| Dropping the matrix's `Panel` | 441 |

**Why one value change rebuilds the matrix.** Each matrix row shows its range: the span its assignment covers around the parameter's value (`MatrixRow::range`, also the Depth slider's description). A new cutoff moves that span, so the cutoff's row changes, and so does the panel's model. That text depends on the value, so it belongs in the model. Live text would not fit it well: the line can change its width, and a live value repaints without a new layout.

**Why the rebuild was so costly.** Each card copied every source label for its Source select (`row_sources`) and every target label for its Target select. With 522 cards and a few hundred labels in each list, every view built, compared, cloned, and dropped hundreds of thousands of strings. `loom-ui` then cloned each select's options again into the layout (`Layout::add`).

**The fix.** A select's options are now one shared list, `Arc<[String]>` (`Select::shared` in `crates/loom-ui/src/select.rs`; `Select::new` still takes a `Vec`). The matrix panel's model holds the source labels and the target labels once, and a card records only how its Source list differs from the shared one (`OwnSource`: its own label, or a source Add cannot offer, at its place). The model stays plain data that compares by value (ADR-0021), and nothing has to be kept in sync by hand (`crates/loom-app/src/matrix/panel.rs`).

| Number | Before | After |
|---|---:|---:|
| `value_change` | 119 ms | 54 ms (53.5 to 55.0) |
| `first_build` | 152 ms | 61 ms (60.3 to 62.0) |
| First build, first window | 175 ms | 63 ms |
| Allocations per change | 2,660,835 | 451,201 |
| Bytes per change | 147 MiB | 51.6 MiB |
| Heap growth during a change | 46.5 MiB | 15.6 MiB |
| Live heap added by the matrix | 75.4 MiB | 44.5 MiB |

After the fix, 3,371 samples were inside `Ui::set_value`. `Window::lay_out` took 2,223 of them: taffy placing the whole window took 1,239, and rebuilding the layout's tree took 627. `Fields::sync` took 349. `App::view` was down to 250, and the matrix's element tree to 140. So most of what is left is in `loom-ui`: when one card changes, the matrix panel is built again whole, and its 522 cards are laid out again whole. Getting well under 16 ms needs the runtime to rebuild and lay out only the changed part of a panel. That is a change to `loom-ui`, not to the matrix.

The matrix shows the same as before. The matrix tests pass, and the parity records (`parity_tests`, `11-matrix` and `17-modulation-matrix`: the tree, both walks, and the picture) are the same, byte for byte, before and after.

## Remaining cost

At this point the 54 ms value change still rebuilt and laid out the matrix when one card changed. The follow-up for [#963](https://github.com/brylie/LoomDSP/issues/963) records the cost after updating the affected text in place. [Incremental layout measurements](2026-11-29-matrix-incremental-layout.md)
