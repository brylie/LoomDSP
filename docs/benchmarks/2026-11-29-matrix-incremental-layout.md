# Updating the range of a modulation matrix row

The release benchmark for [#963](https://github.com/brylie/LoomDSP/issues/963) changes a filter cutoff with 522 assignment cards laid out and the 1,000-entry browser open. The timing includes the parameter edit, release and layout for the frame. The renderer and audio device are outside the timing.

On the reference Apple M1 Pro (10 cores, 32 GiB), macOS 27.0.1, Rust 1.100.0, the same fixture at `410eed38` and with the UI changes gave these measurements. Criterion's intervals are in parentheses. Other builds were running during the measurements.

| Measurement | Before | After |
| --- | ---: | ---: |
| Change one cutoff, including layout | 65.39 ms (63.20–67.16) | 11.80 ms (10.67–13.57) |
| First layout after opening the browser | 124.85 ms (87.03–186.32) | 73.04 ms (41.14–120.87) |
| Browser first layout in the process's first window | 78.23 ms | 39.95 ms |
| Allocations per change | 476,365 | 101,677 |
| Heap bytes allocated per change | 53,505.6 KiB | 8,014.9 KiB |
| Largest increase in live heap during a change | 15,936.1 KiB | 893.0 KiB |
| Additional live heap for the open matrix | 44.8 MiB | 44.9 MiB |

The integrated changes measured **9.33 ms** (9.27–9.38 ms) on the same machine and fixture, below the 16 ms target. That run also made 101,677 allocations per change.

Run the existing benchmark from the workspace root.

```sh
nice -n 10 cargo bench -p loom-app --bench browser_matrix --features test-ui
```

The range on each card is a keyed text value in the panel model. Changing it updates the retained label and the Depth slider's accessible description. Taffy remeasures that label and its ancestors. Sibling labels keep their measurements, and a range that grows can still move the elements around it. The window reuses focus order when the ordered roots, focus stops, radio groups and slots match. It locates fields and live text through the records built for those elements.

The parity recorder produced byte-identical screenshots, accessibility trees, Tab walks and Shift+Tab walks for `11-matrix` and `17-modulation-matrix` before and after the UI changes. The matrix interaction suite also checks that changing a base value updates the painted range and the focused Depth slider's description while preserving its node ID. The layout test counts measurements when a label grows and verifies the new placement of its sibling.
