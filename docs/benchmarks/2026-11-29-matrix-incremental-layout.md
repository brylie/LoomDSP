# Updating the range of a modulation matrix row

The release benchmark for [#963](https://github.com/brylie/LoomDSP/issues/963) changes a filter cutoff with 522 assignment cards laid out and the 1,000-entry browser open. The timing includes the parameter edit, release and layout for the frame. The renderer and audio device are outside the timing.

The reference machine was an Apple M1 Pro (10 cores, 32 GiB) running macOS 27.0.1 and Rust 1.100.0. The table compares the base commit `410eed38` with the integrated implementation at `5b6357d9`. Parentheses give Criterion’s confidence intervals. The artifact records the full commit IDs, commands, iteration counts, elapsed times and parity result. [Raw samples](2026-11-29-matrix-samples.json)

| Measurement | Base | Integrated |
| --- | ---: | ---: |
| Change one cutoff, including layout | 105.41 ms (102.66–108.40) | 9.33 ms (9.27–9.38) |
| First layout after opening the browser | 118.86 ms (85.27–160.14) | 36.81 ms (35.99–37.70) |
| Allocations per change | 476,365 | 101,677 |
| Heap bytes allocated per change | 53,505.6 KiB | 8,014.9 KiB |
| Largest increase in live heap during a change | 15,936.1 KiB | 893.0 KiB |
| Additional live heap for the open matrix | 44.8 MiB | 44.9 MiB |

The integrated cutoff update met the 16 ms target. The first baseline run measured 65.39 ms. Criterion overwrote those raw samples, so the table reports a repeat at the same revision. Machine load varied between runs, which limits comparisons of speedup.

Run the existing benchmark from the workspace root.

```sh
nice -n 10 cargo bench -p loom-app --bench browser_matrix --features test-ui
```

The range on each card is a keyed text value in the panel model. Changing it updates the retained label and the Depth slider's accessible description. Taffy remeasures that label and its ancestors. Sibling labels keep their measurements, and a range that grows can still move the elements around it. The window reuses focus order when the ordered roots, focus stops, radio groups and slots match. It locates fields and live text through the records built for those elements.

The parity recorder produced byte-identical screenshots, accessibility trees, Tab walks and Shift+Tab walks for `11-matrix` and `17-modulation-matrix` before and after the UI changes. The matrix interaction suite also checks that changing a base value updates the painted range and the focused Depth slider's description while preserving its node ID. The layout test counts measurements when a label grows and verifies the new placement of its sibling.
