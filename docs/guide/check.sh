#!/usr/bin/env bash
# The guide's only test. It builds the book and proves five things:
#   1. the book builds (which also proves every SUMMARY entry names a page that exists);
#   2. every source page is reachable from SUMMARY.md;
#   3. every image a page references exists, and every page a page links to exists;
#   4. the facts that must not drift are present, and the stale save line is gone.
set -euo pipefail
cd "$(dirname "$0")"
mdbook="${MDBOOK:-$HOME/.cargo/bin/mdbook}"

# 1. the book builds
"$mdbook" build >/tmp/guide-build.log 2>&1 || { cat /tmp/guide-build.log; exit 1; }

# 2. every page is reachable from SUMMARY.md, and every SUMMARY entry exists
for page in src/*.md; do
  [ "$page" = src/SUMMARY.md ] && continue
  grep -qF "(${page#src/})" src/SUMMARY.md || { echo "not in SUMMARY: $page"; exit 1; }
done

[ -f src/img/mapping-card.png ] || { echo "missing mapping-card.png"; exit 1; }
# 3. every image a page references exists
#    (`|| true` because a book with no images yet is not a broken book, and pipefail would abort on grep's 1)
{ grep -rhoE 'img/[A-Za-z0-9._-]+\.png' src --include='*.md' || true; } | sort -u | while read -r img; do
  [ -f "src/$img" ] || { echo "missing image: src/$img"; exit 1; }
done
# 3b. every page a page links to exists
#     (a cross-reference is written as [`01-what-it-is`](01-what-it-is.md); a typo there is a dead link no reader can
#     follow, and check 2 only guards the table of contents)
{ grep -rhoE '\]\([A-Za-z0-9._-]+\.md\)' src --include='*.md' || true; } | sed 's/^](//; s/)$//' | sort -u |
  while read -r page; do
    [ -f "src/$page" ] || { echo "missing page: src/$page"; exit 1; }
  done

# 4. the facts that must not drift (phase 2's rack, card, colour and clipboard; the themes' source and its credit; phase 3's
#    deck, pause, transpose row, banks and copy/paste; phase 4's drum machine, the playhead on both faces, and
#    the drum banks each demo's Drums device carries)
# Every negative guard reads the book with its line breaks flattened to spaces, because a sentence a page wraps is still the
# sentence it was: page 12 once printed `NAMES AND EXTRA DEVICES ARE NOT` and then `SAVED YET`, and a line-based guard for that
# phrase stayed green while the app had stopped printing it. Runs of spaces (wrapped bullet indentation) collapse to one.
# `gone` is the one negative guard; `gone_re` is the same for a pattern.
flat="$(mktemp)"
trap 'rm -f "$flat"' EXIT
cat src/*.md | tr '\n' ' ' | tr -s ' ' >"$flat"
gone() { ! grep -qF -- "$1" "$flat" || { echo "$2"; exit 1; }; }
gone_re() { ! grep -qE -- "$1" "$flat" || { echo "$2"; exit 1; }; }

gone 'saved on exit and 2 s after a change' "the guide repeats the stale save line"
gone 'this build upgrades it' "the guide says older save files are upgraded"
gone 'Device 1 is also written in the old flat fields' "the guide says the old flat mirror is still written"
gone 'written in the older flat shape' "the guide says the old flat mirror is still written"
gone 'saved MIDI kinds shift forward one on load' "the guide says old effect kinds are shifted on load"
gone 'at exactly the settings it had' "the guide says a pre-picker song keeps its bespoke effect settings"
gone 'which is the same sound again' "the guide says a pre-picker song keeps its exact old sound"
gone 'saved on exit' "the guide still says the session saves on exit"
gone 'the session is written when you close the app' "the guide says closing writes the session"
gone 'only the exit save always happens' "the guide says exit always saves"
gone 'nothing is written while you play' "the guide gives the old autosave-off promise"
# The phase replaced the saved word and moved the name out of the middle; both are claims a rewrite can put back, and neither is
# a positive fact, so each needs its own guard.
gone_re 'on (its )?lit plate' "the guide promises a plate the face does not paint"
gone 'in the middle of the top strip' "the guide puts the name back in the middle"
gone_re '`(RUN|STOP)` (is|stays) lit|`SAVED` / `UNSAVED`' "the guide describes the retired transport keys"
# A device no longer comes in on the step the rack happens to be on: it waits for the bar (plan 04).
gone 'comes in on the step the others are on' "the guide has a device joining mid-bar again"
# The same kind of miss, three more ways: a retired word printed as the face spells it on a page whose subject was the saved
# state, the bank browser under its old name, and the stop's rule told as the pause's. Each is narrowed to the sentence that
# was the lie — `UNSAVED` is still engraved on the browser's header, and a pause really does return to the top of the bar.
gone 'not yet on disk, `UNSAVED`' "the guide spells a word the face no longer prints"
gone 'MY SONGS' "the guide names the bank browser as it was, not as it is"
gone 'the next start begins from the top of the bar' "the guide gives the pause the stop's rule"
gone_re 'hears it|walked by ear|identify by ear' "the guide sells a selection by ear"
# The sampler has the performance row now; the sentence that said it did not outlived the band it described, and a green gate did not
# see it. Narrowed to the clause, because the *rest* of that sentence (`KIT` row) is still true.
gone 'are **not** on this face — the LFO row has that band' "the guide says the sampler has no performance row"
gone 'a pattern written on the step row holds more than one voice' "the guide calls the sampler's step-row pattern polyphonic"
# The readouts are painted in the normal face font in a recessed well; the seven-segment look is retired everywhere.
gone 'seven-segment' "the guide describes a seven-segment display"
gone 'digital display' "the guide calls a selection well a digital display"
gone 'digital `ZONE`' "the guide calls the ZONE selector digital"
# Phase 65 plan 03: the drum filter picker is as tall as the voice dials beside it, not the retired 42 design px band.
grep -qF -- 'an arrow selector as tall as the voice dials' "$flat" || { echo "the guide never says the drum filter picker matches the voice dials"; exit 1; }
gone 'a 42 design px arrow selector' "the guide gives the drum filter picker the retired 42 design px height"
gone_re '([Pp]oly ?[Ss]ampler|[Rr]oll)[^.]{0,60}(is|plays|holds) (monophonic|one note at a time)' "the guide calls the roll monophonic"
# The drum machine's nine controls did print their captions and nothing more, and this round gave every one of them a tip: the
# bullet that said so is deleted from page 22, and this guard is why a rewrite cannot put the claim back.
gone 'No per-voice hover help yet' "the guide says the drum controls have no hover help"
# The transpose was one number for the rack; it is the device on the panel's now. The old claim cannot come back, and the new one
# is pinned below.
gone 'moves the whole rack' "the guide makes the transpose rack-wide again"
gone 'the whole rack forgets together' "the guide says the rack forgets one transpose"
# A song keeps every device now, so the picker's apology and the "first device only" file table are lies the guide may not tell
# again. The new sentences are pinned in the list below.
gone 'NAMES AND EXTRA DEVICES ARE NOT SAVED YET' "the guide apologises for a format that saves everything"
gone 'the first device only' "the guide says the session file holds one device"
# The arrows split at the modifier, and no page may go back to calling the plain pair the tempo's or the shifted pair the
# note's. The pins below keep the new wording; these keep the old one out.
gone 'plain up/down' "the guide puts the tempo on the plain arrows again"
# Phase 5's second round renamed one heading and added two sections, and the words are the point of that round: the card says
# SONGS, PATTERN BANKS and RACKS, and no page may go back to the name a song list had while it was the only list.
gone 'MY BANKS' "the guide names a section the card no longer prints"
# Phase 8 gave `RACKS` a working section: a rack is a file with rows of its own, so the keys that refused are gone, and the
# sentence that said the section did nothing is a claim the book may not make again.
gone 'LOAD RACK' "the guide names a key the card no longer prints"
gone 'does nothing yet' "the guide says the rack section is unwired"
# Phase 8's third round made the card one searchable list: the four headings it used to print are rows now, each under its
# kind's word, and no page may sell the player a section the card does not draw — or call the songs the first of four lists.
gone 'PATTERN BANKS' "the guide names a heading the card no longer prints"
gone 'DEMO BANKS' "the guide names a heading the card no longer prints"
gone 'the first list on the card' "the guide counts lists the card no longer stacks"
# And the count itself: page 12's heading was "The four lists", and a rewrite can put that phrase back on a card that draws one.
# `four sections` stays unguarded on purpose — page 20 says the *help* card has four, which is true.
gone 'four lists' "the guide counts lists the card no longer stacks"
# "a later round" is the other half of the same claim: a rack document was deferred, and it is not deferred now. The phrase
# is narrowed to the sentence that said so, because two other pages use "a later round" for things that still are.
gone 'is a later round' "the guide defers a round that has landed"
# Phase 6 turned the two undecided cells into `GRID` and its readout: no page may still call them TBC, and the three grid
# captions, the key's name and the two new demos are the facts the round is about (`23-pattern-grids`).
gone 'TBC' "the guide still names the undecided cells"
gone 'CLEARED' "the guide still says a grid press destroys notes"
gone 'five demo' "the guide still counts five demos"
gone 'sixteen rows, the playing one lit' "the guide counts the card's rows from the factory table alone"
# Anchored so the *correct* card line (`shift+up / down: tempo by 1 BPM`, which a page may quote) cannot trip it: the
# character before `up` must not be a `+`.
gone_re '(^|[^+])up / down: tempo' "the guide gives the tempo the plain arrows again"
gone_re 'where the `VERB` send is taken' "the guide gives the send pair the reverb's send alone again"
# The picker made a slot a place rather than an effect, and the four send captions are slot names now. These are the old
# captions as the face spelled them: `REVERB` is a kind, `PRE-DLY` is a knob, and neither is the send the strip used to have.
gone_re '`VERB`' "the guide names a send after a kind again"
gone_re '`GLB`' "the guide names a send after a kind again"
gone_re '`GDL`' "the guide names a send after a kind again"
gone_re '`DLY`' "the guide names a send after a kind again"
gone_re 'PRE. is the one that keeps the strip feeding it' "the guide says PRE survives the mute again"
# The routing changed what a send knob is. The retired claim was absolute — a knob that *is* the mix, because nothing else could be
# — and it is replaced by two readings of one knob, so the old sentence may not come back. The new ones are pinned below. The mute's
# own sentence was scoped in the same round: an inserted slot is fed before the mute, so "it feeds nothing" is now "nothing to its sends".
gone_re 'send knob \*is\* the mix' "the guide says a send knob is only ever a mix"
gone_re 'every kind is wet: its send knob' "the guide gives a slot one reading again"
gone_re 'six kinds' "the guide counts the kinds short again"
for word in 'manual by default' 'xdg-desktop-portal' 'MIDI: none (retrying)' 'RETRY' '--midi-map' \
            'Ctrl+1' 'F3' 'COLOUR' 'DUPLICATE' 'drag a cell' 'moves it in the rack' 'Ctrl+C' 'eight machines' 'VINYL NOIR' \
            'every machine in the rack' 'theme is saved with the device' 'unmuted, running forwards and in tune' \
            'media.io/color-palette/music-color-palette.html' "that page's work" \
            'it makes no sound until the bar the rack is in finishes' 'NOTHING TO PAUSE' \
            'BANKS' 'PAUSE' 'REVERSE' 'TRANS -' 'COPY' 'PASTE' \
            '`KIT`' '`MY KITS`' 'Acoustic' \
            'the whole repair' \
            'the next play carries on from there' 'tape deck' 'writes as you go' 'DRUMS' \
            'KICK' '`FLT`' 'drum machine' 'General MIDI percussion' \
            'walk it up and down the grid' 'strikes the selected voice' \
            'move the selected step' 'writes the selected voice into it' \
            '`l`, `b` and `p`' '`H` on `HIT`' 'tooltip names the `l`, `b` and `p` keys' 'stopped or running' \
            'moves **the device on the panel**' \
            'the step that sounds, not the step the clock is on' \
            'runs the column right to left with the pattern' \
            '| `shift+up` / `shift+down` | tempo' \
            'SAVE BANK' 'SAVE RACK' 'banks/<name>.json' 'racks/<name>.json' 'click again to replace the rack' \
            '`ALL` `SONGS` `BANKS` `RACKS` `DEMOS`' \
            'sits under the title, above the chips' \
            'follows the chip you are on' \
            'Every key on the card explains itself on hover' \
            'Makes a new file, Easy 2.' \
            '1/16' '1/32' '1/8T' 'GRID' 'Acid Jazz' 'Fast Acid' 'newer' 'HELD' \
            'could not save: ' 'Every control in the row explains itself' \
            'MIX' 'Shift+Tab' 'PRE' 'POST' 'MASTER' 'SOLO' 'every manual mute returns exactly as it was' \
            'its `S` solo, its `M` mute' 'click `S` | solo that device' 'Rack strip solos, slots 1–4 (`TrackAt`)' \
            'Focused `SOLO`' \
            'A muted strip feeds nothing to its sends' 'mute takes it away' 'every send this strip has' \
            'Muting a strip stops it feeding the slots it sends to; it does not empty them.' \
            'a muted strip keeps filling it' \
            'TRACK EQ' 'GLOBAL EQ' 'LOW' 'MID' 'HIGH' 'FDBK' 'PING' 'ECO' \
            'fades its return over a moment' 'after every return' 'A rack slot does not feed another' \
            'SLOT 1' 'SLOT 2' 'TRACK EFFECT 1' 'The knobs stay where you are' 'A kind change cuts the tail' \
            'CHORUS' 'SHAPER' 'PHASER' 'CRUSH' 'TRK1' 'GLB1' 'TRK2' 'GLB2' 'BIAS' 'BITS' 'DEPTH' \
            'a hard-panned strip sits 6 dB lower there than it does in stereo' \
            'SEND' 'INSERT' '(INSERT)' '(INS)' 'routing toggle' 'folded to one channel' \
            'after the strip'"'"'s `EQ` and before its `MUTE`' \
            'a fader at zero is **silence**' '`ON` off is a bypass, not silence' \
            'A routing change does not' 'two slots only ever send' \
            'the same knob is its **wet/dry mix**' 'its routing' \
            'COMPRESSOR' 'THRESH' 'RATIO' 'RELEASE' 'FAST' 'SLOW' 'SC' 'SIDECHAIN' 'SELF' \
            'A key is a track, not a position' 'Keyed from ACID 2.' 'falls back to `SELF`' \
            '`GLOBAL` slot can be keyed too' 'the fifteen kinds one by one' \
            'PUMP' 'INTENSITY' 'OFFSET' 'MAKEUP' 'a **channel effect**' \
            'GAIN' 'BASS' 'TREBLE' 'PRESENCE' 'six knobs over two pages' \
            'Where the key is taken is yours to choose' 'before its fader' 'the pump stays with the source' \
            'A key is one audio buffer old' 'one switch drawn twice' 'leaves the card open' \
            'send shut, every pan centred and the master at unity' 'clip lamp' \
            'SAMPLER' 'SAMPLER INIT' 'ZONE' 'RATE' 'DEPTH' 'the destination key' 'the shape key' \
            'amp envelope' 'amp-envelope' 'ATTACK' 'SUSTAIN' 'RELEASE' 'ADSR' 'LFO1' 'LFO2' '44 px' 'holds the held DX7 source' \
            'effect-style' 'the same size as one effects row' 'on the left under the heading' 'in the right-hand column' \
            '`ADSR` first, then `LFO1` and `LFO2`' 'one full-width row' 'three bordered sections' \
            'AMP ATTACK' 'AMP DECAY' 'AMP SUSTAIN' 'AMP RELEASE' \
            'shipped templates do not map' 'the VCA is bypassed' \
            'neutral' 'VCA' 'the amp row' 'one row of three effect-style boxes' \
            'PITCH' 'CUTOFF' 'AMP' 'PAN' 'RESO' 'ENV MOD' 'LFO 2' 'SINE' 'TRI' 'SQR' 'SAW' \
            'is offered on LFO 1 only' 'each move half of their knob' \
            'Ten voices' 'steal the note under a finger before it fades' \
            'the tape bending between two notes' 'run free' \
            '140 recordings from seven CC0 collections' \
            'the sixteen' 'Where the sounds come from' \
            'same three bordered sections the 303 has' \
            'transposes the sampler'"'"'s pattern' \
            '`POLYSAMPLER`' 'the `ROLL` key' '`ROLL`' \
            '`FM`' '`FM INIT`' '`ALGO`' '`IMPORT SYSEX`' 'six-operator' 'thirty-two' \
            'TakkaAcid' 'Master (EU/JP)' 'Keyboard & Plucked (2)' 'Yamaha Black Boxes' 'CC0' 'VRC' 'Pianos & Mallets' 'Sound Effects' 'twenty-one built-in banks' \
            '`PREV`' '`NEXT`' '`PAGE n / m`' \
            '`PANIC`' \
            'chord progression' 'Value:' 'octave well' \
            'pitch name in the gutter' \
            'Midi Through' 'ALL PORTS' 'hears every connected input' \
            'normal face font' 'recessed well' 'wrapping at the ends' 'cycle the zones' 'caption baseline' \
            'click an empty cell' 'drag a note' 'drag its right edge' 'double-click a note' \
            'Shift+click a note' 'wheel over the roll' 'whole grid cells' \
            'notes held past a narrower grid' 'drag a lit step sideways' 'the sampler'"'"'s own swing' \
            'Ctrl+Z' 'Closing the roll accepts the edits and clears the undo history.' \
            'the last note is released' '`LEN`' 'click `LEN`' \
            'collect a held chord at the captured column' 'write it once when the last note is released' \
            'RETRIG' 'RETRIG OFF' 'RETRIG 4' \
            'A retrigger count longer than the pattern keeps going across a pattern change and can restart partway into the next pattern.' \
            'has this row, in the same place' \
            'Your own samples' 'NEW PATCH FROM A SAMPLE' 'ADD A ZONE' 'DELETE' \
            'The file can be a WAV, an MP3, a FLAC, an OGG or an M4A' 'a patch is a folder of WAVs' \
            'headphone button' 'AUDITION' 'the patch row the pointer is on' \
            'left sidebar' 'quick-start points' 'HOME' 'DATA' 'PATCHES' 'readable text size' \
            'the same modal the vocoder' 'could not preview <name>' \
            'halfway between them in pitch' 'keeps the silence rather than substituting a sound' \
            'A file longer than ten seconds is cut at ten' 'measured an octave low' \
            'IMPORTED PIANO - 1 ZONES, ROOTED A3, LOOPED' \
            'the pencil on every row' 'rooted on that note' \
            'EDIT' 'RENAME' 'AUTO' 'SNAP' 'RESET' 'MASH' 'a loop point you move is still a wave' \
            'CANCEL' 'SAVE' 'PREVIEW' 'a song remembers which devices were muted' \
            'SUS START' 'SUS END' 'TIME' 'independent of the playback start and end' \
            'DELETE ZONE' 'DELETE PATCH' 'The map stays a gapless partition of the keyboard, and duplicate roots share one slot and one range.' \
            'MY PIANO (1 MISSING)' 'could not import PIANO.WAV' \
            'MIDI DELAY' 'CHORD' 'ARPEGGIATOR' 'TYPE' 'SPREAD' 'STRUM' 'OCTAVES' 'HOLD' \
            'MIDI effects live in track slots only' 'Step entry and recording write the dry note you played' \
            '`ON` key is its bypass' 'Stopping or pausing flushes' 'A MIDI slot has no audio send' \
            'is not a WAV, MP3, FLAC, OGG or M4A file this build can read' \
            'E-MU Xboard25' 'Korg nanoKONTROL2' 'Akai MPK mini' 'Akai APC40 Mk1' 'Akai APC40 Mk2' \
            'Traktor Kontrol F1' 'GENERIC 8K/8P' \
            '## `Akai APC40 Mk1`' '## `Akai APC40 Mk2`' \
            'NOTE FOCUS' 'CUSTOM' 'PERFORMANCE' 'Saved resolved bindings' \
            'Saving a session writes the resolved bindings, not a pointer to the template table' \
            'Communications Protocol for Akai APC40 Controller, Rev 1 (May 1, 2009)' \
            'APC40 MkII Communications Protocol (v1.2)' \
            'channel-per-column and note-per-row' 'sequential note numbers' \
            'sixteen programmable knobs' 'Controller Editor' 'MIDI mode' \
            'crossfader (CC 15)' 'STOP ALL CLIPS' 'dual-function encoder' 'LED feedback' \
            'track-select buttons may not transmit in generic Mode 0' \
            'Several controllers at once' 'Each template is a controller layer' 'Programming the E-MU Xboard25' \
            'press the **Edit**' 'Knob Bypass' 'leave `CHANNEL` at `CH ANY`' \
            'selected drum voice' 'MAP: <template> + CUSTOM' 'the longer match wins' \
            'ALL MAPPINGS' 'DEVICE MAPPINGS' 'PATTERN MAPPINGS' 'MIXER MAPPINGS' 'TRANSPORT MAPPINGS' \
            'SOURCE' 'CUSTOM / ANY' 'updates the source to that' 'follows the moved row' \
            'already-mapped control wears the mapped-outline colour' 'Mapped: <controller> (<input>)' \
            'MAPPINGS' 'mapping browser' 'RE-LEARN INPUT' 'CHANGE TARGET' 'MOVE A CONTROL' \
            'bindings n / 256' 'FOCUSED' 'DEV n <name>' 'selected voice' 'selector' \
            'Shift+C' 'Shift+R' 'Shift+I' 'Shift+V' 'Shift+L' 'Shift+B' 'Shift+P' 'Shift+O' 'Shift+M' 'Shift+N' 'Shift+Q' 'Ctrl+S' 'Ctrl+Backspace' \
            'reveals the `Ctrl` shortcut letter' 'greyed out and unclickable' 'scrollbar can be clicked or dragged' \
            'The timeline view' 'PATTERN' 'LOOP' 'PLACE' 'DELETE' 'bar ruler' 'loop markers' \
            'CLIP' 'OVERDUB' 'REPLACE' 'UNDO REC' 'RECORD' 'NOTE' 'AUTO' \
            'ARM NOTE' 'ARM AUTO' 'BAR BACK' 'BAR FORWARD' 'F9' 'Shift+F9' 'Ctrl+Shift+F9' \
            'owned clip' 'linked launch' 'loop traversal' 'takes over' 'only what you change' 'fills the gaps' \
            'keeps the transport rolling through empty bars' 'needs no track arm' 'each unmuted device' \
            'crash-recovery snapshot' 'asks whether to save' 'returns to the song' 'recovery snapshot' 'the `Delete` key' \
            'vertical wheel and a horizontal wheel' \
            'EDIT' 'SPLIT' 'DUP' 'MAKE UNIQUE' 'CAPTURE' "machine's own editor" 'BAR nn' \
            'separate stack' 'Automation' 'SNAP' 'TOUCH' 'LATCH' 'RACK' 'LANE' 'HOLD' 'LINEAR' 'SMOOTH' \
            'manual base' 'ENV' 'CLIP ENVELOPE' 'clip envelope' 'remaps' 'owned-clip' \
            'all eight lane slots' 'fixed height' '`RACK` row is its own lane' 'never hide the track list' 'picker card' \
            "device's own theme colour" \
            ; do
  grep -rqF -- "$word" src || { echo "the guide never says: $word"; exit 1; }
done
# Phase 70: the timeline tidy-up — STOP stops in place and a second STOP rewinds, FOLLOW (Ctrl+F) pages the bar window,
# the BAR readout prints bar/total and time/total, the loop region is two visible handles, and the face shows song
# automation while playing. Positive pins read the flattened book; the gone guards keep the retired one-STOP rewinds out.
for fact in '`FOLLOW`' '`Ctrl+F`' 'stops in place' 'second `STOP`' 'third `STOP`' 'timeline start' 'two visible loop handles' '`BAR` readout' \
            'accent ring' 'automation strip'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide never says: $fact"; exit 1; }
done
gone 'returns it to the start bar' "the guide still says one STOP rewinds the song"
gone 'puts it back at the top' "the guide still says one STOP rewinds"
gone 'puts the bar back at the top' "the guide still says one STOP rewinds"
gone 'goes back to the top of the bar' "the guide still says one STOP rewinds"
gone 'recording requires `SONG` playback source' "the guide says SONG recording requires SONG playback source"
gone 'never outlives the DX7 source' "the guide says a long FM release cannot outlive the DX7 source"
gone 'bordered `ADSR` group' "the guide puts the ADSR back in the old bordered group"
gone 'bordered `LFO1` and `LFO2` groups' "the guide puts the LFOs back in the old bordered groups"
gone 'group with a legend' "the guide puts a legend on the top border again"
gone 'dials match the 42 px amp-envelope dials' "the guide describes the old 42 px LFO dials"
gone 'Every rectangular key on the face' "the guide says every key on the face is 44 px"
gone 'outside the LFO groups' "the guide leaves the patch select outside the old LFO groups"
gone 'boxes on the left and its patch select at the far right' "the guide puts the LFOs back in the upper row"
gone 'sampler fills that upper row' "the guide puts the LFO boxes back in the performance band's upper row"
gone 'far right of the row, outside the LFO boxes' "the guide puts the patch select back at the right of the LFO row"
gone 'far right of that row' "the guide puts the patch select back at the right of the box row"
gone 'at the far right of the LFO row' "the guide puts the FM patch select back at the right of the LFO row"
gone 'first cell of the LFO row' "the guide puts the FM patch select in a removed LFO cell"
gone 'the LFO row above' "the guide puts the LFOs back above the performance row"
gone 'both LFO rows' "the guide calls the LFO boxes rows again"
gone 'the amp-envelope row beneath it' "the guide puts ADSR back in a row of its own"
gone 'bordered `AUTO`' "the guide restores the AUTO group"
gone '`AUTO` box' "the guide restores the AUTO group"
gone '`AUTO` group' "the guide restores the AUTO group"
gone 'align under the second LFO' "the guide still aligns the performance row under LFO2"
gone 'four dials across the panel' "the guide still spreads the ADSR dials across the row"
gone '`OCT -` [octave well] `OCT +` `CLEAR` `RANDOM`' "the guide puts RANDOM back in the left cluster"
gone 'SONG recording requires SONG playback source' "the guide says SONG recording requires SONG playback source"
gone 'pre-loop state' "the guide still describes the REPLACE pre-loop reset"
gone '**Yes** writes and **No** discards them' "the guide leaves no Cancel on the quit save prompt"
gone_re 'seven kinds' "the guide counts the kinds short again"
gone 'RECORD IS NOT WIRED YET' "the guide still says the deck record key is unwired"
gone 'BACK IS NOT WIRED YET' "the guide still says the deck back key is unwired"
gone 'FORWARD IS NOT WIRED YET' "the guide still says the deck forward key is unwired"
gone 'the three that are not wired' "the guide says the deck keys are unwired"
gone 'drawn, not wired yet' "the guide still says the playhead keys are unwired"
gone '`REC 1` | CC 64 | `STEP`' "the guide restores the old REC 1 to STEP mapping"
gone '| Notes 0x5B / 0x5C / 0x5D | `PLAY` / `STOP` / `STEP` |' "the guide restores the old transport RECORD to STEP mapping"
gone '`NOTE` and `AUTO` arm keys' "the guide calls the lane arm icons words again"
gone 'Eight keys. Six of them work today' "the guide restores the old eight-key switch-row count"
gone_re 'Eight keys' "the guide restores the old eight-key switch-row count"

gone '`TRIM`' "the guide names the retired TRIM row"
gone 'trim card' "the guide names the retired trim card"
gone 'Every change commits on the gesture that made it' "the guide says each edit writes the document on the gesture"
grep -qF 'The map stays a gapless partition of the keyboard, and duplicate roots share one slot and one range.' src/26-the-sampler.md || {
  echo "page 26 lost the range sentence"; exit 1;
}
gone 'four kinds of machine' "the guide counts the kinds short again"
gone 'retunes the 303s beside it' "the guide says a drum bank retunes the other machines"
gone 'at the demo'"'"'s tempo' "the guide says a drum bank brings its own tempo"
gone 'nine built-in banks' "the guide counts the FM built-in banks short again"
gone 'Save version 28' "the guide keeps the old FM save version"
gone 'instead of being cut by a second sampler envelope' "the guide says FM still has no VCA amp envelope"
gone 'the same filter, the same envelope, the same accent pulse' "the guide says the sampler has only one envelope"
gone 'four machines rather than one' "the guide counts the machine kinds short again"
gone 'no control on it can be taught' "the guide says the mixer cannot be taught"
gone 'LEARN has nothing to teach on the drum' "the guide says the drums cannot be taught"
gone 'it is not teachable to a controller' "the guide says SOLO is not teachable"
gone 'except `SOLO`' "the guide excludes SOLO from learnable strip controls"
gone 'A drum voice takes no controller this round' "the guide says a drum voice takes no controller"
gone 'MIDI pads and per-voice controllers are a later round' "the guide says drum controllers are not here"
# The drum machine has played the General MIDI percussion note numbers all along; the pages used to say a MIDI note on its
# channel was silent and that pads were a later round. The old guard above watched a wording the book never carried; these
# watch the claims that were actually printed, and the table itself is pinned below.
gone 'takes no notes' "the guide says a drum machine takes no notes"
gone 'a MIDI note on its channel is silent' "the guide says a drum machine ignores a MIDI note"
gone 'MIDI pads and fixed-voice targets are a later round' "the guide defers drum MIDI pads to a later round"
gone 'no control here can be taught to a controller' "the guide says the mixer controls cannot be taught"
gone 'One active map' "the guide says only one controller template can be active"
gone 'take no controller' "the guide says the sampler and FM controls cannot be taught"
gone 'mouse-only for now' "the guide says the sampler and drum controls are mouse-only"
gone 'for the first layer' "the guide says FOCUSED belongs to the first layer"
gone 'starts with no ports ticked' "the guide says a new device starts silent"
gone 'Template bindings still follow the selected machine' "the guide gates template bindings on the selected machine"
gone 'a `FOCUSED` mapping obeys the selected machine' "the guide gates FOCUSED maps on the selected machine"
gone 'quitting asks to save or discard' "the guide leaves Cancel out of the quit prompt"
gone 'pick a file' "the guide sells a sample door as a file picker"
gone 'a file dialog' "the guide says a sample door opens a file dialog"
gone 'the file dialog' "the guide says the sample door opens the file dialog"
gone 'Choose a vocoder modulator' "the guide names the retired vocoder file dialog"
gone 'choose a file' "the guide tells the player to choose a file from a sample door"
gone 'hovering a row does nothing' "the guide says hovering does nothing while the audition is lit"
gone 'Hovering a patch row auditions it' "the guide says a patch row auditions on hover"
gone 'hover audition' "the guide says the patch card auditions on hover"
gone 'resting the pointer on one of your patches' "the guide says a patch row auditions on hover"
for page in src/14-midi.md src/13-settings.md src/20-reference.md ../../README.md; do
  grep -qF '29-performance-templates' "$page" || { echo "$page does not link the templates page"; exit 1; }
done
for heading in 'E-MU Xboard25' 'Korg nanoKONTROL2' 'Akai MPK mini' 'Akai APC40 Mk1' 'Akai APC40 Mk2' 'Traktor Kontrol F1' 'GENERIC 8K/8P'; do
  grep -qF -- "## \`$heading\`" src/29-performance-templates.md || { echo "templates page lost section: $heading"; exit 1; }
done
# Page 31 is the JUNIOR: the machine's caption and self-authored bank, its original-device inspiration and SysEx
# compatibility, its tone dials, its `WAVE` selector, the `LFO`/`VCF` box captions and the chorus keys are the facts the
# machine is. Each must stay printed on that page.
for junior in '`JUNIOR`' '`JUNIOR INIT`' '`JUNIOR PATCH`' '`TakkaJunior`' 'self-authored 32-voice starter bank' \
              'inspired by the sound of the Roland Juno-106' \
              'compatible with Juno-106 single-patch and librarian SysEx banks imported through `IMPORT SYSEX`' \
              '`Factory`' '`Accordion`' '`Xylophone`' '128 presets' \
              'ten `Factory ...` instrument sections' 'Each section is one or two pages' \
              '`Factory Bass`' '`Factory Brass`' '`Factory Keys`' '`Factory Plucked`' '`Factory Organ`' \
              '`Factory Strings`' '`Factory Winds`' '`Factory Percussion`' '`Factory Synth & Pads`' \
              '`Factory Effects`' '`Accordion` is in `Factory Winds`' '`Xylophone` is in `Factory Percussion`' \
              'Imported banks join the dropdown after `TakkaJunior` and the ten factory sections' \
              '`PWM`' '`SUB`' '`NOISE`' '`CUT OFF`' '`RES`' '`ENV`' '`WAVE`' '`SAW`' '`PULSE`' \
              '`TO DCO`' '`TO VCF`' '`KEY TRACK`' '`LEVEL`' '`CHORUS I`' '`CHORUS II`'; do
  grep -qF -- "$junior" src/31-the-junior.md || { echo "page 31 lost the JUNIOR fact: $junior"; exit 1; }
done
# No community or CC0 Juno-106 bank ships; a rewrite may not claim one is bundled.
gone 'a CC0 Juno bank exists' "the guide claims a CC0 Juno bank exists"
gone 'bundles a community Juno bank' "the guide says a community Juno bank ships"
gone 'Two built-in banks ship' "the guide says only two built-in JUNIOR banks ship"
# Page 32 is the TEXZY: the machine's caption and self-authored bank, its original-device inspiration and SysEx
# compatibility, its shared FM face's six dials, the eight-step `ALGO` selector, the ADSR/LFO boxes and the four factory
# banks are the facts the machine is. Each must stay printed on that page.
for texzy in '`TEXZY`' '`TEXZY INIT`' '`TEXZY PATCH`' '`TakkaTexzy`' 'self-authored 32-voice starter bank' \
             'inspired by the sound of the Yamaha TX81Z' \
             'compatible with TX81Z VCED/ACED/VMEM SysEx' \
             'four factory banks A–D' 'user-imported 32-voice VMEM banks' \
             '`Factory A`' '`Factory B`' '`Factory C`' '`Factory D`' '128 presets' \
             '`ALGO`' '`TUNING`' '`CUT OFF`' '`RESONANCE`' '`ENV MOD`' '`DECAY`' '`ACCENT`' \
             '`ADSR`' '`LFO1`' '`LFO2`' '`IMPORT SYSEX`'; do
  grep -qF -- "$texzy" src/32-the-texzy.md || { echo "page 32 lost the TEXZY fact: $texzy"; exit 1; }
done
# No community or CC0 TX81Z bank ships; a rewrite may not claim one is bundled.
gone 'a CC0 TX81Z bank exists' "the guide claims a CC0 TX81Z bank exists"
gone 'bundles a community TX81Z bank' "the guide says a community TX81Z bank ships"
# Phase 62 renamed the device kinds and their guide pages and images; no page may go back to the retired UI captions,
# bank titles, init voice names, patch-card titles, links or image paths. Compatibility prose may still name the
# original devices (Juno-106, TX81Z), which is why only the retired UI spellings and file paths are guarded here.
for retired in '`JUNO`' '`JUNO INIT`' '`JUNO PATCH`' '`TakkaJuno`' '`TX81Z`' '`TX81Z INIT`' '`TX81Z PATCH`' '`TakkaTX81Z`' \
               'JUNO INIT' 'TX81Z INIT' 'JUNO PATCH' 'TX81Z PATCH' 'TakkaJuno' 'TakkaTX81Z' \
               '31-the-juno-106' '32-the-tx81z' 'juno-face.png' 'tx81z-face.png'; do
  gone "$retired" "the guide names a retired JUNO/TX81Z caption, link or picture: $retired"
done
# Page 33 is the vocoder: the kind's caption, its three dial captions (`MIX`, `SHIFT`, `RELEASE`), the `SOURCE`
# key, the `MOD` door and the two modulator sources (`DEVICE`, `SAMPLE`; `SELF` is `DEVICE` with no track picked, from
# the device list) are the facts the kind is, and the looped whole-file sample and the band bank are the behaviour the
# round settled. Each must stay printed on that page.
for vocoder in '`VOCODER`' '`SOURCE`' '`MIX`' '`SHIFT`' '`RELEASE`' '`RES`' '`ATTACK`' '`1/2`' '`MOD`' '`SELF`' '`SAMPLE`' '`DEVICE`' \
               '**The whole sample loops**' '16 log-spaced bands' '80 Hz to 8 kHz' \
               'img/vocoder-face-page2.png' 'img/sample-browser.png' \
               'the **sample browser**' 'CHOOSE A SAMPLE' 'loops it through the output' \
               'SELECTED: <name>' 'NO FILE SELECTED' 'could not preview <name>' \
               'left sidebar' 'quick-start points' 'HOME' 'DATA' 'PATCHES' 'readable text size' \
               'opens the same browser' 'already in the vocoder sample store is reused in place'; do
  grep -qF -- "$vocoder" src/33-the-vocoder.md || { echo "page 33 lost the vocoder fact: $vocoder"; exit 1; }
done
# The face revision made `SOURCE` a cycling key and gave the freed dial to `RELEASE`, the envelope follower's
# smoothing time (log-spaced ~5-200 ms). The page must say so, and the old dial wording may not come back. Round 2 made
# the key 2-way (`DEVICE ↔ SAMPLE`) with `SELF` from the device list, and took the key before the source's mute.
for rev in '`SOURCE` key' '`SOURCE` is a **key**, not a dial' 'a press cycles `DEVICE ↔ SAMPLE`' \
           '`DEVICE` with no track picked is `SELF`' '`SOURCE` = `DEVICE` with no track picked' \
           'at both taps, so a muted source still modulates' \
           '`RELEASE` | the envelope follower' 'log-spaced from about `5` ms at the left to `200` ms at the right' \
           'log-spaced `5`–`200` ms' \
           'Five dials over two pages' \
           '`RES` | on page 2, the band-pass sharpness' \
           '`ATTACK` | on page 2, the envelope follower' \
           '`1/2` | which page of dials is up: page 1 is `MIX` `SHIFT` `RELEASE`, page 2 is `RES` `ATTACK`' \
           '`RES` and `ATTACK` sit on a **second page**, reached by the `1/2` key beside `SOURCE` and `MOD`' \
           '**view, not a setting**' \
           '`RES` sets the band-pass sharpness across the whole bank' \
           'log-spaced band Q from 2 at the' \
           'the banks re-tune in place, keeping their state' \
           '`KNOB 1` through `KNOB 9`'; do
  grep -qF -- "$rev" src/33-the-vocoder.md || { echo "page 33 lost the vocoder revision fact: $rev"; exit 1; }
done
grep -qF -- "**The key is taken before the source track's mute**" src/33-the-vocoder.md || {
  echo "page 33 lost the pre-mute key statement"; exit 1;
}
gone '`SOURCE` is a **detent**' "the guide calls SOURCE a detent dial again"
gone 'Three knobs, one door' "the guide counts SOURCE among the three vocoder knobs"
gone 'SELF → SAMPLE → DEVICE' "the guide cycles SOURCE through the retired 3-way SELF/SAMPLE/DEVICE"
gone 'SELF/SAMPLE/DEVICE' "the guide describes SOURCE as a three-way source"
gone '3-way' "the guide describes SOURCE as a three-way source"
gone 'three modulators' "the guide counts three vocoder modulators again"
gone 'dark and inert' "the guide says SELF leaves the MOD door dark and inert"
gone 'Three knobs, two keys and' "the guide counts the vocoder's dials and keys from before its second page"
gone 'it and the three dials are learnable' "the guide counts three vocoder dials again"
gone 'the two kinds that show more than three controls' "the guide counts the two-page kinds short of the three"
gone 'the two kinds that add a second page' "the guide counts the two-page kinds short of the three"
gone 'page-2 `MAKEUP` is the other' "the guide names only the compressor as the amp's fellow two-page kind"
# The compressor gained a page-2 `MAKEUP` and the key is now taken before its source's mute; the old no-makeup claim and
# the after-mute tap wording may not come back.
for comp in '`MAKEUP` | the output gain after the curve' '`MAKEUP` sits on a **second page**' \
            'page 2 is `MAKEUP` alone' '**The key is taken before the mute**' \
            'before its mute' 'a muted source still modulates'; do
  grep -qF -- "$comp" src/25-the-effects.md || { echo "page 25 lost the compressor/key fact: $comp"; exit 1; }
done
gone 'no makeup knob' "the guide says the compressor has no makeup knob"
gone 'lack of a makeup knob' "the guide says the compressor lacks a makeup knob"
gone 'after its mute' "the guide takes the key after the source's mute"
# The vocoder is a thirteenth kind and its DEVICE source is a second reader of the compressor's key; neither the old
# count nor the "only the compressor" claim may come back. The robot voice is the fourteenth, so the count may not go
# back to thirteen either.
gone_re 'twelve kinds' "the guide counts the effect kinds short again"
gone_re 'thirteen kinds' "the guide counts the effect kinds short again"
gone 'Only the **compressor** reads a key' "the guide says only the compressor reads a key"
# Page 34 is the robot voice: the fourteenth kind, insert-only with the vocoder's SOURCE/MOD face, fixed robot tuning and the
# step-by-step classic setup. Each must stay printed on that page.
for robot in '`ROBOT`' '`SOURCE`' '`MIX`' '`SHIFT`' '`MOD`' '`DEVICE`' '`SAMPLE`' '`SELF`' '`ON`' \
             'dry spoken phrase' 'hold a chord' '16 log-spaced bands' 'img/robot-face.png' \
             'no `SEND`/`INSERT` toggle' '`TRK1` or `TRK2`' 'send return' 'fourteenth kind' \
             'no second page' 'a **bypass**' \
             'already in the vocoder sample store is reused in place'; do
  grep -qF -- "$robot" src/34-the-robot-voice.md || { echo "page 34 lost the robot fact: $robot"; exit 1; }
done
# Page 35 is the RE-PLAYER: the eighth kind, its single monophonic sample and the sample card's states, the three new
# controls (`START` in seconds, `REPITCH`, `RESTART`) and the whole-file import. Each must stay printed on that page.
for replayer in '`RE-PLAYER`' 'eighth kind of device' 'one monophonic voice over one long sample' '`RE-PLAYER n`' \
                '`NO SAMPLE`' '`MISSING`' '`REPITCH` defaults on' 'C3 (MIDI 48) plays the sample at its native speed' \
                'every key plays the sample at its native speed' '`RESTART` defaults on' 'keeps its read position' \
                'a release tail does not count' '`START` is in seconds' 'no loop' 'whole file' \
                'no ten-second cut on this path' 'no 21.8-second refusal' '`<data>/sounds/<name>.wav`' \
                'the original file is not needed after the import' '`NOTE LEN`' 'continuation marker' \
                'suppresses its own next start' 'starts on every bar' 'img/re-player-face.png'; do
  grep -qF -- "$replayer" src/35-the-re-player.md || { echo "page 35 lost the RE-PLAYER fact: $replayer"; exit 1; }
done
# The long roll notes changed every roll face's playback and editor: the NOTE LEN field, the continuation marker and the
# held-note self-suppression rule are facts the whole book must keep saying, and the old bar-clipped length claims are gone.
for long_note in '`NOTE LEN`' 'continuation marker' 'suppresses its own next start' 'starts on every bar' \
                 'a release tail after the gate has closed does not suppress' \
                 'The same rule runs on every roll face' 'that is not a note length in cells' \
                 'whole file' 'no ten-second cut on this path'; do
  grep -qF -- "$long_note" "$flat" || { echo "the guide never says: $long_note"; exit 1; }
done
gone 'the bar'"'"'s end is the longest' "the guide says every roll note ends at the bar"
gone 'clipped to the cells left from its start column' "the guide clips a roll note's length at its start column"
gone 'a note lasts the cells left in the bar' "the guide clips every roll note to its bar"
# Page 22's drum note table is the General MIDI percussion map (`Drum::midi_note()` in acid-core's `drums.rs`), in grid
# order; every voice and its number must stay printed, so a rewrite cannot quietly drop a row.
for row in '`KICK` 36' '`SNR` 38' '`RIM` 37' '`CLAP` 39' \
           '`CHH` 42' '`OHH` 46' '`LOT` 45' '`MID` 47' \
           '`HTOM` 50' '`CRS` 49' '`RDE` 51' '`CWB` 56' \
           '`LCO` 63' '`HCO` 62' '`CLV` 75' '`SHK` 82'; do
  grep -qF -- "$row" src/22-the-drum-machine.md || { echo "page 22 lost a drum note-table row: $row"; exit 1; }
done
# Phase 46's two locks: the strip and mixer icon keys, what each pins, how `LEARN` teaches them and that they are live
# state. Phase 50 turned both locks into chains clicked with the same normal/Shift rule as mute and solo, so the old
# single-target and move-the-lock wording may not return and the chain sentences are pinned instead. Positive pins read
# the flattened book so a wrapped sentence still counts; the old pages said a focused target always follows the selected
# strip and listed the strip and mixer controls without the locks, and those may not return.
for lock in 'KEY LOCK' 'AUTO LOCK' \
            'the keyboard lock, whose tip reads `KEY LOCK`' \
            'not saved with the session or a rack file' \
            'every note from an open MIDI port and from the computer keyboard' \
            '`FOCUSED` mappings follow the chain, explicit and rack targets do not' \
            'overrides both `NOTE FOCUS` and each locked device'"'"'s `PORTS`' \
            'the computer keyboard only auditions on every locked pitched device' \
            'Each is a chain of devices, clicked with the same rule as `S`' \
            'a `Shift`-click adds it to the chain, or removes only that device when it is already in it' \
            'Membership follows the device number rather than its slot' \
            'removing one device drops it from both chains and leaves the rest' \
            'on every device in the `AUTO LOCK` chain when one is set' \
            'No shipped template maps either lock' \
            'not saved with the song or a rack file'; do
  grep -qF -- "$lock" "$flat" || { echo "the guide never says: $lock"; exit 1; }
done
gone 'Only one device can hold each lock at a time' "the guide says only one device can hold each lock"
gone 'moves the lock there' "the guide moves a lock between devices"
gone 'click the lit key to clear' "the guide clears a lock by clicking its lit key only"
gone 'moves the computer keyboard'"'"'s target there' "the guide moves the computer keyboard to one locked device"
gone 'the computer keyboard only auditions on the locked device' "the guide auditions the computer keyboard on one locked device"
gone 'the locked device is not the one you are editing' "the guide makes the locked device the only one the keyboard reaches"
gone 'removing the device they name' "the guide clears a lock by removing one device alone"
gone 'the device a lock names' "the guide gives a lock one named device"
gone 'device named by the `AUTO LOCK`' "the guide gives the automation lock one device"
gone 'to the locked device while explicit' "the guide points the automation lock at one device"
gone 'A `KEY LOCK` on a device overrides' "the guide pins the keyboard lock to one device"
gone 'a focused target follows the selected strip while an explicit' "the guide says a focused target always follows the selected strip"
gone 'fader, `PAN`, the four sends, `PRE`/`POST`, `SOLO` and `MUTE`' "the guide lists strip controls without the two locks"
gone 'Every mixer strip control, including `SOLO`, and every effect band control' "the guide lists mixer strip controls without the two locks"
gone 'Mixer holds faders, pan, sends, pre/post, mute, solo, master and effects' "the guide omits the lock targets from the mapping browser section"
# Phase 50's editor-normalise round: imports are raw, each instrument store has one folder per instrument, and the
# normalise action lives as explicit in-place `NORM STD` / `NORM MAX` keys in the sampler edit card and the RE-PLAYER
# sample card, never in the sample browser. Positive pins read the book page by page where the exact wording matters and
# the flattened book otherwise; the gone guards keep the retired browser-key, import-normalise and flat-store sentences
# out.
for page in src/26-the-sampler.md src/27-the-poly-sampler.md src/35-the-re-player.md src/20-reference.md; do
  grep -qF 'NORM STD' "$page" || { echo "$page lost the NORM STD key"; exit 1; }
  grep -qF 'NORM MAX' "$page" || { echo "$page lost the NORM MAX key"; exit 1; }
done
for fact in \
  'no normalise key on any door' 'imports raw' 'identical audio' \
  'in place' 'no copy' 'peak-normalises the kept ten-second slice to' \
  'lifts a quiet body to an RMS of `0.25` under that ceiling' \
  'already-loud' 'patches/<KIND>/<PATCH>/' '<data>/sounds/<name>/<name>.wav' \
  'reopens the sample card' 'reopens this card' 'migrates into'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide never says: $fact"; exit 1; }
done
# Page 26: the sampler's own raw import, dedupe and edit-card opening and normalise wording.
for fact in 'import is raw' \
            'A file already in that patch'"'"'s folder is reused by its own name' \
            'identical audio already in that same folder is reused' \
            '`NEW PATCH FROM A SAMPLE` lands beside as `NAME (2)`' \
            'edit card opens on the new patch' \
            '**in place**' 'rewritten atomically, with no copy and no rename' \
            'peak-normalises the kept ten-second slice to' \
            'lifts a quiet body to an RMS of `0.25` under that ceiling'; do
  grep -qF -- "$fact" src/26-the-sampler.md || { echo "page 26 lost: $fact"; exit 1; }
done
# Page 27: the PolySampler shares the browser, edit card and keys, and says so itself.
for fact in 'no normalise key on any door' \
            '`NEW PATCH FROM A SAMPLE` imports raw and opens the new patch'"'"'s edit card' \
            'returns to the edit card' \
            'A file already in that patch'"'"'s folder is reused by its own name' \
            'identical audio already in that same folder is reused rather than copied beside' \
            '`NEW PATCH FROM A SAMPLE` lands beside as `NAME (2)`' \
            "keys rewrite the selected zone's stored WAV **in place**, with no copy or rename" \
            'peak-normalises the kept ten-second slice to `0.89`' \
            'lifts a quiet body to an RMS of `0.25` under that ceiling'; do
  grep -qF -- "$fact" src/27-the-poly-sampler.md || { echo "page 27 lost: $fact"; exit 1; }
done
# Page 35: the RE-PLAYER's own folder path, raw dedupe, legacy migration, re-opening and in-place normalise.
for fact in 'imports the selected file raw (no gain applied) and reopens this card' \
            '<data>/sounds/<name>/<name>.wav' \
            'an identical re-import reuses the same name and folder, never a `-2`' \
            '`<data>/sounds/<name>.wav` migrates into `<name>/<name>.wav` by rename' \
            'browser has no normalise key on any door' \
            'rewrite the stored `<name>/<name>.wav` **in place**' \
            '`STD` peak-normalises the whole file to `0.89`' \
            'lifts a quiet body to an RMS of `0.25` under that ceiling'; do
  grep -qF -- "$fact" src/35-the-re-player.md || { echo "page 35 lost: $fact"; exit 1; }
done
# Page 20: the reference book says no door has a normalise key, lists the two folders and both cards' keys.
for fact in 'No door shows a normalise key' \
            'browser only imports the selected file raw' \
            'A file already in a patch'"'"'s folder is reused by its own name' \
            'identical audio already in that folder is reused rather than copied beside' \
            'reuses the same sound name and folder in place' \
            '`NEW PATCH FROM A SAMPLE` lands beside as `NAME (2)`' \
            '`patches/<KIND>/<PATCH>/`' '<data>/sounds/<name>/<name>.wav' \
            'the vocoder'"'"'s sample store, flat' \
            'opens the new patch'"'"'s edit card after the import' \
            '`LOAD` reopens the sample card'; do
  grep -qF -- "$fact" src/20-reference.md || { echo "page 20 lost: $fact"; exit 1; }
done
# Page 2: the install overview names the folders, the flat vocoder store and the two editor cards' keys.
for fact in '`patches/` — two device-kind folders, `patches/SAMPLER/` and `patches/POLYSAMPLER/`' \
            '`sounds/` — one folder per RE-PLAYER sample' \
            '`vocoder/` — the vocoder'"'"'s sample store, flat' \
            'The sample browser has no normalise key on any door'; do
  grep -qF -- "$fact" src/02-install.md || { echo "page 2 lost: $fact"; exit 1; }
done
# Phase 52: custom sampler patches live under their device kind's folder (`SAMPLER` or `POLYSAMPLER`), a patch made by
# the other kind is copied into the using kind's folder, and old flat folders migrate into both. Positive pins read the
# flattened book; the gone guards keep the retired flat layout out.
for fact in 'patches/SAMPLER/<PATCH>/' 'patches/POLYSAMPLER/<PATCH>/' \
            'copies it into this kind'"'"'s folder' \
            'The patch card lists the custom patch names from both kind folders' \
            'migrated into both kind folders'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide never says: $fact"; exit 1; }
done
gone 'patches/<PATCH>/' "the guide still gives the flat patch path"
gone '`patches/` — one folder per' "the guide still describes one flat patches folder"
gone 'NORM: STD' "the guide names the retired browser normalise caption"
gone 'NORM: MAX' "the guide names the retired browser normalise caption"
gone 'resets to `STD` every time the browser opens' "the guide resets a browser normalise choice"
gone 'normalised at import' "the guide normalises an import"
gone 'normalised and stored' "the guide normalises on the RE-PLAYER import path"
gone 'the footer also carries the **normalise key**' "the guide puts the normalise key back in the browser footer"
gone 'the vocoder door shows no normalise key' "the guide contrasts a vocoder door with browser normalise keys"
gone 'never shows a normalise key' "the guide contrasts the vocoder door with browser normalise keys"
gone "browser's normalise key sits beside \`LOAD\`" "the guide puts the normalise key back in the RE-PLAYER browser"
gone 'peak-normalised to 0.89' "the guide says an import is only peak-normalised to 0.89"
gone 'peak-normalised to `0.89`' "the guide says an import is only peak-normalised to 0.89"
# Phase 47: eight devices in a two-row strip of four slots, the compact eight-channel console, and the drum face with no
# caption. Positive pins read the flattened book so a wrapped sentence still counts; the gone guards keep the retired
# four-device, four-wide-mixer and drum-caption claims out.
for fact in 'One window can hold **eight machines**' 'two rows of four' 'EMPTY SLOT' \
            'Ctrl+1..8' 'Eight machines is the limit' \
            'Eight devices saved are eight devices after a restart' \
            'nine columns of 100 design px' '322 design px tall' 'two rows of two' \
            'four design px above the bottom action row' '156 design px' '62 px shared row' \
            '`DEVICE 1..8`' 'still cover the first four devices' \
            '`Kit: <name>`' '`Kit: 808`' 'no caption above its dials' 'The face prints no kit name'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide never says: $fact"; exit 1; }
done
gone 'One window can hold **four machines**' "the guide caps the rack at four machines"
gone 'One window can hold **four** of those machines' "the guide holds four machines on the first page"
gone 'Four machines in one window' "the guide counts four machines in the window"
gone 'At four devices' "the guide greys the picker at four devices"
gone 'Four machines is the limit' "the guide removes the limit at four machines"
gone 'Four devices saved are four devices' "the guide saves four devices"
gone 'keeps four machines on one clock' "the guide clocks four machines"
gone 'feed four devices' "the guide feeds four devices from one port"
gone 'What the rack gives you is four' "the guide gives the rack four voices"
gone_re 'Ctrl\+1[^A-Za-z0-9]{0,8}Ctrl\+4' "the guide stops the keyboard device shortcuts at Ctrl+4"
gone 'strips four wide' "the guide lays the console out four wide"
gone '406 pixels' "the guide gives the console the old 406 px"
gone '234 design px tall' "the guide gives the mixer strip its retired 234 px height"
gone '314 design px tall' "the guide gives the mixer strip its retired 314 px height"
gone 'eight design px above the bottom action row' "the guide puts the console back eight design px above the action row"
gone 'eight pixels apart' "the guide puts the mixer gaps back at eight pixels"
gone 'The 356 pixels' "the guide gives the console the retired 356 px span"
gone 'KIT 808' "the guide prints the retired drum kit caption"
gone 'in dim silk at the right-hand end' "the guide puts the kit caption back over the drum dials"
gone 'KIT Init` on the face' "the guide puts Init back on the drum face"
gone 'name is printed above the dials' "the guide prints the voice name above the drum dials"
gone 'one cell per device' "the guide describes the retired one-row strip"
# Phase 49: mute and solo are chains of devices on the strip, mixer and card, and the single-solo claims are gone. The
# solo and lock chain rule (normal click isolates / Shift-click adds-or-clears) is pinned on every page that offers the
# control; MIDI presses are normal clicks because MIDI has no Shift modifier. Phase 65 inverted mute's rule: a normal
# click toggles only that device and a Shift-click isolates it, so the mute pins carry that wording and the retired
# mute-isolates / Shift-adds-to-the-mute-chain sentences are gone.
for chain in 'Mute is a chain' 'Solo is a chain too' 'both are chains' \
             'a normal click on `M` toggles only that device'"'"'s mute' \
             'A `Shift`-click on `M` isolates that device' \
             'a normal click on `S` isolates that device' 'a `Shift`-click adds a device to the solo chain' \
             'A normal click on `SOLO` isolates that strip' 'a `Shift`-click adds a strip to the solo chain' \
             'a normal click on `MUTE` toggles only that strip'"'"'s mute' \
             'a `Shift`-click isolates it, muting that strip and unmuting every other muted strip' \
             'The card has no mute key: mute is the strip cell'"'"'s `M` and the mixer strip'"'"'s `MUTE`' \
             'a normal click isolates that device (or clears it when it is the only one soloed)' \
             'a normal click isolates that strip (or clears it when it is the only one soloed)' \
             'a normal click on the strip'"'"'s solo chain isolates that strip, while a normal click on its mute chain toggles only that strip, since MIDI has no Shift' \
             'without changing any other muted device' \
             'removes only that device when it is already in it' \
             'removes only that strip when it is already in it' \
             'every manual mute returns exactly as it was'; do
  grep -qF -- "$chain" "$flat" || { echo "the guide never says: $chain"; exit 1; }
done
gone 'Only one device can be soloed at a time' "the guide says only one device can be soloed"
gone 'Only one strip can be soloed' "the guide says only one strip can be soloed"
gone 'clears the chain when the device is already in it' "the guide clears a whole chain on a Shift-click"
gone 'A normal click on `M` isolates that device' "the guide says a normal mute click isolates the device"
gone 'A `Shift`-click adds the device to the mute chain' "the guide says Shift adds a device to the mute chain"
gone 'A normal click on `MUTE` isolates that strip' "the guide says a normal mute click isolates the strip"
gone 'a `Shift`-click adds a strip to the mute chain' "the guide says Shift adds a strip to the mute chain"
gone 'a `Shift`-click adds it to the mute chain' "the guide says Shift adds to the mute chain"
gone 'a normal click isolates that device (or unmutes it when it is the only muted one)' "the guide says a normal mute click isolates the device"
gone 'a normal click isolates that strip (or unmutes it when it is the only muted one)' "the guide says a normal mute click isolates the strip"
gone 'the same mute as the cell'"'"'s `M`, said in full: a normal click isolates that device' "the card describes the retired mute click"
gone 'the same mute as the cell'"'"'s `M`, said in full' "the card describes the retired mute key"
gone 'and the same one the device card shows' "the guide says the device card shows the mute"
gone 'a normal click on the strip'"'"'s solo or mute chain, since MIDI has no Shift' "the guide says MIDI mute is a normal-chain click"
gone 'clicked with the same rule as `M`' "the guide says the locks share mute's click rule"
gone 'same click rule as `S` and `M`' "the guide says the locks share mute's inverted click rule"
# Phase 54: REPEAT RANDOM on every non-drum face, BARS 1..16, chopper AMOUNT in the SCALE cell with RESET in the upper
# row, the shared right cluster aligned under the upper-row cluster, and Shift+N toggling REPEAT RANDOM. The gone guards
# keep the retired empty upper row, per-bar drift and AMOUNT-in-the-upper-row claims out.
for fact in 'whole number from `1` to `16`' '`Shift+N`' 'every machine including `DRUMS`'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide never says: $fact"; exit 1; }
done
gone 'upper row is empty on every face' "the guide leaves the performance band's upper row empty"
gone 'space kept for a later round' "the guide defers the upper row to a later round"
gone 'upper row holds the `REPEAT RANDOM` key and the `AMOUNT` dial' "the guide keeps AMOUNT in the upper row"
gone 'At each bar wrap' "the guide rolls REPEAT RANDOM every bar"
gone 'every bar; a low amount walks the pattern' "the guide drifts the chopper every bar"
gone 'clears the chain when the strip is already in it' "the guide clears a whole chain on a Shift-click"
gone 'clears the chain when it is already in it' "the guide clears a whole chain on a Shift-click"
# Phase 53: the CHOPPER is the ninth device kind — one break sliced one section per grid step, slice i at MIDI 36 + i, a
# SPEED (HALF/NORM/DOUBLE) that repitches like tape or, with STRETCH lit, changes duration at the same pitch, a live
# REPEAT RANDOM with AMOUNT, the bar-marker break card and the break-bank picker. Page 36 pins the facts; the gone guards
# keep the retired eight-kind picker, roll-face lists and tape-only SPEED claims out.
for chopper in '`CHOPPER`' 'ninth kind of device' '`CHOPPER n`' '`NO BREAK`' '`MISSING`' \
               'The seventh is the **`SPEED`** selector' '`HALF`' '`NORM`' '`DOUBLE`' \
               'MIDI note 36 + i' 'slice 0 is C2 (MIDI 36)' 'one section per grid step' \
               '`REPEAT RANDOM`' '`AMOUNT`' '`BARS`' 'Every `BARS`-th bar wrap' 'the stored bank pattern' \
               '`START`' '`END`' '`BREAK`' '`BANKS`' '`LOAD`' '`BREAK BANKS`' \
               '`Funk`' '`Hip-Hop`' '`Jungle/DnB`' '`Breakbeat`' '`House`' '`Techno`' '`Dub`' '`IDM`' '`Rock`' \
               '`YOUR BREAKS`' 'eight breaks each' 'seventy-two in all' 'CC0 1.0' \
               '`that is not a time in seconds`' "the CHOPPER's roll offers only its slice notes" \
               '`STRETCH`, `SPEED`, `REPEAT RANDOM` and `AMOUNT` are learnable' \
               'the whole break in order' 'labelled with their slice number' 'one-cell slice notes' '`RESET`' \
               '<data>/breaks/<name>.wav' 'img/chopper-face.png'; do
  grep -qF -- "$chopper" src/36-the-chopper.md || { echo "page 36 lost the CHOPPER fact: $chopper"; exit 1; }
done
for chopper_book in '`36-the-chopper`' '`breaks/<name>.wav`' 'ninth kind' 'a ninth' \
                    'nine bundled genre banks' '`CHOPPER`'; do
  grep -qF -- "$chopper_book" "$flat" || { echo "the guide never says: $chopper_book"; exit 1; }
done
for chopper_page in src/18-a-rack-of-devices.md src/05-the-three-cards.md src/20-reference.md src/02-install.md; do
  grep -qF '`CHOPPER`' "$chopper_page" || { echo "$chopper_page omits the CHOPPER"; exit 1; }
done
grep -qF '`CHOPPER`, `CEAZY` and `CORGY` — and a click puts the new machine' src/18-a-rack-of-devices.md || {
  echo "page 18 picker list omits CHOPPER/CEAZY/CORGY"; exit 1;
}
grep -qF '[`36-the-chopper`](36-the-chopper.md) the ninth' src/18-a-rack-of-devices.md || {
  echo "page 18 does not link the ninth kind"; exit 1;
}
gone '`TEXZY` and `RE-PLAYER` — and a click' "the guide lists the picker without CHOPPER"
gone '`35-the-re-player` the eighth; they all share' "the rack page drops the ninth kind"
gone '`RE-PLAYER`. At eight devices' "the guide lists the picker without CHOPPER"
gone '`TEXZY`, `RE-PLAYER`), and `CLOSE`' "the reference picker list omits CHOPPER"
gone '`TEXZY` and `RE-PLAYER` —' "the roll face list omits CHOPPER"
gone '`TEXZY`, `RE-PLAYER`, `CHOPPER`), and `CLOSE`' "the reference picker list omits CEAZY"
gone '`TEXZY` and `RE-PLAYER` faces, which share the roll' "the roll page omits CEAZY"
gone '`TEXZY` or `RE-PLAYER`)**' "the reference roll heading omits CHOPPER"
gone '`TEXZY` and `RE-PLAYER` faces, which share the roll' "the roll page omits CHOPPER"
gone_re 'eight kinds' "the guide counts the device kinds short again"
# Phase 55: the CHOPPER's STRETCH key switches SPEED's HALF/NORM/DOUBLE detents between tape repitch and
# pitch-preserving duration change, with the session tempo extra relative to the default 130 BPM. Page 36 pins the key,
# the mode caption, the tempo baseline, the pitch-preserved HALF/DOUBLE wording and the learnable target; page 20 pins
# the gesture row and the learnable list; the gone guards keep the retired tape-only claims out.
for stretch in '`SPEED`/`STRETCH` mode key at the far left' 'The session tempo is extra' \
               '`SPEED` selector plays the break at one of three absolute rates' \
               'plays a slice over twice the time at the same pitch' \
               'plays it over half the time at the same pitch' \
               '`STRETCH`, `SPEED`, `REPEAT RANDOM` and `AMOUNT` are learnable' \
               'reads `SPEED` when it is off' \
               'default `130` BPM' \
               'automating `TUNING` falls back to tape speed' \
               'its `STRETCH` key'; do
  grep -qF -- "$stretch" src/36-the-chopper.md || { echo "page 36 lost the STRETCH fact: $stretch"; exit 1; }
done
grep -qF 'click the mode key (`SPEED` / `STRETCH`)' src/20-reference.md || { echo "page 20 lost the STRETCH gesture row"; exit 1; }
grep -qF "the CHOPPER's \`STRETCH\`, \`SPEED\`, \`REPEAT RANDOM\` and \`AMOUNT\`" "$flat" || {
  echo "the guide never lists STRETCH among the learnable CHOPPER controls"; exit 1;
}
gone 'tape-style repitch and never a pitch-preserving time-stretch' "the guide says SPEED is only tape-style repitch"
gone 'Time-stretching is not in this machine yet' "the guide says the CHOPPER cannot time-stretch"
# Phase 56: the pitched sample players (`SAMPLER`, `POLYSAMPLER`, `RE-PLAYER`) gained a `STRETCH` key that decouples
# pitch from duration. With it on, the keyboard/TUNING/TRANS/glide/LFO set pitch while the session tempo sets duration
# relative to the default 130 BPM (a 1/16th stays a 1/16th), sampled at note-on; with it off playback stays tape-style.
# On the RE-PLAYER `REPITCH` and `STRETCH` are separate switches. The key is learnable as one shared device-scoped
# `STRETCH MODE` target. The gone guards keep the retired "pitched sample players cannot time-stretch / pitch and speed
# are always coupled" claims out.
for fact in '`STRETCH` key sits at the left' \
            'duration follows the session tempo relative to the default `130` BPM' \
            'a 1/16th sample at `130` BPM stays a 1/16th' \
            '`STRETCH` is sampled at note-on' \
            'the keyboard sets pitch' \
            'playback speed move together' \
            '`REPITCH` off + `STRETCH` on' \
            '`STRETCH MODE`'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide never says: $fact"; exit 1; }
done
# Each of the six pages that describe the pitched sample players' upper row or faces must carry the key, and the
# pages that also mention the CHOPPER's STRETCH key pin their own sampler wording so a rewrite cannot drop it behind
# the CHOPPER's.
for page in src/26-the-sampler.md src/27-the-poly-sampler.md src/35-the-re-player.md src/20-reference.md src/04-the-face.md src/10-performance-row.md; do
  grep -qF 'STRETCH' "$page" || { echo "$page omits the pitched sample-player STRETCH key"; exit 1; }
done
for fact in 'its patch select in the top row of the `DEVICE` box' \
            '`STRETCH` key in that box'"'"'s bottom row (off at launch)' \
            '`REPITCH`, `RESTART`, `STRETCH` and `QUALITY` on `RE-PLAYER`'; do
  grep -qF -- "$fact" "$flat" || { echo "page 04 lost the sample-player STRETCH wording: $fact"; exit 1; }
done
for fact in 'bottom row carries the face'"'"'s own keys in equal cells' \
            'starts dark with tape-style playback; lit, the keyboard sets pitch while'; do
  grep -qF -- "$fact" "$flat" || { echo "page 10 lost the sample-player STRETCH wording: $fact"; exit 1; }
done
for fact in 'on, the keyboard sets pitch while the session tempo sets duration relative to the default `130` BPM, so a 1/16th sample stays a 1/16th at every tempo, sampled at note-on' \
            '`REPITCH` off keeps every key at the sample'"'"'s native pitch (only `TUNING`/`TRANS` move it), and duration follows tempo in either state; sampled at note-on' \
            'and the keyboard sets pitch only: `REPITCH` on changes pitch with duration still following tempo, while'; do
  grep -qF -- "$fact" "$flat" || { echo "page 20 lost the sample-player STRETCH wording: $fact"; exit 1; }
done
for fact in '`STRETCH` key sits at the left of the `DEVICE` box'"'"'s bottom row' 'duration follows the session tempo relative to the default `130` BPM' 'a 1/16th sample at `130` BPM stays a 1/16th'; do
  grep -qF -- "$fact" src/26-the-sampler.md || { echo "page 26 lost the STRETCH rule: $fact"; exit 1; }
done
for fact in '`REPITCH` off + `STRETCH` on' '`STRETCH MODE`' 'a session written before the key existed opens with `STRETCH` off'; do
  grep -qF -- "$fact" src/35-the-re-player.md || { echo "page 35 lost the STRETCH interplay: $fact"; exit 1; }
done
grep -qF 'It is saved with the device' src/26-the-sampler.md || { echo "page 26 lost the STRETCH save note"; exit 1; }
gone 'no time-stretch on the pitched sample players' "the guide says the pitched sample players cannot time-stretch"
gone 'pitched sample players cannot time-stretch' "the guide says a pitched sample player cannot time-stretch"
gone 'pitch and speed always move together' "the guide says pitch and speed are always coupled"
# Phase 57: a successful session save sweeps the vocoder sample store of canonical `<name>.wav` files that no slot in the
# committed session names; named files are kept, non-store files are left alone, and the sweep reads only the session being
# saved. Pages 33 and 34 state the behaviour and its live-session limit; page 20's `vocoder/` row does too.
for sweep in 'files in `vocoder/` that no slot in the session names are removed' \
             'named files are kept and non-store files are left alone' \
             'The sweep reads only the session being saved'; do
  for page in src/33-the-vocoder.md src/34-the-robot-voice.md; do
    grep -qF -- "$sweep" "$page" || { echo "$page lost the Phase 57 sweep fact: $sweep"; exit 1; }
  done
done
for sweep in 'files in `vocoder/` that no slot in the session names are removed' \
             'named files are kept and non-store files are left alone' \
             'the sweep reads only the session being saved'; do
  grep -qF -- "$sweep" src/20-reference.md || { echo "page 20 lost the Phase 57 sweep fact: $sweep"; exit 1; }
done
# Phase 58: the CHOPPER's STRETCH quality key chooses HI-Q (the default, Signalsmith Stretch prepared on the UI thread
# with tape-speed fallback until ready, note-on tempo/SPEED and live TUNING/TRANS repitch) or LIVE (per-voice WSOLA in
# the audio callback, no pre-render or extra copy, live tempo/SPEED/TUNING/TRANS/pitch LFO on a sounding slice). STRETCH
# and QUALITY are sampled at note-on; the key is face-only and not learnable, and a session saved before it existed
# opens on HI-Q. Page 36 pins the facts, the reference/face/performance pages pin the key, and
# the gone guards keep the retired universal note-on snapshot and "STRETCH always pre-renders" claims out.
for quality in '`QUALITY` key immediately to its right' '`HI-Q` dark at launch' \
               'With `STRETCH` off, both `QUALITY` settings play the same tape-style `SPEED` path' \
               '**`HI-Q`** (the launch default)' 'Signalsmith Stretch, spectral, prepared offline' \
               'WSOLA granular, per voice in the audio callback' 'a whole-break render on the UI thread' \
               'may fall back to tape speed until the rendering is prepared' \
               'immediate: no pre-render and no fallback' \
               'live tempo, `SPEED`, `TUNING`, `TRANS` and pitch-LFO changes move the slice already sounding' \
               'an extra stretched copy of the break (up to twice the break at `HALF`)' \
               'a tiny preallocated per-voice workspace' \
               '`STRETCH` and the `QUALITY` key are sampled at note-on' \
               'In `LIVE`, each struck voice runs the WSOLA stretch engine in the audio callback' \
               'switching back to `HI-Q` re-renders on' \
               'A session saved before the `QUALITY` key existed opens on `HI-Q`.' \
               'the face-only `QUALITY` key'; do
  grep -qF -- "$quality" src/36-the-chopper.md || { echo "page 36 lost the CHOPPER quality fact: $quality"; exit 1; }
done
for quality_page in 'click `QUALITY`' 'its `QUALITY` key is face-only and not learnable'; do
  grep -qF -- "$quality_page" src/20-reference.md || { echo "page 20 lost the CHOPPER quality fact: $quality_page"; exit 1; }
done
for quality_page in 'its `QUALITY` key (`HI-Q` dark at' 'the CHOPPER also puts its `QUALITY` key immediately right of that mode key'; do
  grep -qF -- "$quality_page" "$flat" || { echo "the guide never says: $quality_page"; exit 1; }
done
grep -qF '`QUALITY` key' src/04-the-face.md || { echo "page 04 omits the CHOPPER QUALITY key"; exit 1; }
grep -qF '`QUALITY` key' src/10-performance-row.md || { echo "page 10 omits the CHOPPER QUALITY key"; exit 1; }
gone 'changing any of them affects the next note' "the guide gives the CHOPPER one note-on snapshot in both qualities"
gone '`SPEED`, the mode key and the tempo are sampled at note-on' "the guide samples CHOPPER SPEED and tempo at note-on in both qualities"
gone 'With `STRETCH` on, the app prepares a pitch-preserving rendering' "the guide says STRETCH always pre-renders on the UI thread"
# Phase 59: the three pitched sample players (`SAMPLER`, `POLYSAMPLER`, `RE-PLAYER`) gained a `QUALITY` key beside
# `STRETCH` choosing LIVE (the launch default and lighter engine in use, WSOLA per sounding voice in the audio callback)
# or HI-Q (a spectral engine per sounding voice, whose main benefit is strings and pads and which can have a performance
# hit of CPU and ~0.6 MB of reserved spectral workspace per voice even while LIVE plays, so LIVE does not save memory;
# short percussive one-shots may not benefit). QUALITY is sampled at note-on, saved, face-only and not MIDI-learnable;
# old sessions open LIVE; CHOPPER and DRUMS are unaffected. Page 26 pins every fact; pages 27 and 35 pin the key and
# wording too; the reference/face/performance pages pin the presence and the non-learnability; the gone guards keep the
# retired "the sample players have no quality key / run only WSOLA" claims out.
for quality in '`QUALITY` sits immediately right of `STRETCH`' \
               'launches on **`LIVE`** (lit)' 'toggles to **`HI-Q`** (dark)' \
               'It is saved with the device' \
               'a session written before the key existed opens on `LIVE`' \
               'With `STRETCH` off, both settings play the same tape path' \
               'sounds essentially the same in either' \
               '**`LIVE`** (the launch default, lit) is the lighter engine in use' \
               '**`HI-Q`** (dark) runs a spectral stretch engine' \
               'the main benefit is for strings and pads' 'held notes and loops' \
               'about 8–11 dB lower sideband energy than `LIVE`' \
               'Short percussive one-shots may not benefit' \
               "the spectral engine's 120 ms" \
               '**The performance hit.** `HI-Q` can cost more CPU than `LIVE`' \
               'especially with many voices or chords' \
               'reserved per sample-player voice for the life of the voice' \
               'about 0.6 MB per voice, roughly 6 MB for a ten-voice sampler' \
               'whether `LIVE` or `HI-Q` is selected' 'so `LIVE` does not save memory' \
               'it is only the lighter choice in use' \
               'Use `LIVE` when light or dense live playing matters' \
               '`QUALITY` is sampled at note-on like `STRETCH`' \
               'It is face-only and not MIDI-learnable' \
               'Only `SAMPLER`, `POLYSAMPLER` and `RE-PLAYER` have this `QUALITY` key' \
               '`DRUMS` is unaffected'; do
  grep -qF -- "$quality" <(tr '\n' ' ' < src/26-the-sampler.md | tr -s ' ') || { echo "page 26 lost the sample-player quality fact: $quality"; exit 1; }
done
for quality in 'launching on `LIVE` (lit)' 'toggling to `HI-Q` (dark)' \
               'the default and lighter engine in use' \
               'main benefit is for strings and pads' 'performance hit' \
               'more CPU per sounding voice' 'about 0.6 MB of spectral' \
               'even while `LIVE` plays' '`LIVE` does not save memory' \
               'Short percussive one-shots may not benefit' \
               'with `STRETCH` off both play tape' 'at identity' \
               'sampled at note-on' 'not MIDI-learnable' 'saved with the session' \
               'session written before the key existed opens on `LIVE`' \
               '`DRUMS` is unaffected'; do
  grep -qF -- "$quality" <(tr '\n' ' ' < src/27-the-poly-sampler.md | tr -s ' ') || { echo "page 27 lost the sample-player quality fact: $quality"; exit 1; }
done
for quality in '**`QUALITY`** is the fourth key' 'launches on **`LIVE`** (lit)' \
               'toggles to **`HI-Q`** (dark)' \
               'the main benefit is for strings and pads' 'held notes and loops' \
               'about 8–11 dB lower sideband energy than `LIVE`' \
               'Short percussive one-shots may not benefit' \
               '**The performance hit.** `HI-Q` can cost more CPU than `LIVE`' \
               'about 0.6 MB per voice' 'so `LIVE` does not save memory' \
               'Use `LIVE` when light live playing matters' \
               '`QUALITY` is sampled at note-on like `STRETCH`' \
               'It is face-only and not MIDI-learnable' 'saved with the session' \
               'session written before the key existed opens on `LIVE`' \
               '`DRUMS` is unaffected'; do
  grep -qF -- "$quality" <(tr '\n' ' ' < src/35-the-re-player.md | tr -s ' ') || { echo "page 35 lost the sample-player quality fact: $quality"; exit 1; }
done
for quality_page in 'with its `QUALITY` key (`LIVE` lit at launch) immediately right of it' \
                    '`REPITCH`, `RESTART`, `STRETCH` and `QUALITY` toggle keys' \
                    'while the face-only `QUALITY` key is not' \
                    'The sample players have their own face-only `QUALITY` key' \
                    'the `QUALITY` keys beside it on those faces are face-only and not learnable'; do
  grep -qF -- "$quality_page" <(tr '\n' ' ' < src/20-reference.md | tr -s ' ') || { echo "page 20 lost the sample-player quality fact: $quality_page"; exit 1; }
done
grep -qF 'face-only and not learnable, separate from the sample players' <(tr '\n' ' ' < src/20-reference.md | tr -s ' ') || {
  echo "page 20 still says the CHOPPER quality is not on the sample players"; exit 1;
}
for quality_face in 'with its `QUALITY` key (`LIVE` lit at launch) immediately right of it' \
                    '`REPITCH`, `RESTART`, `STRETCH` and `QUALITY` on `RE-PLAYER`' \
                    'The `QUALITY` key is face-only and not learnable'; do
  grep -qF -- "$quality_face" <(tr '\n' ' ' < src/04-the-face.md | tr -s ' ') || { echo "page 04 lost the sample-player quality fact: $quality_face"; exit 1; }
done
for quality_perf in 'its `QUALITY` key fourth' \
                    'The CHOPPER'"'"'s mode key reads `SPEED` while off (the launch state) and `STRETCH` while lit' \
                    'these `QUALITY` keys are face-only and not learnable, and `DRUMS` has none' \
                    'The `QUALITY` key beside it starts on `LIVE` (lit), the lighter default engine in use'; do
  grep -qF -- "$quality_perf" <(tr '\n' ' ' < src/10-performance-row.md | tr -s ' ') || { echo "page 10 lost the sample-player quality fact: $quality_perf"; exit 1; }
done
gone 'The sample players have no quality key' "the guide says the sample players have no QUALITY key"
gone 'runs only the live WSOLA engine' "the guide says the sample players' STRETCH runs only WSOLA"
gone 'is not on the sample players' "the guide says the sample players have no quality choice"
gone 'not on the sample players' "the guide says the sample players have no quality choice"
gone 'the sample players'"'"' face-only, not learnable `QUALITY` keys' "the reference lists the sample players' QUALITY keys inside the learnable sentence"
# Phase 60: the shared LFO boxes became effect-style rows with an `ON`/`OFF` switch on the right and shape/destination keys
# on the left, and the random controls moved into a bordered two-LFO-high `RANDOM` box with the old `RANDOM` button renamed
# `NOW`. The `ON`/`OFF` switch is learnable as a toggle appended after `RETRIG` at saved-target index 5, with shipped
# templates unchanged; JUNIOR's own LFO box and the DRUMS face are exceptions. The gone guards keep the old placement out.
for box in 'the bordered `RANDOM` box' 'one LFO box wide' 'two LFO boxes high' \
           '`REPEAT RANDOM` and `BARS`' '`NOW`, `DENSITY` and `SCALE`' \
           '`NOW`, `DENSITY` and `AMOUNT` in its bottom row' \
           'old `RANDOM` button with a new caption' '`Shift+R`' \
           'shape and destination keys on the left under the heading' \
           '`ON`/`OFF` switch on the right' '`ON` lit at launch' \
           'zero modulation while the phase keeps running' 'old sessions opening it `ON`' \
           'saved-target index 5' 'no shipped template mapping it' \
           'the shared effect-style `LFO1`/`LFO2` boxes and their `ON`/`OFF` switch are not on this face'; do
  grep -qF -- "$box" "$flat" || { echo "the guide never says: $box"; exit 1; }
done
gone '`RANDOM` sits directly below `REPEAT RANDOM`' "the guide puts RANDOM back under REPEAT RANDOM in the old right cluster"
gone 'aligned under the upper row' "the guide aligns a shared right cluster under the upper row again"
gone '`RESET` key at the left of `REPEAT RANDOM`' "the guide puts RESET at the left of REPEAT RANDOM again"
gone 'stacked at the right end' "the guide stacks the LFO shape and destination keys at the right again"
gone 'the LFO boxes with their stacked shape and destination keys' "the guide stacks the LFO keys at the right again"
gone '98 px band' "the guide gives the performance band its old 98 px height"
gone 'is 30, with the 6 px gap' "the guide gives the performance band its old 30 px upper row"
gone_re 'LFO boxes?.{0,24}five controls|both LFOs.{0,24}five controls' "the guide counts five LFO controls instead of six"

# Phase 60 plan 02: the non-drum performance band became three matching 312 x 112 bordered boxes — DEVICE under ADSR,
# PATTERN under LFO1 and RANDOM under LFO2. PATTERN holds CLEAR (and the CHOPPER's RESET) in the spare-key slots, the
# BARS-style GRID and OCT selectors in its top row, and SHUFFLE and REVERSE in its bottom row. DEVICE holds the
# patch/sample/break heading and the BARS-style TR selector in its top row and the face keys in its bottom row. The
# transport row and DRUMS are unchanged for now (temporary duplication of REVERSE/transpose/grid and no boxes on DRUMS).
# The top band moved down clear of the corner screws and dropped its top/bottom rules; the tempo nudge keys are arrow
# keys. The gone guards keep the old left-cluster/open-middle/upper-row placement and the stale captions out.
for fact in 'three bordered sections' '`DEVICE` on the left' '`PATTERN` in the middle' '`RANDOM` on the right' \
            '`DEVICE` under `ADSR`' '`PATTERN` under `LFO1`' '`RANDOM` under `LFO2`' \
            'one LFO box wide' 'two LFO boxes high' '312 × 112 design px' \
            'a BARS-style' 'transpose selector' 'signed semitone count' '`TR` selector' \
            'two BARS-style selectors' '`GRID` selector' '`OCT` selector' '`GRID`' '`OCT`' \
            'on the left, whose arrows step the pattern through `1/16`, `1/32` and `1/8T`' 'on the right, whose arrows move the whole line an octave down or up' \
            'signed median octave' '`SHUFFLE`' '`REVERSE`' \
            '`CLEAR` key' 'two clicks, `Shift+C`' '`RESET` in the third spare' \
            '`TAPE` while off and `STRETCH` while lit' '`TAPE` while dark and `STRETCH` while lit' \
            '`STRETCH` key sits at the left of the `DEVICE` box' \
            '`REPITCH` off + `STRETCH` on' '`REPITCH` | `STRETCH`' 'Chromatic tape' 'Fixed tape' \
            'two stacked arrow keys' 'no plate border around the stepper' \
            'clear of the corner' 'no rule above or below it'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide never says: $fact"; exit 1; }
done
for fact in '`REPITCH` | `STRETCH` | What you hear' 'off + `STRETCH` on is the combination that holds the sample at its native pitch' \
            'every key plays the recording at its native pitch and speed' 'Keys change pitch only'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide never says: $fact"; exit 1; }
done
gone 'open middle of the shared performance row' "the guide puts the patch select back in the open middle"
gone 'the band'"'"'s upper row carries the `STRETCH` key' "the guide puts the STRETCH key back in a band upper row"
gone 'the band'"'"'s upper row (off at launch)' "the guide puts the STRETCH key back in a band upper row"
gone 'keeps its `REPITCH`, `RESTART` and' "the guide puts the RE-PLAYER keys back at the left of an upper row"
gone 'at the far left of the performance band'"'"'s upper row' "the guide puts STRETCH back at the far left of the band"
gone 'immediately left of the `RANDOM` box' "the guide puts RESET left of the RANDOM box again"
gone '`DRUMS` has no `RANDOM` box' "the guide leaves DRUMS out of the three-box statement"
gone '`OCT -`' "the guide names a retired OCT key"
gone '`OCT +`' "the guide names a retired OCT key"
gone 'the band'"'"'s bottom row holds' "the guide describes the old shared bottom row again"
gone 'the band'"'"'s top row holds' "the guide describes the old upper row again"
gone 'Every non-drum face has the box' "the guide says every non-drum face has only the RANDOM box"
gone 'a 44 px upper row' "the guide gives the band the old 44 px upper row"
gone 'a small `-` and `+` stacked' "the guide gives the tempo its old minus and plus keys"
gone 'small, stacked `-` and `+`' "the guide gives the tempo its old minus and plus keys"
gone 'upper row' "the guide describes the old performance-band upper row"
gone 'open middle' "the guide puts a control back in the open middle"
# Phase 65 plan 04: the pattern and tempo readouts carry dim captions inside their wells — `PTN` beside the pattern id and
# `BPM` beside the tempo number, value left and caption right — at the larger well legend size.
for fact in 'dim `PTN` caption' 'dim `BPM` caption' 'the value at the left' 'its caption at the right'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide never says: $fact"; exit 1; }
done
# Phase 65 plan 04 Task 2: the picker value ink scheme — accent values, neutral values dimmed, dim captions.
for fact in 'The value is in the accent ink' 'the caption is the dim silk' \
            'In every recessed value well the value is printed in the accent ink and its caption in the dim silk' \
            'A control at its neutral setting dims its value to the dim silk instead' \
            '`+0` on `TR` or `OCT`' '`1/16` on `GRID`' 'wears the accent ink' \
            'the value is in the dim silk at `+0` or on silence and in the accent ink once the pattern is moved' \
            '`1/16` is in the dim silk and `1/32`/`1/8T` are in the accent ink'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide never says: $fact"; exit 1; }
done
gone 'dim at `1/16` and lit' "the guide gives GRID the old dim/lit ink instead of the accent ink"
# Phase 65 plan 06: the mixer strip's lock row uses the boxed effects boxes' 4 px bottom inset, and the four send cells
# grew to 39 design px tall two-row cells while the strip grew to 322 design px.
for mixer in '39 design px tall' \
             'the two lock keys, which sit the same four design px above the strip bottom border as the spare keys of an effects box'; do
  grep -qF -- "$mixer" "$flat" || { echo "the guide never says: $mixer"; exit 1; }
done
gone '28 px row' "the guide gives the mixer send cells their retired 28 px height"
# Phase 65: the old switches and transport rows became one 32 px bottom action row of seven keys on every face, COPY and
# PASTE moved into the PATTERN box's heading spares, SHUFFLE/CLEAR/REVERSE into its bottom row, the scale dial became a
# sixteen-scale arrow picker, and the drum machine gained the three performance boxes, the kit picker, the filter picker,
# mapped-voice SWAP mode and STEP entry from GM drum notes. The gone guards keep the retired rows, six-scale dial, drum
# filter key, empty-drum-face and STEP-writes-nothing claims out.
for fact in '`BANKS`, `SAVE`, `MIX`, `ROLL`, `STEP`, `LEARN`, `TIMELINE`' \
            '`ROLL` is greyed out and inert on `ACID`, `SAMPLER` and `DRUMS`' \
            '`COPY` and `PASTE` in its heading spares' \
            '`SHUFFLE`, `CLEAR` and `REVERSE` in its bottom row' \
            '`SCALE` picker a two-arrow selector wrapping sixteen scales' \
            '`CHROM`, `MAJOR`, `MINOR`, `DORIAN`, `MIN PEN`, `MAJ PEN`, `PHRYG`, `LYDIAN`, `MIXO`, `LOCRIAN`, `HARMIN`, `MELMIN`, `PHR DOM`, `BLUES`, `WHOLE` and `DIMIN`' \
            '112 design px band above the bottom action row' \
            'ten design px above' \
            'kit picker showing the current kit name' \
            'dim caption `FLT`' \
            'two-arrow selector wrapping `LP`, `BP` and `HP`' \
            '`DENSITY` is dimmed and face-inert while `SWAP` is lit' \
            '`STEP` works on the drums through MIDI' \
            'runtime state, not saved, and a song or device load resets it' \
            '`SWAP` and `SWAP RESET`'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide never says: $fact"; exit 1; }
done
gone_re 'switch(es)? row|switch-row|transport row' "the guide describes a retired bottom row"
gone 'scale dial' "the guide calls the scale an arrow picker a dial"
gone 'six scales' "the guide counts the scales short again"
gone 'six faces' "the guide counts the scales short again"
gone 'six-note scale' "the guide counts the scales short again"
gone '`LP | BP | HP`' "the guide puts the drum filter back on the retired three-way key"
gone '`STEP` lights and writes nothing' "the guide says STEP writes nothing on the drums"
gone 'there is no `RANDOM` box on this face' "the guide leaves the drum machine out of the three-box row"
gone 'temporarily show `REVERSE` twice' "the guide says the moved controls appear twice"
gone 'the transport row is unchanged for now' "the guide keeps the old transport row"
gone 'its face is unchanged for now' "the guide leaves the drum face unchanged"
gone 'technical debt' "the guide leaves the drum face as technical debt"
gone '`RESET` beside it in the second spare slot' "the guide puts the CHOPPER RESET back in the second spare"
gone 'no longer prints the kit' "the guide says the kit name left the face"
gone 'the letter that presses a control is underlined on it, so the face says its own keys' "the guide says the drum filter's l/b/p letters are underlined on the face"
# Phase 61: DENSITY, SCALE and the MONO/POLY mode are per device; the heading column's bottom-left spare is now the
# `KEY` toggle (phase 75) with the MONO/POLY mode key immediately right of it on the seven chord faces;
# tooltips follow device and mode; the sampler's REPEAT RANDOM rolls steps like NOW; old songs open every device on the
# defaults with no migration. Positive pins read the flattened book; gone guards keep the retired session-wide,
# chord-only, face-only and unlearnable wording out.
for fact in \
  'Each device keeps its own `RANDOM` settings' \
  'a new device starts on `50%`, `CHROM`, `POLY` and `KEY` off' \
  'every device opens on those defaults (`50%`, `CHROM`, `POLY`) with `KEY` off' \
  'old session-wide values are not migrated' \
  'per-device `RANDOM` settings default to `50%`, `CHROM`, `POLY` and `KEY` off' \
  'sits at the bottom-left of the heading column under the `RANDOM` title' \
  'reading `POLY` (unlit, the default) or `MONO` (lit)' \
  'On the seven chord-generating faces (`POLYSAMPLER`, `FM`, `JUNIOR`, `TEXZY`, `RE-PLAYER`, `CEAZY` and `CORGY`)' \
  'There is no mode key on `ACID`, `SAMPLER`, `DRUMS` or `CHOPPER`' \
  'toggles the mode and marks the session unsaved' \
  '2 chords below 1/3, 4 below 2/3, then 8 up to the grid size at 100%' \
  'one chord per cell' \
  'single-note lead line' \
  'one-cell notes at most one per cell' \
  'pitched from the scale in **C2–B3 (MIDI 36–59)**' \
  'At zero density one note is still guaranteed on the first' \
  'notes held past a narrower bar' \
  'written for the device and the mode' \
  "the mode key's tip names the current mode and what a click switches to" \
  'step line on the 303 and sampler, slice pattern on the CHOPPER' \
  'on the sampler `REPEAT RANDOM` rolls the step line, matching `NOW`'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide never says: $fact"; exit 1; }
done
gone 'two, four or eight' "the guide gives chord density the old two/four/eight stop"
gone 'a chord progression on the roll faces' "the guide calls every roll face a chord progression"
gone 'one step in two by default' "the guide gives every density dial the old step-face default"
gone 'chord progression on a PolySampler' "the guide says a chord progression without the MONO/POLY choice"
gone_re 'session-wide (density|scale|RANDOM)' "the guide calls DENSITY, SCALE or mode session-wide"
gone 'old session-wide values are migrated' "the guide migrates old session-wide RANDOM values"
gone 'The mode key is **face-only**' "the guide calls the mode key face-only again"
gone 'The mode key is face-only' "the guide calls the mode key face-only again"
gone 'mode key is face-only and not MIDI-learnable' "the guide calls the mode key unlearnable"
gone 'mode key is face-only with no learn target' "the guide calls the mode key face-only and unlearnable"
gone 'mode key has no `LEARN` target' "the guide gives the mode key no learn target"
gone_re 'mode key (is|remains) (face-only|not (MIDI-)?learnable)' "the guide calls the mode key unlearnable"
gone 'clicks during a learn session change nothing' "the guide says learn clicks on the RANDOM box do nothing"
gone '`DENSITY`, `SCALE`, `NOW` and `MONO`/`POLY`' "the guide lists the RANDOM box as unlearnable"
gone '`DENSITY`, `SCALE`, `NOW`, the `MONO`/`POLY` mode key' "the guide lists the RANDOM box as unlearnable"
gone '`DENSITY`, `SCALE`, `NOW` and `REPEAT RANDOM`' "the guide lists the RANDOM box as unlearnable"
gone 'The `DENSITY` dial, `BARS` picker and `RESET` are not learnable' "the guide says the CHOPPER RANDOM box cannot be taught"
# Phase 61 plan 03: every control in the RANDOM box is MIDI-learnable as a device-scoped PATTERN MAPPINGS target —
# REPEAT RANDOM, BARS, NOW, DENSITY, SCALE and the POLY/MONO mode key (ROLL MODE) — with the CHOPPER's AMOUNT already
# its own target, its REPEAT RANDOM face teaching the shared target, and an older saved chopper repeat binding still
# applying as CHOPPER REPEAT. Shipped templates are unchanged; a learn click picks instead of acting. Positive pins read
# the flattened book, and the gone guards above keep the retired face-only and unlearnable claims out.
for fact in \
  'Every control in the `RANDOM` box is learnable' \
  'Every control in the `RANDOM` box is a device-scoped target' \
  'The mode key is MIDI-learnable as the device-scoped `ROLL MODE` toggle' \
  'labelled `ROLL MODE` in the mapping browser' \
  '`NOW` is a trigger' \
  "rolls the bound device's pattern at once" \
  '`CHOPPER REPEAT`' \
  'No shipped template maps any `RANDOM` box control' \
  'a click in a learn session picks the target instead of changing the control'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide never says: $fact"; exit 1; }
done

# Phase 63: the CEAZY is the tenth device kind — a phase-distortion poly inspired by the Casio CZ-101/CZ-1000, with two
# lines, eight waveforms, a curated face, a self-authored TakkaCeazy starter bank including RAVE ORGAN, ten bundled
# SynthLib banks under a documented exception (not CC0 and not a Casio factory bank) and CZ SysEx import. The chord-face
# count moved from five to six, MIDI learn for the Ceazy-specific controls is deferred, and the gone guards keep the
# retired five-face, factory/CC0 and learnable claims out.
for ceazy in '`CEAZY`' 'tenth kind of device' '`CEAZY INIT`' '`CEAZY PATCH`' '`TakkaCeazy`' '`RAVE ORGAN`' \
              'CZ-101 factory' '`ELEC. ORGAN`' '32-voice starter bank' \
              '`LINE`' '`VIB RATE`' '`VIB DEPTH`' '`VIB DELAY`' '`VIB WAVE`' '`DCA KEY`' '`DCW KEY`' \
              'first three cells of the tone row' 'next four cells are pickers' \
              '`DCA KEY` and `DCW KEY`' 'line 2 when `LINE` is `2`' \
              'heard when `VIB DEPTH` is above zero' \
              '`ATTACK`' '`DECAY`' '`SUSTAIN`' '`RELEASE`' '`WAVE 1`' '`WAVE 2`' '`OCTAVE`' '`RING`' '`NOISE`' \
              '`DETUNE`' '`OCT`' '`NOTE`' '`FINE`' '`DOWN`' '`UP`' \
              'holds three arrow pickers' '`FINE` is the only dial' 'nine pickers' \
              '`SAW`' '`SQUARE`' '`PULSE`' '`DOUBLE SINE`' '`SAW PULSE`' '`RESONANCE 1`' '`RESONANCE 2`' '`RESONANCE 3`' \
              'eight voices' 'four voices' 'paired modes' 'patch-only' 'no filter' 'no chorus' 'no key split' \
              '`Bass`' '`Lead`' '`Organ`' '`Keys & Pluck`' '`Bells & Mallets`' '`Pads & Strings`' '`Brass & Horns`' \
              '`Drums & Percussion`' '`Sound FX`' '`User & Misc`' '232 voices' 'SynthLib' 'contributor' \
              'documented exception' 'not CC0' 'not a Casio factory bank' 'CREDITS.md' '`.names`' \
              '`IMPORT SYSEX`' '264-byte dump-to-CZ' '263-byte dump-from-CZ' '256 nibble bytes' 'low nibble first then high' \
              'no checksum' 'concatenated' '`VOICE 01`' '<data>/ceazy/<name>.json' '`MY LEAD 2`' \
              'not learnable' 'deferred and not yet offered' 'no shipped controller template maps them' \
              '`AMP ATTACK`'; do
  grep -qF -- "$ceazy" <(tr '\n' ' ' < src/37-the-ceazy.md) || { echo "page 37 lost the CEAZY fact: $ceazy"; exit 1; }
done
for ceazy_book in '`37-the-ceazy`' '`ceazy/<name>.json`' 'tenth kind' 'a tenth' \
                   'seven chord-generating' 'offered on the seven chord-generating faces' '`CEAZY`'; do
  grep -qF -- "$ceazy_book" "$flat" || { echo "the guide never says: $ceazy_book"; exit 1; }
done
for ceazy_page in src/18-a-rack-of-devices.md src/05-the-three-cards.md src/20-reference.md src/02-install.md; do
  grep -qF '`CEAZY`' "$ceazy_page" || { echo "$ceazy_page omits the CEAZY"; exit 1; }
done
grep -qF '`CHOPPER`, `CEAZY` and `CORGY` — and a click puts the new machine' src/18-a-rack-of-devices.md || {
  echo "page 18 picker list omits CEAZY"; exit 1;
}
grep -qF '[`37-the-ceazy`](37-the-ceazy.md) the tenth' src/18-a-rack-of-devices.md || {
  echo "page 18 does not link the tenth kind"; exit 1;
}
grep -qF '**The CEAZY'"'"'s face.**' src/20-reference.md || { echo "page 20 lost the CEAZY face"; exit 1; }
grep -qF '`CEAZY` is the tenth kind' src/20-reference.md || { echo "page 20 does not call CEAZY the tenth kind"; exit 1; }
grep -qF '`ceazy/<name>.json`' src/20-reference.md || { echo "page 20 files table omits ceazy banks"; exit 1; }
grep -qF '`ceazy/`' src/02-install.md || { echo "page 2 omits the ceazy bank folder"; exit 1; }
gone_re 'ten kinds' "the guide counts the device kinds short again"
gone_re 'nine kinds' "the guide counts the device kinds short again"
gone_re 'six chord' "the guide counts the chord-generating faces short again"
gone_re 'five chord' "the guide counts the chord-generating faces short again"
gone 'a CC0 CZ bank exists' "the guide claims a CC0 CZ bank exists"
gone 'bundles a community CZ bank' "the guide says a community CZ bank ships"
gone 'bundles a Casio factory bank' "the guide says a Casio factory bank ships"
gone 'the SynthLib banks are CC0' "the guide labels the SynthLib banks CC0"
gone 'CEAZY dials are learnable' "the guide claims CEAZY dials are learnable"
gone 'CEAZY keys are learnable' "the guide claims CEAZY keys are learnable"
gone 'CEAZY controls are learnable' "the guide claims CEAZY controls are learnable"
gone 'CEAZY-specific controls are learnable' "the guide claims CEAZY-specific controls are learnable"

# Phase 64: the CORGY is the eleventh device kind — an M1-inspired PCM workstation voice with two oscillators,
# single 16 / double 8 voices, a non-resonant VDF, 6-stage EGs, pitch/VDF MGs, a self-authored TakkaCorgy 41-program
# bank and a hybrid self-authored + CC0 sample bank (CREDITS, no Korg ROM/factory data), and M1 program SysEx import
# (0x40/0x4C/0x50, 7-in-8 packing, unique fallback names). The chord-face count moved from six to seven, MIDI learn
# for the Corgy-specific controls is deferred, save version 58 carries its bank and voice, and the gone guards keep
# the retired six-face, ten-kind, learnable and Korg-factory claims out.
for corgy in '`CORGY`' 'eleventh kind of device' '`CORGY INIT`' '`CORGY PATCH`' '`TakkaCorgy`' \
             '`HOUSE ORG`' '`PIANO STAB`' '`STARFIELD`' '`SITAR`' '`TABLA BAY`' '`TABLA DAY`' '`TANPURA`' \
             '`RAVE PIANO`' '`SOLO PIANO`' '`TRIP KEYS`' '`SOUL KEYS`' '`MOTOWN`' '41-program starter bank' \
             '`CUTOFF`' '`VDF EG`' '`KEY TRACK`' '`VEL SENS`' '`P MG INT`' '`V MG INT`' '`MODE`' \
             '`SINGLE`' '`DOUBLE`' 'sixteen voices' 'eight voices' \
             '`ADSR`' '`ATTACK`' '`DECAY`' '`SUSTAIN`' '`RELEASE`' \
             '`OSC`' '`MOD`' '`OSC 1`' '`OSC 2`' '`INTERVAL`' '`MONO`' '`HOLD`' \
             '`OCT 1`' '`OCT 2`' '`DETUNE`' '`P SYNC`' '`V SYNC`' \
             'live VDA macro' 'OSC 1 VDA envelope seeds the box' '6-stage VDA' 'non-resonant' 'two-pole low-pass VDF' \
             '6-stage EG' 'pitch EG' 'pitch/VDF modulation' 'no `RESONANCE`' \
             'patch-only' 'raw drums-mode' 'last-note priority' \
             'self-authored procedural PCM' 'CC0 recordings' '`kits/samples`' '`808` kit' \
             'corgy_banks/CREDITS.md' 'not affiliated with, endorsed by' 'No Korg ROM samples' \
             '`IMPORT SYSEX`' '`0x40` program dump' '`0x4C` all-program dump' '`0x50` all-data dump' \
             '7-in-8' 'Korg' '`0x42`' '`0x19`' 'concatenated' 'upper-cased and sanitised' '`MY LEAD 2`' \
             'M1 - Factory Preload Data' 'M1_Preload.zip' 'Loading Korg' \
             'https://www.korg.com/us/support/download/software/1/139/3374/' \
             'Software Licensing Agreement' 'original purchaser' 'single computer' 'one person at a time' \
             'derivative works based on the data file' \
             '`VOICE nn`' '<data>/corgy/<name>.json' 'imported N CORGY voices from <bank>' \
             'not learnable' 'deferred and not yet offered' 'no shipped controller template maps them' \
             'Save version' '58' '`AMP ATTACK`'; do
  grep -qF -- "$corgy" <(tr '\n' ' ' < src/38-the-corgy.md) || { echo "page 38 lost the CORGY fact: $corgy"; exit 1; }
done
for corgy_book in '`38-the-corgy`' '`corgy/<name>.json`' 'eleventh kind' 'seven chord-generating' \
                   'eleven machine kinds' '`CORGY`'; do
  grep -qF -- "$corgy_book" "$flat" || { echo "the guide never says: $corgy_book"; exit 1; }
done
for corgy_page in src/18-a-rack-of-devices.md src/05-the-three-cards.md src/20-reference.md src/02-install.md; do
  grep -qF '`CORGY`' "$corgy_page" || { echo "$corgy_page omits the CORGY"; exit 1; }
done
grep -qF '`CHOPPER`, `CEAZY` and `CORGY` — and a click puts the new machine' src/18-a-rack-of-devices.md || {
  echo "page 18 picker list omits CORGY"; exit 1;
}
grep -qF '[`38-the-corgy`](38-the-corgy.md) the eleventh' src/18-a-rack-of-devices.md || {
  echo "page 18 does not link the eleventh kind"; exit 1;
}
grep -qF "**The CORGY's face.**" src/20-reference.md || { echo "page 20 lost the CORGY face"; exit 1; }
grep -qF '`CORGY` is the eleventh kind' src/20-reference.md || { echo "page 20 does not call CORGY the eleventh kind"; exit 1; }
grep -qF -- '`SITAR`, `TABLA BAY`, `TABLA DAY` and `TANPURA`' <(tr '\n' ' ' < src/20-reference.md) || { echo "page 20 does not list the four Indian CORGY voices"; exit 1; }
grep -qF -- '`RAVE PIANO`, `SOLO PIANO`, `TRIP KEYS`, `SOUL KEYS` and `MOTOWN`' <(tr '\n' ' ' < src/20-reference.md) || { echo "page 20 does not list the five new CORGY voices"; exit 1; }
grep -qF '`corgy/<name>.json`' src/20-reference.md || { echo "page 20 files table omits corgy banks"; exit 1; }
grep -qF '`corgy/`' src/02-install.md || { echo "page 2 omits the corgy bank folder"; exit 1; }
gone_re 'ten kinds' "the guide counts the device kinds short again"
gone_re 'six chord' "the guide counts the chord-generating faces short again"
gone 'bundles Korg factory programs' "the guide says Korg factory programs are bundled"
gone 'ships Korg factory programs' "the guide says Korg factory programs are shipped"
gone 'includes Korg factory programs' "the guide says Korg factory programs are included"
gone 'bundles Korg ROM samples' "the guide says Korg ROM samples are bundled"
gone 'ships Korg ROM samples' "the guide says Korg ROM samples are shipped"
gone 'includes Korg ROM samples' "the guide says Korg ROM samples are included"
gone 'a Korg factory bank ships' "the guide says a Korg factory bank ships"
gone '32-program starter bank' "the guide still calls the CORGY a 32-program starter bank"
gone 'self-authored 32 programs' "page 20 still counts 32 CORGY programs"
gone '36-program starter bank' "the guide still calls the CORGY a 36-program starter bank"
gone 'self-authored 36 programs' "page 20 still counts 36 CORGY programs"
gone 'CORGY dials are learnable' "the guide claims CORGY dials are learnable"
gone 'CORGY keys are learnable' "the guide claims CORGY keys are learnable"
gone 'CORGY controls are learnable' "the guide claims CORGY controls are learnable"
gone 'CORGY-specific controls are learnable' "the guide claims CORGY-specific controls are learnable"
# Phase 65 plan 08: the three performance boxes sit in the same 112 design px band above the bottom action row on
# every face; the step row / mini piano roll moved up to end ten design px above them; the expanded roll keeps the
# three boxes visible and interactive; and the large boxes' heading spares bottom-align with the bottom-row large keys.
# Positive pins read the flattened book, and the gone guards keep the retired band order, "band of its own", "shorter
# band" and "takes the knob, performance and step bands" claims out.
for fact in \
  'the strip, the top strip, the knob row, the step row, the performance row and the bottom action row' \
  'The step row sits in the band above the three performance boxes and ends ten design px above them' \
  'leaves the three performance boxes visible and interactive below it' \
  'sit on the same bottom line as the bottom-row large keys' \
  'The row between the step keys and the bottom action row' \
  'On every face the three boxes sit in a 112 design px band above the bottom action row' \
  'the keyboard and mini piano roll end ten design px above it' \
  'so their bottom borders align' \
  'spare keys keep their own four design px inset' \
  'the step row and mini roll ending ten design px above it' \
  'The performance band below the step row is the shared three-box one' \
  'swaps the knob and step bands for the roll' \
  'the whole of the step band' \
  'The grid ends ten design px above the three boxes' \
  'in the band above the bottom action row that every face shares' \
  'Below the step row are the **same three bordered sections the 303 has**' \
  'switches the knob and step bands to the full roll, leaving the three performance boxes visible below it' \
  'The roll takes the knob and step bands' \
  'stops ten design px above the three performance boxes' \
  'the boxes stay visible and interactive while the roll is open' \
  'Below the mini preview is the shared three-box performance row' \
  'Below the mini preview is the shared performance row' \
  'The heading spares of the large `DEVICE`, `PATTERN` and `RANDOM` boxes sit on the bottom-row key line instead' \
  'the gaps above and below it are equal' \
  'the monophonic step keyboard keeps its shorter band' \
  'filling that space there belongs to the next phase' \
  'filling that space on those faces belongs to the next phase' \
  'the monophonic step row keeps its shorter band' \
  'That mini preview is the taller band: it starts ten design px below the knob band' \
  'The mini preview fills the taller band from ten design px below the knob band' \
  'On a roll face the mini preview is taller, starting ten design px below the knob band'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide never says: $fact"; exit 1; }
done
gone 'shorter band of their own' "the guide puts the boxes in a shorter band of their own"
gone 'band of its own' "the guide puts the boxes in a band of their own"
gone 'short band' "the guide calls the shared boxes band a short band"
gone 'runs down through the performance and step bands' "the guide runs a grid through the retired performance band"
gone 'the whole of the performance and step bands' "the guide gives the grid the retired performance band"
gone 'between the knobs and the step keys' "the guide puts the performance row back between the knobs and the step keys"
gone 'a drum machine draws the same three in a 112' "the guide gives only drums the 112 band"
gone 'swaps the knob, performance and step bands' "the guide says the roll swaps the performance band away"
gone 'switches the knob, performance and step bands' "the guide says ROLL switches the performance band away"
gone 'takes the knob, performance and step bands' "the guide says the roll takes the performance band"
gone 'performance band above the step row' "the guide puts the performance row above the step row"
gone 'Under the LFOs are the same three bordered sections' "the guide puts the boxes directly under the LFOs"
gone 'Below those is the shared' "the guide puts the boxes directly under the LFO boxes"
gone 'hides the three boxes' "the guide says the expanded roll hides the three boxes"
gone 'hides the boxes' "the guide says the expanded roll hides the boxes"
gone 'the boxes disappear' "the guide says the boxes disappear with the roll open"
gone 'puts a mini preview of its notes in that same band' "the guide puts the roll preview in the shorter step band"
# Phase 68: the three view names, the TIMELINE/DEVICE view key, Shift+Q and the timeline Ctrl chords are pinned,
# and the guide cannot go back to calling the view the song timeline or the bottom key SONG.
for fact in \
  'The three views' \
  '**device view**' \
  '**mix view**' \
  '**timeline view**' \
  'reads `TIMELINE`' \
  'reads `DEVICE`' \
  '`Shift+Q`' \
  '`Ctrl+P`' \
  '`Ctrl+T`' \
  '`Ctrl+B`' \
  '# Glossary' \
  'its note-arm and automation-arm keys wear that device' \
  'while the timeline view is open that last key reads `DEVICE`'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide never says: $fact"; exit 1; }
done
gone 'song timeline' "the guide calls the timeline view the song timeline"
gone_re 'Song face|song face|song view|Song view' "the guide calls the timeline view the song face or song view"
# Phase 69: all sixteen demos are full-rack arranged songs — the seven original rows converted into arranged songs —
# and the BANKS card has a PREV/NEXT pager while the shared patch/break card carries a search filter. The guide must
# keep naming all sixteen and all nine newer arranged songs, describing each of the seven converted songs' tempo, bar
# count, key/chords, devices/presets/kits and structure as well as the newer nine's tempo/bar count/devices/duration,
# the whole-rack loads from every face, the simple single-303 first-run starter, and the browser controls; the gone
# guards keep the retired seven-, eight-, nine-, ten- and eleven-demo counts, sketch/drum-bank wording and old
# first-run-Slow-Acid and full-song-exception wording out.
for fact in \
  'seventeen demo songs to start from' \
  'all seventeen are full-rack arranged songs' \
  'A first run and `NEW` open a simple single-303 starter line named `New song`' \
  'a simple single-303 starter line' \
  'It is not a demo rack' \
  'The single-303 starter line' \
  'the one a first run opens on, named `New song`' \
  'The starter plays it at 130 BPM with no swing' \
  'then the seventeen demos' \
  'the seventeen that ship inside the app' \
  'Feeling Love' \
  'Stay' \
  'Bookem' \
  'Tabla Trance' \
  'Italo Rave' \
  'Canon in D' \
  'Bristol Rain' \
  'Velvet Soul' \
  'Made to Love' \
  'Xote da Lua' \
  'All seventeen are full-rack arranged songs' \
  'their original line and fill as their first 303' \
  'their original eight drum grooves as their Drums device' \
  'Slow Acid** is a five-device, 128-bar acid song at 118 BPM in A minor over `Am9 | Fmaj7 | Dm9 | Em7`' \
  'about four minutes twenty seconds' \
  'ACID ECHO' \
  'AMBIENT PAD' \
  'ROUND PAD' \
  'ELECTRIC KEYS' \
  'RHODES EP' \
  'SLOW DRUMS' \
  'Hard Techno Acid** is a six-device, 128-bar song at 142 BPM in E Phrygian over `Em7 | Fmaj7 | Cmaj7 | Dm9`' \
  'about three minutes thirty-six seconds' \
  'huge breakdown/build' \
  'massive drop return' \
  'ACID SCREAM' \
  'TECHNO DRUMS' \
  'DARK ORGAN' \
  'FULL ORGAN' \
  'DARK PAD' \
  'DARK CHOIR' \
  'SUB BASS' \
  'Blues** is a six-device, 96-bar song at 92 BPM with swing `0.35`' \
  'a 12-bar blues in A over `A7 | D9 | A7 | A7 | D9 | D9 | A7 | A7 | E7 | D9 | A7 | E7`' \
  'about four minutes ten seconds' \
  'harmonica solo' \
  'guitar solo' \
  'harp–guitar trade' \
  'HARMONICA' \
  'vrc2b' \
  'vrc1a2' \
  'Elec.Guit' \
  'UPRIGHT BASS' \
  'FRETLESS' \
  'BLUES DRUMS' \
  'Acoustic' \
  'BLUES ORGAN' \
  'SOFT ORGAN' \
  'Rock** is a six-device, 136-bar song at 126 BPM in E minor over verse `Em | G | C | D`' \
  'pre-chorus `Am | C | D | B7`' \
  'chorus `G | D | Em | C`' \
  'solo/bridge `Am | Em | C | D`' \
  'about four minutes nineteen seconds' \
  'guitar solo 16' \
  'bridge 8' \
  'RHYTHM GUITAR' \
  'LEAD GUITAR' \
  'Comp.Lead' \
  'ROCK DRUMS' \
  'ROCK ORGAN' \
  'WARM ORGAN' \
  'ROCK KEYS' \
  'SOLO PIANO' \
  'Funk** is a six-device, 112-bar song at 104 BPM with swing `0.12` in E Dorian over `Em9 | A13 | Dmaj9 | B7#9`' \
  'about four minutes eighteen seconds' \
  'clav/synth solo' \
  'FUNK BASS' \
  'SLAP BASS' \
  'FUNK DRUMS' \
  'CLAVINET' \
  'CLAV KEYS' \
  'RHODES' \
  'HORNS' \
  'BRASS STAB' \
  'Acid Jazz** is a six-device, 112-bar song at 140 BPM with every device and pattern on the `1/8T` triplet grid' \
  'the 8-bar jazz form `Am9 | D13 | Gmaj9 | Cmaj9 | Fmaj7 | Bm7b5 | E7b9 | Am9`' \
  'about three minutes twelve seconds' \
  'sax solo 16' \
  'piano solo 16' \
  'JAZZ ACID' \
  'JAZZ PIANO' \
  'TENOR SAX' \
  'JAZZ BASS' \
  'JAZZ DRUMS' \
  'VIBES' \
  'Fast Acid** is a six-device, 160-bar song at 152 BPM with every device and pattern on the `1/32` grid' \
  'about four minutes thirteen seconds' \
  '32-bar layered final drop' \
  'FAST COUNTER' \
  'TRANCE STABS' \
  'DIGI PLUCK' \
  'TRANCE PAD' \
  'PULSE PAD' \
  'TRANCE ORGAN' \
  'Every demo row loads its whole rack, effects, patterns, timeline, automation and clip envelopes as an unsaved' \
  'pick any of the seventeen on any face, including a drum machine and a `PolySampler`' \
  'Every demo row loads its whole rack and timeline as an unsaved `New song` from this face too' \
  'so every demo row loads its whole rack, effects, sixteen one-bar patterns per device' \
  'five devices' \
  'six devices' \
  'sixteen one-bar patterns' \
  '160-bar full-length timeline' \
  '128-bar full-length timeline' \
  '112-bar full-length timeline' \
  '96-bar full-length timeline' \
  '64-bar full-length timeline' \
  'about five minutes' \
  'Cm7-Fm7-Bb7-Eb progression' \
  'about three minutes forty-one seconds' \
  'about three minutes fifty-three seconds' \
  'about three minutes fifty-six seconds' \
  'about three minutes thirty-three seconds' \
  'about four minutes thirty-four seconds' \
  'about three minutes thirty-nine seconds' \
  'about three minutes thirty-seven seconds' \
  'a 174 BPM atmospheric drum and bass song with five devices — a CHOPPER on the factory `dnb-174` break' \
  'a 132 BPM Indian-fusion song with six devices — the CORGY `TABLA BAY`, `TABLA DAY`, `SITAR` and `TANPURA` presets, TEXZY sub bass and a CHOPPER on the factory `indian-slope` break' \
  'a 130 BPM early-90s Italo piano house song with six devices — a 909 drum kit, the CORGY `RAVE PIANO` voice, TEXZY `ITALO BASS` pick bass, JUNIOR `ITALO STRINGS` string pad, CEAZY `RAVE ORGAN` and CEAZY `ITALO LEAD`' \
  'a public-domain orchestration of Johann Pachelbel' \
  'at 72 BPM with five devices — CORGY `SOLO PIANO`, JUNIOR `VIOLINS`, CORGY `STRINGS`, TEXZY `HORNS` and SAMPLER `CELLO`' \
  'an 84 BPM trip-hop song in the spirit of Portishead and Massive Attack with five devices — a CHOPPER on the factory `boom-bap-86` break, TEXZY `DARK BASS`, CORGY `TRIP KEYS`, JUNIOR `DARK STRINGS` and CEAZY `EERIE LEAD`' \
  'a 105 BPM smooth soul song in the spirit of Marvin Gaye' \
  'with six devices — DRUMS `SOUL DRUMS` on the `Acoustic` kit, JUNIOR `SOUL BASS`, CORGY `SOUL KEYS`, JUNIOR `SOUL STRINGS`, CEAZY `CLAVINET` and TEXZY `HORNS`' \
  'a 124 BPM upbeat Motown song in the spirit of Stevie Wonder' \
  'with six devices — DRUMS `MOTOWN DRUMS` on the `Acoustic` kit, JUNIOR `MOTOWN BASS`, CORGY `MOTOWN`, CEAZY `MOTOWN CLAV`, TEXZY `MOTOWN HORNS` and JUNIOR `MOTOWN STRINGS`' \
  '`PUNCH BASS`' \
  'a tenth full-rack arranged song: an 80-bar original acoustic forró pé-de-serra song at 92 BPM' \
  'about three minutes twenty-nine seconds' \
  'a B minor half-time intro, a D major xote, an E major half-time bridge that lifts into baião, and a D major final xote resolving on D' \
  'seven devices are DRUMS `FORRO TRIO` on the new `Forro` kit' \
  'dry-tuned accordion `SANFONA` (`SANFONA`)' \
  'wordless choir `CORO` (`CORO`)' \
  'half-time feel written on the `1/16` grid with every strike and note on the even steps' \
  'the drums and bass enter at bar 8 for the swung xote' \
  'zabumba keeps the forró 1-2-3-pause groove' \
  'the bass carries the 3+3+2 baião syncopation' \
  '8-bar interlude and breque (bar 39 a two-beat stop)' \
  '8-bar half-time bridge in E major a tone up' \
  '24-bar baião on straight sixteenths' \
  '8-bar final swung xote returning to D' \
  'reverb and synced 1/8 delay sends and a warm EQ' \
  'one clip envelope per device' \
  'in A minor' \
  'in A major' \
  'in D minor' \
  'in Eb major' \
  'in D major' \
  '174 BPM atmospheric drum and bass song' \
  '132 BPM Indian-fusion song' \
  'dnb-174' \
  'indian-slope' \
  'boom-bap-86' \
  '909 drum kit' \
  'about three minutes forty-two seconds' \
  '104 BPM in B Dorian' \
  'funk bass, funky drums, clavinet, Rhodes and horn section' \
  'the same seventeen demo names' \
  'self-authored 41-program starter bank' \
  '`RAVE PIANO`' \
  '`SOLO PIANO`' \
  '`TRIP KEYS`' \
  '`SOUL KEYS`' \
  '`MOTOWN`' \
  '17 rows fit at the design size' \
  'A pager row under the band holds `PREV` and `NEXT` with a `PAGE n / m` readout' \
  'sixteen one-bar patterns per device in `A1` to `B8`' \
  'The seven original songs keep their original line and fill as `A1`–`A8` and add `B1`–`B8`' \
  'The pager row under the band holds `PREV` and `NEXT` with a `PAGE n / m` readout' \
  'dimmed and inert where there is no page in' \
  'the shared `search` filter row above the selected bank' \
  'The shared patch and break cards add a `search` filter row' \
  'the genre titles in the menu' \
  'the `SAMPLER` and `POLYSAMPLER` `PATCH` cards use the same card' \
  'a one-page list reads `PAGE 1 / 1` with both keys inert' \
  'A change of chip or search puts the list back on page 1' \
  'a pager row with `PREV`, `NEXT` and a `PAGE n / m` readout' \
  'a `search` filter field beneath the title' \
  'narrows the selected bank' \
  'bank-menu titles, case-insensitively' \
  'Paging counts the filtered rows' \
  '`NOTHING MATCHES` is drawn in the voice area and in the bank menu' \
  'CHOPPER' \
  'BREAK BANKS' \
  'carries a `search` filter field above its voice list and bank menu' \
  'filter field sits between the title row and the voice list' \
  'filtered rows' \
  '`NOTHING MATCHES` is drawn in the voice area or in the bank menu'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide never says: $fact"; exit 1; }
done
gone 'seven demo' "the guide still counts seven demos"
gone 'the seven that ship' "the guide still counts seven demos"
gone 'same seven rows' "the guide still counts seven demos"
gone 'sixteen-bar timeline' "the guide still calls Feeling Love a sixteen-bar song"
gone 'eight demo songs to start from' "the guide still counts eight demo songs"
gone 'then the eight demos' "the guide still counts eight demos"
gone 'the eight that ship' "the guide still counts eight demos"
gone 'same eight rows' "the guide still counts eight demo rows"
gone 'same eight demo names' "the guide still counts eight demo names"
gone 'nine demo' "the guide still counts nine demos"
gone 'then the nine demos' "the guide still counts nine demos"
gone 'the nine that ship' "the guide still counts nine demos"
gone 'same nine rows' "the guide still counts nine demo rows"
gone 'same nine demo names' "the guide still counts nine demo names"
gone 'one of the nine' "the guide still counts nine demos"
gone 'ten demo' "the guide still counts ten demos"
gone 'then the ten demos' "the guide still counts ten demos"
gone 'the ten that ship' "the guide still counts ten demos"
gone 'same ten rows' "the guide still counts ten demo rows"
gone 'same ten demo names' "the guide still counts ten demo names"
gone 'one of the ten' "the guide still counts ten demos"
gone 'eleven demo' "the guide still counts eleven demos"
gone 'then the eleven demos' "the guide still counts eleven demos"
gone 'the eleven that ship' "the guide still counts eleven demos"
gone 'same eleven rows' "the guide still counts eleven demo rows"
gone 'same eleven demo names' "the guide still counts eleven demo names"
gone 'one of the eleven' "the guide still counts eleven demos"
gone 'sixteen demo songs to start from' "the guide still counts sixteen demo songs"
gone 'all sixteen are full-rack arranged songs' "the guide still calls all sixteen demos full-rack arranged songs"
gone 'then the sixteen demos' "the guide still counts sixteen demos"
gone 'the sixteen that ship inside the app' "the guide still counts sixteen demos shipping"
gone 'All sixteen are full-rack arranged songs' "the guide still calls all sixteen demos full-rack arranged songs"
gone 'the same sixteen demo names' "the guide still counts sixteen demo names"
gone 'pick any of the sixteen on any face' "the guide still counts sixteen demos on any face"
gone 'the nine newer songs' "the guide still counts nine newer demo songs"
gone 'pick any of the four' "the guide counts only four full-rack songs"
gone 'on any face except a drum machine' "the guide says full-song demos cannot load on a drum machine"
gone 'the same sixteen rows' "the guide says all sixteen demo rows load as drum banks"
gone 'keeps its own layout and has no filter row' "the guide says the sampler card is still a separate layout"
gone 'keep their own layout without one' "the guide says the sampler card has no filter"
gone 'A factory patch has no pencil' "the guide says a factory patch has no pencil"
gone 'copying one remains later work' "the guide defers copying a factory patch"
gone 'the sixteen are code' "the guide says copying a factory patch is not possible"
gone 'Feeling Love, Stay, Bookem and Tabla Trance take the whole-rack path instead' "the guide lists only four full-rack songs"
gone 'a 112 BPM upbeat Motown song' "the guide still gives Made to Love its old tempo"
gone 'about three minutes twenty-six seconds' "the guide still gives Made to Love its old duration"
gone 'seventeen rows' "the guide counts a stale seventeen rows"
gone '`B1` onward are empty' "the guide says demo B slots are empty"
gone_re 'sketch' "the guide still describes demos as sketches"
gone 'drum bank' "the guide still describes a demo drum bank"
gone 'A full-song row is the exception on that face too' "the guide keeps the old full-song exception wording"
gone 'full-song demo row' "the guide keeps the old full-song demo row wording"
gone 'take the whole-rack path instead' "the guide calls out a whole-rack exception"
gone 'Slow Acid demo' "the guide still calls the first run the Slow Acid demo"
gone_re 'first run[^.]{0,80}Slow Acid|Slow Acid[^.]{0,80}first run' "the guide says first run opens the Slow Acid demo"
gone 'starts from the starter phrase' "the guide describes the retired starter phrase wording"
gone 'Nineteen rows fit' "the guide gives the old band row count"
# Phase 71: the sampler card is the shared bank card with seven factory banks and Your Patches, and the six new banks
# are CC0. Pin the bank titles and counts, the shared search filter, the multisample/split examples, the audition and
# pencil, and the factory-copy rename-before-SAVE behaviour; the gone guards above keep the retired own-layout claims out.
for fact in '128 patches across them' \
            '`TakkaSampler`' '`Acoustic`' '`Electronic`' '`Vocal`' '`Orchestral`' '`Percussion`' '`Crazy`' '`Forro`' \
            '`Your Patches`' 'the `BANK:` selector' '`search` filter field' \
            '140 recordings from seven CC0 collections' '150 recordings in all' \
            '10 self-authored forró synthesis recordings' 'src/forro_kit.rs' 'src/forro_samples.rs' \
            'The eight factory banks are the box it arrives with' 'kits/CREDITS.md' \
            'GRAND PIANO' 'ELECTRIC BASS' 'BASS AND LEAD' 'CHOIR SPLIT' 'multisamples' 'splits' \
            'one to four notes' 'one to four of them' \
            'a 1 ms fade in and a 120 ms fade out' '2 ms de-click floor' \
            'The shared patch and break cards add a `search` filter row' \
            'The sampler and PolySampler `PATCH` cards, the JUNIOR, TEXZY, CEAZY and CORGY patch cards and the CHOPPER'\''s `BREAK BANKS` picker share this filter' \
            'the `SAMPLER` and `POLYSAMPLER` `PATCH` cards use the same card' \
            'the pencil on every row' 'temporary copy into `Your Patches`' 'suggested as `NAME (2)`' \
            'rename field focused on that suggested name' '`SAVE` moves the copy into `Your Patches`' \
            '`CANCEL` or `DELETE PATCH` on a pending copy discards it' 'factory patches themselves are immutable' \
            '`NEW PATCH FROM A SAMPLE`' 'AUDITION' 'the patch row the pointer is on'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide never says: $fact"; exit 1; }
done
gone 'The seven factory banks hold' "the guide counts seven factory banks short again"
gone 'The seven factory banks are the box it arrives with' "the guide counts seven factory banks short again"
gone 'The six new banks' "the guide counts the sampler's newer banks short again"
gone 'Each of the other six factory banks' "the guide counts the other sampler banks short again"
gone '112 patches across them' "the guide counts the factory sampler patches short again"
gone 'Every recording is **CC0**' "the guide calls every sampler recording CC0, including the self-authored forró samples"
gone '`Crazy` and `Your Patches`' "the guide lists the sampler banks without Forro"
gone '`Crazy`, and `Your Patches`' "the guide lists the sampler banks without Forro"

# Phase 72: drum groups are a per-kit voice setting on a small group button at the left of each grid row — OFF and
# 1..4, cycling on click, choking within a group only, not learnable, with CHH and OHH grouped in the factory kits and
# the group stored in kit.json. The gone guard keeps the retired hardcoded-hat claim out.
for fact in \
  "At the left of every row's label is a small **group button**" \
  'showing `OFF`, `1`, `2`, `3` or `4`' \
  'a click cycles `OFF` to `1` to `2` to `3` to `4` and back to `OFF`' \
  'A hit in a group fades every other voice in the same group through its release' \
  'Voices not in a group (`OFF`) are unaffected' \
  "The grid's group button is not learnable" \
  'a click on it while `LEARN` is choosing changes nothing' \
  'The factory kits ship `CHH` and `OHH` in group `1`' \
  "recording each voice's group" \
  "each row's group button resolves and edits that mapped voice" \
  "each row's group button resolves that mapped voice" \
  "ten controls in the face's help, while only the nine teachable ones are learn targets" \
  'with the group button above is how a pair sounds like one' \
  '**The triggered row flashes.**' \
  'When the pattern, `HIT` or `h`, or a MIDI pad fires a voice' \
  'its label becomes an accent plate' \
  'so the row that sounded is visible even when it is not the selected one' \
  'the row returns to rest after about 140 ms' \
  'A live MIDI pad wakes an idle panel to show its flash'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide never says: $fact"; exit 1; }
done
gone_re "a hat's[[:space:]]+choke group" "the guide puts back the retired hardcoded hat choke group"

# Phase 73: the factory roster grew from three kits to fifteen — classic electronic, acoustic, African, Brazilian, vocal and
# the self-authored Oddity — with generated provenance in kits/CREDITS.md. Pin every factory name on the drum page, the
# Vox long-phrase exception, Oddity's self-authored synthesis and the credits page; keep the three-kit claims out.
for kit in '606' '707' '727' '808' '909' 'Acoustic' 'African' 'Bahia' 'Darbuka' 'Forro' 'LinnDrum' 'Oddity' 'RX5' 'Samba' 'Synth Perc' 'Vox'; do
  grep -qF -- "\`$kit\`" src/22-the-drum-machine.md || { echo "page 22 lost a factory kit name: $kit"; exit 1; }
done
for fact in 'Sixteen kits ship' \
            '`Forro` is a self-authored forró kit' \
            '`src/forro_kit.rs` and written by `examples/forro_samples.rs`' \
            'are electronic drum-machine kits' \
            '`Vox` is a vocal kit whose phrases run up to 3.0 s' \
            '`Oddity` is a self-authored kit synthesised by' \
            '`src/oddity_kit.rs` and written by `examples/oddity_kit.rs`' \
            'self-authored original synthesis synthesised by `src/oddity_kit.rs` and written by' \
            '`examples/oddity_kit.rs`' \
            'where every fetched sample in the factory kits came from and that the fetched samples are all CC0' \
            'kits/CREDITS.md'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide never says: $fact"; exit 1; }
done
gone 'Three kits ship' "the guide counts the factory kits short again"
gone 'The three that ship' "the guide counts the factory kits short again"
gone 'The three kits that ship' "the guide counts the factory kits short again"
gone 'the three that ship' "the guide counts the factory kits short again"
gone 'the three kits that ship' "the guide counts the factory kits short again"
gone 'Fifteen kits ship' "the guide counts the factory kits short again"
gone 'The fifteen factory kits' "the guide counts the factory kits short again"
gone 'The fifteen that ship' "the guide counts the factory kits short again"
gone 'Fifteen ship under' "the guide counts the factory kits short again"
gone 'that they are all CC0' "the guide says every factory kit sample is CC0, including the self-authored Oddity"
# The README carries the same roster: keep its retired three-kit claims and all-CC0 sentence out.
for retired in 'three ship in the binary' 'Three ship under `FACTORY`' 'where every sample came from (all CC0)'; do
  ! grep -qF -- "$retired" ../../README.md || { echo "README still says: $retired"; exit 1; }
done
for fact in 'Sixteen ship under `FACTORY`' 'where every fetched sample came from' 'self-authored synthesis'; do
  grep -qF -- "$fact" ../../README.md || { echo "README never says: $fact"; exit 1; }
done

# Phase 74: the MUTATOR is the fifteenth effect kind — a stereo pair of 24 dB/oct resonant low-pass filters with an
# envelope follower, a 4-waveform LFO and a VCA, nine knobs over three pages (`1/3`, `2/3`, `3/3`), the `ENV`/`GATE`
# and `VCF`/`BOTH`/`VCA` keys, wet-only and routable, with a launch reset, nine learnable knobs and save version 59's
# nine-knob/mode-byte slot widening. Positive pins read page 41 and the flattened book; the gone guard keeps the
# fourteen-kind count and the old six-knob language out.
for mutator in '`MUTATOR`' 'fifteenth kind' 'CUTOFF' 'RESO' 'ENV SWP' 'SENS' 'ATTACK' 'RELEASE' 'RATE' 'LFO DEP' 'WAVE' \
               '`TRI`' '`SQR`' '`RAMP+`' '`RAMP-`' '`ENV`' '`GATE`' '`VCF`' '`BOTH`' '`VCA`' '`1/3`' '`2/3`' '`3/3`' \
               '`SEND`' '`INSERT`' '24 dB/oct' '4-waveform LFO' "right side's LFO is always inverted" \
               '**VCA is always in**' 'no external sidechain' 'no `SC`' 'Save version' 'version 59' \
               'img/mutator-face.png' 'img/mutator-face-page2.png' 'img/mutator-face-page3.png'; do
  grep -qF -- "$mutator" src/41-the-mutator.md || { echo "page 41 lost the mutator fact: $mutator"; exit 1; }
done
for mutator_book in '`41-the-mutator`' 'fifteen kinds' 'fifteen kinds one by one' 'nine knobs, two' \
                     'fifteen rows' '`MUTATOR`'; do
  grep -qF -- "$mutator_book" "$flat" || { echo "the guide never says: $mutator_book"; exit 1; }
done
grep -qF '`MUTATOR`' src/25-the-effects.md || { echo "page 25 omits the MUTATOR kind"; exit 1; }
grep -qF '`41-the-mutator`' src/25-the-effects.md || { echo "page 25 does not link the Mutator page"; exit 1; }
gone_re 'fourteen kinds' "the guide counts the effect kinds short again"

# Phase 75: the song's 24-key Major/Minor picker left of the BPM, the RANDOM box's `KEY` toggle at the heading column's
# bottom-left and `FORCE NOW` replacing the scale picker while KEY is on, the roll's in-key row marks, and the plain-language
# harmonic walkthrough on page 10. Positive pins read the flattened book; gone guards keep the retired placement and the
# idea that the picker is learnable out.
for fact in \
  'the top band'\''s `KEY` picker' \
  'the **24 Major/Minor keys**' \
  '`C MAJ`, `C MIN`' \
  'clamping at both ends rather than wrapping' \
  'the scale picker is replaced by a **`FORCE NOW`** key' \
  'a small **`KEY`** toggle' \
  'immediately right of `KEY`' \
  'dimmed and face-inert while the song key is `OFF`' \
  'the song-key picker itself has no learn target' \
  'the `KEY` toggle and the `FORCE NOW` trigger' \
  'Harmonic tracks without music theory' \
  'The piano roll marks in-key rows' \
  'When a song key is set, the rows that belong to it are marked' \
  '`DRUMS` and `CHOPPER` are **unaffected**' \
  'No shipped template maps any `RANDOM` box control'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide never says: $fact"; exit 1; }
done
gone 'mode key at the bottom-left' "the guide puts the mode key back at the heading column's bottom-left"
gone 'mode key bottom-left' "the guide puts the mode key back at the heading column's bottom-left"
gone 'song key picker is learnable' "the guide calls the song key picker learnable"

# Phase 75: page 10 carries the plain-language harmonic walkthrough and page 04 crosses over to it.
grep -qF '## Harmonic tracks without music theory' src/10-performance-row.md || {
  echo "page 10 lost the harmonic walkthrough"; exit 1;
}
# The walkthrough's own instructions, not just its heading and its closing sentence: emptying the seven steps must fail.
for walk in \
  'The `KEY` picker sits left of the BPM' \
  '**`C MAJ` is bright**' \
  '**`A MIN` is dark**' \
  'Each device has its own `KEY` toggle' \
  'writes a chord progression in the key (`POLY`)' \
  'Nothing happens until you click it' \
  'Notes from a MIDI controller or the computer keyboard snap to the nearest in-key' \
  'accent colour down the left edge and on their note names' \
  'Turn a device'\''s `KEY` off' \
  'step the picker to `OFF`'; do
  grep -qF -- "$walk" "$flat" || { echo "the harmonic walkthrough lost a step: $walk"; exit 1; }
done
grep -qF '10-performance-row.md#harmonic-tracks-without-music-theory' src/04-the-face.md || {
  echo "page 04 does not link the harmonic walkthrough"; exit 1;
}
for page in src/04-the-face.md src/10-performance-row.md src/20-reference.md; do
  grep -qF '`FORCE NOW`' "$page" || { echo "$page omits FORCE NOW"; exit 1; }
done
for page in src/26-the-sampler.md src/27-the-poly-sampler.md src/28-the-fm-machine.md src/31-the-junior.md \
            src/32-the-texzy.md src/35-the-re-player.md src/36-the-chopper.md src/37-the-ceazy.md src/38-the-corgy.md; do
  grep -qF '`FORCE NOW`' "$page" || { echo "$page omits FORCE NOW"; exit 1; }
done

# Phase 76: the sampler edit card's ROOT row has a DETECT key beside ROOT -/+ that re-measures the selected zone's root
# from its current playback region, setting the draft and leaving the root unchanged with a notice when no pitch is
# found. Positive pins read the flattened book.
for detect in '`DETECT` sits beside `ROOT -`/`ROOT +`' \
              'current playback region' \
              'no pitch found in ZONE N; root unchanged' \
              'detected ZONE N root <note> <hz> Hz' \
              'click `DETECT`'; do
  grep -qF -- "$detect" "$flat" || { echo "the guide never says: $detect"; exit 1; }
done

# Phase 76: each zone's key range always keeps the nearest MIDI key to its root, range overrides and auto boundaries
# clamp to keep it, and the edit card persistently flags warned zones with `! ` and the ZONES caption warning text.
# Positive pins read the flattened book; no gone guard here would false-match existing wording.
for rootkey in 'always keeps the nearest MIDI key to its root' \
                'G2-rooted zone plays the recording at its recorded speed on G2' \
                'clamped to keep each distinct-root zone' \
                'duplicate roots share one slot and one range' \
                'ZONE 2 ROOT A3 SHARED WITH ZONE 1' \
                'ZONE 2 ROOT OUTSIDE KEYBOARD' \
                'ROOT WARNINGS' \
                'warning: ...'; do
  grep -qF -- "$rootkey" "$flat" || { echo "the guide never says: $rootkey"; exit 1; }
done
for rootkey in 'always keeps the nearest MIDI key to its root' \
                'clamped to keep each distinct-root zone' \
                'ZONE 2 ROOT A3 SHARED WITH ZONE 1' \
                'ZONE 2 ROOT OUTSIDE KEYBOARD' \
                'ROOT WARNINGS' \
                'warning: ...'; do
  grep -qF -- "$rootkey" src/26-the-sampler.md || { echo "page 26 lost the root-key fact: $rootkey"; exit 1; }
done
for rootkey in 'keeps each distinct-root zone' \
                "each zone's root key" \
                'ZONE n ROOT <note> SHARED WITH ZONE m' \
                'ZONE n ROOT OUTSIDE KEYBOARD' \
                'ROOT WARNINGS' \
                'warning: ...'; do
  grep -qF -- "$rootkey" src/20-reference.md || { echo "page 20 lost the root-key fact: $rootkey"; exit 1; }
done

# Phase 77: the device card gained a `TYPE` row that changes the rack slot's kind in place, the card lost its
# `MUTE OFF` / `MUTE ON` key (mute stays on the strip cell and mixer strip), and `REMOVE` moved beside `DUPLICATE` on
# the bottom key row. Positive pins read the page that owns each fact; the gone guards keep the old card mute row and
# the old document-only wording out.
for fact in 'the kind of machine this slot is' \
            'of all eleven kinds' \
            'CHANGING TO <KIND> CLEARS N PATTERNS' \
            '`CANCEL` and `CHANGE` sit underneath it' \
            'It sits beside `DUPLICATE` on the bottom key' \
            'patterns are carried verbatim' \
            'audible step in the current bar becomes a note at its step' \
            'owned song clips follow the same rule as the bank' \
            'There is no inverse conversion from notes to steps' \
            'The conversion never warns' \
            'changed <name> to <KIND>' \
            '`ACID 1` stays `ACID 1` after'; do
  grep -qF -- "$fact" src/19-a-devices-card.md || { echo "page 19 lost the kind-change fact: $fact"; exit 1; }
done
for fact in 'The card has no mute key' 'mute is the strip cell'"'"'s `M` and the mixer strip'"'"'s `MUTE`'; do
  grep -qF -- "$fact" src/19-a-devices-card.md || { echo "page 19 lost the card mute fact: $fact"; exit 1; }
done
for fact in '`TYPE` (the kind'"'"'s name, and the key that opens the list of all eleven kinds)' \
            'There is no `MUTE` key on the card' \
            '`DUPLICATE`, `REMOVE` beside it, and `CLOSE`' \
            'the kind-change warning on a device card, above `CANCEL` and `CHANGE`'; do
  grep -qF -- "$fact" src/20-reference.md || { echo "page 20 lost the card fact: $fact"; exit 1; }
done
grep -qF 'The device card has no mute key' src/24-the-mixer.md || {
  echo "page 24 still ties the mixer strip mute to the device card"; exit 1;
}
gone '`MUTE OFF` / `MUTE ON`, `REMOVE`, `DUPLICATE`, `CLOSE`' "the reference gives the device card a mute row again"
gone 'name, role, ports, channel, colour, mute and removal' "page 05 gives the device card a mute again"

# Phase 78: automation takeover while a recording pass captures a control, wheel-scrolled automation/clip-envelope lane
# lists with a scrollbar thumb, the MAX strip toggle, and the record-arm vs KEY LOCK/AUTO LOCK distinction. Positive pins
# read the flattened book; the gone guard keeps the unqualified refusal sentence and the old window-around-selection claim
# out.
for fact in \
  'record arms' \
  'performance routing chains' \
  '`KEY LOCK` and `AUTO LOCK` keys' \
  '`MAX`' \
  'left of `DEL PT`' \
  'raises the strip over the device lanes' \
  'lit while maximised' \
  'scrollbar thumb' \
  'wheel over the list' \
  'the hand takes over' \
  'driven control refuses the hand and returns to the lane' \
  'recording pass is recording' \
  'about fifteen rows' \
  'song lanes and clip envelopes alike' \
  'absolute index' \
  'restore the normal strip'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide never says: $fact"; exit 1; }
done
gone 'a dial the song is driving refuses the hand' "the guide gives the unqualified refusal sentence again"
gone 'windows around the selected lane' "the guide says the lane list windows around the selected lane again"

# Phase 78 task 3: whole-lane selection (including the device name chip), top-strip/keyboard/MIDI selection
# following into the timeline and leaving RACK, and the `TRACK` owner cycle in the song automation header only, in
# normal and MAX view. Positive pins read the flattened book; gone guards keep the retired empty-row-only selection
# and shared-header wording out.
for fact in \
  'Clicking anywhere on a device lane row — including the device name chip at its left — selects that track' \
  'A click in the lane'"'"'s bar area also moves the selected bar' \
  'the note-arm and automation-arm icons only toggle their arms' \
  'Selecting a device in the top strip, or by keyboard or MIDI, also selects that track in the timeline and leaves the `RACK` row' \
  'when the device changes, the selected clip placement clears' \
  'selecting the already-selected device from the header keeps its placement' \
  'The `TRACK` key in the song automation strip'"'"'s header, left of `MAX`' \
  'cycles the automation editor'"'"'s owner through every track that has automation lanes' \
  'skipping tracks with none' \
  'with fewer than two owners it does nothing' \
  'It works in both the normal and `MAX` views, keeping `MAX` lit and the bar scroll unchanged' \
  'moving to a device selects that track just as clicking its lane does (the selected bar stays put)' \
  'moving to `RACK` leaves the selected device alone' \
  'The clip-envelope header has no `TRACK` key'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide never says: $fact"; exit 1; }
done
for fact in \
  'click anywhere on the row — including the device name chip at its left — to select that track' \
  'in the timeline view also selecting that track and leaving the `RACK` row' \
  'the song automation strip'"'"'s header also carries a `TRACK` key that cycles the editor'"'"'s owner' \
  'in the song automation strip'"'"'s header only, left of `MAX` (not in the clip-envelope header)' \
  'works in normal and `MAX` view, keeps `MAX` lit and the bar scroll unchanged' \
  'selects a device track as a lane click does, emitting that device selection to the face and top strip'; do
  grep -qF -- "$fact" src/20-reference.md || { echo "page 20 lost the timeline track fact: $fact"; exit 1; }
done
gone 'clicking a lane'"'"'s empty row selects that device and bar' "the guide says only an empty lane row selects a track and bar"
gone 'shares the automation strip'"'"'s lane list and header' "the guide says the clip-envelope strip shares the automation header"
gone 'The clip-envelope strip shares the automation strip'"'"'s lane list and header' "the guide says the clip-envelope strip shares the automation header"

# Phase 78 plan 03: the strip's round lamp is an external MIDI activity lamp that lights for about 150 ms on notes or
# mapped controllers addressed to that device, and not on transport, clock, internal edits or computer-keyboard/automation
# activity. Positive pins read the flattened book; gone guards keep the retired lamp-while-running wording out.
for fact in \
  'MIDI activity lamp' \
  'status indicator, not a button' \
  'lights for about 150 ms whenever that device receives external MIDI' \
  'transport playing, MIDI clock and transport bytes, internal edits and computer-keyboard or automation activity do not light it' \
  'lit for about 150 ms on external MIDI addressed to that device, dark otherwise'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide never says: $fact"; exit 1; }
done
for fact in \
  'round **MIDI activity lamp**' \
  'notes delivered to it, or a mapped controller or button note addressed to it' \
  'stays dark otherwise'; do
  grep -qF -- "$fact" src/04-the-face.md || { echo "page 04 lost the MIDI activity lamp fact: $fact"; exit 1; }
done
for fact in \
  'a status indicator, not a button — lighting for about 150 ms whenever that device receives external MIDI (a note delivered to it, or a mapped controller or button note addressed to it) and staying dark otherwise;' \
  'transport playing, MIDI clock and transport bytes, internal edits and computer-keyboard or automation activity do not light it;'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide lost the MIDI activity lamp sentence: $fact"; exit 1; }
done
for fact in \
  'The lamp is a status indicator, not a button: it lights for about 150 ms whenever that device receives external MIDI — notes delivered to it, or a mapped controller or button note addressed to it — and stays dark otherwise;' \
  'transport playing, MIDI clock and transport bytes, internal edits and computer-keyboard or automation activity do not light it.'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide lost the MIDI activity lamp sentence: $fact"; exit 1; }
done
for fact in \
  'a round MIDI activity' \
  'lit for about 150 ms on external MIDI addressed to that device, dark otherwise'; do
  grep -qF -- "$fact" src/40-glossary.md || { echo "page 40 lost the MIDI activity lamp fact: $fact"; exit 1; }
done
gone 'lamp while it runs' "the guide still calls the strip lamp a running lamp"
gone "lit while that device's sequencer is running" "the guide still lights the lamp from the sequencer running"
gone 'its cell in the strip is already lit' "the guide still lights the strip cell from transport playback"
gone "it is playing the rack's transport" "the guide still ties the strip lamp to transport playback"

# Phase 78 plan 04: mapped-controller and button-note activity lights follow the AUTO LOCK chain — with the chain empty
# every targeted device lights; with a chain set only the automation-locked devices light (like KEY LOCK gates note
# delivery), while explicit DEV n mappings still drive their own device. Positive pins read the flattened book.
for fact in \
  'Mapped controller or button-note activity follows the `AUTO LOCK` chain: with the chain empty a mapped controller or button note lights every device it targets, and with a chain set it lights only the automation-locked devices, like `KEY LOCK` gates note delivery — an explicit `DEV n` mapping still drives its own device, while the lamp follows the lock gate.' \
  'mapped controller or button-note activity follows the `AUTO LOCK` chain: with the chain empty a mapped controller or button note lights every device it targets, and with a chain set it lights only the automation-locked devices, like `KEY LOCK` gates note delivery — an explicit `DEV n` mapping still drives its own device, while the lamp follows the lock gate;' \
  'mapped controller or button-note activity follows the `AUTO LOCK` chain — with the chain empty it lights every device it targets, and with a chain set only the automation-locked devices, like `KEY LOCK` gates note delivery, while an explicit `DEV n` mapping still drives its own device'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide lost the AUTO LOCK lamp gate fact: $fact"; exit 1; }
done
for page in src/04-the-face.md src/20-reference.md; do
  grep -qF -- 'Mapped controller or button-note activity follows the `AUTO LOCK`' "$page" \
    || { echo "page $page lost the AUTO LOCK lamp gate sentence"; exit 1; }
done

# Phase 80: the RACK row is the rack's one global automation lane, TEMPO joins its targets across the
# normalised 0..=100% to 40..=300 BPM mapping, a TEMPO lane drives SONG playback, the readout, the curved
# BAR clock and CHOPPER preparation, the tempo nudges and MIX global controls follow the takeover rule, and
# the manual tempo, learned MIDI tempo fader and external MIDI clock follower stay the manual base. Positive
# pins read the flattened book; the gone guards keep the retired incomplete target list and manual-BPM claim out.
for fact in \
  'one global automation lane' \
  '`MASTER`, `TEMPO`, the rack EQ and both rack effect slots' \
  'its normalised `0..=100%` value mapped linearly to `40..=300 BPM`' \
  '`TEMPO -` and `TEMPO +` stepper arrows' \
  'refuse outside a capturing recording pass' \
  'the readout stays on the driven BPM' \
  'a nudge never latches the readout onto the manual base' \
  'a learned MIDI tempo fader and the external MIDI clock follower all remain the manual base' \
  'In `PATTERN` source, on pause and while stopped the base is what sounds' \
  'elapsed and total time follow the same `TEMPO` curve' \
  'reads `RACK TEMPO`' \
  'master fader and the `GLOBAL` rack effect and rack EQ controls' \
  'a dial wearing the circular accent ring, the fader and keys a rectangular accent outline' \
  'hover readout ending in `(automated)`' \
  'lane is flat at the playhead' \
  'lane is moving at the playhead' \
  'fall back to tape speed until the lane is flat again' \
  'the tempo well shows the driven lane BPM and wears a rectangular accent outline' \
  '`LIVE` engine and `SPEED` mode are unaffected'; do
  grep -qF -- "$fact" "$flat" || { echo "the guide never says: $fact"; exit 1; }
done
gone 'rack targets (master, rack EQ and effects)' "the guide gives the RACK row the incomplete old target list"
gone 'the tempo well shows the manual BPM' "the guide says the tempo well ignores a driving lane"

echo "guide: ok"
