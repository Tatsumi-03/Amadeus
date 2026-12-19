---
label: wayfinder:grilling
status: closed
assignee: kae-ser
blocked_by: []
map: ../map.md
---

# What are the things in the library, and how does the queue behave?

## Question

What do track, album, artist, playlist and queue mean in Amadeus?

Settle:

- Identity: what makes two files the same track, or two folders the same album. Compilations, multi-disc sets, deluxe editions, featured artists.
- What survives a file being moved, renamed or retagged.
- Queue rules: what pressing play on an album does to the current queue, "play next" versus "add to queue", shuffle, repeat, and what is restored after a restart.
- Playlists: their relation to the queue, and import or export.

Start the project glossary from the answers.

## Resolution

Closed 2026-12-17 with the owner. The terms are defined in [GLOSSARY.md](../../GLOSSARY.md). The rules are here.

### Tracks

- One file is one track. The same song on an album and on a best-of is two tracks with separate plays.
- A track survives its file being moved, renamed or retagged outside Amadeus, keeping its plays and playlist places. Amadeus recognises it by its audio.
- A file is only matched to an old track when that track's own file has gone. Identical copies that both exist stay two tracks.
- Replacing a file with a different encoding, such as MP3 with FLAC, makes a new track.
- A missing track leaves the album grid, is greyed out and skipped in playlists, and works again if the file returns. Only the owner removes it for good.

### Albums

- Files with the same album artist and title are one album, wherever they are stored.
- If that would put two files at the same disc and track number, each folder becomes its own album. FLAC and MP3 copies of one album therefore show as two.
- A multi-disc set is one album with disc headings. Missing disc numbers are taken from folder names such as CD1 and CD2, before checking for clashes.
- A deluxe edition is its own album when its title tag differs.
- An album with several main artists and no album artist tag is a compilation, under Various Artists.
- Tracks with no album tag go to one Loose tracks view, not the album grid.

### Artists

- The artist list shows album artists only. Guests and compilation artists are found by search, and their page shows the tracks they appear on.
- "A feat. B" credits A and B. Names containing "&" or commas are never split.

### Queue

- The queue is the picks, then the rest of the lineup.
- Playing an album or playlist starts it at once and replaces the lineup. Picks stay, and play after its first track. A clear button empties them.
- Playing track 4 of an album or playlist continues with track 5 onwards.
- "Play next" puts a track at the front of the picks. "Add to queue" puts it at the end of the picks.
- A pick plays once and is then gone. Repeat covers only the lineup or the current track.
- Shuffle mixes the rest of the lineup once, and the new order is visible. Each track plays once, and picks are not mixed. Turning shuffle off restores the normal order from the current track.
- When everything has played and repeat is off, playback stops.
- After a restart the queue, track and position come back, paused.

### Playlists

- Playing a playlist copies its order into the lineup. Later edits don't change what is playing.
- A playlist can hold the same track twice.
- Phase 1 saves playlists as M3U files and imports none.

### Filled in while writing this up

These follow from the rules above but were not put to the owner one by one:

- An album with no album artist tag and one main artist is listed under that artist.
- Guests don't make an album a compilation. Only different main artists do.
- With no album artist tag, only files in the same folder are grouped, so two different albums called "Greatest Hits" don't merge.
- "Pick" and "lineup" are names chosen for the glossary. "Context" is avoided because GPUI uses it for something else.
