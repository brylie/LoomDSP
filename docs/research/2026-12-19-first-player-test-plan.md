# First player test plan, 2026-12-19

- **Kind.** Dated research snapshot: a plan for a small user test, and the state of the test build on this date. It is frozen. The results go in a new snapshot, not here.
- **Date and build.** 2026-12-19. `main` at [`77eef29c`](https://github.com/brylie/LoomDSP/commit/77eef29c0655ae7cfa15b14f94f5fba4f3a3c233), with the ad hoc signing fix from the same pull request as this plan. macOS 27.0.1, Apple Silicon.
- **Method.** Read the vision, roadmap, personas, the visual system, the UI layer and canvas accessibility specs, and the `ux-review` skill. Built the release zip with `scripts/package-release.sh macos arm64`, unpacked it as a download would be, checked its signature and Gatekeeper's answer, and drew the first windows a player meets from the app inside that zip.
- **Limits.** Nobody was recruited or contacted. No VoiceOver output was heard and no Gatekeeper dialog was clicked through: both are steps in Brylie's pilot (below). The windows were drawn headless, so no audio was heard.

Nothing so far has been judged by a player from outside the project, except one viewer whose remark ("Windows NT") started the calmer-controls redesign. The vision's success measures are "first proposals" to revisit "with the feedback of the first players, in M3.5" ([vision](../product/vision.md#success-measures), [roadmap](../product/roadmap.md#m35-studio-and-polish)). This is that first round. The [release polish snapshot](2026-11-19-release-polish.md), step 3, suggested such a round, and the [canvas accessibility spec](../design/canvas-accessibility.md) says native screen reader playtests are still pending.

## Which build to test

**Decided by Brylie, 2026-12-19: "Wait for calmer".** The redesign of the controls is on `claude/calmer-app`, not yet on `main`, and "Does the look earn trust?" would get a different answer on each. So the sessions wait until the calmer controls merge. The test build is `main` after that merge, signed with the Developer ID and notarised once the key exists (section 8). Record its commit on every recording sheet.

The tasks below do not depend on the look, so the calmer controls change none of them. Check the task wording against that build during the pilot, in case a control was renamed.

## 1. Goals

We want to answer six questions. Each has the evidence that answers it.

| Ref | Question | Evidence |
|---|---|---|
| Q1. Sound and flow | Can a musician get from opening the app to playing a sound quickly, and then stay with the music rather than the tool? | Time to first sound. Where they stop to read or ask. Whether they keep playing after a task is done. |
| Q2. Controls | Do they find a control, change it, hear the change, and undo it? | Task completion, wrong targets, what they say they expected. |
| Q3. Patching | Can they connect a cable and add a module from the browser? | Completion, search words they type, missed ports. |
| Q4. MIDI | Does a MIDI keyboard play at once, and can they map a hardware knob? | Completion, where they looked for the setting. |
| Q5. Trust | Does the look and behaviour earn trust as a finished instrument? | Words they choose in the first look, and the closing questions. |
| Q6. Screen reader | Can a VoiceOver user build and play a small patch with no sighted help? | Completion of the VoiceOver tasks, what VoiceOver said at each step, where focus was lost. |

Q6 is the vision's access measure on a small scale: "A screen reader user builds the tutorial's subtractive synth and plays it, with no help from a sighted person."

What a newcomer meets first, seen in the test build:

- **An empty start is quiet.** With no file, the window opens with one Transport tile, and the right column asks for authors, credit, tags, and a licence. The only hint about making sound is a small line, "Press A over the canvas to add one." Hold note cannot be heard on a new patch, because nothing reaches Audio Out. This is read from the getting-started guide and the [November play test](2026-11-19-desktop-playtest.md), not heard here, and [#505](https://github.com/brylie/LoomDSP/issues/505) is still open. So every task starts from an example patch except the one that tests building.
- **Opening an example takes the file dialog.** Examples are in `patch-library/patches` beside the app in the download. Read, not seen: the Browse button lists the player's own patches, and the library browser inside the app is planned for M4 ([patch library spec](../design/patch-library.md)). Brylie opens the first patch with each participant, then they use Open or Recent.
- **The toolbar is long and even.** Fifteen buttons of the same grey, with Panic in red as the brightest thing on screen. At the default framing of a larger patch, tile text is small.

## 2. Participants

Four people, each in their own session.

| Code | Who | Why |
|---|---|---|
| Player A | A musician with no modular experience. Plays an instrument or a DAW. | Tests whether the app makes sense from scratch. The vision says LoomDSP is a place to learn. |
| Player B | A musician who uses hardware modular (Eurorack) or VCV Rack. | Tests whether a patcher's habits carry over: cables, normals, search words. |
| Player C | A musician who uses Bitwig Grid or a similar software modular. | Tests expectations about polish and modulation. Optional if only two musicians are found. |
| Player V | A musician who uses VoiceOver on macOS every day. | Tests Q6. Uses their own Mac, with their own VoiceOver settings. |

The codes are letters, so they cannot be read as milestone or priority names. Use them everywhere: on sheets, file names, and in the results. Names stay with Brylie only.

### Recruiting questions

Ask these before booking. None asks for personal data beyond what the session needs.

1. What do you use to make music now? Which instruments, apps, or hardware?
2. Have you used modular synthesis? Hardware, software, or none? About how long?
3. Which Mac do you use, and which macOS version? (Settings, General, About.) Apple Silicon or Intel?
4. Do you have a MIDI keyboard or a controller with knobs you could bring or use? (We can lend one.)
5. Are you happy to think aloud while you work, for about 45 minutes?
6. For Player V only: how long have you used VoiceOver? Do you use Quick Nav, and do you use a braille display? Which apps do you make music with?
7. Would you agree to a screen and sound recording? (A "no" is fine; we take notes instead.)
8. Do you need anything to take part comfortably: breaks, a quieter room, more time, a different time of day?

Do not recruit anyone who has built LoomDSP or read its code. Avoid close friends where you can, because they are kinder than strangers.

## 3. Tasks

Every starting patch is in `patch-library/patches/` and ships in the download, so no new patch was needed. Times are a guide. When a task runs past its time, thank the participant, show the answer only if they ask, and move on. A task they give up on is data, not a failure.

| # | Task (as said to the participant) | Start | Success signal | Watch for | Time |
|---|---|---|---|---|---|
| T0 | "Here is the app with a patch open. Without touching anything, tell me what you think it is and what you could do with it. Give me three words for how it looks." | `drifting-bed.ron`, already open and running | They say something about what it is. Note the three words. | Where the eye goes first. Words such as "old", "busy", "technical", "calm", "pro". Whether they see that it is playing. | 2 min |
| T1 | "Make it play a note." | `subtractive.ron`, opened by Brylie | A note is heard. Record the time from the prompt to the first sound. | Do they reach for the MIDI keyboard, Hold note, or the canvas? Do they check the output in the bottom bar? Target from the release polish snapshot: within one minute. | 3 min |
| T2 | "Make the sound brighter, then darker. Then make the note ring longer after you let go. Then put it back as it was." | `subtractive.ron` | Cutoff changes while playing. The release of the amplitude envelope changes. Undo or a typed value brings them back. | Do they find Cutoff on SVF and Release on the second envelope? Drag, wheel, or typed value? Do they know which envelope is which? Do they find Undo? | 4 min |
| T3 | "Make the sound move by itself: let something slowly sweep the brightness." | `subtractive.ron` | A slow LFO modulates Cutoff, by a cable to the Cutoff input or a drag onto the knob, and the sweep is heard. | How they open the module browser. The words they type (note "LFO", "modulator", "wobble"). How they find the port. Whether a missed port target makes them retry. | 6 min |
| T4 | "Use a knob on your controller to change the brightness." | `subtractive.ron`, controller plugged in | A hardware knob moves Cutoff. | Do they find MIDI learn? Do they understand the learn state? Skip if no controller. Note: the keyboard should already play in T1 with no setup. | 4 min |
| T5 | "Start a new patch and make something you can play from the keyboard." | New (empty) | A note plays through Audio Out. | Search words (note "VCO", "oscillator", "ADSR", "synth"). Whether they find Synth voice, or build from parts. How many cables before the first sound. Whether they read port names, colours, or shapes. | 8 min |
| T6 | "Save this patch, close it, and open it again." | Their T5 patch, or `subtractive.ron` | The patch reopens as it was. | Save, the credit question if it appears, Recent. | 3 min |

If time is short, drop T6, then T4. Keep T0, T1, and T5: they answer the trust, first sound, and patching goals.

Signals that the session is going well for flow: the participant plays on after a task without being asked, or says what they want to try next. Note these as carefully as the problems.

## 4. Session script (musicians, about 45 minutes)

Brylie reads the parts in quotes. Say them in your own words if that is more natural, but keep the meaning, and do not add hints.

### Before the participant arrives (10 minutes, not counted)

- Install the test build on the Mac to be used and pass the first-launch check (section 8).
- Turn the volume to a comfortable level. Connect the MIDI keyboard and check it plays `subtractive.ron`.
- Open `drifting-bed.ron` and leave Transport running.
- Start the recording only after consent.
- Have the recording sheet ready, one per participant.

### Introduction (5 minutes)

"Thank you for coming. I'm testing a new music app called LoomDSP, and I want to see where it is easy and where it gets in the way. We are testing the app, not you. If something is confusing, that is exactly what I need to find."

"Please think aloud while you work: say what you are looking for, what you expect, and what surprises you. I may not answer questions during a task, because I want to see what you would do on your own. I'll answer everything at the end."

"You can stop or take a break at any time, and you can skip any task." Then go through the consent note (section 6).

### Tasks (30 minutes)

Run T0 to T6 in order. Say each task once, as written. Then stay quiet.

Think-aloud prompts, when the participant goes silent for more than about 15 seconds:

- "What are you looking for now?"
- "What do you expect to happen?"
- "What are you thinking?"

When they ask for help:

- "What would you try if I weren't here?"
- After about two minutes stuck: "Would you like to move on?" Then note it as not finished.

Do not say:

- Leading questions: "Did you see the Hold note button?", "Was that easy?", "Do you like the colours?"
- The name of a control before they find it.
- "Right" or "good" after an action. It tells them they guessed well.

Neutral follow-ups for after a task: "How did that go?", "What did you expect there?", "What would you change?"

### Closing questions (8 minutes)

1. "In your own words, what is this app for?"
2. "What was the easiest part? What was the hardest?"
3. "Was there a moment where you forgot about the app and just played? When?"
4. "If you saw this app on a stage or in a studio, what would you think of it?"
5. "Look at it once more. Does it look like a finished instrument? What would make it look more trustworthy?"
6. "Would you use it again? For what?"
7. "Is there anything I didn't ask that you want to say?"

### Debrief (2 minutes)

Answer their questions now. Thank them. Tell them how their notes will be kept (section 6). Stop the recording.

## 5. VoiceOver session script (Player V, about 45 minutes)

Player V uses their own Mac, their own VoiceOver voice and speed, and their own keyboard. Brylie must not take the keyboard. If Brylie needs to see what VoiceOver says, turn on the VoiceOver caption panel only with Player V's agreement.

### Pilot first (Brylie, 15 minutes, before booking Player V)

Nobody has listened to the app with VoiceOver since the spike that found the macOS gaps. Before Player V's session, Brylie runs these with VoiceOver on (Cmd+F5), with the screen covered, and notes what is said:

1. The first-launch check of the downloaded app (section 8), by VoiceOver alone.
2. Open `subtractive.ron`. Does VoiceOver read the window title and the toolbar buttons by name?
3. Press O on the canvas. Is the outline summary read? Do Down, `[`, and `]` move as the [canvas accessibility spec](../design/canvas-accessibility.md) says?
4. Enter on the SVF row, then change Cutoff with the arrows. Is the knob's **name** read, or only its value? [#960](https://github.com/brylie/LoomDSP/issues/960) (open) says the macOS adapter may read a slider with no name.
5. Press A, type "synth voice", press Enter. Is the browser list read?
6. With a tile selected, press C. Are the port lists read?

If step 4 or 5 fails, fix that before Player V's session, or tell Player V at the start which part is known to be broken, so their time goes to what we do not know.

VoiceOver's Quick Nav turns letter keys into VoiceOver commands. Ask Player V to turn Quick Nav off while in LoomDSP, in whatever way they usually do, because the app uses single letters (A, C, O, `[`, `]`).

### Introduction (5 minutes)

As for the musicians, plus: "Please use VoiceOver the way you normally do. Tell me what you hear when it helps, and tell me when VoiceOver says something unclear, too much, or nothing."

Give Player V the app's keys in a short list before starting, in text they can read with VoiceOver, because these keys are not discoverable by ear yet. Use the in-app list (Keyboard shortcuts button) or this one:

| Key | What it does |
|---|---|
| Ctrl+Tab, Ctrl+Shift+Tab | Move between the canvas, the right column, and the toolbar |
| O | Open the patch outline |
| `[` and `]` | Follow the signal upstream and downstream |
| Cmd+`[` | Back to where the last jump started |
| Enter | On an outline row, go to that module's first control |
| A | Add a module (opens a search list) |
| C | With a module selected, connect one of its ports |
| Cmd+Z | Undo |

### Tasks (30 minutes)

| # | Task | Start | Success signal | Watch for | Time |
|---|---|---|---|---|---|
| VO1 | "Open the patch called subtractive and make it play a note." | App open with no patch. The file is in `patch-library/patches` beside the app. | The note is heard. | The file dialog. Finding Hold note in the toolbar, or using their MIDI keyboard. | 5 min |
| VO2 | "Find out what this patch is made of, and where the sound goes." | `subtractive.ron` | They can say roughly: notes to an oscillator, a filter, an amplifier, the output. | The outline: summary, order, row length, verbosity. `[` and `]`. | 7 min |
| VO3 | "Make the sound brighter, then put it back." | `subtractive.ron` | Cutoff changes and is restored with Undo. | Whether the knob's name and unit are read. Whether focus lands where they expect after Enter. | 5 min |
| VO4 | "Start a new patch and make something you can play." | New | A note plays through Audio Out. | Module browser by ear. Connecting with C. Knowing what is connected. Hold note to check. | 10 min |
| VO5 | "Save it and open it again." | VO4's patch | It reopens. | The save dialog and Recent. | 3 min |

Drop VO5 first if time is short. Keep VO2 and VO4.

### Closing questions (8 minutes)

1. "How did the app compare with other music software you use with VoiceOver?"
2. "Where did VoiceOver say too much, too little, or the wrong thing?"
3. "Did you always know where you were? When did you not?"
4. "Could you build a patch on your own with what you have now? What is missing?"
5. "What would you fix first?"
6. "Is there anything I didn't ask that you want to say?"

## 6. Consent and privacy

Read or send this note before the session, in an accessible format (plain text or an email body, not a scanned PDF). Ask for a spoken or written yes for each choice.

> **About this session**
>
> You are helping test LoomDSP, a free, open-source music app in an early stage. We are testing the app, not you.
>
> The session takes about 45 minutes. You can take a break, skip a task, or stop at any time, with no need to give a reason.
>
> **Recording.** With your agreement, we record the screen and the sound in the room, so we can check our notes later. You can say no and we will take written notes only. You can ask us to stop recording at any point.
>
> **What we keep.** Your name stays with the person running the session. Our notes use a code, such as "Player A", never your name. Recordings are used only to check the notes, are not shared or published, and are deleted after [Brylie fills in: when, for example once the results are written up].
>
> **What we publish.** A summary of what we learned goes into the project's public documents on GitHub, in our own words. It never names you, quotes you in a way that identifies you, or includes images of you or your screen with personal details on it.
>
> If you have questions later, or want your notes removed, contact [Brylie fills in: how].

Rules for Brylie:

- Keep names, contact details, consent answers, recordings, and filled sheets **outside the repository**, in a place only Brylie can reach. Brylie decides where and for how long, and fills in the two blanks above.
- The results snapshot in `docs/research/` uses codes only. Paraphrase rather than quote. Leave out the participant's job, city, or anything that could identify them in a small music community.
- Do not commit screenshots from a participant's Mac. The Preferences screen shows real device names.
- Write the anonymised notes within a day of the session, while memory is fresh, then delete the raw recording when the blank above says.

## 7. Recording sheet

One sheet per participant. Copy it outside the repository and fill it there.

```text
Participant code:          Date:            Build commit:
Mac and macOS:             Input: mouse / trackpad / keyboard only / VoiceOver
Modular background:        Controller used:
Recording: yes / no

First-launch check (section 8): passed alone / needed help / failed. Notes:

T0 first look. Three words:            Where the eye went first:

| Task | Done (yes / with help / no) | Time | What they did | What they said | Finding refs |
|------|-----------------------------|------|---------------|----------------|--------------|
| T1   |                             | first sound at: |  |                |              |
| ...  |                             |      |               |                |              |

Flow moments (played on, said what they want next):

Closing answers: 1.  2.  3.  4.  5.  6.  7.
```

### Findings

Each finding gets one row, numbered across all sessions (F1, F2, ...), so the same problem met by two people is one finding with two participants.

| Ref | Task | Participants | What happened | Severity | Lens | Direction |
|---|---|---|---|---|---|---|

Severity follows the [`ux-review` skill](../../.claude/skills/ux-review/SKILL.md#5-report):

- **High:** blocks the task or misleads the player. An accessibility barrier that stops Player V finishing a task is High, however few people it affects.
- **Medium:** slows the player, needs help, or looks broken.
- **Low:** polish. Several Low findings with one cause count as one finding, ranked by their joint effect.

Lens is one of accessibility, usability, functionality, consistency, convention, gestalt, aesthetics, as in the skill. Keep the participant's words apart from the moderator's reading of them.

### How findings feed back

1. Within a week of the last session, write a results snapshot, `docs/research/YYYY-MM-DD-first-player-test-results.md`, with codes only. Include the time to first sound for each participant, the completion table, the three-word first looks, and the findings table.
2. Sort each finding as the `ux-review` skill does: a bug against an agreed spec, a spec that causes it (change the spec), an accepted ADR that causes it (a new ADR), or already filed.
3. **Fix, do not file, where we can.** A finding that a pull request already in flight touches is fixed in that pull request. One that is small is fixed in its own pull request, with the spec updated in the same change. Only work too large for the current milestone becomes an issue, through `/retro`, with Priority and Size, linking the results snapshot.
4. Update the vision's success measures with what the round showed, since they were left open for this.
5. Run the same plan again after the fixes land, with new participants, and compare.

## 8. The test build

### State on 2026-12-19

- **No release exists.** `gh release list` is empty and the release workflow has never run.
- **A manual run of the release workflow builds without publishing.** Run it by hand (Actions, Release, Run workflow): it builds `macos-arm64` and `macos-x86_64` zips, smoke-tests them, and keeps them as workflow artifacts. Only a pushed tag publishes a release. Downloading a workflow artifact needs a GitHub sign-in, so Brylie downloads it and sends the zip to the participants, or brings it on a USB stick.
- **A local build covers this Mac's architecture only.** `scripts/package-release.sh macos arm64` after `cargo build --release -p loom-app -p loom-cli` gives `dist/LoomDSP-0.1.0-macos-arm64.zip`, about 15 MB. For an Intel Mac, use the workflow's `macos-x86_64` zip.
- **Minimum macOS:** 11.0 (`LC_BUILD_VERSION` of the binary).

### What blocked a clean install, and what was fixed

**Fixed in this pull request: the bundle's signature was broken.** The linker signs the `loom-app` binary ad hoc, but that signature does not cover the bundle's `Info.plist`. Checked on the unpacked zip:

```text
codesign --verify --deep --strict  ->  code has no resources but signature indicates they must be present
syspolicy_check distribution       ->  Fatal: Code has no resources but signature indicates they must be present
```

On Apple Silicon, a downloaded app with an invalid signature can be reported as damaged, with no Open Anyway. `scripts/bundle-macos.sh` now signs the whole bundle ad hoc (`codesign --force --sign -`), which needs no certificate. After the fix, on the same unpacked zip:

```text
codesign --verify --deep --strict  ->  valid on disk, satisfies its Designated Requirement
spctl -a -t exec (quarantined)     ->  rejected
syspolicy_check distribution       ->  Warning: adhoc signed. Fatal: no notarization ticket stapled.
```

"Rejected" is the expected answer for any app without a Developer ID. It is the case the player can pass in System Settings.

**Fixed in this pull request: the first-launch steps were out of date.** `README.txt`, the project README, the getting-started guide, and the releases spec said to right-click the app and choose Open. Since macOS 15, that no longer passes the check. This is from Apple's change in macOS 15 as recalled, not seen here: no Gatekeeper dialog was clicked through for this snapshot, so the pilot checks the wording. The steps now say: double-click, close the message, then System Settings, Privacy & Security, **Open Anyway**, password, **Open Anyway** again. The right-click way is kept for macOS 14 and older. The getting-started guide also pointed at an `examples` folder that the download does not have; it now says `patch-library/patches`.

**Ready, waiting only for the key: Developer ID signing and notarisation.** Brylie has the Apple Developer Program membership and makes the certificate next. This pull request adds what the build needs, so signing then takes only the key:

1. `scripts/sign-macos.sh` signs with the **Developer ID Application** certificate and the **hardened runtime**, notarises with `notarytool`, staples the ticket, and checks the result. `scripts/package-release.sh` runs it before it zips the app.
2. `scripts/macos-entitlements.plist` asks for `com.apple.security.device.audio-input` only, because the hardened runtime blocks audio input without it. MIDI and audio output need no entitlement. Checked here with an ad hoc stand-in for the certificate (`LOOM_SIGN_IDENTITY=-`): the app signs with the runtime flag and the entitlement, and starts. Sound and MIDI under the hardened runtime are not yet checked: that is a step in the checklist.
3. Two settings name the certificate and the notary profile: `LOOM_SIGN_IDENTITY` and `LOOM_NOTARY_PROFILE`. The key and the password stay in the keychain. With neither set, the build is signed ad hoc, as before.
4. [macOS signing](../dev/macos-signing.md) is Brylie's checklist: the certificate, the app-specific password, the keychain profile, a backup of the key, the build, the checks on a second Mac, and what to send testers.

The notarisation half of the script has never run, because it needs the real profile: Brylie's first signed build is its first test.

Not done: signing in the release workflow. It needs the certificate and the notary password as GitHub secrets, and stays off until they exist ([releases spec](../design/releases.md#signing)).

Until a notarised build exists, every participant meets the Open Anyway step once. With a notarised build, they see only the usual question about an app downloaded from the internet.

**What this means for the sessions:**

- **Musicians:** Brylie installs the build and passes the check before the participant sits down, so the session time goes to the tasks. If a participant uses their own Mac, ask them to install it before the session and note whether they managed alone: that is a finding too.
- **Player V:** with a notarised build, the only check is one dialog. Without one, the check is a series of dialogs and System Settings panes. It should be doable with VoiceOver, but it has not been tried. Try it in the pilot. If it fails, Brylie and Player V do it together before the session starts, by voice, with Player V at the keyboard. As a last resort, with Player V's agreement, removing the quarantine mark in Terminal skips the check for this one app: `xattr -dr com.apple.quarantine /path/to/LoomDSP.app`.
- **Translocation:** until the player moves `LoomDSP.app` with the Finder, macOS may run it from a hidden copy. The bundled patches are still found, because the download marks them. Ask participants to keep the app and the `patch-library` folder side by side, as unpacked.
- **Microphone:** the app may ask for microphone access the first time audio starts. Any answer is fine for these tasks, which use no audio input. Note what the participant chose and whether the question surprised them.

### Steps for Brylie

1. Wait until `claude/calmer-app` has merged, and note the commit of `main` to test (section "Which build to test").
2. Build and sign it locally for both kinds of Mac, following [macOS signing](../dev/macos-signing.md). Without the certificate, run the release workflow by hand on that commit, or build locally for Apple Silicon only.
3. Unzip the build on a Mac that has never run LoomDSP, run the three checks from the signing page, open it following `README.txt`, play `subtractive.ron` with Hold note and a MIDI keyboard, and hear sound.
4. Run the VoiceOver pilot (section 5).
5. Send each participant the zip, or install it on the test Mac.
