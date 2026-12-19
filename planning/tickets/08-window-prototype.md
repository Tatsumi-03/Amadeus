---
label: wayfinder:prototype
status: open
assignee: kae-ser
blocked_by: [04-phases-and-v1-cut, 05-library-vocabulary]
map: ../map.md
---

# What do the main window and the now-playing view look like?

## Question

Which layout should the album-art led direction take?

Make a few clearly different rough versions with realistic covers and track data, and react to them. They need to show the library grid, an album, the now-playing view, the queue, and how you move between them at small and large window sizes.

For each version, note which effects it depends on. Official GPUI has no live blur, custom shaders or image rotation, so a design that needs them limits the choice of GPUI version. See [gpui-on-windows.md](../research/gpui-on-windows.md).

Already settled in [What are the things in the library, and how does the queue behave?](05-library-vocabulary.md): the queue view has to tell picks from the rest of the lineup, and the library needs a Loose tracks view, disc headings, and greyed-out missing tracks in playlists.

## Progress

The owner asked for the real app instead of a mockup (2026-12-17), so the first version of the app stands in for the prototype. This stays open until the owner has used it and said what to keep or change.
