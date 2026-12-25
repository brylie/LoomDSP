# Stutter and tape stop

Two live effects that play with time: a stutter repeats a short slice of the sound, and a tape stop slows the sound down to nothing. [Stutter](../design/buffer-repeat.md) does both.

## A stutter is a loop of what just happened

To repeat a slice, you must have it. So the effect records the sound into a buffer, and when you ask for a repeat it starts a new slice at that moment. For the first slice length you hear the sound as it is, because that sound is the slice being recorded. After that the slice plays again from its start, again and again, until you let go.

This order matters. The repeat begins the instant you press, so it feels tight. If the effect instead repeated a slice from the past, the first repeat would jump back in time.

A slice of a sixteenth note at the tempo gives the classic stutter. Shortening the slice while you hold it makes the stutter faster and higher: a loop of 1/32 repeats 32 times a bar, and a very short loop starts to sound like a pitch of its own.

## Why the seams need a splice

A slice rarely ends at the same level it began. Jumping from its end back to its start is a step, and a step is a click. So at each seam the effect crossfades over 2 ms: the new pass fades in while the old pass, carried on a little past its end, fades out.

The fades are `sin²` and `cos²` of the same angle. They add to exactly 1, so a steady sound passes the seam at the same level. Two copies of nearly the same sound are correlated, so their amplitudes add, and gains that sum to 1 keep the level.

## A tape stop is a falling speed

When a tape machine or a turntable loses power, it slows down. The sound slows with it, and its pitch falls, because every cycle takes longer to pass the head.

To copy this, the effect writes the sound into a delay line and reads it at a speed that falls from 1 to 0. Reading at speed `s` means the read falls `1 - s` frames further behind the write each frame. At speed 1 the read keeps up; at speed 0 it stands still.

If the speed falls evenly over a time `T`, the read is `T / 8` behind halfway through, and `T / 2` behind at the halt: the area under the falling speed. A 4 s stop needs a line of 2 s.

At the very end the read is crawling over one sample, which would hold a constant level. So over the last part of the fall the level fades with the speed, and the halt is silent.

## Further reading

- U. Zölzer (ed.), *DAFX: Digital Audio Effects*, 2nd ed., Wiley, 2011, chapter 6, on time-segment processing.
- J. O. Smith, *Physical Audio Signal Processing*, on variable delay lines.
