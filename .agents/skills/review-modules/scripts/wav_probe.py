#!/usr/bin/env python3
"""Read values out of a WAV file that `kudelma render` wrote.

`kudelma analyze` gives a file's peak, DC, and RMS. A behaviour question often
needs something else: the value of a phase or a count at a given time, or
how many times a trigger fired before the transport started. This prints
those, so a finding can quote a number and the command that gave it.

Python's `wave` module refuses the extensible 32-bit float format `kudelma
render` writes, so this reads the chunks itself. Standard library only.

    wav_probe.py out.wav --at 0.3 0.6 2.4          # the left channel's value at each time
    wav_probe.py out.wav --edges --until 0.5       # rising edges before 0.5 s
    wav_probe.py out.wav --window 1.0 2.0          # lowest, highest, and peak in a span
    wav_probe.py out.wav --channel 1 --window 0 1  # the same on the right channel
"""

import argparse
import struct
import sys


def load(path):
    """The sample rate, channel count, and samples (interleaved floats) of a WAV file."""
    data = open(path, "rb").read()
    if data[:4] != b"RIFF" or data[8:12] != b"WAVE":
        sys.exit(f"{path}: not a WAV file")
    at, fmt, body = 12, None, None
    while at + 8 <= len(data):
        ident, size = data[at:at + 4], struct.unpack("<I", data[at + 4:at + 8])[0]
        chunk = data[at + 8:at + 8 + size]
        if ident == b"fmt ":
            fmt = struct.unpack("<HHIIHH", chunk[:16])
        elif ident == b"data":
            body = chunk
        at += 8 + size + (size & 1)
    if fmt is None or body is None:
        sys.exit(f"{path}: no fmt or data chunk")
    _tag, channels, rate, _, _, bits = fmt
    count = len(body) // (bits // 8)
    if bits == 32:
        samples = struct.unpack(f"<{count}f", body[:count * 4])
    elif bits == 16:
        samples = [s / 32768 for s in struct.unpack(f"<{count}h", body[:count * 2])]
    elif bits == 24:
        samples = [int.from_bytes(body[k:k + 3], "little", signed=True) / 8388608 for k in range(0, count * 3, 3)]
    else:
        sys.exit(f"{path}: {bits}-bit samples are not handled")
    return rate, channels, samples


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("file")
    parser.add_argument("--channel", type=int, default=0, help="0 is left (default), 1 is right")
    parser.add_argument("--at", type=float, nargs="+", default=[], metavar="S", help="print the value at each time in seconds")
    parser.add_argument("--window", type=float, nargs=2, metavar=("FROM", "TO"), help="lowest, highest, and peak between two times")
    parser.add_argument("--edges", action="store_true", help="count rising edges, and print the time of the first ten")
    parser.add_argument("--from", dest="start", type=float, default=0.0, help="where --edges starts counting, in seconds")
    parser.add_argument("--until", type=float, help="where --edges stops counting, in seconds")
    parser.add_argument("--high", type=float, default=0.5, help="an edge rises through this (default 0.5; scale it if the patch scaled the signal)")
    parser.add_argument("--low", type=float, default=None, help="the signal must fall below this before the next edge (default: --high)")
    args = parser.parse_args()

    rate, channels, samples = load(args.file)
    if args.channel >= channels:
        sys.exit(f"{args.file}: has {channels} channels")
    one = samples[args.channel::channels]
    print(f"{args.file}: {rate} Hz, {channels} channels, {len(one) / rate:.3f} s, channel {args.channel}")
    for t in args.at:
        index = int(t * rate)
        print(f"  at {t} s: " + (f"{one[index]:.6f}" if index < len(one) else "past the end"))
    if args.window:
        span = one[int(args.window[0] * rate):int(args.window[1] * rate)]
        if span:
            print(f"  {args.window[0]} to {args.window[1]} s: lowest {min(span):.6f}, highest {max(span):.6f}, "
                  f"peak {max(abs(s) for s in span):.6f}")
    if args.edges:
        low = args.high if args.low is None else args.low
        end = len(one) if args.until is None else min(len(one), int(args.until * rate))
        armed, times = True, []
        for i in range(int(args.start * rate), end):
            if armed and one[i] > args.high:
                times.append(i / rate)
                armed = False
            elif not armed and one[i] <= low:
                armed = True
        print(f"  rising edges from {args.start} s to {end / rate:.3f} s: {len(times)}"
              + (f"; first at {', '.join(f'{t:.4f}' for t in times[:10])} s" if times else ""))


if __name__ == "__main__":
    main()
