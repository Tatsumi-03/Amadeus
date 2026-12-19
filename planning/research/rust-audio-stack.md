# Rust audio stack for gapless, glitch-free playback on Windows

Research for [ticket 02](../tickets/02-rust-audio-stack.md). Checked on 2026-12-17.

How claims are marked:

- **[V]** verified in a primary source (linked at the end).
- **[M]** measured on this machine today. The method is near the end.
- **[U]** unverified. Treat as a guess until tested.

## What this means for Amadeus

1. **The project is feasible in Rust.** FLAC, WAV, ALAC, Vorbis, Opus and properly tagged MP3 all decode to the exact sample count, which is what gapless needs. [M]
2. **AAC in M4A files is the exception.** The current Symphonia release plays 23 ms of encoder silence at the start of every track and 14 ms of padding at the end. Amadeus must trim this itself, or wait for two open pull requests. [M]
3. **Your gear sets a clear ceiling.** The onboard device accepts only 44.1 and 48 kHz. Bluetooth on Windows 10 re-encodes everything with aptX or SBC. Bit-perfect output cannot reach your ears over Bluetooth. What can be protected is: no gaps, no clicks, no clipping, one good resample at most. [M] [V]
4. **Your two outputs run at different rates:** onboard at 48 kHz, Bluetooth at 44.1 kHz. So moving between them changes whether a track needs resampling. [M]
5. **Windows can move a playing stream to a new default device by itself**, but only in shared mode, and only if the stream is opened a particular way. [V] What happens when Bluetooth drops mid-track is not documented, and I could not test it. [U]
6. **Two popular choices have problems here.** `rodio` resamples by linear interpolation and is still on the older Symphonia. `cpal` works, but its current release has open Windows bugs around device loss. [V]

**A starting stack to argue with (not a decision):** `symphonia` plus `symphonia-adapter-libopus` to decode, Amadeus's own trimming layer, `rubato` to resample, `rtrb` between threads, and the `wasapi` crate for output on Windows, behind a small output interface that `cpal` can fill on macOS and Linux later. `ebur128` for loudness scanning. FFmpeg is the fallback if AAC proves painful.

## 1. Decoding

[Symphonia](https://github.com/pdeljanov/Symphonia) 0.6.1 (August 2026) is the main pure-Rust option. It covers every format in the ticket except Opus, which comes from the third-party `symphonia-adapter-libopus` 0.3.0. [V]

I encoded a 6-second noise file with ffmpeg 9.1, decoded it with Symphonia, and compared it with the original. [M]

| Format | Extra samples | Music starts in the right place | Result |
|---|---|---|---|
| WAV, FLAC, ALAC | 0 | Yes | Gapless |
| MP3 with a LAME/Xing header | 0 | Yes | Gapless |
| MP3 with no header | +360 | 1,105 samples late | Not gapless, and the last 17 ms of music is cut |
| Vorbis | 0 | Yes | Gapless |
| Opus | 0 | Yes | Gapless, but see output gain below |
| AAC in M4A | +1,640 (37 ms) | 1,024 samples late | Not gapless |

**AAC/M4A.** Symphonia reads the file's edit list, which holds the trim values, then throws it away. Its README lists MP4 and AAC as not gapless. [V] The fix is split over two open pull requests: [#574](https://github.com/pdeljanov/Symphonia/pull/574) (edit lists) and [#473](https://github.com/pdeljanov/Symphonia/pull/473) (the decoder applying them). Neither is merged. [V] The workaround is simple in principle: read the delay and length, drop that many samples at the start, and stop at the right length. An independent tester got exact joins that way. [V] iTunes-style files also carry an `iTunSMPB` tag with the same numbers, and Symphonia exposes it as a raw tag. [V] Files with neither need a guess. Apple's documented convention is 2,112 samples; ffmpeg's encoder uses 1,024. [V] [M]

**The FDK AAC adapter does not fix this.** It adds its own delay. Music started 2,709 samples late at 44.1 kHz, not 1,024. [M] It does add HE-AAC, which Symphonia cannot decode. [V] Its licence is also non-standard. [V]

**MP3 with no header.** Nothing in the file records the delay, so no player can be sure. The cut ending is a Symphonia bug: it treats an estimated length as exact. A fix is open as [#669](https://github.com/pdeljanov/Symphonia/pull/669). [V] [M]

**Opus output gain is ignored.** The Opus header can carry a gain that players should apply by default. [V] The adapter does not apply it. A file set to -10 dB played at full level, while ffmpeg played it 10 dB quieter. [M] Amadeus must read that field and apply it.

**Seeking.**

- "Accurate" seek lands up to about 3,200 samples *before* the target and reports where it landed. Amadeus must drop the difference. [M]
- For MP3, coarse seek reported the wrong position by one frame on a variable-bitrate file. Use accurate mode. [M]
- After a Vorbis seek, the first block comes back empty, so real audio starts 1,024 samples later than reported. [M]
- For Opus, the standard advises decoding 80 ms before the target. Symphonia landed only 3 ms before it. Amadeus should seek 80 ms early and discard. [V] [M]

**Build note.** The Opus adapter compiles C code and needs CMake. It is not on this machine's PATH, and the first build failed without it. [M] Pure-Rust Opus decoders exist (`opus-decoder` 0.1.1, `opus-rs` 0.1.42), and one is proposed for Symphonia. I did not test them. [U]

**Alternatives.**

- **FFmpeg** (`ffmpeg-next` 9.1.0). It returned the exact length for the AAC, MP3, Vorbis and Opus files above, except the headerless MP3. [M] The Rust crate describes itself as maintenance-only, and building it uses `bindgen`. [V] `bindgen` normally needs Clang, which I did not find on this machine's PATH. I did not try building it. [U]
- **libmpv** (`libmpv2` 7.0.1). A whole player engine, with exclusive mode built in. Its default gapless mode closes and reopens the device when the format changes, so joins between different sample rates may gap. [V] It also owns the signal chain, which limits the later equaliser, crossfade and visualiser work. [U]

## 2. Output on Windows

### What this machine offers [M]

| Output | Windows mixes at | Exclusive mode accepts |
|---|---|---|
| Onboard | 48 kHz | 44.1 and 48 kHz, 16 and 24 bit. Not 88.2, 96 or 192 kHz |
| Bluetooth stereo (the default when checked) | 44.1 kHz | 44.1 kHz, 16 bit only |
| Bluetooth hands-free | 16 kHz mono | None of the stereo formats tried |

I identified outputs by name pattern, and only asked the drivers. Nothing was played. High-resolution files need resampling on every output you have, in any mode.

### Shared or exclusive

**Shared mode** goes through the Windows mixer. Other apps can still make sound. The default period is 10 ms, and Microsoft advises apps that do not need low latency to keep it. [V]

**Exclusive mode** skips the mixer, its resampler and its limiter. The costs are real: [V]

- All other sound on that device is silenced.
- Microsoft says to release the device when the app loses focus, which does not suit a background music player.
- Windows' automatic move to a new default device does not work with it. Opening such a stream fails.
- The user can switch exclusive mode off per device.

On this gear the gain is small. It would avoid the 44.1 to 48 kHz conversion on the onboard output. Setting that output's default format to 44.1 kHz in Windows might do the same for CD-rate music, with none of the costs. The hardware accepts that rate, but I did not check that Windows offers it. [U]

### The crates

| | `wasapi` 0.28.0 | `cpal` 0.18.2 | `rodio` 0.23.0 |
|---|---|---|---|
| Level | Thin, safe wrapper | Cross-platform callback | Ready-made player on cpal |
| Exclusive mode | Yes | No. A [pull request](https://github.com/RustAudio/cpal/pull/1368) waits for 0.19 | No |
| Follows the default device | Yes, opt-in | Yes, for the default device | Depends on cpal, not checked |
| Buffer control | Full | Fixed size or default | 50 ms default |
| Resampling | Windows, optional | Windows | Linear interpolation |
| Platforms | Windows only | Windows, macOS, Linux, more | Same as cpal |

All [V] from the published source and docs, except where noted.

- **`wasapi`** gives the most control and the clearest documentation. You write the audio thread yourself. Its maintainer also maintains `rubato`.
- **`cpal`** is much less code, and covers the later ports. Its real-time thread priority is an optional feature, off by default. On Windows it does not report output underruns, so Amadeus would have to count them itself.
- **`rodio`** still depends on Symphonia 0.5.5. Linear interpolation is a poor fit for "sound quality wins".

A `cpal` collaborator has started rewriting its Windows backend on top of `wasapi`, though another maintainer is cautious about it. Version 0.19 will change the API. [V] That argues for keeping it behind Amadeus's own interface.

## 3. Device changes

This is the most likely source of audible faults, so plan a test for it early.

**How Windows does it.** Since Windows 10 version 1607, a shared-mode stream opened on the special "default render" interface is moved to the new default device automatically. A stream opened on a specific device is not. [V] A `cpal` collaborator confirmed the move on real hardware. Rebuilding the stream instead took about 50 ms longer for the person who reported it. [V]

**What is not documented.** Microsoft does not say what a running stream sees when the new device has a different mix rate. The `wasapi` crate's docs note the same gap. [V] This matters, because yours differ. Opening with Windows' automatic format conversion on should cover it. [U]

**When the move fails or does not apply**, calls return a "device invalidated" error. The app must release everything, reopen, and resume from the last played position. [V] Amadeus needs this path even when it uses automatic routing.

**Bluetooth on Windows 10.** [V]

- A headset appears as two outputs, "Stereo" and "Hands-Free".
- If any app opens the headset microphone, the headset switches profile and *stereo audio is discarded*. Music goes silent. I found no statement that the player gets an error. [U]
- The A2DP codecs are aptX or SBC. AAC needs Windows 11.

**Bluetooth on Windows 11.** The two outputs become one. A call drops music to 8 or 16 kHz, then it recovers. The player does not need to act. [V]

**How each option reports changes.** [V]

- **`wasapi`**: callbacks for default device changed, device added, removed or changed state, and session disconnected with a reason.
- **`cpal` 0.18.2**: an error callback. It reports `StreamInvalidated` on a default change although the stream has already moved. An app that rebuilds on that error adds a needless gap. Version 0.18.3 corrects this. Its changelog is dated 2026-12-10, but it was not on crates.io when I checked.
- **Open `cpal` bugs**: after a device is removed, opening the default device can fail [until the app restarts](https://github.com/RustAudio/cpal/issues/1402). A crash is possible if the [first thread to use cpal exits](https://github.com/RustAudio/cpal/issues/1302).

## 4. Resampling

**What Windows does in shared mode.** [V]

- It mixes in 32-bit float at the device's rate.
- It converts sample rates only if the app asks. There is a "better quality" flag, and `cpal` sets it. Microsoft publishes no quality figures, and I did not measure it. [U]
- The last stage is a limiter. A Microsoft engineer saw it act on peaks above roughly 0.985 of full scale, about -0.13 dB (2011 blog). An unsigned comment on a 2007 Microsoft blog says it then recovers slowly. I found no current documentation of it.
- Device makers can add effects. An app can ask for a "raw" stream that skips them, but Microsoft advises against it unless the implications are understood.

So very loud tracks may be turned down briefly by Windows. Keeping peaks slightly below full scale avoids that.

**`rubato` 5.1.1**, stereo 44.1 to 48 kHz: [M]

| Mode | Error on a 997 Hz tone | Error on a 19 kHz tone | CPU, one core |
|---|---|---|---|
| FFT (fixed ratio) | -134 dB | -135 dB | under 1% |
| Sinc, 256 points, cubic | -136 dB | -134 dB | 5 to 6% |
| Polynomial (no filter) | -145 dB | -9 dB | 1 to 2% |

The CPU was fully loaded by another task, so real costs are lower. The FFT mode is inaudibly clean and cheap. The polynomial mode is not suitable for music.

**For gapless:** keep one resampler running across tracks of the same rate. When the rate changes, flush the old one and trim the new one's start-up delay. Keep the device stream open throughout.

## 5. Loudness

**Reading tags.** Symphonia recognises ReplayGain tags in ID3v2, APE, Vorbis comments and iTunes-style tags. It does not recognise Opus's own `R128_TRACK_GAIN` and `R128_ALBUM_GAIN`; those arrive as raw text. [V]

**Two reference levels.** ReplayGain 2.0 targets -18 LUFS. The Opus tags target -23 LUFS. Opus tags therefore need about +5 dB to match. [V] for the levels; the 5 dB is arithmetic.

**Clipping.** The usual rule is to cap the gain at 1 divided by the stored peak. [V]

**Scanning.** `ebur128` 0.1.11 is MIT, and passes the EBU test sets according to its README. [V] A 4-minute track took 0.7 to 1.3 seconds for loudness, or 2.2 to 2.7 seconds with true peak, on a busy CPU. [M] For 5,000 tracks that is up to about 4 hours on one thread, once, plus decoding. Fine as a background job.

Scan results can live in the library database, so loudness matching does not require writing to your files.

## 6. Room for later phases

All three features fit if Amadeus owns the chain between decoder and output. They are hard to add if a library such as libmpv owns it. [U]

- **Equaliser.** `biquad` 0.6.0 provides the standard filters. Boosts need headroom before them, or the limiter will act.
- **Crossfade.** Needs two decoders and two resamplers running at once, mixed before output. Design the engine for two "decks" from the start, even if phase 1 uses the second only to pre-load the next track.
- **Visualisers.** Copy samples into a second ring buffer, and drop them when it is full. The visualiser can then never block the sound. It must allow for output latency. Bluetooth adds delay that Windows may not report fully. [U]

## 7. Licence, upkeep and real-time pitfalls

| Crate | Version, date | Licence | Upkeep |
|---|---|---|---|
| `symphonia` | 0.6.1, 2026-08 | MPL-2.0 | Active, about 150 open issues and pull requests |
| `symphonia-adapter-libopus` | 0.3.0, 2026-05 | MIT or Apache-2.0 | Only routine updates since May |
| `wasapi` | 0.28.0, 2026-11 | MIT | Active, 8 open |
| `cpal` | 0.18.2, 2026-08 | Apache-2.0 | Very active, API still moving |
| `rodio` | 0.23.0, 2026-10 | MIT or Apache-2.0 | Active, larger release planned |
| `rubato` | 5.1.1, 2026-12 | MIT or Apache-2.0 | Active, none open |
| `ebur128` | 0.1.11, 2026-10 | MIT | Quiet but maintained |
| `rtrb` | 0.4.1, 2026-10 | MIT or Apache-2.0 | Active |
| `ffmpeg-next` | 9.1.0, 2026-11 | WTFPL; FFmpeg itself LGPL or GPL | Maintenance-only |
| `libmpv2` | 7.0.1, 2026-11 | LGPL-2.1; mpv itself GPL by default | Small project |

All [V]. Amadeus is a private app, so none of these licences is an obstacle. That would need another look if it were ever distributed.

**Rules for the audio thread** (input for the architecture ticket):

- No allocation, locks, file access or logging. Read from a ring buffer, apply gain, write out.
- Decode and resample on another thread. `rubato`'s own docs say not to resample in the callback.
- Keep all Windows audio calls on one long-lived thread that Amadeus owns. With `cpal` this avoids the crash in #1302, but not #1402, which happens inside `cpal` itself.
- Raise the thread's priority through Windows' multimedia scheduler.
- Device-change callbacks should only set a flag. The engine thread does the work.
- Count underruns and expose the number. It is the only way an agent can check "no glitches" without listening.
- `assert_no_alloc` can fail a test build that allocates on the audio thread. `rtsan-standalone` aims at the same class of fault. I did not try either on Windows. [U]

**Good news for automated checks.** The gapless results above came from a small program that compares decoded samples with the source. The same check can run in Amadeus's tests.

## Open questions

1. **Which formats are in your library?** If there is little or no AAC, the main gapless problem mostly disappears. This is the most useful fact to get next.
2. **What happens when Bluetooth drops mid-track?** Does the stream move to the onboard output, fail, or stall? Needs a short hands-on test with your headset.
3. **What happens to a moved stream when the mix rate changes** from 44.1 to 48 kHz? The same test would answer it.
4. **Should music jump to the laptop speakers** when headphones disconnect, or pause? Windows will move it by default. This is a choice for the sound quality ticket.
5. **Who resamples?** Windows is simpler and survives device changes. `rubato` has known quality, but must be reconfigured when the rate changes. Using `rubato`, with Windows conversion as a safety net during a switch, combines both. [U]
6. **How good is Windows' own resampler?** Not established.
7. **Will you move to Windows 11?** This machine runs Windows 10 (build 19045). The upgrade would add AAC over Bluetooth and fix the silent-music case during calls.

## How the measurements were made

- **Decoding.** Six seconds of pink noise at 44.1 and 48 kHz, encoded with ffmpeg 9.1. Decoded with Symphonia 0.6.1 and the adapters, then aligned with the source by cross-correlation. Synthetic files only. Real files from other encoders may behave differently.
- **Opus gain.** One file with its header gain set to -10 dB, compared by average level.
- **Outputs.** Read-only queries through `wasapi` 0.28.0. No sound was played and no setting was changed.
- **Resampling and loudness.** 60-second and 4-minute tones on an Intel i5-8250U that was at 100% load from another job. Quality figures are unaffected. Speed figures are worst case.
- **Not tested.** Live playback, live device switching, Bluetooth loss, exclusive playback, and the quality of Windows' resampler.

## Sources

**Decoding**

- [Symphonia README, format and gapless tables](https://github.com/pdeljanov/Symphonia)
- [Symphonia releases](https://github.com/pdeljanov/Symphonia/releases)
- [Issue #544, MP4 gapless](https://github.com/pdeljanov/Symphonia/issues/544); pull requests [#574](https://github.com/pdeljanov/Symphonia/pull/574), [#473](https://github.com/pdeljanov/Symphonia/pull/473), [#669](https://github.com/pdeljanov/Symphonia/pull/669), [#398, pure-Rust Opus](https://github.com/pdeljanov/Symphonia/pull/398)
- [symphonia-adapters](https://github.com/aschey/symphonia-adapters)
- [RFC 7845, Ogg Opus](https://www.rfc-editor.org/rfc/rfc7845)
- [Apple TN2258, AAC encoder delay](https://developer.apple.com/library/mac/technotes/tn2258/_index.html) (read through search excerpts only)
- [rust-ffmpeg](https://github.com/zmwangx/rust-ffmpeg); [FFmpeg licence](https://github.com/FFmpeg/FFmpeg/blob/master/LICENSE.md)
- [mpv options, `--gapless-audio`](https://github.com/mpv-player/mpv/blob/master/DOCS/man/options.rst); [mpv licence](https://github.com/mpv-player/mpv/blob/master/Copyright); [libmpv2](https://github.com/kohsine/libmpv-rs)

**Output and device changes**

- [wasapi on docs.rs](https://docs.rs/wasapi/0.28.0/wasapi/); [pull request #90, default-device clients](https://github.com/HEnquist/wasapi-rs/pull/90)
- [cpal changelog](https://github.com/RustAudio/cpal/blob/master/CHANGELOG.md); [0.18.3 notes, stable branch](https://github.com/RustAudio/cpal/blob/stable-0.18/CHANGELOG.md)
- cpal [#1339, rerouting confirmed](https://github.com/RustAudio/cpal/issues/1339), [#1402](https://github.com/RustAudio/cpal/issues/1402), [#1302](https://github.com/RustAudio/cpal/issues/1302), [#1368, exclusive mode](https://github.com/RustAudio/cpal/pull/1368), [#1413, backend rewrite discussion](https://github.com/RustAudio/cpal/pull/1413)
- [rodio changelog](https://github.com/RustAudio/rodio/blob/master/CHANGELOG.md), plus the 0.23.0 source for its resampler and Symphonia version
- Microsoft Learn: [automatic stream routing](https://learn.microsoft.com/en-us/windows/win32/coreaudio/automatic-stream-routing), [stream routing](https://learn.microsoft.com/en-us/windows/win32/coreaudio/stream-routing), [routing considerations](https://learn.microsoft.com/en-us/windows/win32/coreaudio/stream-routing-implementation-considerations), [notifications](https://learn.microsoft.com/en-us/windows/win32/coreaudio/relevant-device-notifications-for-stream-routing), [exclusive mode](https://learn.microsoft.com/en-us/windows/win32/coreaudio/exclusive-mode-streams), [device formats](https://learn.microsoft.com/en-us/windows/win32/coreaudio/device-formats), [stream flags](https://learn.microsoft.com/en-us/windows/win32/coreaudio/audclnt-streamflags-xxx-constants), [low latency audio](https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/low-latency-audio), [signal processing modes](https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/audio-signal-processing-modes), [Bluetooth Classic audio](https://learn.microsoft.com/en-us/windows-hardware/drivers/bluetooth/bluetooth-classic-audio)
- Limiter: [Audio Fidelity: Clipping](https://learn.microsoft.com/en-us/archive/blogs/audiofool/audio-fidelity-clipping) (behaviour described in a reader comment), [Matthew van Eerde, 2011](https://matthewvaneerde.wordpress.com/2011/05/11/linearity-of-windows-volume-apis-iaudiometerinformation-and-full-scale-signals/)

**Resampling, loudness, real-time**

- [rubato](https://github.com/HEnquist/rubato), [ebur128](https://github.com/sdroege/ebur128), [ReplayGain 2.0 specification](https://wiki.hydrogenaudio.org/index.php?title=ReplayGain_2.0_specification)
- [rtrb](https://github.com/mgeier/rtrb), [biquad](https://github.com/korken89/biquad-rs), [audio_thread_priority](https://github.com/mozilla/audio_thread_priority), [assert_no_alloc](https://github.com/Windfisch/rust-assert-no-alloc), [rtsan-standalone](https://github.com/realtime-sanitizer/rtsan-standalone-rs)
- Versions, dates and licences: the crates.io API, 2026-12-17
