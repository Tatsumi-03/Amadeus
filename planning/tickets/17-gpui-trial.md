---
label: wayfinder:prototype
status: open
assignee:
blocked_by: [01-gpui-on-windows, 08-window-prototype]
map: ../map.md
---

# Can GPUI run the chosen look smoothly on your machine?

## Question

Does the layout you picked hold up as a real GPUI window on the Intel UHD 620, using official GPUI 0.3.0?

Build a throwaway window with a large cover grid and the now-playing view, then look at it together. Find out:

- Whether a cover blurred once on the CPU looks good enough, or the design needs live blur or shaders.
- GPU and memory use while scrolling hundreds of covers, and while the now-playing view moves.
- How noticeable the missing top border and laggy window dragging are, and whether the window ever freezes under input.
- Whether the media keys keep working when the window is hidden.

Background: [gpui-on-windows.md](../research/gpui-on-windows.md).
