# Notes and chords in a patch

Why a patch stores notes apart from step patterns, why the end of one note must come before the start of the next, and why a chord is stored as a symbol. For musicians who wonder what a clip holds, and developers who write modules that play one.

- **Kind:** explainer.
- **Used by:** [Module data specification](../design/module-data.md#notes) (notes and chords), [polyphony](../design/polyphony.md) (voices and the Chord module).
- **Related:** [Voices and polyphony](voices-and-polyphony.md), [Phase and cycles](phase-and-cycles.md), [Triggers and gates](triggers-and-gates.md).
- **Code:** `crates/kudelma-core/src/data/notes.rs` (a clip), `notes/player.rs` (its events: `go_to` for a step either way, and `jump_to` for a jump), and `crates/kudelma-core/src/data/pattern/chord.rs` (a chord).

## Steps and notes are two different things

A step pattern is a row of boxes. Each box is on or off, and all boxes are the same length. Four on the floor is boxes 0, 4, 8, and 12 of 16.

A played melody does not fit into boxes:

| Note | Starts at beat | Lasts |
|---|---|---|
| C | 0 | 1 beat |
| E | 0.97 | 2.5 beats |
| G | 1 | 0.25 beats |

E starts a little early, and it still sounds when G starts. The obvious way is to use very small boxes, such as 96 in a beat. That fails in two ways: a note longer than one box needs a second kind of mark that says "go on", and two notes at once need a row of boxes each. So a clip is a list of notes, and each note says where it starts and how long it lasts. A hardware step sequencer works like the boxes. A piano roll works like the list.

## The end comes first

Say one note ends on beat 2 and the next starts on beat 2. Both happen on the same sample. Which comes first?

Take a synth with one voice:

| Order | What the voice does |
|---|---|
| Start, then end | The new note asks for a voice. The only one is taken, so it is stolen. Then the old note's end arrives, and can silence the new note. |
| End, then start | The voice becomes free. The new note takes it. |

So ends come before starts. There is one exception. A note with no length starts and ends on the same sample. Its end must come after its own start, or it would never sound and never stop. That gives three groups on one sample: ends of earlier notes, starts, then ends of the notes that just started.

There is a second trap. Two notes of the same pitch can overlap:

```text
beat   0    1    2    3    4    5    6
A      |-------------------|
C                |-------------------|
```

C strikes the voice that A holds, so they are one voice from beat 2 on. If A's end at beat 4 closed that voice, C would stop two beats early. So an end does nothing when a later note of its pitch has started since.

## A note across the loop point

A clip plays in a loop. In a loop of 4 beats, a note that starts at beat 3 and lasts 2 beats goes past the end:

```text
beat   3    4=0   1
note   |----------|
```

The easy way is to end every note at the loop point and start it again. Then a long pad is struck again in each loop, and its envelope starts over with a bump. A player who draws a held note wants it held. So the note goes on over the loop point and ends at beat 1 of the next loop.

A note that is exactly as long as the loop is a limit case. Its end and its next start are on the same sample. It is struck again there: held on forever, it would never have a start again, and a filter envelope would open only once.

## No note is left on

A note that never ends is the worst bug of a sequencer on stage. It comes from one mistake: something takes the note's end away. The clip is replaced while the note sounds, the loop gets shorter, or play jumps to another place.

So the player does not look up the end in the clip. When a note starts, the player writes down when it ends, and keeps that. Another clip changes nothing about it. A jump ends the notes that sound, except a pitch that is held on both sides of it. And a list that is full ends one note before it starts another.

## A clip played backward

A phase can run backward, and then the clip does too. The player reads it as you would read the page from right to left: the right edge of a note comes first.

```text
beat      0    1    2    3
note           |---------|
forward        start     end
backward       end       start
```

So a note starts at its end and stops at its start, and it sounds for as long as before. If the phase turns round inside a note, the note just goes on. That is why the player writes down both edges of a note when it starts, and not only the one it is heading for.

## A chord is a symbol

A chord could be stored as its pitches: C, E, and G. Kudelma stores what a musician would write: a root and a shape, such as `C major`, or "the fifth step of the scale, with a seventh".

The pitches come out when the patch plays, in the Chord module. That is what makes these work:

| Change while playing | With pitches | With a symbol |
|---|---|---|
| The scale changes from C major to C minor | The chord stays and clashes | A chord written as a scale step follows |
| The player wants a wider voicing | Every chord must be drawn again | One knob moves every chord that has no voicing of its own |
| The tuning has 19 notes | The pitches are wrong | The root finds the nearest note |

A name is kept as it was written: Bb stays Bb and does not become A#, because the spelling shows the key.

## How other systems do it

A step sequencer in a modular rack stores steps. A piano roll in a workstation stores notes, as here. A lead sheet stores chords as symbols, as here, and each player chooses the voicing.
