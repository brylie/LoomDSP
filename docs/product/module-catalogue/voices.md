# Voices

Part of the [module catalogue](../module-catalogue.md), which says how to read an entry and how to change one.

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-VOICE-01 | Voice merge | Turns a polyphonic signal into one signal: sum, average, last voice, lowest, or highest, with a gate for the voice it picks, or for any voice when it sums. | | M2 | FR-VOICE-03 | Built (`core.voice.merge`) |
| MT-VOICE-02 | Voice split | Separates the voices of a polyphonic signal into outputs. Copying one signal to every voice needs no module: a mono cable feeds every voice. | | M2 | FR-VOICE-05 | Built (`core.voice.split`) |
| MT-VOICE-03 | Voice spread | Gives each voice a different value from one control, by an even spread, a series, or a seeded random set. | Spread, Seed | M2 | FR-VOICE-05 | Built (`core.voice.spread`) |
| MT-VOICE-04 | Voice assigner | Redistributes notes across voices, or doubles them into unison voices. | | M2 | FR-VOICE-02 | Built (`core.voice.assign`) |
