# Amadeus

A music player for one person's own library of local files. These are the words the spec, the code and the interface use.

## Library

**Library**:
Everything Amadeus knows about the music in the library folders, including missing tracks.
_Avoid_: Collection, database

**Library folder**:
A folder the owner has told Amadeus to look in for music.
_Avoid_: Source, root, watch folder

**Track**:
One music file in the library. The same song in two files is two tracks.
_Avoid_: Song, file, item

**Missing track**:
A track whose file can't currently be found. It keeps its plays and its places in playlists.
_Avoid_: Deleted track, broken track, orphan

**Loose track**:
A track with no album tag. It belongs to no album.
_Avoid_: Single, unknown album

**Album**:
Tracks that share an album artist and an album title. A deluxe edition with a different title is a different album.
_Avoid_: Release, record, folder

**Disc**:
A numbered part of a multi-disc album. It is never an album of its own.
_Avoid_: CD, volume

**Compilation**:
An album whose tracks have different main artists, listed under Various Artists.
_Avoid_: Mix, sampler, VA

## Artists

**Album artist**:
The artist an album is listed under. Only album artists appear in the artist list.
_Avoid_: Band, main artist

**Main artist**:
The artist of a track, without its guests.
_Avoid_: Primary artist, lead

**Guest**:
An artist credited on a track after "feat.".
_Avoid_: Featured artist, contributor

## Playing

**Queue**:
Everything due to play: the picks, then the rest of the lineup.
_Avoid_: Up next, now playing list

**Pick**:
A track put into the queue by hand. It plays once, before the rest of the lineup.
_Avoid_: Queued song, manual item

**Lineup**:
The tracks of the album or playlist being played, in playing order.
_Avoid_: Context, source, play queue

**Playlist**:
A named, ordered list of tracks made by the owner. It may hold the same track twice.
_Avoid_: Mix, list
