---
label: wayfinder:task
status: open
assignee:
blocked_by: []
map: ../map.md
---

# Survey what your music files actually contain

## Question

Run a read-only scan over the real library and record the facts that later decisions depend on. The owner supplies the folder path and agrees to the scan; the agent does the rest.

Record counts only:

- Tracks, albums, formats, sample rates and total size.
- How many files have embedded artwork, album artist, separate artist lists, ReplayGain, lyrics and MusicBrainz IDs.
- How many files are AAC/M4A, and how many MP3s have no LAME header. These are the two formats that need extra work to play gaplessly.
- Compilations, multi-disc sets, and files with missing or unreadable tags.
- How often the album rules in [What are the things in the library, and how does the queue behave?](05-library-vocabulary.md) would be put to the test: files with no album tag, albums with no album artist, missing disc numbers, two files at the same disc and track number, and files with identical audio.
- Where the folders live: local disk, external drive or network.
