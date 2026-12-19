---
label: wayfinder:task
status: open
assignee:
blocked_by: []
map: ../map.md
---

# Test what happens to playing audio when Bluetooth drops

## Question

What does a playing stream really do on this machine when its output disappears or changes? Microsoft doesn't document it, and it is the likeliest source of audible faults.

The agent writes a small throwaway player. The owner listens, and connects and disconnects the headset when asked.

Record what is heard and what the program is told when:

- The Bluetooth headset is switched off mid-track.
- It reconnects while the onboard output is playing.
- The default output is changed in Windows settings. Onboard runs at 48 kHz and Bluetooth at 44.1 kHz, so the rate changes too.
- Another app opens the headset microphone.

Background: section 3 of [rust-audio-stack.md](../research/rust-audio-stack.md).
