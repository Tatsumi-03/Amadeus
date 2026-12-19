---
label: wayfinder:research
status: closed
assignee: research-agent
blocked_by: []
map: ../map.md
---

# Which crates and online services can supply tags, artwork, lyrics and scrobbling?

## Question

What is available for reading and enriching the library, and on what terms?

Cover:

- Tag crates (for example `lofty`): formats and tag types covered, embedded artwork, lyrics fields, multi-value artists, ReplayGain tags, and how safe writing is.
- Artwork, tag and fingerprint lookup: MusicBrainz, Cover Art Archive, AcoustID and alternatives.
- Lyrics: LRCLIB and alternatives, synced formats, and legal limits.
- Scrobbling: Last.fm and ListenBrainz.
- For every service: access terms, API keys, rate limits, and whether personal use is allowed.
- File watching and library storage crates on Windows: `notify`, SQLite bindings, full-text search options.

## Resolution

Closed 2026-12-17 by research. Full findings: [metadata-and-services.md](../research/metadata-and-services.md). These are facts and suggestions; the choices stay with the tickets that use them.

- **Reading tags:** `lofty` 0.26.0 covers every common format except WMA, plus artwork, lyrics, ReplayGain and artist lists.
- **Writing tags:** the main risk. `lofty` edits in place with no backup, and past bugs destroyed audio while reporting success. Copying, editing the copy, checking it and swapping it in worked in a small test.
- **Lookup:** MusicBrainz and Cover Art Archive are free for personal use. MusicBrainz allows one request a second and wants a contact link or email sent with each one. AcoustID needs a user key as well from 2027-01-01.
- **Lyrics:** LRCLIB is free with no key, but does not claim to license the lyrics.
- **Scrobbling:** ListenBrainz is free. A new Last.fm API key has needed a paid Pro account since 2026-12-01. Staff say scrobbling keeps working after Pro lapses, but the written terms are less clear.
- **Storage:** SQLite through `rusqlite` is enough at this size. Every search method tested took under 20 ms on 5,000 invented tracks.
- **Folder watching:** `notify` can lose events and sees nothing while the app is closed, so a startup rescan is needed too.
