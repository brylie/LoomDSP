"""Aliasing, level, and match figures for the shapers spec (docs/design/shapers.md).

Run: uv run --no-project --with numpy python -I docs/research/2026-12-06-shaper-aliasing-and-match.py

Method. A sine sits on FFT bin k of an N-point frame (k prime, N a power of
two), so every true harmonic lands on a multiple of k and every folded
harmonic lands elsewhere. The curve runs over two periods of the frame and
the second is measured, so the method's memory has settled. "Aliasing" is the
power in every bin that is not DC and not a harmonic, relative to the power
in the harmonics. Levels are RMS with the mean removed, as the DC blocker
removes it.

Methods compared:
  naive  - the curve on each sample;
  adaa1  - first-order antiderivative anti-aliasing (Parker, Zavalishin, and
           Le Bivic, DAFx-16, eq. 9 and eq. 10);
  os2, os4, os8 - the curve at 2, 4, or 8 times the rate, with ideal
           (brick-wall, FFT) filters up and down: the best any real
           oversampler could do;
  adaa1+os2 - both.

The filters of Drive are modelled by their response at each frequency (the
standard biquad forms of R. Bristow-Johnson's "Cookbook formulae for audio
EQ biquad filter coefficients"), applied to the periodic signal in the
frequency domain, which is its steady state. The build uses loom-dsp's own
sections.
"""

import numpy as np

FS = 48_000.0
N = 1 << 16
NEAR = 1e-5


# The curves, each with its antiderivative F.

def tanh_f(x):
    return np.tanh(x)


def tanh_F(x):
    a = np.abs(x)
    return a + np.log1p(np.exp(-2 * a)) - np.log(2)


def hard_f(x):
    return np.clip(x, -1, 1)


def hard_F(x):
    a = np.abs(x)
    return np.where(a <= 1, 0.5 * x * x, a - 0.5)


# Cubic soft clip: f = x - (4/27) x^3 for |x| <= 1.5, and +-1 beyond.
def cubic_f(x):
    c = np.clip(x, -1.5, 1.5)
    return c - (4 / 27) * c ** 3


def cubic_F(x):
    a = np.abs(x)
    inner = 0.5 * x * x - x ** 4 / 27
    return np.where(a <= 1.5, inner, a - 0.5625)


# Triangle fold: reflect at +-1, period 4.
def fold_f(x):
    u = np.mod(x + 1, 4)
    return np.where(u < 2, u - 1, 3 - u)


def fold_G(u):
    return np.where(u < 2, 0.5 * u * u - u, 3 * (u - 2) - 0.5 * (u * u - 4))


def fold_F(x):
    return fold_G(np.mod(x + 1, 4))


# Rectify and Half rectify act on the Hard clip of x, so they stay bounded.
def rect_f(x):
    return np.abs(np.clip(x, -1, 1))


def rect_F(x):
    c = np.clip(x, -1, 1)
    return 0.5 * c * np.abs(c) + np.abs(c) * (x - c)


def half_f(x):
    return np.maximum(np.clip(x, -1, 1), 0)


def half_F(x):
    c = np.clip(x, 0, 1)
    return 0.5 * c * c + np.maximum(x - 1, 0)


def cheb(n):
    from numpy.polynomial import chebyshev as C

    tn = C.Chebyshev.basis(n)
    itn = tn.integ()
    t0 = tn(0.0)  # subtracted, so silence stays silence

    def f(x):
        return tn(np.clip(x, -1, 1)) - t0

    def F(x):
        c = np.clip(x, -1, 1)
        return itn(c) + tn(np.sign(x)) * (x - c) - t0 * x

    return f, F


CURVES = {
    "Saturate": (tanh_f, tanh_F),
    "Soft clip": (cubic_f, cubic_F),
    "Hard clip": (hard_f, hard_F),
    "Fold": (fold_f, fold_F),
    "Rectify": (rect_f, rect_F),
    "Half rectify": (half_f, half_F),
}
for n in range(2, 9):
    CURVES[f"Harmonic {n}"] = cheb(n)

# Where each curve has a corner, for the F' = f and corner checks.
CORNERS = {
    "Saturate": [],
    "Soft clip": [-1.5, 1.5],
    "Hard clip": [-1.0, 1.0],
    "Fold": [-7.0, -5.0, -3.0, -1.0, 1.0, 3.0, 5.0, 7.0],
    "Rectify": [-1.0, 0.0, 1.0],
    "Half rectify": [0.0, 1.0],
}
for n in range(2, 9):
    CORNERS[f"Harmonic {n}"] = [-1.0, 1.0]


def adaa1(x, f, F):
    """First-order method over a signal; x[-1] is the previous sample."""
    prev = np.roll(x, 1)
    d = x - prev
    with np.errstate(divide="ignore", invalid="ignore"):
        y = (F(x) - F(prev)) / d
    near = np.abs(d) < NEAR
    y[near] = f(0.5 * (x[near] + prev[near]))
    return y


def oversample(x, L):
    X = np.fft.rfft(x)
    Xu = np.zeros(len(x) * L // 2 + 1, complex)
    Xu[: len(X)] = X * L
    return np.fft.irfft(Xu, len(x) * L)


def downsample(y, L):
    Y = np.fft.rfft(y)
    n = len(y) // L
    return np.fft.irfft(Y[: n // 2 + 1] / L, n)


def measure(y, k):
    spec = np.abs(np.fft.rfft(y)) ** 2
    harm = np.zeros(len(spec), bool)
    harm[k::k] = True
    harm[0] = False
    other = ~harm
    other[0] = False
    ph, pa = spec[harm].sum(), spec[other].sum()
    return 10 * np.log10(pa / ph + 1e-30)


def prime_bin(freq_hz, n=N):
    k = int(round(freq_hz * n / FS))
    while any(k % p == 0 for p in range(2, int(k ** 0.5) + 1)):
        k += 1
    return k


def run(curve, gain_db, k, amp=0.5):
    f, F = CURVES[curve]
    g = 10 ** (gain_db / 20)
    t = np.arange(N)
    x = g * amp * np.sin(2 * np.pi * k * t / N)
    out = {}
    out["naive"] = measure(f(x), k)
    xx = np.concatenate([x, x])
    out["adaa1"] = measure(adaa1(xx, f, F)[N:], k)
    for L in (2, 4, 8):
        xu = oversample(x, L)
        out[f"os{L}"] = measure(downsample(f(xu), L), k)
    xu = oversample(x, 2)
    xxu = np.concatenate([xu, xu])
    out["adaa1+os2"] = measure(downsample(adaa1(xxu, f, F)[2 * N:], 2), k)
    return out


def rms(y):
    y = y - np.mean(y)
    return np.sqrt(np.mean(y * y))


# ---------------------------------------------------------------- checks

def check_antiderivatives():
    print("\n## F' = f: central differences, h = 1e-6 in f64, 4000 points from -8 to 8 at least 2h from a corner (largest error)")
    h = 1e-6
    x = np.linspace(-8, 8, 4000) + 1.234e-4
    for c, (f, F) in CURVES.items():
        keep = np.ones(len(x), bool)
        for k in CORNERS[c]:
            keep &= np.abs(x - k) >= 2 * h
        xs = x[keep]
        err = np.max(np.abs((F(xs + h) - F(xs - h)) / (2 * h) - f(xs)))
        print(f"- {c}: {err:.1e}")


def check_corners():
    print("\n## Corners: (F(b) - F(a)) / (b - a) against f's range on [a, b], gaps 1e-4 to 1 across every corner (largest excess)")
    gaps = np.logspace(-4, 0, 9)
    for c, (f, F) in CURVES.items():
        worst = 0.0
        for k in CORNERS[c]:
            for d in gaps:
                for t in (0.1, 0.5, 0.9):
                    a, b = k - d * t, k + d * (1 - t)
                    s = (F(np.array([b])) - F(np.array([a])))[0] / (b - a)
                    grid = np.linspace(a, b, 20001)
                    lo, hi = f(grid).min(), f(grid).max()
                    worst = max(worst, lo - s, s - hi)
        print(f"- {c}: {max(worst, 0):.1e}" + ("" if CORNERS[c] else " (no corner)"))


def check_slow_input():
    print("\n## Slow input: a 20 Hz sine at amplitude 0.5, +12 dB, through the method, against f at the midpoint of the two inputs (largest error)")
    n = 48_000
    t = np.arange(2 * n)
    u = 10 ** (12 / 20) * 0.5 * np.sin(2 * np.pi * 20 * t / FS)
    for c, (f, F) in CURVES.items():
        y = adaa1(u, f, F)[n:]
        mid = f(0.5 * (u[n:] + u[n - 1:-1]))
        print(f"- {c}: {np.max(np.abs(y - mid)):.1e}")


def check_harmonic_purity():
    print("\n## Harmonic: a cosine at amplitude 1, drive 0, through the method; strongest other component re the wanted one, DC aside")
    for fr in (100.0, 200.0):
        k = prime_bin(fr)
        t = np.arange(N)
        x = np.cos(2 * np.pi * k * t / N)
        xx = np.concatenate([x, x])
        cells = []
        for n in range(2, 9):
            f, F = CURVES[f"Harmonic {n}"]
            spec = np.abs(np.fft.rfft(adaa1(xx, f, F)[N:]))
            want = spec[n * k]
            other = spec.copy()
            other[0] = 0
            other[n * k] = 0
            cells.append(f"T{n} {20 * np.log10(other.max() / want):.1f}")
        print(f"- {k * FS / N:.0f} Hz: " + ", ".join(cells) + " dB")


# ---------------------------------------------------------------- aliasing

def table(freq_hz, gains):
    k = prime_bin(freq_hz)
    print(f"\n## Aliasing re harmonics, dB: sine at {k * FS / N:.1f} Hz, amplitude 0.5, fs {FS:.0f}")
    methods = ["naive", "adaa1", "os2", "os4", "os8", "adaa1+os2"]
    print("| curve | drive dB | " + " | ".join(methods) + " |")
    print("|---|---|" + "---|" * len(methods))
    for c in CURVES:
        for gdb in gains:
            r = run(c, gdb, k)
            print(f"| {c} | {gdb} | " + " | ".join(f"{r[m]:.1f}" for m in methods) + " |")


# ---------------------------------------------------------------- match

REF_AMP = 0.5          # -6 dBFS
TABLE_POINTS = 4096    # points of one cycle
TABLE_STEPS = 257      # steps of drive from 0 to 1
MATCH_CAP_DB = 24.0


def match_row(f, range_db, bias=0.0, pre_gain=1.0):
    """The match gain at each drive step: R(x) / R(f(g x + bias) - f(bias) - mean)."""
    t = np.arange(TABLE_POINTS)
    x = REF_AMP * np.sin(2 * np.pi * t / TABLE_POINTS)
    row = np.empty(TABLE_STEPS)
    cap = 10 ** (MATCH_CAP_DB / 20)
    for i in range(TABLE_STEPS):
        g = 10 ** (range_db * i / (TABLE_STEPS - 1) / 20) * pre_gain
        y = f(g * x + bias) - f(np.array([bias]))[0]
        r = rms(y)
        row[i] = cap if r == 0 else min(cap, max(1 / cap, rms(x) / r))
    return row


def read_row(row, drive):
    p = drive * (TABLE_STEPS - 1)
    i = min(int(p), TABLE_STEPS - 2)
    return row[i] + (row[i + 1] - row[i]) * (p - i)


MATCH_N = 1 << 14
# Drive points: every step and every midpoint between steps.
DRIVES = np.linspace(0, 1, 2 * (TABLE_STEPS - 1) + 1)


def shaper_match_errors(freq_hz):
    k = int(round(freq_hz * MATCH_N / FS))
    t = np.arange(MATCH_N)
    x = REF_AMP * np.sin(2 * np.pi * k * t / MATCH_N)
    xx = np.concatenate([x, x])
    out = {}
    for c, (f, F) in CURVES.items():
        row = match_row(f, 36.0)
        errs = []
        for d in DRIVES:
            g = 10 ** (36 * d / 20)
            y = adaa1(g * xx, f, F)[MATCH_N:]
            errs.append(20 * np.log10(read_row(row, d) * rms(y) / rms(x)))
        errs = np.array(errs)
        out[c] = (errs.min(), errs.max())
    return k * FS / MATCH_N, out


def match_tables():
    print("\n## Shaper match: level error of a -6 dBFS sine through the method, match on, drive 0 to 1 (lowest and highest, dB)")
    print(f"Table: {TABLE_POINTS} points per cycle, {TABLE_STEPS} steps of drive, read by a straight line; cap +-{MATCH_CAP_DB:.0f} dB; measured at every step and every midpoint.")
    for fr in (100.0, 1000.0):
        hz, out = shaper_match_errors(fr)
        print(f"\n### {hz:.1f} Hz")
        print("| curve | lowest | highest |")
        print("|---|---|---|")
        for c, (lo, hi) in out.items():
            print(f"| {c} | {lo:+.2f} | {hi:+.2f} |")


def match_at_other_levels():
    print("\n## Static match at other input levels: plain curve, match on, level out re level in (dB)")
    print("| curve | drive | -30 dBFS | -18 dBFS | -6 dBFS | 0 dBFS |")
    print("|---|---|---|---|---|---|")
    t = np.arange(TABLE_POINTS)
    s = np.sin(2 * np.pi * t / TABLE_POINTS)
    for c, gdb in (("Saturate", 12), ("Saturate", 24), ("Hard clip", 36), ("Fold", 12)):
        f, _ = CURVES[c]
        row = match_row(f, 36.0)
        m = read_row(row, gdb / 36)
        g = 10 ** (gdb / 20)
        cells = []
        for lev in (-30, -18, -6, 0):
            a = 10 ** (lev / 20)
            cells.append(f"{20 * np.log10(m * rms(f(g * a * s)) / rms(a * s)):+.1f}")
        print(f"| {c} | +{gdb} dB | " + " | ".join(cells) + " |")


def level_table():
    print("\n## Without match: level of a 1 kHz sine at -6 dBFS through the plain curve, RMS with the mean removed, out re in (dB)")
    k = int(round(1000 * N / FS))
    t = np.arange(N)
    x = 0.5 * np.sin(2 * np.pi * k * t / N)
    print("| curve | " + " | ".join(f"+{g} dB" for g in (0, 12, 24, 36)) + " |")
    print("|---|" + "---|" * 4)
    for c, (f, _) in CURVES.items():
        row = [20 * np.log10(rms(f(10 ** (g / 20) * x)) / rms(x)) for g in (0, 12, 24, 36)]
        print(f"| {c} | " + " | ".join(f"{v:+.1f}" for v in row) + " |")


# ---------------------------------------------------------------- Drive

def biquad_response(kind, hz, w, q=0.7071, gain_db=0.0):
    """Response at angular frequencies w (radians per sample)."""
    A = 10 ** (gain_db / 40)
    w0 = 2 * np.pi * hz / FS
    alpha = np.sin(w0) / (2 * q)
    c = np.cos(w0)
    if kind == "lowpass":
        b = [(1 - c) / 2, 1 - c, (1 - c) / 2]
        a = [1 + alpha, -2 * c, 1 - alpha]
    elif kind == "highpass":
        b = [(1 + c) / 2, -(1 + c), (1 + c) / 2]
        a = [1 + alpha, -2 * c, 1 - alpha]
    elif kind == "bell":
        b = [1 + alpha * A, -2 * c, 1 - alpha * A]
        a = [1 + alpha / A, -2 * c, 1 - alpha / A]
    elif kind == "highshelf":
        sa = 2 * np.sqrt(A) * alpha
        b = [A * ((A + 1) + (A - 1) * c + sa), -2 * A * ((A - 1) + (A + 1) * c), A * ((A + 1) + (A - 1) * c - sa)]
        a = [(A + 1) - (A - 1) * c + sa, 2 * ((A - 1) - (A + 1) * c), (A + 1) - (A - 1) * c - sa]
    else:
        raise ValueError(kind)
    z = np.exp(-1j * w)
    return (b[0] + b[1] * z + b[2] * z * z) / (a[0] + a[1] * z + a[2] * z * z)


def dc_blocker_response(w, hz=5.0):
    r = np.exp(-2 * np.pi * hz / FS)
    z = np.exp(-1j * w)
    return (1 - z) / (1 - r * z)


# Mode: curve, bias, most drive (dB), filters before, filters after.
MODES = [
    ("Warm", "Saturate", 0.1, 12, [], []),
    ("Tape", "Saturate", 0.0, 24, [("highshelf", 3000, 0.7071, 6.0)], [("highshelf", 3000, 0.7071, -6.0), ("lowpass", 12000, 0.7071, 0.0)]),
    ("Tube", "Saturate", 0.2, 30, [], [("lowpass", 9000, 0.7071, 0.0)]),
    ("Overdrive", "Soft clip", 0.0, 30, [("bell", 800, 0.7, 4.0)], [("lowpass", 6000, 0.7071, 0.0)]),
    ("Distortion", "Hard clip", 0.0, 40, [("bell", 1200, 0.7, 6.0)], [("lowpass", 5000, 0.7071, 0.0)]),
    ("Fuzz", "Hard clip", 0.3, 48, [], [("lowpass", 4000, 0.7071, 0.0)]),
]
LOW_CUT_HZ = 30.0


def chain_response(filters, w):
    h = np.ones_like(w, dtype=complex)
    for kind, hz, q, gdb in filters:
        h *= biquad_response(kind, hz, w, q, gdb)
    return h


def drive_match():
    print(f"\n## Drive match: a 1 kHz sine at -6 dBFS, Low cut {LOW_CUT_HZ:.0f} Hz, Tone 0, match on, drive 0 to 1 (lowest and highest level error, dB)")
    print("Each mode's row is built at its bias, range, and curve, minus f(bias), with the gain of Low cut and the filter before at 1 kHz counted. The filters after are not counted.")
    k = int(round(1000 * MATCH_N / FS))
    hz = k * FS / MATCH_N
    t = np.arange(MATCH_N)
    w_bins = 2 * np.pi * np.arange(MATCH_N // 2 + 1) / MATCH_N
    w0 = np.array([2 * np.pi * hz / FS])
    x = REF_AMP * np.sin(2 * np.pi * k * t / MATCH_N)
    print("| mode | lowest | highest | silence out |")
    print("|---|---|---|---|")
    for name, curve, bias, most, before, after in MODES:
        f, F = CURVES[curve]
        h_in = biquad_response("highpass", LOW_CUT_HZ, w0)[0] * chain_response(before, w0)[0]
        pre = abs(h_in)
        row = match_row(f, most, bias, pre)
        x_in = pre * REF_AMP * np.sin(2 * np.pi * k * t / MATCH_N + np.angle(h_in))
        xx = np.concatenate([x_in, x_in])
        h_out = dc_blocker_response(w_bins) * chain_response(after, w_bins)
        fb = f(np.array([bias]))[0]
        errs = []
        for d in DRIVES:
            g = 10 ** (most * d / 20)
            y = adaa1(g * xx + bias, f, F)[MATCH_N:] - fb
            y = np.fft.irfft(np.fft.rfft(y) * h_out, MATCH_N)
            errs.append(20 * np.log10(read_row(row, d) * rms(y) / rms(x)))
        z = adaa1(np.zeros(8) + bias, f, F) - fb
        print(f"| {name} | {min(errs):+.2f} | {max(errs):+.2f} | {np.max(np.abs(z)):.1e} |")


# ---------------------------------------------------------------- treble

def treble():
    print("\n## The method at low level: the two-sample average, cos(pi f / fs)")
    for fs in (44_100.0, 48_000.0, 96_000.0):
        cells = []
        for fr in (5_000, 10_000, 15_000, 20_000):
            if fr < fs / 2:
                cells.append(f"{fr / 1000:.0f} kHz {20 * np.log10(np.cos(np.pi * fr / fs)):+.2f} dB")
        print(f"- fs {fs / 1000:g} kHz: " + ", ".join(cells))
    print("\n## Mix 0.5 at low level: dry plus the method's average, 0.75 + 0.25 z^-1")
    for fs in (44_100.0, 48_000.0):
        cells = []
        for fr in (5_000, 10_000, 15_000, 20_000):
            w = 2 * np.pi * fr / fs
            cells.append(f"{fr / 1000:.0f} kHz {20 * np.log10(abs(0.75 + 0.25 * np.exp(-1j * w))):+.2f} dB")
        print(f"- fs {fs / 1000:g} kHz: " + ", ".join(cells))


# ---------------------------------------------------------------- Bit Reducer

def bit_reducer_holds():
    """Hold lengths of the spec's rule 18: an f64 phase, check then grow."""
    print("\n## Bit Reducer holds: rate 1 kHz at 48 kHz, 10 s, the phase in f64, check then grow, p = 1 after reset")
    rng = np.random.default_rng(1)
    for jitter in (0.0, 1.0):
        p = 1.0
        nominal = 1000.0 / FS
        holds = []
        length = 0
        s = nominal
        for _ in range(int(10 * FS)):
            if p >= 1.0:
                p -= 1.0
                if length:
                    holds.append(length)
                length = 0
                r = rng.uniform(-1.0, 1.0)
                s = min(1.0, nominal / (1.0 + 0.5 * jitter * r))
            length += 1
            p += s
        holds = np.array(holds)
        print(f"- jitter {jitter * 100:.0f}%: {len(holds)} holds, shortest {holds.min()}, longest {holds.max()}, "
              f"mean rate {FS / holds.mean():.1f} Hz")


if __name__ == "__main__":
    check_antiderivatives()
    check_corners()
    check_slow_input()
    check_harmonic_purity()
    table(1000.0, [0, 12, 24, 36])
    table(5000.0, [0, 12, 24, 36])
    level_table()
    match_tables()
    match_at_other_levels()
    drive_match()
    treble()
    bit_reducer_holds()
