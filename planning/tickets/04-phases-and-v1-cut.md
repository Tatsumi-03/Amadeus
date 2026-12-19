---
label: wayfinder:grilling
status: closed
assignee: kae-ser
blocked_by: []
map: ../map.md
---

# What goes in each phase, and where is the v1 cut line?

## Question

Which features belong to phase 1, and in what order do the rest follow?

The vision already includes local playback, lyrics and metadata, DSP and visuals, and history and discovery. Settle:

- The smallest phase 1 that would make you stop using your current player.
- The order of the later phases, and what each one must deliver to count as done.
- How much detail the spec owes each later phase, given that AI agents will build from it.

## Resolution

Closed 2026-12-17 with the owner. Phase 1 replaces Windows Media Player and VLC for music in the library folders.

### Phase 1: the daily player

**In:**

- Scan library folders, album grid, album pages, search.
- Immersive now-playing view. Polished type and colour, little motion.
- Queue, gapless playback, playlists (create, edit, reorder).
- Volume levelling, using only the levels already stored in the files.
- Media keys, playing on in the tray when the window is closed, and resuming after a restart.
- A silent record of what is played, kept only on this machine, with no screen for it yet. Plays that aren't recorded can't be recovered later.

**Out:**

- Anything online. Phase 1 makes no network requests, and an album without a cover gets a designed placeholder.
- Lyrics and fixing tags (phase 2), and any history screen (phase 3).
- Measuring loudness, equaliser, crossfade, visualisers and rich motion (phase 4).
- Opening files from File Explorer. Stray files still open in the old player, and that doesn't count as going back to it.

**Done when** every automated check passes, and the owner then uses only Amadeus for library music for two weeks with no crash, no audible glitch and no return to the old player.

### Later phases, in order

Each one is done when its checks pass, phase 1's speed and no-glitch targets still hold, the owner has used it for two weeks, and its own test below is met.

| Phase | Contains | Its own test |
|---|---|---|
| 2. Lyrics and metadata | Synced lyrics, artwork lookup, fixing tags | Lyrics follow the song when timed lyrics exist. Missing covers can be found, tags can be corrected, and any wrong match can be undone. |
| 3. History and discovery | Listening history, smart playlists, scrobbling, recommendations | The owner can browse what was played. Smart playlists update themselves, scrobbles survive being offline, and it suggests owned but neglected music. |
| 4. Sound and visuals | Equaliser, crossfade, loudness measuring, visualisers, richer motion | All of them run without an audible glitch. |

The order puts lyrics first because they fill out the now-playing view, gives history time to collect plays, and leaves the riskiest graphics work until last.

macOS and Linux are kept possible by the platform boundary, but no phase promises a port.

### What the spec owes each phase

- **Phase 1:** precise enough to build from.
- **Phases 2 to 4:** features, how they behave, what phase 1 must leave room for, and the done test. The technical design is written when the phase starts.

### Accepted risk

Nobody has counted how many files carry a stored level. The owner chose to keep levelling to stored levels even if that turns out to be few, so phase 1 levelling may do little until phase 4 measures the rest.
