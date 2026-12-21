# Amadeus

Amadeus is a music player for Windows, written in Rust with [GPUI](https://crates.io/crates/gpui). You choose the folders that hold your music. Amadeus shows your albums as a grid of covers and plays them with no gap between tracks. It reads your music files and never changes them.

This page explains how it works. Click any line that starts with an arrow to open it.

**Pick a question**

- [What are the main parts?](#what-are-the-main-parts)
- [What happens when I add a folder?](#what-happens-when-i-add-a-folder)
- [How do files become albums?](#how-do-files-become-albums)
- [What happens when I press play?](#what-happens-when-i-press-play)
- [Why is there no gap between tracks?](#why-is-there-no-gap-between-tracks)
- [What plays next?](#what-plays-next)
- [What does Amadeus remember?](#what-does-amadeus-remember)
- [Which keys can I use?](#which-keys-can-i-use)
- [How do I build it?](#how-do-i-build-it)

## What are the main parts?

Amadeus is three Rust crates. `amadeus-core` knows your library, `amadeus-audio` makes the sound, and `amadeus` is the window that joins them.

```mermaid
flowchart TD
    files[("Your music files")]
    subgraph core["amadeus-core"]
        scan["Scan"]
        db[("library.db")]
        library["Library"]
        queue["Queue"]
    end
    subgraph app["amadeus"]
        player["Player"]
        window["Window"]
    end
    subgraph audio["amadeus-audio"]
        engine["Sound engine"]
    end
    speakers(["Speakers or headphones"])

    files -->|"tags"| scan
    scan --> db
    db --> library
    library --> player
    queue <--> player
    player <--> window
    player -->|"commands"| engine
    engine -->|"events"| player
    files -->|"audio"| engine
    engine --> speakers
```

<details>
<summary>Where is each part in the code?</summary>

| Part | File | What it does |
|---|---|---|
| Window | [`crates/app/src/ui/`](crates/app/src/ui) | Draws the album grid, album page, now-playing view, and queue. Handles keys and clicks. |
| Player | [`crates/app/src/player.rs`](crates/app/src/player.rs) | Joins the queue, the sound engine, and the library. The window only talks to this. |
| Covers | [`crates/app/src/covers.rs`](crates/app/src/covers.rs) | Loads cover images in the background, at the size the window needs. |
| Scan | [`crates/core/src/scan.rs`](crates/core/src/scan.rs) | Compares your folders with the database. |
| Albums | [`crates/core/src/albums.rs`](crates/core/src/albums.rs) | Groups tracks into albums. |
| Queue | [`crates/core/src/queue.rs`](crates/core/src/queue.rs) | Decides what plays, and in what order. |
| Database | [`crates/core/src/store.rs`](crates/core/src/store.rs) | Reads and writes `library.db`, a SQLite file. |
| Sound engine | [`crates/audio/src/engine.rs`](crates/audio/src/engine.rs) | Runs the sound thread. |
| Renderer | [`crates/audio/src/render.rs`](crates/audio/src/render.rs) | Turns a run of tracks into one stream of sound. |
| C sound library | [`crates/audio/src/sound.c`](crates/audio/src/sound.c) | Calls FFmpeg to decode files, and miniaudio to reach the speakers. |

[`GLOSSARY.md`](GLOSSARY.md) defines the words the code uses, such as "pick", "lineup", and "loose track".

</details>

<details>
<summary>Why are there separate threads?</summary>

A slow disk or a busy window must not interrupt the music, so the work is split.

- The **interface thread** draws the window and runs the player.
- The **sound thread** decodes files and keeps about one second of sound ready.
- The **audio callback** belongs to miniaudio. It copies that sound to the output, and it never waits for a lock or a file.
- **Background tasks** scan folders and load covers, up to four files or covers at a time.

The player sends the sound thread commands such as `Play`, `Seek`, and `SetNext`. The sound thread sends back events such as `Started`, `Finished`, and `Failed`. Four times a second, the player also reads the current position.

</details>

## What happens when I add a folder?

Amadeus looks through the folder and its subfolders for music, reads each file's tags, and saves what it finds in its database. It scans again each time it starts. Files with the same size and modified time as before are skipped.

```mermaid
flowchart TD
    found["A music file"] --> same{"Same size and<br/>modified time as before?"}
    same -->|"yes"| skip["Skip it"]
    same -->|"no"| read["Read its tags and<br/>fingerprint its audio"]
    read --> place{"Is a known track<br/>already at this path?"}
    place -->|"yes, same audio"| tags["Update its tags"]
    place -->|"yes, different audio"| match
    place -->|"no"| match{"Does the audio match<br/>a track whose file has gone?"}
    match -->|"yes"| moved["Same track, new location"]
    match -->|"no"| added["New track"]
```

The fingerprint is a hash of the first 2 MB of the file's audio, without its tags. It lets Amadeus recognise a track after you move, rename, or retag its file.

**What do you think happens if you change a file yourself?** Each answer applies after the next scan.

<details>
<summary>You rename a file, or move it to another library folder</summary>

It stays the same track and keeps its listening history. The audio still matches.

</details>

<details>
<summary>You fix a typo in its title with a tag editor</summary>

It stays the same track, with the new title. Tags are not part of the fingerprint.

</details>

<details>
<summary>You replace an MP3 with a FLAC of the same song</summary>

The FLAC becomes a new track, because its audio data is different. Amadeus marks the old track as missing.

</details>

<details>
<summary>You delete a file</summary>

Amadeus marks the track as missing and takes it out of the album grid. Its history stays in the database. If the file comes back, so does the track.

</details>

<details>
<summary>Which file types does it look for?</summary>

It looks for `.mp3`, `.flac`, `.m4a`, `.mp4`, `.aac`, `.ogg`, `.oga`, `.opus`, `.wav`, `.aif`, `.aiff`, `.ape`, `.wv`, and `.wma`. The automated tests cover playback of MP3, FLAC, M4A, OGG, Opus, and WAV.

A file with unreadable tags still becomes a track, named after the file.

</details>

<details>
<summary>Where do the covers come from?</summary>

Amadeus looks inside the music file first. If there is no picture in it, Amadeus looks in the same folder for a `.jpg`, `.jpeg`, `.png`, or `.webp` file whose name starts with `cover`, `folder`, `front`, or `album`. It never downloads a cover.

It saves a 256-pixel copy of each cover it shows, so the grid loads faster next time. The backdrop behind the now-playing view is the same cover, blurred and darkened.

</details>

## How do files become albums?

Tags decide, not folders. Files with the same album artist and album title are one album, wherever you store them. Folders only settle the cases that tags leave open.

**Guess how many albums each of these makes, then open it.**

<details>
<summary>The same album as FLAC in one folder and as MP3 in another</summary>

Two albums. Both folders have a track 1, and one album can't have two of them, so each folder becomes its own album.

</details>

<details>
<summary>One album split into folders named <code>CD1</code> and <code>CD2</code></summary>

One album with two discs. If the files have no disc number, Amadeus takes it from the folder name. `Disc 1` and `Disk 1` work too.

</details>

<details>
<summary>Two albums called "Greatest Hits", by different artists, with no album artist tag</summary>

Two albums, if they are in different folders. Without an album artist tag, Amadeus only groups files that share a folder.

</details>

<details>
<summary>One folder of songs by different artists, with the same album title and no album artist tag</summary>

One album, listed under Various Artists.

</details>

<details>
<summary>Songs with no album title at all</summary>

No album. They go to the **Loose tracks** tab, which appears when you have some.

</details>

## What happens when I press play?

The player asks the queue what to play, then tells the sound engine. It also tells the engine which track comes after that, so the next file is lined up long before it is needed.

```mermaid
sequenceDiagram
    actor You
    participant Player
    participant Queue
    participant Engine as Sound engine
    You->>Player: Click track 4
    Player->>Queue: Play this album from track 4
    Player->>Engine: Play track 4
    Player->>Queue: What comes next?
    Queue-->>Player: Track 5
    Player->>Engine: Set next to track 5
    Engine-->>Player: Started track 4
    Note over Engine: Track 4 ends and track 5<br/>follows with no gap
    Engine-->>Player: Started track 5
    Player->>Queue: Move on to track 5
    Player->>Queue: What comes next?
    Queue-->>Player: Track 6
    Player->>Engine: Set next to track 6
```

<details>
<summary>What if a file is broken?</summary>

Amadeus skips it and shows a message with the track's name. After ten failures in a row it stops, so an unplugged drive doesn't make it run through your whole library.

</details>

<details>
<summary>What if I unplug my headphones?</summary>

When Windows moves the sound to another output, Amadeus opens that output and carries on from the same position. If there is no output at all, it shows a message, keeps your place, and tries again every second.

</details>

<details>
<summary>What if I change my mind about the next track?</summary>

The next track may already be in the stream, because the engine works up to a second ahead. In that case the engine drops what it has prepared, goes back to the position you are hearing, and lines up the new choice.

</details>

## Why is there no gap between tracks?

The output never stops between tracks. The renderer writes every track into one continuous stream, so the first sample of a track directly follows the last sample of the track before it.

```mermaid
flowchart TD
    file["Music file"] --> decode["FFmpeg decodes it to<br/>32-bit stereo"]
    decode --> level["Apply the stored<br/>volume level"]
    level --> rate{"Same sample rate<br/>as the output?"}
    rate -->|"yes"| buffer["One-second buffer"]
    rate -->|"no"| convert["Convert the rate"] --> buffer
    buffer --> volume["Apply your volume"] --> out(["Speakers or headphones"])
```

<details>
<summary>What if the file and the output use different sample rates?</summary>

The converter keeps running from one track to the next. Restarting it at each join would leave a small fault in the sound. Between tracks, it only restarts when the next file has a different sample rate.

</details>

<details>
<summary>How does it know which track I'm hearing?</summary>

The engine is always ahead of your ears, so it can't use its own position. It notes the stream position where each track begins, and the audio callback counts what has been played. When the count passes the start of the next track, the engine sends `Started`, and the window changes.

</details>

<details>
<summary>Why don't pause and volume changes click?</summary>

A sudden jump in level makes a click. Amadeus changes the level gradually instead, over at most 12 milliseconds.

</details>

<details>
<summary>What is volume levelling?</summary>

Some files store ReplayGain tags, which say how loud the track is. Amadeus uses them to play tracks at a similar loudness. When you play an album in order, it uses the album's level, so quiet tracks stay quieter than loud ones. If the file also stores its peak, Amadeus never raises the level far enough to distort it.

Files without these tags play unchanged.

</details>

## What plays next?

The queue has two parts. **Picks** are tracks you add by hand. The **lineup** is the album you are playing. Picks play first, once each, and then the lineup carries on.

```mermaid
flowchart TD
    ended["A track ends"] --> one{"Is repeat set<br/>to one track?"}
    one -->|"yes"| again["Play it again"]
    one -->|"no"| picks{"Any picks waiting?"}
    picks -->|"yes"| pick["Play the first pick"]
    picks -->|"no"| rest{"Anything left<br/>in the lineup?"}
    rest -->|"yes"| line["Play the next track"]
    rest -->|"no"| all{"Is repeat on?"}
    all -->|"yes"| top["Start the lineup again"]
    all -->|"no"| stop["Stop"]
```

**Work out what plays, then open the answer.** In each one, you are playing an album with tracks A, B, and C, and you are hearing A.

<details>
<summary>You choose <b>Add to queue</b> for X, then for Y, and then <b>Play next</b> for Z</summary>

A, **Z, X, Y**, B, C. **Play next** puts a track at the front of the picks, and **Add to queue** puts it at the end.

</details>

<details>
<summary>X is waiting in your picks, and you start another album with tracks D and E</summary>

D, **X**, E. A new album replaces the lineup, but your picks stay.

</details>

<details>
<summary>Repeat is set to one track, and you press Next</summary>

B plays, and then B repeats. Pressing Next leaves the repeated track, but repeat stays on.

</details>

<details>
<summary>You turn shuffle on, B and C swap places, and you turn shuffle off while C plays</summary>

The music stops after C, and B never plays. Turning shuffle off restores the album's own order from the track you are hearing, and nothing comes after C.

</details>

<details>
<summary>Repeat is set to everything, and X is in your picks</summary>

A, **X**, B, C, A, B, C, and so on. A pick plays once, and repeat only covers the lineup.

</details>

## What does Amadeus remember?

After a restart, Amadeus comes back to the same queue, track, position, and volume, paused. It also records every listen, however short. There is no screen for that history yet.

All of it stays on your computer, in `%LOCALAPPDATA%\Amadeus`. Amadeus has no network code of its own.

<details>
<summary>What exactly is stored?</summary>

| What | Where |
|---|---|
| Your library folders | `folder` table in `library.db` |
| Each track's location, tags, and fingerprint | `track` table |
| Each listen: when it started, how long you listened, whether it finished, and whether it was a pick, on an album, or shuffled | `play` table |
| The queue, position, and volume | `state` table |
| Small copies of your covers | `covers` folder |

While music plays, Amadeus saves your position every five seconds.

</details>

<details>
<summary>How do I start over?</summary>

Close Amadeus and delete `%LOCALAPPDATA%\Amadeus`. You lose your listening history, your queue, and your choice of folders. Your music files are not affected.

</details>

## Which keys can I use?

| Key | What it does |
|---|---|
| Space | Play or pause |
| Ctrl+Right | Next track |
| Ctrl+Left | Restart the track, or go to the previous one in the first three seconds |
| Ctrl+Up, Ctrl+Down | Volume up, volume down |
| Ctrl+N | Open or close the now-playing view |
| Ctrl+Q | Open or close the queue |
| Esc, Alt+Left | Go back |

## How do I build it?

You need Windows, Rust, Visual Studio 2022 with the C++ tools and a Windows SDK, and the FFmpeg 9.1 DLLs. The DLLs are not in this repository.

<details>
<summary>Show the steps</summary>

1. Clone the repository.

	```powershell
	git clone https://github.com/Tatsumi-03/Amadeus.git
	cd Amadeus
	```

2. Download a **shared** 64-bit build of FFmpeg 9.1. The headers in this repository come from the [gyan.dev](https://www.gyan.dev/ffmpeg/builds/) full build.

3. Create the folder `crates/audio/vendor/ffmpeg/bin`, and copy these four files into it:
	- `avcodec-63.dll`
	- `avformat-63.dll`
	- `avutil-61.dll`
	- `swresample-7.dll`

4. Build and start Amadeus. The build copies the DLLs next to the program.

	```powershell
	cargo build --release
	.\target\release\amadeus.exe
	```

</details>

<details>
<summary>How do I try it without touching my real library?</summary>

Set these variables before you start it:

```powershell
$env:AMADEUS_DATA = "$env:TEMP\amadeus-test"  # keep the database and covers here
$env:AMADEUS_SILENT = "1"                     # keep time, but make no sound
.\target\release\amadeus.exe
```

</details>

## What is missing?

Amadeus is at an early stage. It has no search, playlists, or media key support yet, and the music stops when you close the window. [`CHANGELOG.md`](CHANGELOG.md) lists what each version added.
