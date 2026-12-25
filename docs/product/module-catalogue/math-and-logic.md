# Math and logic

Part of the [module catalogue](../module-catalogue.md), which says how to read an entry and how to change one.

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-MATH-01 | Arithmetic | Adds, subtracts, multiplies, or divides two or more signals. | | M1 | FR-LIB-05 | Built (`core.math.add`, `core.math.subtract`, `core.math.multiply`, `core.math.divide`, none with a parameter: a fixed scale or offset is MT-LEVEL-03, [ADR-0072](../../adr/0072-math-modules-are-single-purpose.md); Divide outputs 0 while B is within 1e-9 of zero) |
| MT-MATH-02 | Function | Applies one chosen function: power, root, exponential, logarithm, rounding, absolute value and sign, minimum, maximum, mean, or trigonometry. | | M3 | FR-LIB-05 | Built (`core.math.function`, [spec](../../design/logic-and-gate-tools.md#function-mt-math-02)) |
| MT-MATH-03 | Convert | Converts between units: linear and decibels, frequency and pitch. Proposed: between a pair of X and Y values and an angle with a distance, with the angle as a phase. | | M1 | FR-SIG-05 | Built (`core.math.convert`: dB, level, pitch, Hz; limits are -120 to 120 dB, 0.001 Hz, and pitch 1.0); the X and Y conversion is proposed, not built |
| MT-LOGIC-01 | Compare | Outputs a gate when one signal is above, below, or equal to another, inside a window, or on a rising or falling edge. Proposed: a soft threshold that a signal below it sometimes passes, less often the further below it is. | | M1 to M3 | FR-LIB-05 | Built (`core.logic.compare`, with above, below, equal, window, and edge modes, [M1 modules](../../design/p1-modules.md#compare-corelogiccompare)) |
| MT-LOGIC-02 | Logic | AND, OR, NOT, XOR, and their inverses, on two or more gates. | | M1 | FR-LIB-05 | Built (`core.logic.logic`) |
| MT-LOGIC-03 | Memory | Stores a gate state: set and reset, toggle, and data on a clock. The latch that cycles through N states is Counter (MT-LOGIC-04), with Step Select for a gate per state. | | M1 to M3 | FR-LIB-05 | Built (`core.logic.memory`; the N-state latch is `core.clock.counter`) |
| MT-LOGIC-04 | Counter | Counts triggers from 0 to N-1, outputs the count as a phase, and fires when it wraps. Covers countdowns and "after N times". | | M3 | FR-LIB-22 | Built (`core.clock.counter`, [spec](../../design/arrangement.md#counter-details)) |
| MT-LOGIC-05 | Step select | N gate outputs, one high at a time, chosen by a phase. | | M3 | FR-LIB-22 | Built (`core.gate.step-select`, [spec](../../design/arrangement.md#step-select-details)) |
| MT-LOGIC-06 | Shift register | Passes values or gates down a chain of stages on each clock. In a loop, the last stage feeds the first, and each bit may flip as it comes round, with a set chance: none gives a fixed loop, a little gives a loop that slowly changes. The first eight stages also give a stepped value. | Seed | M3 | New | Built (`core.logic.shift-register`, [spec](../../design/logic-and-gate-tools.md#shift-register-mt-logic-06)) |
| MT-LOGIC-07 | State machine | Moves between numbered states on triggers and conditions, with one gate out per state. Named states wait for a table kind of module data. | | M3 | FR-LIB-22 | Built (`core.logic.state-machine`, [spec](../../design/logic-and-gate-tools.md#state-machine-mt-logic-07)) |
| MT-LOGIC-08 | Value stack | Stores values and gives them back first-in-first-out or last-in-first-out. | | M3 | New | Built (`core.logic.value-queue`, [control modules](../../design/control-modules.md)) |
| MT-LOGIC-09 | Binary code | Converts a number to one gate per bit, and back. | | M3 | New | Built (`core.logic.to-bits`, `core.logic.from-bits`, [control modules](../../design/control-modules.md)) |
| MT-LOGIC-10 | Sorter | Sends the high values of a stream one way and the low ones another, with a limit on how long it can go on before it must forget. | | M3 | New | Idea |

A typed-formula module (MT-MATH-04, Expression) was dropped on 2026-12-14: math stays in modules with parameters, and free-form text is never run ([ADR-0086](../../adr/0086-no-module-evaluates-typed-formulas-or-code.md)).
