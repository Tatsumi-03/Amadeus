# GPUI for a standalone Windows app

Research for [ticket 01](../tickets/01-gpui-on-windows.md). Checked on 2026-12-17.

How to read the labels: **Verified** means I read it in the linked primary source. **Reported** means another project or user says so and I did not reproduce it. **Inference** is my own reasoning. "0.3.0" means the [v0.3.0 tag](https://github.com/zed-industries/gpui/tree/v0.3.0); "main" means the repository on 2026-12-17.

## What this means for Amadeus

- **The premise holds.** Several music players already ship on GPUI for Windows, including local-library ones. I found nothing that blocks the project.
- **The ground moved last week.** GPUI left the Zed repository on 2026-12-09 and published 0.3.0. The main component library reached 1.0 on 2026-12-14 and uses that release. Advice older than this is mostly out of date.
- **Upgrades will cost work.** GPUI is pre-1.0. Main already has 23 pending breaking-change notes, eight days after 0.3.0.
- **The real gap is visual effects.** Official GPUI has no blur for images or panels, no custom shaders on Windows, no rotating or scaling of images, and only two-colour linear gradients. This matters most for an album-art led design.
- **Covers need our own pipeline.** GPUI draws large images badly at small sizes, and its built-in image cache never evicts. Make thumbnails at the right size ourselves.
- **The owner's GPU is modest.** It is an Intel UHD 620, and GPUI redraws the whole window on any change. Constant motion in the now-playing view needs testing early.
- **Windows 10 has a visible flaw.** With a custom title bar, the window's top border is missing. The owner's machine runs the affected build (19045).
- **Media keys, tray and taskbar buttons are not in GPUI.** All three work in shipped GPUI players through other crates.

**Short recommendation (not a decision):** start from official `gpui` 0.3.0 on crates.io, with `gpui-kit` 1.0 on top, both pinned exactly. Pre-blur covers on the CPU. Move to a fork only if the window prototype shows that live blur or shaders are essential.

## 1. How to depend on it

**Status.** GPUI has its own repository, site and docs. Zed keeps merge rights on the core and wants to share stewardship later. Verified: [Zed blog](https://zed.dev/blog/gpui-own-repository), [repository](https://github.com/zed-industries/gpui).

| Topic | Finding |
| --- | --- |
| Latest release | 0.3.0, 2026-12-09 ([crates.io](https://crates.io/crates/gpui/versions)) |
| Previous release | 0.2.2, 2025-10-22, so nearly 14 months earlier |
| Licence | Apache-2.0 |
| Minimum Rust | No promise. It tracks latest stable ([README](https://github.com/zed-industries/gpui#pre-10-status)). The repository pins 1.100.0, the same version we have |
| Crates needed | `gpui` plus `gpui_platform`, upgraded together ([versioning](https://gpui.rs/docs/reference/versioning/)) |
| Build tools | MSVC C++ tools and a Windows SDK. Release builds need the SDK's `fxc.exe` ([Windows docs](https://gpui.rs/docs/platforms/windows/)) |

**Release versus git revision.**

- The crates.io release is now a real option. Before this month it was over a year stale, which is why existing players use forks or git pins.
- Main is moving fast: 258 commits since 0.3.0 (verified by [comparison](https://github.com/zed-industries/gpui/compare/v0.3.0...main)). About 50 of them touch Windows or the Direct3D renderer, and many are fixes we would want.
- I found no published release schedule. Nobody should assume a 0.3.1 soon.
- Pending breaking changes cover image decoding, image formats, menus and background tasks ([list](https://github.com/zed-industries/gpui/tree/main/release_notes/breaking)). Each has a note, and larger ones have before-and-after steps.
- From the next release, Cargo will reject a build that contains two copies of GPUI ([note](https://github.com/zed-industries/gpui/blob/main/release_notes/breaking/single-gpui-version.md)). Every GPUI library we use must then agree on one version.

**Getting fixes upstream.** Maintainers are reviewing bug fixes first, and features will wait ([priorities](https://github.com/zed-industries/gpui/discussions/466)). They also closed a batch of unreviewed AI-generated pull requests ([example](https://github.com/zed-industries/gpui/pull/661)). Since agents build Amadeus, do not plan on quick upstream fixes.

**The forks.**

| Fork | What it adds | Catch |
| --- | --- | --- |
| [`gpui-ce`](https://github.com/gpui-ce/gpui-ce) 0.3.0 (2026-10-20) | Blur, backdrop blur, letter spacing, style transitions | `gpui-kit` does not support it. API is drifting from upstream |
| [`gpui-fast`](https://github.com/longbridge/gpui-fast) 0.1.23 | Layout and rendering speed; tracks upstream | Run by the `gpui-kit` team, who support it as a backend |
| [`gpui-unofficial`](https://github.com/gpui-archipelago/gpui-unofficial) 2.3.0 | Automated republish of upstream | Less useful now that upstream publishes |
| [`sonorahq/gpui`](https://github.com/sonorahq/gpui) | Blur, edge masks, shaders on Direct3D | Serves one app; git only |

Verified from each repository and crates.io. I confirmed `gpui-ce` 0.3.0 has blur in its Windows renderer by reading the published source.

## 2. Windows maturity

**Foundations are sound.** Verified in source:

- Direct3D 11 rendering and DirectWrite text. It accepts Direct3D feature levels 11.1, 11.0 and 10.1.
- ClearType-style text is supported and follows the system setting.
- Per-monitor DPI awareness (version 2), with handling for moving between monitors of different scale.
- Custom title bars: you mark areas as drag, minimise, maximise or close. The maximise area is reported to Windows in the way Windows 11 Snap Layouts needs.

**Window transparency and blur are weak.** There are five modes: opaque, transparent, blurred, Mica and Mica Alt.

- Mica needs Windows 11 22H2 or later, so it is unavailable on the owner's Windows 10.
- "Blurred" is reported to vanish after the first frame on Windows 11 ([#221](https://github.com/zed-industries/gpui/issues/221)).
- "Transparent" picks up a tint from the system accent colour. A maintainer confirmed it ([#172](https://github.com/zed-industries/gpui/issues/172)).
- Inference: design for an opaque window. This costs an album-art led player very little.

**Open bugs that could affect us.** There are 28 open issues labelled Windows. None is labelled critical.

| Issue | Effect | Relevance |
| --- | --- | --- |
| [#145](https://github.com/zed-industries/gpui/issues/145) | Top window border missing on Windows 10 with a custom title bar | Seen on build 19045, same as ours. Reconfirmed on main on 2026-12-17. Cosmetic |
| [#126](https://github.com/zed-industries/gpui/issues/126) | Window stops updating for seconds during sustained keyboard or mouse input | Reported on Windows 10, including while dragging a scrollbar with an ordinary mouse |
| [#117](https://github.com/zed-industries/gpui/issues/117) | Laggy window dragging and resizing | First report was on build 19045 |
| [#77](https://github.com/zed-industries/gpui/issues/77) | High GPU use, because any change redraws the whole window | Affects always-moving now-playing views |
| [gpui-kit #4598](https://github.com/longbridge/gpui-kit/issues/4598) | Clicks on the top strip of the close button are lost | Needs a workaround in our title bar |

**Idle cost.** In 0.3.0 a background thread wakes on every screen refresh, even when the window is minimised (verified in source). Main parks it when all windows are minimised or hidden ([#711](https://github.com/zed-industries/gpui/pull/711)), but that is unreleased. One player measured about 2 to 3% of one CPU core at idle ([asphonix](https://github.com/aspherex/asphonix/blob/main/docs/PERF.md)). Sonora users report the Windows compositor using a full core while monitors are off ([report](https://github.com/sonorahq/sonora/issues/2361)). That is on Sonora's fork. The same loop is in 0.3.0, so it may affect us too.

**Build check on our machine.** I built a minimal app on official 0.3.0 with our toolchain. It compiled in release mode, used real Direct3D hardware, and opened its window in 332 ms. The window was kept hidden, so this says nothing about how things look. The program was 14.8 MB. The first release build took 17.5 minutes while other builds were running, so expect slow first builds.

The check also showed the graphics hardware: **Intel UHD Graphics 620, with a 2018-era driver, at 125% scale**. That is a modest integrated GPU. In #77 a user reports 70 to 80% GPU use on an Intel integrated GPU from one small spinner. Inference: constant full-window motion is the biggest performance risk on this machine. Test it early, and cap the frame rate of decorative animation.

## 3. What an album-art led player needs

| Need | Official GPUI 0.3.0 on Windows |
| --- | --- |
| Decode JPEG, PNG, WebP and more | Yes, off the UI thread |
| Virtualised lists | Yes: equal-height `uniform_list`, variable-height `list` |
| Virtualised cover grid | No ready-made element found. Build it as a list of rows |
| Rounded corners, shadows, opacity | Yes |
| Gradients | Linear, two colours only. No radial |
| Animation | Timed, eased and spring. Respects reduced motion |
| Rotate or scale an image | No. Only icons can ([discussion](https://github.com/zed-industries/gpui/discussions/406)) |
| Blur an image or a panel | No ([request](https://github.com/zed-industries/gpui/discussions/374)) |
| Custom shaders | No public way |
| Custom drawing | Yes: `canvas` with rectangles, paths and images |

Verified in source, except where a discussion is linked.

**Covers look rough when shrunk.** GPUI uploads the full image and samples it once, so a large cover in a small tile shimmers or looks jagged ([#439](https://github.com/zed-industries/gpui/issues/439)). A [fix](https://github.com/zed-industries/gpui/pull/647) is open, not merged, and does its work on the painting thread.

**Memory needs a plan.** Verified: the built-in `RetainAllImageCache` keeps every image until told otherwise. GPUI does drop unused GPU copies above 64 MB per window. The official gallery example writes its own least-recently-used cache. By arithmetic, a 1000 × 1000 cover is 4 MB decoded, so 500 of them is 2 GB. At 256 × 256 the same 500 take about 125 MB.

**The pattern that works.** [Hummingbird](https://github.com/hummingbird-player/hummingbird/blob/master/src/ui/components/managed_image.rs) resizes covers to seven fixed sizes from 128 to 1024 pixels and allows four decodes at once. asphonix also caches covers on disk by size. Amadeus should do the same.

**Blurred backgrounds are still possible.** Blur the cover once on the CPU when the track changes, then show it as a normal image and cross-fade with opacity. This is inference from the features above. It covers the immersive view. It does not cover frosted panels over moving content.

**Visualisers.** Spectrum bars and waveforms work well with plain drawing. rox tested this and kept it ([decision record](https://github.com/zealsprince/rox/blob/main/docs/02-architecture/decisions/08-adr-visualizer-rendering.md)). Shader visuals needed a patched GPUI in both rox and Sonora.

## 4. Component libraries

**[`gpui-kit`](https://github.com/longbridge/gpui-kit)** is the clear leader. It was called `gpui-component`, which is now one of its layers. Verified facts:

- **Layers.** `gpui-base` gives behaviour without looks: text input, focus, virtual lists. `gpui-component` adds 60+ styled components, including sliders, menus, dialogs, tables, tabs, title bar, notifications and themes.
- **Upkeep.** Version 1.0.0 came out on 2026-12-14, after near-weekly releases since September. It is built by Longbridge for their own commercial desktop app. 23,000 stars, 43 open issues.
- **Licence.** Apache-2.0. Bundled Lucide icons have their own licence file.
- **Stability promise.** Its own API will not break during 1.x. GPUI's API is excluded, and may change in any 1.x minor release ([policy](https://github.com/longbridge/gpui-kit/blob/main/CONTRIBUTING.md#api-compatibility)).
- **How tightly it ties us.** It requires exactly `gpui =0.3.0`. While we use it, the kit decides when we move to a newer GPUI. We cannot pair it with GPUI main or `gpui-ce` without patching.

Inference: `gpui-base` suits a distinctive design better than the styled layer, because the styled layer looks like a web dashboard. You can mix them.

The [Awesome GPUI catalogue](https://zed-industries.github.io/awesome-gpui/) lists about a dozen other component sets, such as Ely GPUI Components, gpui-hero, gpuicn and Base GPUI. The ones I checked have a few hundred stars or fewer. I did not review their code.

## 5. Windows integration

GPUI gives us the native window handle, and that is enough for everything below.

| Feature | In GPUI? | How others do it |
| --- | --- | --- |
| Media keys and system overlay (SMTC) | No | [`souvlaki`](https://crates.io/crates/souvlaki) 0.9.3 (rox, Sonora), or the `windows` crate directly (asphonix, Vleer, Hummingbird) |
| Tray icon | No | [`tray-icon`](https://crates.io/crates/tray-icon) 0.28 (rox, Sonora, Vleer) |
| Taskbar preview buttons | No | Sonora hooks the window's messages to add them ([source](https://github.com/sonorahq/sonora/blob/main/crates/sonora/src/thumbbar.rs)) |
| Taskbar progress | No | Small Windows call (rox, Sonora) |
| Global hotkeys | No | [`global-hotkey`](https://crates.io/crates/global-hotkey) exists. I found no GPUI player using it |
| Drop files in | Yes | `ExternalPaths` drop events |
| Drag files out | Main only, not 0.3.0 | [#316](https://github.com/zed-industries/gpui/pull/316) |
| Jump list, notifications | Yes | Built in |
| Single instance | No API found | Do it ourselves |

**One trap: closing to the tray.** The media overlay is tied to a window, so destroying the window loses the media keys. rox hits exactly this on Windows ([source](https://github.com/zealsprince/rox/blob/main/crates/rox/src/integrations/tray.rs)). Official GPUI has no "hide window" call on Windows: `App::hide` does nothing there. Inference: hide the window through its handle, or attach the overlay to a small hidden window of our own. Prototype this early.

**A second trap.** `souvlaki` panics on Windows without a window handle, so start it after the window opens (reported in rox's source).

## 6. Prior art

| Player | What it is | Uses | Licence |
| --- | --- | --- | --- |
| [Sonora](https://github.com/sonorahq/sonora) | Streaming plus local. 3,900 stars, Windows installers | Own GPUI fork | GPL-3.0 |
| [Hummingbird](https://github.com/hummingbird-player/hummingbird) | Local library, theatre mode, equaliser. Since 2024 | `gpui-unofficial` 1.32 | Apache-2.0 |
| [rox](https://github.com/zealsprince/rox) | Local library, panels, visualisers. One person with AI tools | GPUI 0.2.2 with 46 patches | AGPL-3.0 |
| [asphonix](https://github.com/aspherex/asphonix) | Navidrome client, Windows first, exclusive-mode output | Official 0.3.0, no fork | MIT |
| [Vleer](https://github.com/vleerapp/vleer) | Local library | Own GPUI fork | AGPL-3.0 |

**What they show is possible**

- rox is very close to Amadeus in scope and in how it is built. One person with AI tools shipped library, gapless playback, equaliser, lyrics, scrobbling and visualisers.
- asphonix shows the recommended GPUI version works without a fork. It now pins stock 0.3.0. On an upstream build from shortly before that release, it measured 242 ms to a visible window and about 33 to 41 MB of private memory (their numbers, on a fast Windows 11 machine).
- Outside music, [Arke](https://github.com/Koimsurai/Arke) is a Windows-first file explorer on GPUI with 16,500 stars. It is good evidence for thumbnails and large lists on Windows.

**What they show is painful**

- Three of these five maintain a patched GPUI, mainly for effects and platform fixes. rox calls this "custody": every upgrade means re-checking the patches.
- asphonix keeps a frank [list of GPUI gaps and workarounds](https://github.com/aspherex/asphonix/blob/main/docs/GPUI-GAPS.md). Highlights: no letter spacing, jumpy mouse-wheel scrolling, swallowed title bar clicks, and no scrollbar for lists. Some entries predate 0.3.0. `gpui-kit` covers at least scrollbars.

**Licence warning.** rox, Sonora, Vleer and Arke are GPL or AGPL. Agents may read them for ideas but must not copy code, unless Amadeus accepts those terms. Hummingbird (Apache-2.0) and asphonix (MIT) can be reused with attribution.

## Options for the decision

| Option | Gain | Cost |
| --- | --- | --- |
| A. `gpui-kit` 1.0 on official 0.3.0 | Most ready-made parts, stable kit API, official docs and agent skills | No blur or shaders; the kit sets the GPUI version |
| B. Official 0.3.0 alone | Fewest dependencies; can pin main for fixes | Build text input, sliders, menus and scrollbars ourselves |
| C. `gpui-ce` 0.3.0 | Blur in a published crate, on Windows | No `gpui-kit`; smaller project; custom shader example excludes Windows |
| D. Our own patched GPUI | Any effect we want | Permanent upkeep, as rox and Sonora show |

I lean towards A. Moving from A to B or D later is moderate work if UI code sits in its own crate. Moving to C means replacing the components.

## Open questions

1. Does the design need frosted panels or shader visuals, or is a pre-blurred cover enough? The window prototype should answer this first, because it decides between A and C or D.
2. How bad do the missing border (#145) and laggy dragging (#117) look on the owner's screen, and how much GPU does a moving now-playing view use on the UHD 620? Only a real window will tell.
3. Does issue #126 (frozen window under input) occur in 0.3.0 with our workload? 0.3.0 has code that gives painting a turn, but the issue is still open.
4. Does hiding the window keep the media overlay alive on Windows 10? Not tested.
5. Does `global-hotkey` work beside GPUI's message loop? It should, since GPUI dispatches messages for the whole thread. Not tested.
6. When will 0.3.1 or 0.4.0 arrive, and how soon will `gpui-kit` follow? No date found.

**Could not establish:** a 0.3.0 changelog (the release notes page shows only unreleased changes); GPU or memory figures for hundreds of covers on Windows; behaviour on macOS and Linux beyond the existence of official backends.

## Sources

- GPUI: [repository](https://github.com/zed-industries/gpui), [docs](https://gpui.rs/docs/), [release notes](https://gpui.rs/docs/reference/release-notes/), [Windows backend source](https://github.com/zed-industries/gpui/tree/v0.3.0/crates/gpui_platform_windows), [Direct3D renderer source](https://github.com/zed-industries/gpui/tree/v0.3.0/crates/gpui_renderer_d3d11), [Windows issues](https://github.com/zed-industries/gpui/issues?q=is%3Aopen+label%3Aplatform%3Awindows)
- Announcement: [Zed blog](https://zed.dev/blog/gpui-own-repository)
- Component library: [gpui-kit releases](https://github.com/longbridge/gpui-kit/releases), [crates.io](https://crates.io/crates/gpui-kit)
- Forks: [gpui-ce](https://github.com/gpui-ce/gpui-ce), [gpui-fast](https://github.com/longbridge/gpui-fast), [gpui-unofficial](https://github.com/gpui-archipelago/gpui-unofficial), [sonorahq/gpui](https://github.com/sonorahq/gpui)
- Players: linked in section 6
