---
label: wayfinder:grilling
status: open
assignee:
blocked_by: [04-phases-and-v1-cut]
map: ../map.md
---

# Which online services does Amadeus talk to?

## Question

Which services are used, in which phase, and what are they told about you?

Settle:

- Scrobbling: ListenBrainz, Last.fm (a new API key needs a paid Pro account), both or neither.
- Lyrics: whether downloading from LRCLIB is acceptable, given that it does not claim to license them.
- Artwork and tag lookup: whether it is wanted at all for a tidy library, and whether you confirm each match.
- Which contact link or email goes with each request, since MusicBrainz, ListenBrainz and LRCLIB ask for one.
- What the app does when it is offline or a service is down.

Background: [metadata-and-services.md](../research/metadata-and-services.md).

Already settled in [What goes in each phase, and where is the v1 cut line?](04-phases-and-v1-cut.md): phase 1 makes no network requests, lyrics and artwork lookup are phase 2, and scrobbling is phase 3.
