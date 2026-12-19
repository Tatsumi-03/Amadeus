---
label: wayfinder:research
status: closed
assignee: research-agent
blocked_by: []
map: ../map.md
---

# What can GPUI do today for a standalone Windows app?

## Question

What is the current, real state of GPUI for an app outside the Zed repository, running on Windows 10 and 11?

Cover:

- How to depend on it: crates.io release versus a pinned Zed git revision, release cadence, breaking changes, licence, minimum Rust version.
- Windows maturity: renderer, text, DPI scaling, custom title bars, transparency or blur, known serious bugs.
- What an album-art led player needs: image decoding and caching for hundreds of covers, virtualised grids and lists, animation, gradients, shadows, blur, custom drawing for visualisers.
- Component libraries (for example `gpui-component`): what they provide, upkeep, licence, and how tightly they tie you to one GPUI version.
- Windows integration from a GPUI app: media keys and the system media overlay (SMTC), tray, taskbar buttons, global hotkeys, file drag and drop.
- Prior art: existing music players built on GPUI, and what they show is possible or painful.

## Resolution

Closed 2026-12-17 by research. Full findings: [gpui-on-windows.md](../research/gpui-on-windows.md). These are facts and suggestions; the choices stay with the tickets that use them.

- **The premise holds.** Local-library players built on GPUI already ship on Windows: rox, Hummingbird and Vleer.
- **Releases:** GPUI left the Zed repository on 2026-12-09 and published 0.3.0 (Apache-2.0). It is pre-1.0, has no published schedule, and 23 breaking-change notes are already waiting.
- **Components:** `gpui-kit` 1.0.0 (formerly `gpui-component`) leads. It requires exactly GPUI 0.3.0, so it decides when Amadeus can upgrade.
- **Effects gap:** official GPUI has no blur, no custom shaders on Windows, no image rotation or scaling, and only two-colour linear gradients. The `gpui-ce` fork has blur but doesn't work with `gpui-kit`. Blurring a cover on the CPU is a likely way round it.
- **Covers:** need our own right-sized thumbnails and cache.
- **Windows integration:** media keys, tray and taskbar buttons come from other crates. Destroying the window loses the media keys.
- **Risks on this machine:** any change redraws the whole window, on an Intel UHD 620. Open bugs include a missing top border on this Windows build, and a window that can freeze under sustained input.
- **Not tested:** how anything looks, and GPU or memory use with hundreds of covers.
