---
label: wayfinder:research
status: closed
assignee: research-agent
blocked_by: []
map: ../map.md
---

# Which Rust audio stack can play local files gaplessly and without glitches on Windows?

## Question

Which crates should the choice be made from, and what does each one really support?

Cover:

- Decoding: format coverage (FLAC, MP3, AAC/M4A, ALAC, Opus, Vorbis, WAV), seeking accuracy, and gapless support including encoder delay and padding.
- Output on Windows: WASAPI shared and exclusive mode, through `cpal`, `rodio`, the `wasapi` crate or others. Latency, buffer control, sample-rate changes.
- Device changes: what happens when Bluetooth connects, drops or switches profile, or the default device changes, and how each option reports it.
- Resampling: quality and cost of the available crates, and what Windows does to the audio itself in shared mode.
- Loudness: ReplayGain and R128 reading and scanning.
- Room for later phases: equaliser, crossfade, and a tap for visualisers.
- Licence and upkeep of each crate, and known real-time pitfalls.

## Resolution

Closed 2026-12-17 by research. Full findings: [rust-audio-stack.md](../research/rust-audio-stack.md). These are facts and suggestions; the choices stay with the tickets that use them.

- **Decoding:** Symphonia 0.6.1 with a libopus adapter decoded FLAC, WAV, ALAC, Vorbis, Opus and MP3s with a LAME header to the exact sample count, on synthetic files.
- **Gapless exceptions:** AAC in M4A files plays 23 ms extra at the start and 14 ms at the end unless Amadeus trims it. MP3s without a LAME header can't be exact, and lose their last 17 ms.
- **The gear's ceiling:** onboard output accepts only 44.1 and 48 kHz. Bluetooth on Windows 10 is always re-encoded, so bit-perfect output is impossible there.
- **Exclusive mode:** gains little on this gear, silences other apps, and can't use Windows' automatic move to a new default device.
- **Bluetooth risk on Windows 10:** if any app opens the headset microphone, the music goes silent.
- **Output crates:** `rodio` resamples too crudely. `cpal` covers all platforms but has open Windows bugs around device loss. `wasapi` gives the most control, on Windows only.
- **Suggested stack:** Symphonia, libopus adapter (needs CMake), own trimming, `rubato`, `rtrb`, and `wasapi` behind an output interface that `cpal` can fill on other platforms. FFmpeg is the fallback for AAC.
- **Not tested:** live playback, and what a playing stream does when Bluetooth drops.
