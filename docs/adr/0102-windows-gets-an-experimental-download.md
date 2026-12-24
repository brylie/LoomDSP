# ADR-0102: Windows gets an experimental download

- **Status:** Accepted
- **Date:** 2026-12-24
- **Related requirements:** FR-APP-01, NFR-PORT-01
- **Supersedes:** [ADR-0097](0097-versions-and-what-a-release-promises.md) in part: in decision 4, that Windows gets no download until it can be checked. Everything else in it still holds, also for Intel Macs.
- **Specification:** [Release downloads](../design/releases.md)
- **Decided by:** Brylie, 2026-12-24.

## Context

FR-APP-01 asks for a desktop app on macOS, Windows, and Linux. ADR-0097 left Windows out of the downloads, for two reasons: the project has no Windows certificate, and no Windows computer to check a release on. Both are still true.

Version 0.1 is an open beta. Brylie wants Windows players in it from the start, and not left to build from source.

A trial build on 2026-12-24 compiled the app on GitHub's Windows machine, started it, drew its interface as data, and rendered a patch to a sound file. Nobody has opened its window on a real Windows PC, heard it, or played it with a MIDI keyboard.

## Options considered

1. **Wait** until there is a certificate and a computer. Nothing untested goes out, but Windows players wait with no date.
2. **An unsigned download, marked experimental.** Windows players can try it and tell us what fails. The first players may meet faults that we have not seen.
3. **A signed download only.** Windows trusts it more. It needs a certificate or a signing service, which takes time to get, and it still does not show that the app works.

## Decision

1. **Each release has a Windows x86_64 download:** a zip with the app, the command-line tool, the library patches, the licence, and a `README.txt`. It is built and smoke-tested by the same workflow as the others.
2. **It is called experimental** on the website, in the release notes, in the README, and in the getting-started guide. Each place says that nobody on the project has a Windows computer, and asks for reports.
3. **It is unsigned, and each place says so** and tells the player what Windows shows:
   - Usually **Windows protected your PC**. The player chooses **More info**, then **Run anyway**.
   - On a PC with Smart App Control turned on, Windows can block the app, and it has no exception for one app. We do not ask anyone to turn a protection off. Those players wait for a signed build.
4. **A Windows fault does not hold back a release** while the download is experimental. If the Windows build itself fails, the release waits until it is fixed or the download is taken out. *Why:* the workflow publishes the files together or not at all.
5. **The word experimental goes away** when a person has passed the manual checks of the release on a real Windows PC, for that release candidate. Signing is a separate, later decision.

*Why:* a beta exists to find faults, and Windows players cannot report any without a download. Saying plainly what is not tested keeps it honest.

## Consequences

- Some players will see a warning, and some cannot open the app at all.
- Reports from Windows players may be hard to repeat without a Windows computer.
- A build adds about seven minutes of machine time to each release. It runs beside the others.
- Source files keep the same line endings on every system (`.gitattributes`), because Windows line endings broke the build.
- Intel Macs still have no download.
- CI still runs the tests on Linux only. The full test suite has not run on Windows.

## Sources

- Microsoft, [SmartScreen reputation for Windows app developers](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation)
- Microsoft, [Smart App Control frequently asked questions](https://support.microsoft.com/en-us/windows/security/threat-malware-protection/smart-app-control-frequently-asked-questions)
