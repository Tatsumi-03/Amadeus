---
label: wayfinder:grilling
status: open
assignee:
blocked_by: [02-rust-audio-stack, 06-gpui-base, 07-sound-quality, 10-library-storage, 16-device-loss-test]
map: ../map.md
---

# How do the interface, audio engine and library talk to each other?

## Question

What are the main modules, who owns which state, and what crosses between threads?

Settle:

- Crate and module boundaries, and which of them may depend on GPUI.
- Where playback state lives, and how the interface learns about changes.
- The rules for the real-time audio thread.
- The platform boundary that keeps macOS and Linux possible.
- How errors reach the user.

Already settled in [What are the things in the library, and how does the queue behave?](05-library-vocabulary.md): the queue is picks plus a lineup, its upcoming order is always known, and it is restored after a restart.
