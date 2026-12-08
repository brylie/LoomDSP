"""Fit the Hilbert Pair's coefficients (docs/design/filters.md, rule 42).

Run: uv run --no-project --with numpy --with scipy python -I scripts/hilbert_pair_fit.py

Two chains of first-order all-pass sections, `H(z) = (a + z^-1) / (1 + a z^-1)`,
run in parallel. The script finds the coefficients for which the phase of the
Real chain minus the phase of the Imaginary chain is closest to 90 degrees
over the band from `LOW * f_s` to `HIGH * f_s`, in the minimax sense: the
largest error over the band is as small as it can be made. The theory is
Gold, Oppenheim, and Rader (1969) and Oppenheim and Schafer, chapter 12: two
all-pass networks whose phases differ by 90 degrees over a band.

Method. Each section is set by the frequency `f` (a share of `f_s`) where its
phase is -90 degrees, its pole frequency: `a = (c - 1) / (c + 1)` with
`c = tan(pi f)`, the bilinear transform of an analogue first-order all-pass.
The start puts the pole frequencies of both chains on one geometric series
across the band, alternating between the chains, which is the shape of the
classic analogue design. From there, sequential least squares (SLSQP) solves
"minimise t with |error| <= t at every grid point" over the logarithms of the
pole frequencies, on a grid of points spaced evenly in log frequency. The
grid is then made four times denser and the solve repeated. Nothing is
random, so every run prints the same numbers.

The output is the coefficients as Rust constants, the largest error on a grid
16 times denser than the last solve's, and the frequencies of the band at
44.1, 48, 96, and 192 kHz.
"""

import numpy as np
from scipy.optimize import minimize

SECTIONS = 7
LOW = 1.04e-4
HIGH = 0.45


def coefficient(f):
    """The all-pass coefficient whose phase is -90 degrees at f (a share of f_s)."""
    c = np.tan(np.pi * f)
    return (c - 1.0) / (c + 1.0)


def phase(coefficients, w):
    """The unwrapped phase, in radians, of a chain of sections at angular frequencies w."""
    z1 = np.exp(-1j * w)
    total = np.zeros_like(w)
    for a in coefficients:
        total += np.angle((a + z1) / (1.0 + a * z1))
    return total


def error_degrees(log_f, w):
    """The phase difference minus 90 degrees, at w, for the pole frequencies exp(log_f)."""
    f = np.exp(log_f)
    real, imaginary = coefficient(f[0::2]), coefficient(f[1::2])
    difference = np.degrees(phase(real, w) - phase(imaginary, w))
    # Wrap into -180..180 before taking off 90 degrees.
    difference = (difference + 180.0) % 360.0 - 180.0
    return difference - 90.0


def grid(points):
    """Angular frequencies spaced evenly in log frequency over the band."""
    return 2.0 * np.pi * np.geomspace(LOW, HIGH, points)


def solve(log_f, w):
    """One minimax solve on the grid w, from the start log_f."""
    start = np.append(log_f, np.max(np.abs(error_degrees(log_f, w))))
    constraints = [
        {"type": "ineq", "fun": lambda v: v[-1] - error_degrees(v[:-1], w)},
        {"type": "ineq", "fun": lambda v: v[-1] + error_degrees(v[:-1], w)},
    ]
    bounds = [(np.log(1e-6), np.log(0.4999))] * (2 * SECTIONS) + [(0.0, 90.0)]
    result = minimize(
        lambda v: v[-1],
        start,
        method="SLSQP",
        constraints=constraints,
        bounds=bounds,
        options={"maxiter": 2000, "ftol": 1e-12},
    )
    return result.x[:-1]


def main():
    # The start: one geometric series over a band a little wider than the
    # target, alternating between the chains.
    log_f = np.log(np.geomspace(LOW * 0.6, HIGH * 0.9, 2 * SECTIONS))
    if np.mean(error_degrees(log_f, grid(64))) < -90.0:
        # The series gives -90 degrees with this alternation: swap the chains.
        log_f = log_f.reshape(-1, 2)[:, ::-1].reshape(-1)
    for points in (200, 800):
        log_f = solve(log_f, grid(points))
    worst = np.max(np.abs(error_degrees(log_f, grid(800 * 16))))

    f = np.exp(log_f)
    real, imaginary = coefficient(f[0::2]), coefficient(f[1::2])
    print(f"// Fitted by scripts/hilbert_pair_fit.py: {SECTIONS} + {SECTIONS} sections,")
    print(f"// band {LOW:g} f_s to {HIGH:g} f_s, largest phase error {worst:.4f} degrees.")
    for name, values in (("REAL", real), ("IMAGINARY", imaginary)):
        print(f"const {name}: [f64; {SECTIONS}] = [")
        for value in values:
            # The shortest text that reads back as the same f64.
            print(f"    {float(value)!r},")
        print("];")
    print()
    print(f"largest error over the band: {worst:.6f} degrees")
    for rate in (44_100.0, 48_000.0, 96_000.0, 192_000.0):
        print(f"band at {rate:.0f} Hz: {LOW * rate:.2f} Hz to {HIGH * rate:.0f} Hz")


if __name__ == "__main__":
    main()
