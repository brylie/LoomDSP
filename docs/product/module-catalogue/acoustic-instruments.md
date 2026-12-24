# Acoustic instruments

Part of the [module catalogue](../module-catalogue.md), which says how to read an entry and how to change one.

Instruments calculated as they are played, with no recordings. One type is one family, and the player picks the instrument. The [instrument catalogue](../instrument-catalogue.md) lists the instruments, the techniques, and the order to build them. The [specification](../../design/physical-instruments.md) gives the goal and the limits. How each family is split into modules may change as experiments show what works.

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-ACOUS-01 | Struck bars and bells | Bars, bells, bowls, and tines struck with a mallet or plucked with a thumb. Builds on modal synthesis, as the Modal resonator (MT-SRC-06) does. | | M4 | FR-LIB-32 | Built (`core.acoustic.bars` and `core.acoustic.bells`, [Bars and Bells](../../design/bars-and-bells.md)). Bars plays the bars and tines, and Bells the tubular bell and the singing bowl, whose modes are pairs that beat. |
| MT-ACOUS-02 | Plucked strings | A string plucked by a finger or a pick, with a body: guitars, harps, lutes, zithers. | | M4 | FR-LIB-32 | Built (`core.acoustic.plucked-string`, [Plucked String](../../design/plucked-string.md)) |
| MT-ACOUS-03 | Bowed strings | A string driven by a bow whose speed, force, and place can each be moved: the violin family and its relatives. | Seed | M4 | FR-LIB-32 | Built (`core.acoustic.bowed-string` and `core.acoustic.string-section`, [Bowed String and String Section](../../design/bowed-string.md)) |
| MT-ACOUS-04 | Reeds | A reed on a tube or a cone, driven by breath: clarinets, saxophones, oboes, bassoons. | Seed | M4 | FR-LIB-32 | Planned |
| MT-ACOUS-05 | Flutes | A jet of air across an edge, driven by breath: flutes, whistles, pan pipes. | Seed | M4 | FR-LIB-32 | Planned |
| MT-ACOUS-06 | Brass | Lips on a tube, with breath, lip tension, and mutes: trumpets, horns, trombones, tubas. | Seed | M4 | FR-LIB-32 | Planned |
| MT-ACOUS-07 | Drums | A skin over air, struck by a hand, a stick, a mallet, or a kick drum's beater, with a pitch that falls after a hard hit. | Seed | M4 | FR-LIB-32 | Built (`core.acoustic.drum`, [Drum](../../design/drum.md)) |
| MT-ACOUS-08 | Shaken | Many small hits that die away: maracas, shakers, tambourines, sleigh bells, rattles. | Seed | M4 | FR-LIB-32 | Built (`core.acoustic.shaker`, [Shaker](../../design/shaker.md)) |
| MT-ACOUS-09 | Struck strings | Strings struck by hammers, which ring together while a pedal is down: pianos, cimbaloms, dulcimers. | | M4 | FR-LIB-32 | Idea |
| MT-ACOUS-10 | Free reeds and organ pipes | Reeds that set their own pitch, and pipes in ranks: accordions, harmonicas, organs. | Seed | M4 | FR-LIB-32 | Idea |
| MT-ACOUS-11 | Buzzing and sympathetic strings | Strings that touch their bridge, or ring because others do: tanpura, sitar, hurdy-gurdy. | | M4 | FR-LIB-32 | Idea |
| MT-ACOUS-12 | Rubbed solids | Bars, glasses, and plates made to sing by rubbing or bowing. | | M4 | FR-LIB-32 | Idea |
| MT-ACOUS-13 | Gongs, cymbals, and steel pans | Metal that grows brighter after a hard hit, as its parts pass energy to each other. | Seed | M4 | FR-LIB-32 | Built in part (`core.acoustic.cymbal`, [Cymbal](../../design/cymbal.md)): the hi-hat. Ride, crash, gongs and steel pans are not built. |
| MT-ACOUS-14 | Voices | Sung vowels, alone or as a choir. | Seed | M4 | FR-LIB-32 | Idea |
| MT-ACOUS-15 | Electric strings and tines | A string or a tine heard through a pickup: electric guitars, basses, and pianos. | | M4 | FR-LIB-32 | Idea |
| MT-ACOUS-16 | Scraped | Something that crosses ridges: güiro, washboard, ratchet. | Seed | M4 | FR-LIB-32 | Idea. A first güiro was built and then taken out before 0.1, because it did not sound good enough ([what we learned](../../research/2026-12-24-guiro-taken-out.md)). |
