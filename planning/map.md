---
label: wayfinder:map
status: open
created: 2026-12-17
---

# Amadeus: the way to spec.md

## Destination

A `spec.md` at the project root that describes the full product vision for Amadeus, split into phases: a local-file music player for Windows, written in Rust with GPUI, built for one person's daily listening. Phase 1 is precise enough for AI agents to build from; later phases are decided but may be lighter.

## Notes

**Standing facts and preferences**

- Audience: the owner, as a daily player. Not a public release.
- Source: local files. Library is under about 5,000 tracks and mostly well tagged.
- Platform: Windows first. Platform-specific code sits behind clear boundaries so macOS and Linux can follow.
- Goals: speed and feel, looks, sound quality, finding music. **When they conflict, sound quality wins.**
- Listening gear: motherboard or laptop audio, and Bluetooth. No external DAC.
- UI direction: album-art led (large cover grids, immersive now-playing view).
- Builder: mostly AI agents, so decisions should end in explicit contracts and checks.
- The machine: Windows 10 build 19045, Intel UHD 620 graphics, Rust 1.100.0 stable (`x86_64-pc-windows-msvc`).
- Other GPUI players are useful to study. rox, Sonora and Vleer are GPL or AGPL, so never copy their code. Hummingbird (Apache-2.0) and asphonix (MIT) can be reused with attribution.

**Building has started**

On 2026-12-17 the owner asked to build the app before finishing the plan, in Rust and GPUI, with any language allowed for the sound engine. The first version is in `crates/`. It made these choices so it could start. They are provisional, and the open tickets still decide them:

- GPUI 0.3.0 from crates.io, with no component library.
- FFmpeg 9.1 decodes and resamples, and miniaudio handles output, in shared mode at the output's own rate. Both are C.
- SQLite holds the library, the queue and every listen, however short. Music files are only ever read.
- A cover grid, an album page, a bar at the bottom, a full-window now-playing view with a pre-blurred cover, and a queue panel on the right.
- Music carries on through the new output when Windows changes it.

**How to work this map**

- Use the words in [GLOSSARY.md](../GLOSSARY.md), and add to it when a ticket settles a new term.
- Ask the owner with question prompts (`AskUserQuestion`), a recommended answer marked in each.
- Skills to consult: `mattpocock-skills:grilling` and `mattpocock-skills:domain-modeling` for grilling tickets, `mattpocock-skills:prototype` for prototype tickets.
- Resolve one ticket per session. Research tickets are the exception.
- When no tickets and no fog remain, the way is clear: assemble `spec.md` from the closed tickets.

**Tracker conventions (local markdown)**

- One file per ticket in `planning/tickets/`. Frontmatter holds `label`, `status` (`open` or `closed`), `assignee` and `blocked_by` (a list of ticket file names).
- Claim a ticket by setting `assignee` before any work.
- The frontier is every ticket that is open, has no assignee, and whose `blocked_by` tickets are all closed. Take the lowest-numbered one first.
- Resolve a ticket by adding a `## Resolution` section, setting `status: closed`, and adding one line to "Decisions so far" below.
- Research findings live in `planning/research/` and are linked from their ticket. There is no git repo yet, so they are files instead of throwaway branches.

## Decisions so far

<!-- one line per closed ticket: [title](link): gist -->

- [Which crates and online services can supply tags, artwork, lyrics and scrobbling?](tickets/03-metadata-and-services.md): reading tags, storage and search are well covered by existing crates; writing tags is the risky part; every service suits personal use, but a new Last.fm key now costs money.
- [Which Rust audio stack can play local files gaplessly and without glitches on Windows?](tickets/02-rust-audio-stack.md): feasible with Symphonia and a thin output layer; AAC needs its own trimming; on this gear the realistic goal is no gaps, clicks or clipping, not bit-perfect output.
- [What can GPUI do today for a standalone Windows app?](tickets/01-gpui-on-windows.md): enough for this player, and others already ship on it; the gaps are visual effects and smooth motion on a modest GPU.
- [What goes in each phase, and where is the v1 cut line?](tickets/04-phases-and-v1-cut.md): phase 1 is an offline daily player for library music, done after two weeks of sole use; then lyrics and metadata, history and discovery, and sound and visuals last, each specified by behaviour only.
- [What are the things in the library, and how does the queue behave?](tickets/05-library-vocabulary.md): one file is one track, recognised by its audio; albums come from tags; hand-picked tracks play before the rest of the album or playlist, as on Spotify; playlists start fresh and can be exported.

## Not yet specified

- **The signal chain.** Equaliser, crossfade, ReplayGain order, and how visualisers tap the audio without disturbing it. Waits on what sound quality means and how the parts talk to each other.
- **Lyrics and lookup in use.** How lyrics are shown and timed, what correcting a tag feels like, and how a wrong match is undone. Waits on the online services, on whether Amadeus writes to files, and on the window prototype.
- **History and discovery.** Smart playlist rules, and what recommendations could be based on in a small library. Waits on what Amadeus records when you play something.
- **Visual identity.** Type, colour, motion, theming, and whether colour comes from the cover art. Waits on the window prototype.
- **macOS and Linux.** What exactly sits behind the platform boundary. Waits on how the parts talk to each other.
- **Living with it daily.** How it is installed and updated on your own machine, where settings and data live, and what happens when it crashes.

## Out of scope

- **Remote sources**: Navidrome, Jellyfin and other Subsonic-compatible servers. Left out of the vision when choosing later phases.
- **Streaming services, internet radio and podcasts**: the source is local files.
- **Public or commercial distribution**: onboarding, store listings, support for other people's setups, payments.
