# Phase 69.07 — Feeling Love chord rework

The player reports that Feeling Love's chord progression does not sit well under its lead 303 pulse (which they like)
and that the same Cm | Ab | Eb | Bb (i–VI–III–VII) shape appears in other songs (e.g. Italo Rave's Am | F | C | G).

## Change

Keep the ACID `BASS PULSE` 303 line, drums, patches, effects, form and automation intact. Replace the harmonic bed of
JUNIOR `STRING PAD`, TEXZY `GLASS ARP` and CEAZY `ORGAN STAB` with a **Cm7 | Fm7 | Bb7 | Eb** progression (i7–iv7–VII7–III
in C minor / vi–ii–V–I in Eb major), whose chord tones closely match the lead's C–E♭–G–B♭ arpeggio and which is distinct
from the i–VI–III–VII vamp used elsewhere:

- `Cm7` C E♭ G B♭ (the lead's own notes as a chord)
- `Fm7` F A♭ C E♭
- `Bb7` B♭ D F A♭
- `Eb` E♭ G B♭ D (E♭maj7 colour)

Update the string pad, glass arp and organ stab banks' 16 patterns (held/open/high/stab voicings, sparse answers,
arpeggios, organ held/stabs/swells) and their code comments to the new four chords, keep the same slot layout and
section forms, and update the final-chord test (C minor 7), `EAR_TESTING.md` progression text, and plan Progress.

## Tasks

- [ ] Replace Feeling Love's four chord voicings, arp note sets and organ voicings across the three harmonic devices.
- [ ] Update tests/comments/progression docs; run earcheck and all gates (`nextest`, `clippy`, `fmt`, guide check).
- [ ] Commit and record Progress.

## Progress

- [ ] Plan written; implementation pending.
