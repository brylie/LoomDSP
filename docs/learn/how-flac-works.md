# How FLAC works

How a sound can take half the space and still come back exactly, why noise cannot, and why reading a file from a stranger needs so many rules. For musicians who wonder what is in the file, and developers who touch the codec.

- **Kind:** explainer.
- **Used by:** [audio codecs specification](../design/audio-codecs.md).
- **Code:** `crates/kudelma-codecs`. The worked example below is the test `the_worked_example`.
- **Read more:** [RFC 9639](https://www.rfc-editor.org/rfc/rfc9639), chapter 4 for the ideas.

## Lossless means exactly the same

An MP3 leaves out what we are likely not to hear. It can be very small, but what it left out is gone, and each new round trip loses more. FLAC leaves out nothing: the samples that come out are the samples that went in, bit for bit. So it can keep a sound that you will pitch down, reverse, and record again.

How can it be smaller, then? It writes the same numbers in a shorter way. There are three ideas.

## Idea 1: guess the next sample

Sound moves smoothly. If the last sample was 23, the next one is more likely to be 25 than -9,000. So both the writer and the reader make the same guess, and the file holds only how wrong the guess was: the **residual**.

Take eight samples of 16 bits, and the simplest guess, "the same as the last one":

| Sample | 10 | 12 | 15 | 18 | 20 | 23 | 25 | 28 |
|---|---|---|---|---|---|---|---|---|
| Guess | none | 10 | 12 | 15 | 18 | 20 | 23 | 25 |
| Residual | none | 2 | 3 | 3 | 2 | 3 | 2 | 3 |

The first sample has nothing before it, so it is written as it is. From it and the residuals, the reader adds its way back: 10, 10 + 2 = 12, 12 + 3 = 15, and so on.

Better guesses exist. "It goes on in a straight line" uses two samples. A **linear predictor** uses up to 32, each times a number of its own that the writer works out for this block and puts in the file. For a ringing note this guesses very well, because a ringing note repeats itself.

## Idea 2: write small numbers in few bits

The residuals are small, but a small number in a 16-bit box still takes 16 bits. FLAC uses a **Rice code**, which gives small numbers short codes.

1. Make the number positive: 0, -1, 1, -2, 2, ... become 0, 1, 2, 3, 4. So 2 becomes 4, and 3 becomes 6.
2. Cut off some low bits, here two. They are written as they are.
3. Write what is left as that many 0 bits and a 1.

| Residual | Made positive | In binary | High part | Low two bits | Code |
|---|---|---|---|---|---|
| 2 | 4 | 1 00 | 1, so `01` | `00` | `0100` |
| 3 | 6 | 1 10 | 1, so `01` | `10` | `0110` |

Each residual takes 4 bits. All seven take 28. With the first sample (16 bits) and the few bits that say which guess and which code were used (8 + 2 + 4 + 4), the block takes **62 bits instead of 128**.

How many low bits to cut off is the **parameter**. Too few, and a loud residual gets a long row of zeros. Too many, and each small one carries bits it does not need. So a block is cut into **partitions**, each with its own parameter: the attack of a drum gets one, and its tail another.

## Idea 3: left and right are alike

The two sides of a stereo sound often move together. Then the difference between them, the **side**, is small, and small numbers are short. FLAC can keep left and side, side and right, or mid (half the sum) and side. The writer tries all four ways for each block.

Half the sum loses its lowest bit. That looks like a loss, but the sum and the difference of two whole numbers are both odd or both even. So the lost bit is the lowest bit of the side, and the reader puts it back.

The difference of two 16-bit numbers needs 17 bits. A reader that keeps it in 16 bits is wrong only on very loud, very wide sound, so a quiet test does not find the mistake.

## Why noise does not shrink

In white noise, no sample says anything about the next. Every guess is wrong by about as much as the sound is loud, so the residual is as large as the sample. FLAC then writes the samples as they are. The file is a little larger than the sound, by its headers.

No lossless method can do better. The last bits of a 24-bit recording are the noise of the microphone and the room, and they cannot shrink. So a recording with a lot of room in it shrinks less than a clean synthesizer pad.

## Why silence shrinks to nothing, and why that matters

A block in which all samples are equal is written as one value. A block of 65,535 silent samples takes about 15 bytes. So a file of 100 kilobytes can hold more than two hours at 48 kHz.

This is not an error. But a program that reads the whole file into memory first can be made to ask for more than the computer has, by a file that fits in an e-mail. This is why our reader gives one block and waits, and why the caller has to say how much it keeps.

## Why a wrong file must not get far

A FLAC file says many things about itself: how many samples it has, how large a block is, how many bits a number takes. A reader that believes it can be led anywhere.

| What the file says | What a trusting reader does | What ours does |
|---|---|---|
| "I have 68 billion samples" | Asks for 500 GB | Takes it as a claim, and counts what comes |
| "This comment is 4 GB long" | Asks for 4 GB | Checks it against the block it is in |
| "Shift right by -3" | Whatever the processor does | Refuses: the standard forbids it |
| Samples larger than 16 bits | Wraps them around: a loud click | Refuses the frame |
| A frame with one changed bit | Plays a click | Refuses: the checksum differs |

There are three checksums: one for each frame header, one for each frame, and an MD5 over all samples, which comes last. They find damage. They do not find ill will, because whoever made the file can make the checksums right. So the checks on the numbers stay behind the checksums, and the tests make the checksums right again before they look.

## Two traps in the writer

- **A sine is not the same everywhere.** Many windows that weight a block are made with a cosine, and sizes are easy to compare with a logarithm. The standard library's cosine may differ in its last bit from one system to the next, so the same patch would save as different bytes on two computers. Ours uses a parabola (Welch's window) and reads a rough logarithm from the bits of the float. Plus, minus, times, division, and rounding give the same result everywhere.
- **A predictor can be too good to be true.** For a signal that is close to a pure tone, rounding can make the error that is left 0 or less. The writer then stops at the last order that made sense. When the coefficients do not fit their 14 bits, it uses another kind of subframe. What it picks is never wrong, only longer: the residual is worked out from the whole numbers that go into the file, so it always comes back.
