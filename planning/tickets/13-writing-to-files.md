---
label: wayfinder:grilling
status: open
assignee:
blocked_by: []
map: ../map.md
---

# Does Amadeus ever write to your music files?

## Question

When you correct a tag, add artwork or save lyrics, does the change go into the music file, or only into Amadeus's own database?

Settle:

- Whether phase 1 is strictly read-only, and whether a later phase changes that.
- If it ever writes: the required safety steps, and how an edit is undone.
- If it never writes: whether your corrections can be exported, so they aren't locked inside Amadeus.

Background: the "Writing tags" findings in [metadata-and-services.md](../research/metadata-and-services.md).

Already settled in [What goes in each phase, and where is the v1 cut line?](04-phases-and-v1-cut.md): fixing tags starts in phase 2, and nothing in phase 1 needs to write to a music file.
