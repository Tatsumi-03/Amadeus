---
label: wayfinder:grilling
status: open
assignee:
blocked_by: [02-rust-audio-stack, 14-library-survey]
map: ../map.md
---

# What does sound quality mean for Amadeus on your gear?

## Question

Sound quality wins every conflict, but the listening gear is onboard audio and Bluetooth, where bit-perfect output brings little. So what exactly is being protected?

Settle, in terms that can be checked:

- Gapless playback, and what counts as a glitch.
- Shared or exclusive output, and who picks the sample rate.
- Resampling quality, volume control and clipping.
- Loudness matching: off, per track, or per album.
- What should happen when Bluetooth drops or the default device changes mid-track.

Already settled in [What goes in each phase, and where is the v1 cut line?](04-phases-and-v1-cut.md): phase 1 levels volume only from levels stored in the files. Measuring loudness waits for phase 4.
