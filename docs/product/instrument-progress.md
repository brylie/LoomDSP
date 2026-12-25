# Instrument Progress

Where each acoustic instrument stands: built or not, compared with a recording or not, how far it is from that recording, and what Brylie hears.

- **Kind:** living record. The [instrument catalogue](instrument-catalogue.md) holds the plan and the order. This page holds the state.
- **Source coverage:** the dated [acoustic instrument audit](../research/2026-12-20-acoustic-instrument-coverage.md) maps collection groups and current selectors. A named source match is not a progress state.
- **Last measured:** 2026-12-21, with the [acoustic review tour](../dev/acoustic-review.md#play-a-build). Each distance below is the voice at velocity 127 against one take.
- **Why it exists:** so that work goes to the family that is missing or furthest from its recordings, and no family is polished while another waits.

## How to read it

**Compared with** names the open recordings a voice is measured against. The University of Iowa Musical Instrument Samples include single notes and scales at several strengths. The Versilian Community Sample Library (VCSL, CC0) adds single takes of more instruments. No recording is kept in the repository.

**Distance** is the voice at full strength against its recording: how much brighter (+) or duller (−) it is, in octaves, in the attack and then in the body of the note. Half an octave is a difference that a listener hears at once. A recording is one player, one instrument, and one room, so one take places one point and proves little. A voice that is measured more closely has its own table in its family's specification, and that is said in the row.

**Heard** is Brylie's own words, with the date. A measure that improves is no proof that a voice sounds right: only this column says so.

**State** is one of:

| State | Meaning |
|---|---|
| Planned | In the catalogue, with no code |
| Built | Plays in the lab and as a module, and is not compared with a recording |
| Compared | Measured against at least one recording, and not yet worked on from that |
| Refined | Changed from the measurements, mode by mode or stroke by stroke |
| Accepted | Refined, and Brylie hears it as the instrument |

## How to keep it

- For a bowed string or a pluck, [check the pitch of the take](../dev/acoustic-review.md#compare-at-the-recorded-pitch). Use the matched note to judge tone. Keep the distance here on the named key so the table stays comparable.
- When the distance misses a change in the strike or ring, [follow the bands through the note](../dev/acoustic-review.md#follow-a-frequency-band-through-a-note). Compare the same times after onset and the same parts of the note. For a pitched note, also check which multiples of its pitch change.
- To check a swell, a wobble or a sudden stop, [follow the difference through a note](../dev/acoustic-review.md#follow-the-difference-through-a-note). Put the model first. A positive difference means it is louder at that time. In the shape view each track uses its own peak.
- When one part of the sound fades too soon, [read the difference in each band](../dev/acoustic-review.md#read-the-signed-change-in-each-band). Check the share as well as the level to separate a change of tone from a change of volume.
- Change a row in the pull request that changes the voice, and name that pull request in the row.
- Run the tour after a family changes, and copy its distances here with the date above.
- Quote Brylie's words. Do not sum them up as "good".
- When a recording is added for a voice that had none, change its state to Compared.

## Struck bars and bells (MT-ACOUS-01)

Specification: [bars and bells](../design/bars-and-bells.md).

| Instrument | State | Compared with | Distance, attack and body | Heard | Open |
|---|---|---|---|---|---|
| Marimba | Accepted | Iowa, ten takes, three mallets, C2 to C6. VCSL, seven notes at three strengths. | [Its own tables](../design/bars-and-bells.md#the-marimba-against-recordings). From C4 up: −0.23 to +0.02, and 0.0. Below, with yarn: C3 is −1.49 in the attack, and C2 is −1.24 in the body. | 2026-12-20: "Wow! Much more clean and realistic! loving it". Later rounds: "They sound alright", and a yes to the low bars. | The click on C2, the fourth mode, and a second instrument that rings twice as long. #1300, #1304, #1308. |
| Xylophone | Compared | VCSL, C6, medium mallets, a soft and a loud take | Soft: +0.13 and −0.01. Loud: −0.43 and −0.02. | 2026-12-18: "all good", with the other bars | The loud take's attack is brighter than ours at full strength. Iowa also has a xylophone, which is not fetched. |
| Vibraphone | Compared | VCSL, A4, a hard and a soft mallet | −0.06 and 0.0, +0.01 and 0.0 | 2026-12-18: "a little like a lo-fi ringtone, still a good start" | Motor and pedal are not compared |
| Glockenspiel | Accepted | VCSL, G5, C6, C7 and C8 | +0.56, +0.13 | 2026-12-21: "Glockenspiel is ready." | The C5 file measures 1054 Hz, a C6. The four takes sound an octave above their names. #1324. |
| Celesta | Built | None | | | VCSL and Iowa have none |
| Tubular bells | Compared | VCSL, C4, a soft and a loud take | Soft: −1.03 and −0.82. Loud: −1.54 and −1.11. | | Far duller than both takes in the attack. The tour lets our note go after 190 ms while the take rings on, and what that does to the body measure was not measured. |
| Singing bowl | Built | None | | | VCSL and Iowa have none |
| Kalimba | Compared | VCSL, one take, C#5 | −0.06, −0.02 | | The recorded attack takes 45 ms to rise, ours 0.1 ms. The octave is sure: the take measures 561 Hz, 21 cents sharp, though its file is named C#4. Its other tines ring along. |

## Plucked strings (MT-ACOUS-02)

| Instrument | State | Compared with | Distance, attack and body | Heard | Open |
|---|---|---|---|---|---|
| Nylon guitar | Accepted | University of Iowa, six classical guitar recordings, E2 to B4 | | 2026-12-21: "Guitar and harp are much better :-)" | Softer plucks have less finger rub. Iowa names the Raimundo 118. The strings fitted for the session are unknown. #1326 |
| Steel guitar | Built | None | | | VCSL and Iowa have none |
| Harp | Accepted | VCSL, D4 in the tour, B1 to B6 at two strengths for the fit | −0.12, −0.24 | 2026-12-21: "Guitar and harp are much better :-)" | #1326 |
| Lute | Built | None | | | VCSL and Iowa have none. A harpsichord's lute stop is not a lute. |
| Koto | Built | None | | | VCSL and Iowa have no koto, and no other instrument stands in for it. Names and techniques are checked with sources of the tradition. |
| Kora | Built | None | | | The same, for the kora |

Brylie wants to hear each plucked instrument in its own register.

## Bowed strings (MT-ACOUS-03)

One row stands for the single player and for the section.

| Instrument | State | Compared with | Distance, attack and body | Heard | Open |
|---|---|---|---|---|---|
| Violin | Refined | Iowa, five takes, E5 to C6 | +0.2 to −0.75, and +0.1 to −0.3, but for A5 at −1.1 | 2026-12-18: the section's legato "too flat". Harmonics "like MIDI". Tremolo like "grating wool". 2026-12-20, after the body changed: the solo strings "still sound like electronic synthesizer or some kind of horn", the sections "a bit better". | The body's bridge hill and high cut follow the takes (#1312). A5 stays an octave duller, and the attack of the E string takes up to 0.75 duller: [why](../design/bowed-string.md#against-recordings). It reaches full level in 70 ms, where the takes need 50 to 240 ms. |
| Viola | Compared | Iowa, C4 on two strings | 0.0 and 0.0 on the C string, −0.45 and −0.71 on the G string | 2026-12-17: "good" for a first pass | One string for each note is not chosen as a player chooses it |
| Cello | Compared | Iowa, C3 and E3 | −0.25 and 0.0, +0.26 and −0.10 | 2026-12-18: legato "sounds nice" | E3 is 15 dB noisier in the attack than the take |
| Double bass | Refined | Iowa, E1 and A1 | +0.07 and +0.19, −0.02 and +0.10 | | The body's top follows the two takes (#1312). 7 to 14 dB noisier in the attack. #1292 mended its level in a phrase. |
| Erhu | Built | None | | | VCSL and Iowa have no erhu, and no other instrument stands in for it. Names and techniques are checked with sources of the tradition. |
| Viola da gamba | Built | None | | | VCSL and Iowa have none. A cello is not a viol. |

Still open for the whole family: a held note that stands still where a recorded one moves ([measured](../design/bowed-string.md#against-recordings)), which Brylie hears in every solo voice, the erhu and the viola da gamba too ("artificial", 2026-12-20), the change of bow, the swell of legato, glassy harmonics, and sections that are up to 5.9 dB louder inside a phrase.

## Drums (MT-ACOUS-07)

| Instrument | State | Compared with | Distance, attack and body | Heard | Open |
|---|---|---|---|---|---|
| Snare drum | Refined | VCSL, Modern 1, snares on, v3 | +0.21, −1.64 | 2026-12-20, "Keep the round-four snare" | The wires were too loud, too early and too short. The rise now takes 12 ms beside 10 ms. The dry body still loses high frequencies early. [Drum refit][drums]. |
| Tom | Refined | VCSL, high tom, stick, v2 | −0.53, +0.13 | 2026-12-20, "Replace Tom with the refit" | The blow is still duller and rises faster than this take. [Drum refit][drums]. |
| Frame drum | Compared | VCSL, muted | +0.72, +0.05 | | |
| Bass drum | Refined | VCSL, Bass Drum 1 v3 at half Damp and Bass Drum 2 ff at Ring 3 | Damped +0.17 and +0.33. Concert −0.19 and −0.06. | 2026-12-20, "a big beefy tail", then "Keep this default, Damp and Ring range" | The usual stroke rings for less time than the concert setting. The muffled blow rises in 8 ms beside 26 ms. [Drum refit][drums]. |
| Timpani | Compared | VCSL, one drum, a soft and a loud take. Its main tone is 169 Hz, ours 172 Hz. | Soft: +0.56 and +0.81. Loud: −0.77 and +0.34. | | Our full stroke lies between the two takes in the attack, and is brighter than both in the body. It takes 25 ms to rise, the takes 14 to 16 ms. |
| Hand drum | Compared | VCSL, a high bongo, a soft and a loud take. Its main tone is 300 Hz, ours 313 Hz. | Soft: −0.36 and −0.06. Loud: −0.46 and −0.10. | | The hand drum is no one real drum, so the bongo is a nearby instrument and not its own. VCSL's darbuka sounds an octave lower, and the tour does not read its files. |

[drums]: https://github.com/brylie/LoomDSP/pulls?q=is%3Apr+head%3Acodex%2Fdrums-against-recordings

The [drum specification](../design/drum.md#strikes-against-recordings) names the other takes used to fit each stroke. The body of a recording includes its room. On 2026-12-20 Brylie heard a separate trial of the frame drum and timpani as "a bell more than a drum" and the hand drum as "a bit more plastic than hitting an organic membrane". The three rows above still describe the earlier voices.

## Shaken (MT-ACOUS-08)

| Instrument | State | Compared with | Distance, attack and body | Heard | Open |
|---|---|---|---|---|---|
| Maracas | Refined | None. VCSL and Iowa have none. | | 2026-12-18: "sort of sound like maracas", then like "an egg shaker": wanted bigger, with more mass | #1273 |
| Shaker | Accepted | VCSL, large shaker, down and up strokes | +0.02, +0.17 | 2026-12-21: "Shaker is good now." | A few grains lead the main rush. The stroke back spreads further. #1323. |
| Tambourine | Refined | VCSL, a shake | +0.29, +0.32 | 2026-12-18: "closer", and still "a small child's toy" | The recorded shake takes 33 ms to rise, ours 1 ms. #1273. |
| Sleigh bells | Refined | VCSL, a shake | −0.25, −0.18 | 2026-12-18: "like a Christmas decoration" | #1273 |

Brylie has not heard the shaken instruments since #1273.

## Not built

| Family | State | Recordings at hand |
|---|---|---|
| Reeds (MT-ACOUS-04) | Planned | Iowa. VCSL has a tenor saxophone. |
| Flutes (MT-ACOUS-05) | Planned | Iowa. VCSL has recorders and ocarinas. |
| Brass (MT-ACOUS-06) | Planned | Iowa |
| Struck strings (MT-ACOUS-09) | Idea | Pianos in Iowa and VCSL |
| Free reeds and organ pipes (MT-ACOUS-10) | Idea | VCSL has harmonicas and two organs |
| Buzzing and sympathetic strings (MT-ACOUS-11) | Idea | None found yet |
| Rubbed solids (MT-ACOUS-12) | Idea | VCSL has wine glasses |
| Gongs, cymbals, and steel pans (MT-ACOUS-13) | Idea | Iowa and VCSL |
| Voices (MT-ACOUS-14) | Idea | None found yet |
| Electric strings and tines (MT-ACOUS-15) | Idea | None found yet |
| Scraped (MT-ACOUS-16) | Taken out. A güiro was built, and Brylie asked on 2026-12-24 to remove it before 0.1, as one of the worst sounding models ([what we learned](../research/2026-12-24-guiro-taken-out.md)). | VCSL, a medium scrape. Iowa, scrapes away and towards. |

## Held back

A voice held back is not offered: no list has it, and no library patch uses it. A patch that already uses it still plays ([Choices held back](../design/panels.md#choices-held-back)). The code holds the list (`held_back` in `crates/kudelma-modules/src/acoustic/`). This table gives what Brylie heard. On 2026-12-24 Brylie chose to hold back all ten.

| Instrument | Heard |
|---|---|
| Tambourine | 2026-12-24: "Would be better if it sounded shaken and tapped against a wrist" |
| Violin, viola, cello, and double bass, played alone | 2026-12-20: "still sound like electronic synthesizer or some kind of horn" |
| Erhu and viola da gamba, played alone | 2026-12-20: they "also sound artificial" |
| Timpani and frame drum | 2026-12-20: "a bell more than a drum" |
| Hand drum | 2026-12-20: "a bit more plastic than hitting an organic membrane" |

The bowed strings are all of Bowed String, so the whole module is held back. String Section offers the same six instruments. Only the tambourine was in the clips of 2026-12-24. The other nine are held back for what Brylie heard before. The bowed strings have changed since then: #1361 gave them the body's small resonances, and Bowed String a vibrato.

Brylie heard and kept these on 2026-12-24: tubular bells, celesta, singing bowl, kalimba, steel guitar, lute, koto, kora, maracas, and sleigh bells. String Section stays too, though the clip was of an older model: "Let's keep the newer model that was previewed recently but that isn't in this rendering". Of the maracas: "The inner beads are a little bit loose and rubber sounding like they're bouncing around more than sliding".

To offer a voice again, take its place out of `held_back`, name it again in the module's descriptions and help page, move its patches from `examples/held` back to `patch-library/patches`, and take its row out of this table.

## What comes next

Priorities among the built voices on 2026-12-20

1. **Drums.** Check where individual high tones ring through the strike on frame drum, timpani and hand drum. The frame drum and timpani are up to 0.8 octaves off. Check the snare's late high end separately from the room.
2. **Tubular bells.** The attack is 1.0 to 1.5 octaves duller than the takes.
3. **Violin.** One take of five, A5, is an octave duller in the body, and the attacks are up to 0.75 octaves duller. The other bodies are within a third of an octave (#1312).

Nine voices have no recording at hand. They are celesta, singing bowl, steel guitar, lute, koto, kora, erhu, viola da gamba and maracas.
