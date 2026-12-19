# Metadata crates and online services

Research for ticket [03](../tickets/03-metadata-and-services.md). Checked on 2026-12-17.

How to read the labels:

- **Verified**: read in the primary source on that date, linked in place or under Sources.
- **Tested**: I ran it on this Windows 10 machine with Rust 1.100, in a throwaway project. Small samples, so treat timings as rough.
- **Unverified**: I could not confirm it.

Recommendations are suggestions. Nothing here is decided.

## What this means for Amadeus

- **Reading tags is solved.** `lofty` 0.26.0 covers every common format, artwork, lyrics, ReplayGain and multiple artists.
- **Writing tags is the biggest risk in this area.** `lofty` edits the file in place, with no backup or undo. In September a user lost the audio of 36 songs to a bug that still returned "success". It is fixed, but similar bugs keep turning up.
- **A safe way to write exists.** Copy the file, edit the copy, check it, then swap it in. The swap worked in tests, even while the old file was open.
- **No service blocks a personal, non-commercial player.** Two changed their rules in the last month, though:
  - **Last.fm**: since 1 December 2026, creating an API key needs a paid Pro account ($4.99 a month). Scrobbling stays free once the key exists. Everything else needs Pro for as long as you use it.
  - **AcoustID**: from 1 January 2027, lookups need the user's own key as well as an app key.
- **Lyrics: LRCLIB fits, but the lyrics themselves are not licensed.** Its terms leave copyright to you.
- **Storage: SQLite through `rusqlite` is enough.** At 5,000 tracks every search method I tried took under 20 ms. A separate search engine is not needed.
- **Folder watching helps but cannot be the only method.** Windows can drop events, and nothing is recorded while Amadeus is closed. It needs a rescan as well.

## 1. Tag crates

### Choice of crate

| Crate | Version | Reads | Writes | Note |
|---|---|---|---|---|
| `lofty` | 0.26.0, 2026-12-05 | All common formats | Yes | MIT or Apache-2.0, active |
| `symphonia` | 0.6.1, 2026-08-13 | ID3, MP4, RIFF, Vorbis comments | I found no tag writing | Likely already present for decoding |
| `id3` | 1.17.6, 2026-12-05 | ID3 | Yes | ID3 only |
| `metaflac` | 0.2.8, 2025-01-25 | FLAC | Yes | FLAC only |
| `mp4ameta` | 0.13.0, 2025-05-29 | MP4 | Yes | MP4 only |
| `audiotags` | 0.5.0, 2024-02-01 | Several | Yes | No release since early 2024 |

Versions are verified on crates.io. I looked closely only at `lofty`. The write column for the other crates is from memory, so unverified.

**Recommendation:** `lofty` for reading. Hide it behind your own small interface, because it changes often: 0.23.0 to 0.23.3 were all withdrawn, and 0.25 and 0.26 both removed public functions.

### What lofty covers (verified in its source)

- **Formats:** MP3, FLAC, MP4/M4A, Ogg Vorbis, Opus, Speex, WAV, AIFF, AAC, APE, WavPack, Musepack, DSF, DFF. WMA is not listed.
- **Artwork:** reads embedded pictures. `read_cover_art(false)` skips them, which makes a scan cheaper.
- **Multiple artists:** there are two separate fields. `TrackArtist` is the display text ("A feat. B"). `TrackArtists` is the list ("A", "B"). Album artists work the same way. This matches what MusicBrainz Picard writes. Tested on FLAC.
- **ReplayGain:** track and album gain and peak, in ID3v2, Vorbis comments, MP4 and APE. Opus `R128_*` gains are supported too.
- **Lyrics:** one field may hold plain or synced (LRC) text, so you must inspect the content. In MP3, synced lyrics live in a separate binary frame (`SYLT`) that needs MP3-specific code.
- **MusicBrainz and AcoustID IDs:** supported. If your files already carry them, later lookups become exact instead of guesses.

### How safe writing is

**Writes are in place (verified).** `lofty` shifts the rest of the file in 64 KB blocks. The source has no temporary file, backup or crash protection. A crash or power cut partway through can leave a broken file. For FLAC, MP3 and MP4 it often rewrites far more than it needs to, because padding is not fully used ([#445](https://github.com/Serial-ATA/lofty-rs/issues/445)).

**Bugs have destroyed audio (verified).**

| Issue | Effect | Fixed in |
|---|---|---|
| [#729](https://github.com/Serial-ATA/lofty-rs/issues/729) | Ogg Vorbis: all audio dropped, returned `Ok` | 0.25.5 |
| [#759](https://github.com/Serial-ATA/lofty-rs/issues/759) | MP3 with some APE tags: last 32 bytes of audio deleted | 0.26.0 |
| [#751](https://github.com/Serial-ATA/lofty-rs/issues/751) | MP4: required header overwritten, tags vanish in ffprobe | 0.25.5 |
| [#640](https://github.com/Serial-ATA/lofty-rs/issues/640) | FLAC: corruption when metadata shrinks | 0.24.0 |
| [#790](https://github.com/Serial-ATA/lofty-rs/issues/790) | Custom Vorbis comments silently deleted | 0.26.0 |

The maintainer fixes reports quickly, and many now come from fuzzing. But 0.26.0 is 12 days old and has open reports of its own. Two are regressions that stop some MP3s being read ([#822](https://github.com/Serial-ATA/lofty-rs/issues/822), [#823](https://github.com/Serial-ATA/lofty-rs/issues/823)). One unreadable file must never stop a scan.

**Some defaults change data quietly (verified).**

- Characters that do not fit the tag's encoding become `?`.
- Over-long fields are cut.
- ID3v2.2 and v2.3 tags are saved as v2.4.

The first two can be switched off, and an option writes v2.3 instead.

**A safer write path (tested).**

1. Copy the file to a temporary name in the same folder.
2. Edit the copy and flush it to disk.
3. Re-read the copy. Check the tags, the duration, and that the audio is unchanged.
4. Rename it over the original.

Results:

- The audio was byte-identical on the FLAC I checked. On 16 other sample files, covering the formats above, the new title was saved and the duration was unchanged. An old Musepack SV5 file failed with an error.
- The swap worked while a normal Rust reader had the original open, and that reader kept seeing the old data. So a playing track can probably be edited.
- When another program had the file locked against deletion, the swap failed with "Access is denied" and the original was untouched. Amadeus would need to retry later.

A rename keeps the content safe, but the new file may not inherit the original's creation date or permissions. Windows has `ReplaceFileW`, which does preserve them. Its documentation lists a failure case where, without a backup name, the original is gone and only the new copy remains under its temporary name.

**Recommendation:** keep v1 read-only. When tag editing arrives, always use copy, check and swap, and store the old tags so an edit can be undone. Make "audio unchanged" an automatic check.

## 2. Artwork, tag and fingerprint lookup

| Service | Key | Limit | Personal use |
|---|---|---|---|
| MusicBrainz | None | 1 request a second per IP address | Free if non-commercial |
| Cover Art Archive | None | None at present | Images belong to their owners |
| AcoustID | App key, plus user key from 2027 | About 3 a second per user | Free if non-commercial |
| TheAudioDB | Public free key | 30 a minute | Terms not checked |
| Apple search | None | About 20 a minute | Not suitable |
| Discogs | Not checked | Not checked | Awkward |

All rows verified except where the table says otherwise.

**MusicBrainz**

- Go over the limit and *every* request is refused until you slow down.
- You must send a User-Agent with the app name, version, and a contact link or email. Decide which contact you are happy to send.
- One of my two test calls returned "server is currently busy", so retries are required.
- Core data is public domain. Extra data such as tags and ratings is non-commercial, share-alike.
- At one request a second, 5,000 track lookups take about 85 minutes. Looking up by album is far quicker.
- The docs ask apps not to poll for changes.
- A search engine upgrade is planned for 19 January 2027, so search behaviour may shift.

**Cover Art Archive**

- Needs a MusicBrainz release ID. Offers 250, 500 and 1200 pixel sizes, plus the original.
- Images come from archive.org. Two test downloads took 4 to 5 seconds each. Fetch in the background and keep a local copy.

**AcoustID**

- Identifies a whole file by its sound. Useful only for badly tagged files, which you have few of.
- From 1 January 2027 Amadeus would need a registered app key and your own user key. Both are free.
- The usage rules say non-commercial use is fine. A site banner says "free to use in open source applications". Whether a private, unpublished app counts is not spelled out.
- `rusty-chromaprint` 0.3.0 makes the fingerprints in pure Rust. It calls itself an "in-progress port". I did not check that its output matches the official library.

**Alternatives**

- **Apple:** artwork may only be used to promote store content, next to a store badge. That rules out a music player.
- **Discogs:** data must not be shown if it is more than six hours out of date, which works against a local library.
- **Last.fm:** its terms now exclude all images.
- **fanart.tv:** its site refused my requests, so nothing is established.

**Recommendation:** use artwork in the files and folders first. Then MusicBrainz plus Cover Art Archive, with you confirming each match. Leave AcoustID until a real need shows up.

## 3. Lyrics

**LRCLIB (verified)**

- Free, no key. About 90 requests a minute if you send an app name in the User-Agent.
- Wait 200 to 500 ms between requests. You must obey `Retry-After`, or risk a ban.
- Match by title, artist, album and duration. Duration must be within 2 seconds. That is a good guard against wrong versions.
- Returns plain text, line-synced LRC, and sometimes word-level timing.
- The API terms allow use in apps, including commercial ones, and say to "cache results where appropriate".
- Several outages were reported in October and November 2026. Errors in the lyrics are reported too.

**The legal limit.** LRCLIB's terms say lyrics may be protected by copyright and that you must obtain any rights you need. Other developers have asked for explicit permission to show and store lyrics, and the threads I read had no maintainer answer. Private use at home is low-profile, but I cannot tell you it is licensed. Publishing lyrics back, or sharing files with lyrics embedded, is a different matter. This is not legal advice.

**Alternatives**

- **Genius:** its terms forbid copying or scraping content without written permission. Its API documentation describes songs, and I did not find lyrics text offered.
- **Musixmatch:** a commercial licensed API. I could not read its pricing page.

**Formats**

| Format | Timing | Where |
|---|---|---|
| Plain text | None | Tags or `.txt` |
| LRC | Per line | `.lrc` beside the track, or a tag |
| `SYLT` | Per line or syllable | MP3 only |
| Lyricsfile | Per word | LRCLIB, still a draft |

The `lrc` crate (0.2.0, July 2026) parses line timing. I did not test it. The timing detail for `SYLT` is from memory.

**Recommendation:** look for lyrics in the tag, then an `.lrc` file, then LRCLIB. Keep downloads in Amadeus's own storage, not in your music files. Do not build publishing.

## 4. Scrobbling

Both services count a play the same way: half the track or 4 minutes, whichever comes first. Last.fm also requires the track to be longer than 30 seconds. This is a sensible definition of "a play" for local history too.

**Last.fm (verified, changed this month)**

- Since 1 December 2026 a new API key needs a Pro account, shown as $4.99 a month.
- Staff say a key "can be freely used for scrobbling even after your Pro subscription ends". So the minimum cost looks like one month.
- Free methods: send a play, update or remove "now playing", and sign in. Everything else returns error 33 without Pro. That includes similar artists, play counts and reading your own history.
- The written terms are less clear. The top of the page exempts scrobbling, but clause 2.2 says you must keep Pro active to use the API. The staff announcement is the more specific of the two.
- Other limits: 2 requests a second on average, 50,000 a month, 50 MB of stored data, no AI training, no images.
- Up to 50 plays can be sent at once. Docs recommend saving unsent plays to disk.

**ListenBrainz (verified)**

- Free, run by the MusicBrainz foundation. Needs a personal token you paste in.
- No more than 1 request a second, and follow the limit headers it sends. Up to 1,000 plays per request.
- Same User-Agent contact rule as MusicBrainz.
- You can read your history back, and it offers recommendations. Last.fm now charges for reading.
- It was badly overloaded for about 10 days in July 2026, and briefly in November.

**Crates:** `listenbrainz` 0.8.1 dates from December 2024, though its repository is active. `rustfm-scrobble` has had no release since January 2021. Both services use simple web requests, so writing a small client is realistic.

**Recommendation:** record every play locally first, and treat services as copies. Start with ListenBrainz. Add Last.fm only if you want it enough to pay for a key.

## 5. File watching and storage on Windows

### Watching folders

`notify` 9.0.0 (2026-11-21) is the standard choice. Its companion `notify-debouncer-full` 0.8.0 tidies up bursts and renames.

**Windows limits (verified on Microsoft Learn and in the `notify` source)**

- Changes collect in a fixed buffer. If it overflows, *all* of its contents are thrown away. Microsoft says to rescan the folder.
- `notify` uses 64 KB and reports an overflow with a "rescan" flag. Amadeus must act on that flag.
- There is nothing for changes made while the app is closed.
- Changes inside linked subfolders may not be reported ([#629](https://github.com/notify-rs/notify/issues/629), open).
- Network folders may not report changes at all.

**Tested**

- Creating 5,000 files produced about 16,000 events and no overflow. 20,000 files also caused none. I never saw an overflow happen, so that path needs a deliberate test.
- One safe tag save appears as: temporary file created, original **removed**, temporary file renamed to the original. Handled naively, that looks like a deleted song. It must not wipe play counts.

Windows also keeps a change journal on NTFS drives that covers time when the app is closed. At under 5,000 tracks, comparing file sizes and dates at startup is simpler and works on macOS and Linux.

**Recommendation:** scan at startup by path, size and modified time, and re-read only what changed. Watch while running. Rescan on the overflow flag and on request. Wait a few seconds before treating a missing file as gone, and never delete its history outright.

### Database

| Option | Version | For | Against |
|---|---|---|---|
| `rusqlite` | 0.44.0, 2026-12-10 | Simple, few dependencies, includes SQLite 3.55.0 | Blocking, so run it off the UI thread |
| `sqlx` | 0.9.1, 2026-11-18 | Checks queries when compiling | Async, needs its own runtime |
| `redb` | 5.0.1, 2026-12-02 | Pure Rust | Key-value store, no SQL |
| `turso` | 0.8.4, 2026-11-20 | SQLite rewritten in Rust | Newer, and changing quickly |

- The two SQLite crates cannot easily be combined. `sqlx` 0.9.1 accepts only older versions of the SQLite library that `rusqlite` 0.44.0 needs.
- `rusqlite_migration` 2.9.0 handles schema changes.
- SQLite's write-ahead mode (WAL) lets the UI read while a scan writes. It does not work on a network drive, so keep the database on a local disk.

**Recommendation:** `rusqlite` with SQLite built in, WAL on, and one writer thread.

### Search

I timed 5,000 invented tracks on this machine:

| Method | Time per search | Finds |
|---|---|---|
| SQLite FTS5, word starts | 5 to 6 ms | `bjor` finds `Björk` |
| SQLite FTS5, trigram | 6 to 9 ms | Any 3 or more letters inside a word |
| Plain SQL `LIKE` | 7 to 13 ms | Any letters, accents must match |
| `nucleo-matcher`, in memory | 10 to 17 ms | Missing letters: `bjrk midnght` finds `Björk … midnight` |

Building the rows and both indexes took about half a second. `nucleo-matcher` ran on one thread. It is the matcher from the Helix editor, last released in February 2024.

`tantivy` 0.27.0 is a full search engine. It is built for far larger collections, adds over 40 dependencies, and would be a second store to keep in step.

**Recommendation:** use FTS5 or in-memory matching. Speed will not decide it. The choice is about feel: exact word starts, or forgiving of typos. That belongs in ticket 09.

## Open questions

**For you**

1. Is Last.fm worth a paid month to get a key, or is ListenBrainz enough?
2. Should Amadeus ever write to your music files, or keep its changes in its own database?
3. Which contact link or email may Amadeus send to MusicBrainz, ListenBrainz and LRCLIB?
4. Are you comfortable downloading lyrics that LRCLIB does not claim to license?

**For later checks**

5. Do your files already contain MusicBrainz IDs, ReplayGain and an artists list? A read-only scan would answer this and shape the storage decision.
6. Does AcoustID accept a private, unpublished app?
7. Does `rusty-chromaprint` match official fingerprints?
8. Which Last.fm rule applies to a lapsed Pro account: the announcement or clause 2.2?
9. How does Amadeus behave when the watch buffer really overflows?

## Sources

**Crates**

- crates.io API for all versions and dates, for example [lofty](https://crates.io/crates/lofty)
- lofty 0.26.0: [repository](https://github.com/Serial-ATA/lofty-rs), [changelog](https://github.com/Serial-ATA/lofty-rs/blob/main/CHANGELOG.md), [formats](https://github.com/Serial-ATA/lofty-rs/blob/main/SUPPORTED_FORMATS.md), source files `util/io.rs`, `config/write_options.rs`, `tag/item.rs`
- [symphonia README](https://github.com/pdeljanov/Symphonia), [rusty-chromaprint](https://github.com/darksv/rusty-chromaprint), [lrc](https://github.com/magiclen/lrc)
- [notify](https://github.com/notify-rs/notify): `windows.rs`, changelog, known problems
- [rusqlite](https://github.com/rusqlite/rusqlite) 0.44.0 source, [sqlx](https://github.com/launchbadge/sqlx) 0.9.1 README and `Cargo.toml`, [turso](https://github.com/tursodatabase/turso)
- SQLite: [FTS5](https://www.sqlite.org/fts5.html), [WAL](https://www.sqlite.org/wal.html)

**Windows**

- [ReadDirectoryChangesW](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-readdirectorychangesw), [ReplaceFileW](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-replacefilew), [change journals](https://learn.microsoft.com/en-us/windows/win32/fileio/change-journals)

**Services**

- MusicBrainz: [API](https://musicbrainz.org/doc/MusicBrainz_API), [rate limits](https://musicbrainz.org/doc/MusicBrainz_API/Rate_Limiting), [data licence](https://musicbrainz.org/doc/About/Data_License), [search upgrade](https://blog.metabrainz.org/2026/12/15/search-upgrades-postponed-again-to-jan-19-2027/)
- Cover Art Archive: [API](https://musicbrainz.org/doc/Cover_Art_Archive/API), [home page](https://coverartarchive.org/)
- AcoustID: [web service](https://acoustid.org/webservice), [licence](https://acoustid.org/license), [user key announcement, 2026-11-19](https://blog.acoustid.org/posts/2026-11-19-user-api-keys-required-for-lookups/)
- LRCLIB: [API docs](https://lrclib.net/docs), [API terms](https://lrclib.net/developers/terms), [site terms, 2026-12-04](https://lrclib.net/terms), permission questions [#134](https://github.com/tranxuanthang/lrclib/issues/134) and [#145](https://github.com/tranxuanthang/lrclib/issues/145), [Lyricsfile](https://github.com/tranxuanthang/lyricsfile)
- Last.fm: [API terms](https://www.last.fm/api/tos), [announcement, 2026-11-18](https://support.last.fm/t/api-keys-will-require-pro-from-1st-december/121030), [scrobbling exemption, 2026-11-26](https://support.last.fm/t/api-update-pro-will-not-be-required-to-use-scrobbling-methods/121188), [scrobbling rules](https://www.last.fm/api/scrobbling), [Pro price](https://www.last.fm/pro)
- ListenBrainz: [API](https://listenbrainz.readthedocs.io/en/latest/users/api/index.html), [core](https://listenbrainz.readthedocs.io/en/latest/users/api/core.html), [overload report](https://blog.metabrainz.org/2026/11/23/why-listenbrainz-has-been-slow-this-week-and-why-it-wasnt-july-all-over-again/)
- Others: [Apple search API](https://developer.apple.com/library/archive/documentation/AudioVideo/Conceptual/iTuneSearchAPI/index.html), [Discogs API terms](https://support.discogs.com/hc/en-us/articles/360009334593-API-Terms-of-Use), [TheAudioDB](https://www.theaudiodb.com/free_music_api), [Genius terms](https://genius.com/static/terms), [Picard tag mapping](https://picard-docs.musicbrainz.org/en/latest/appendices/tag_mapping.html)
