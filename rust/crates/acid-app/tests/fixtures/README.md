# test fixtures

Committed so the suite never shells out to a program a machine may not have. Nothing under `rust/` runs `ffmpeg`; these are
the bytes it produced once.

## a patch document written before regions existed (phase 18)

`patch_v16.json` is a phase-16 document: one zone, `looped: true`, and no `region` field. It is written by hand in the shape
phase 16's `SavedPatchZone` serialized (source, root, level, looped) and pins that a v16 folder opens as the whole file,
looping over the whole file, exactly as it played before phase 18.

## the sampler's compressed containers (phase 17)

One tone in five containers — `sine=frequency=220:duration=2`, mono, 44.1 kHz — so a test can ask the same question of each
and get the same note back.

| file | the command that wrote it |
|---|---|
| `tone.flac` | `ffmpeg -f lavfi -i "sine=frequency=220:duration=2" -ac 1 -ar 44100 -c:a flac tone.flac` |
| `tone.mp3` | `ffmpeg -f lavfi -i "sine=frequency=220:duration=2" -ac 1 -ar 44100 -c:a libmp3lame -b:a 128k tone.mp3` |
| `tone-tagged.mp3` | the same as `tone.mp3` plus `-metadata title=Tone -metadata artist=takka-acid` |
| `tone.ogg` | `ffmpeg -f lavfi -i "sine=frequency=220:duration=2" -ac 1 -ar 44100 -c:a libvorbis tone.ogg` |
| `tone.m4a` | `ffmpeg -f lavfi -i "sine=frequency=220:duration=2" -ac 1 -ar 44100 -c:a aac -b:a 160k tone.m4a` |

`tone-tagged.mp3` exists because that is how an MP3 in the wild starts: an `ID3` tag before the first frame, which a decoder
without its metadata support has no answer for. `tests/decoder.rs` asserts the file really does start with `ID3`, so the
fixture cannot quietly stop testing what it is there for.

Written with ffmpeg n9.1 on 2026-12-13. `libmp3lame` encoded the MP3s; a build without it can use `lame -b 128` on the same
tone, and this table is where that would be recorded.

The tone is ffmpeg's own `sine` source: no recording, no third-party material, nothing to credit.

A truncated file is **not** committed. `tests/decoder.rs` cuts `tone.mp3` to 4096 bytes itself, so the cut a player can cause
by copying a file mid-write is visible in the test rather than hidden in an opaque fixture.
