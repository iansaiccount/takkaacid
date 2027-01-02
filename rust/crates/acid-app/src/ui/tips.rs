//! Hover help: what every control does, and the key that does the same thing.
//!
//! The text lives here, not beside the widgets, for two reasons: the help card and the tooltips then describe the panel
//! in one voice, and there is a single place to change when a shortcut moves. Only controls a pointer can actually land on
//! are listed: the engravings (BANK, PATTERN, MODE) cannot be hovered, so a tip for them would be dead text. The sixteen
//! step keys are absent for the same reason the help card holds their gestures: they are the instrument, not a control.

use eframe::egui::Response;

use crate::device::{DeviceKind, PatternLanguage};

use super::randomise::RandomMode;

/// What a control does, and the key that does the same thing.
///
/// `shortcut` is `None` for anything with no key: the knobs are drag-and-wheel only, and inventing a key for them would
/// be a lie the player would try to use.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Tip {
    pub title: &'static str,
    pub what: &'static str,
    pub shortcut: Option<&'static str>,
}

impl Tip {
    /// The tooltip's text: title, then what it does, then the key when there is one.
    pub fn text(&self) -> String {
        self.text_with(None)
    }

    /// The same text with one computed line between the sentence and the key: what a card knows and the catalogue cannot —
    /// which document a key would write, or which file it would delete. `None` and an empty line are the same thing, so a
    /// builder with nothing to say leaves no blank line.
    pub fn text_with(&self, detail: Option<&str>) -> String {
        let mut text = format!("{}\n{}", self.title, self.what);
        if let Some(detail) = detail.filter(|detail| !detail.is_empty()) {
            text.push('\n');
            text.push_str(detail);
        }
        if let Some(key) = self.shortcut {
            text.push('\n');
            text.push_str(key);
        }
        text
    }
}

/// One list holds every control and its words.
///
/// The enum, `ALL` and `tip` are generated from the entries below, so a control cannot exist in one and be missing from
/// another — which is what four hand-kept lists for sixty-seven controls used to mean. Add a control by adding an entry.
///
/// The order of `ALL` is the order of the entries below and nothing else: no view reads a control's position, and `Control`
/// answers no index. A `match` over the enum is written out in full wherever a decision is owed (`AGENTS.md`), which is what
/// makes a new entry fail to compile at every place that must know about it.
macro_rules! catalogue {
    ($(
        $(#[$meta:meta])*
        $variant:ident => Tip { title: $title:expr, what: $what:expr, shortcut: $shortcut:expr },
    )*) => {
        /// A control a pointer can land on, and the words that explain it.
        ///
        /// Only controls a pointer can actually land on are listed: the engravings (BANK, PATTERN, MODE) cannot be hovered, so
        /// a tip for them would be dead text. The sixteen step keys are absent for the same reason the help card holds their
        /// gestures: they are the instrument, not a control.
        #[derive(Copy, Clone, Debug, PartialEq, Eq)]
        pub enum Control {
            $($(#[$meta])* $variant,)*
        }

        impl Control {
            /// Every control, in the order the entries below are written — generated with the enum, so it cannot disagree.
            pub const ALL: &'static [Control] = &[$(Control::$variant),*];

            /// This control's help. An arm per entry, generated from the same list, so a control cannot reach a player
            /// without words and no arm can point at the wrong one.
            pub fn tip(self) -> Tip {
                match self {
                    $(Control::$variant => Tip { title: $title, what: $what, shortcut: $shortcut },)*
                }
            }
        }
    };
}

catalogue! {
    Waveform => Tip { title: "WAVE", what: "Chooses the oscillator's wave: saw, square, sine or triangle.", shortcut: None },
    Tuning => Tip { title: "TUNING", what: "Tunes the whole instrument, a semitone either side.", shortcut: None },
    Cutoff => Tip { title: "CUT OFF", what: "Where the filter starts to close: low is dark and muffled, high is open.", shortcut: None },
    Resonance => Tip { title: "RESONANCE", what: "How hard the filter sings at its cut-off. High values whistle.", shortcut: None },
    EnvMod => Tip { title: "ENV MOD", what: "How far the envelope sweeps the cut-off on every note.", shortcut: None },
    Decay => Tip { title: "DECAY", what: "How long the filter takes to close after the attack.", shortcut: None },
    Accent => Tip { title: "ACCENT", what: "How much an accented step pushes: louder, with a filter kick at the attack.", shortcut: None },
    Clear => Tip { title: "CLEAR", what: "Empties the pattern on screen. Takes two clicks, because there is no undo.", shortcut: Some("shift+C: empty the pattern (twice)") },
    Save => Tip { title: "SAVE", what: "Writes the session now: patterns, knobs and the MIDI rig.", shortcut: Some("Ctrl+S: write the session now") },
    Banks => Tip { title: "BANKS", what: "Browse, load, save, copy, import, export or delete a bank. A bank is one device's patterns and knobs.", shortcut: Some("shift+B: open the bank browser") },
    Step => Tip { title: "STEP", what: "Key down writes the selected step, key up walks to the next one. On the roll a held chord waits for the last release, then writes once and walks once.", shortcut: Some("shift+P: toggle step mode") },
    Roll => Tip { title: "ROLL", what: "Opens the piano roll: click an empty cell to add a note, drag a note to move it, drag its right edge to resize it, double-click to delete it, Shift+click to accent it, and the wheel scrolls the pitches.", shortcut: Some("shift+O: toggle the piano roll") },
    RollLength => Tip { title: "LEN", what: "How many grid cells the next step-entered chord lasts in the roll. Click the arrows to step through the lengths the bar allows; notes added with the mouse stay length one.", shortcut: None },
    RollNoteLength => Tip { title: "NOTE LEN", what: "How many cells the highlighted roll note lasts: a decimal count from 1 to 65535, which may run past the bar. Press Enter or leave the field to set it; a note past the bar gets a continuation marker at the bar edge.", shortcut: None },
    Mix => Tip { title: "MIX", what: "Swaps the knobs, the performance row and the step keys for the console: eight strips and a master.", shortcut: Some("shift+M or Shift+Tab: toggle the mixer") },
    Volume => Tip { title: "VOLUME", what: "The machine's own output level, before the strip fader and the master ceiling. Drag or wheel to set it.", shortcut: None },
    MixFader => Tip { title: "MIX FADER", what: "The machine's own VOLUME, seen from the console: drag up for louder, down for quieter.", shortcut: None },
    MixMute => Tip { title: "MIX MUTE", what: "Silences this strip. A muted strip stops feeding its slots; the tail already in the room keeps ringing. Click toggles this strip's mute without changing the other muted strips; Shift-click isolates it: it unmutes every other muted strip, or clears it when it is the only one muted.", shortcut: None },
    MixSolo => Tip { title: "MIX SOLO", what: "Hears this strip and silences the others. Click isolates that strip, or clears it when it is the only one soloed; Shift-click adds it to the solo chain, or removes it from the chain when it is already in it. A soloed strip plays even if muted by hand, clearing solo restores every manual mute, and mute automation is suspended while solo is on.", shortcut: None },
    MixKeyLock => Tip { title: "MIX KEY LOCK", what: "Notes from an open MIDI port and the computer keyboard play every strip in this chain, whatever cell is selected or NOTE FOCUS says. Click isolates that strip, or clears it when it is the only one locked; Shift-click adds it to the keyboard chain, or removes it from the chain when it is already in it. CTRL ONLY machines still ignore notes.", shortcut: None },
    MixAutoLock => Tip { title: "MIX AUTO LOCK", what: "Focused controller mappings drive every strip in this chain, whatever cell is selected; explicit DEV n bindings and rack or global targets stay on their own. Click isolates that strip, or clears it when it is the only one locked; Shift-click adds it to the automation chain, or removes it from the chain when it is already in it.", shortcut: None },
    /// The mixer's own controls: one entry per section — the four sends, the tap they are taken at, the two slots and the heading
    /// that opens the picker, the delay's two keys, the two EQs and the master — because a row of three knobs and its `ON` key are
    /// one section with one explanation.
    MixPan => Tip { title: "MIX PAN", what: "Where this strip sits in the image: left, centre or right. Centre is unity in both channels, so a song that never moved it sounds as it did.", shortcut: None },
    MixVerbSend => Tip { title: "TRK1 SEND", what: "How much of this strip goes into its own first slot. Whatever is there is fully wet, so this knob is the mix. A MIDI effect slot has no audio send.", shortcut: None },
    MixGlobalSend => Tip { title: "GLB1 SEND", what: "How much of this strip goes into the rack's shared first slot, taken where the strip's PRE/POST says.", shortcut: None },
    MixSendDelay => Tip { title: "TRK2 SEND", what: "How much of this strip goes into its own second slot, taken where the strip's PRE/POST says. Whatever is there is fully wet, so this knob is the mix. A MIDI effect slot has no audio send.", shortcut: None },
    MixSendDelayGlobal => Tip { title: "GLB2 SEND", what: "How much of this strip goes into the rack's shared second slot, taken where the strip's PRE/POST says.", shortcut: None },
    MixSendsPre => Tip { title: "MIX PRE/POST", what: "Where every send from this strip is taken. PRE is before the fader and after the mute, so a fader move leaves the sends where they are; POST follows the fader and the mute. Either way a muted strip feeds nothing.", shortcut: None },
    Eco => Tip { title: "ECO", what: "Runs the console on shorter delay lines: two seconds instead of three and a fifth, about four megabytes less, and the longest synced divisions are not offered because the line cannot hold them.", shortcut: None },
    MixTrackSlots => Tip { title: "TRACK EFFECTS", what: "The selected strip's two effects. Each heading chooses what its slot is, and the row's three knobs and two keys are that effect's; a knob keeps its position when the kind changes, and the old tail is cut. A MIDI effect in a track slot runs before the voices and has no audio send; GLOBAL rows and DRUMS offer audio kinds only.", shortcut: None },
    MixGlobalSlots => Tip { title: "GLOBAL EFFECTS", what: "The rack's two effects, one for every strip: each one is fed by that slot's GLOBAL send at the strip's own PRE/POST. Each heading chooses what its slot is; a knob keeps its position and the old tail is cut.", shortcut: None },
    /// The heading over a slot's row: the door to the picker, not the section's explanation — that belongs to the knobs
    /// beside it, and stays there.
    MixSlotPicker => Tip { title: "EFFECT", what: "The heading over a slot: a click opens the list of effects, and the row's three knobs and key are whatever this slot is. A knob keeps its position when the kind changes, and the effect it was holding is cut. A pitched track slot also offers the MIDI effects.", shortcut: None },
    MixDelayFree => Tip { title: "MIX DELAY TIME MODE", what: "Switches TIME between the tempo's divisions and a free time in milliseconds. The knob keeps its position either way.", shortcut: None },
    MixDelayPing => Tip { title: "MIX DELAY PING", what: "Throws the repeats across the image: the first comes back on one side and the next on the other.", shortcut: None },
    /// The compressor's keys and its page-2 knob: the attack's mode, the sidechain's door, and the makeup gain.
    MixCompAttack => Tip { title: "COMP ATTACK", what: "How fast the compressor catches a loud part: FAST catches a drum's transient and SLOW lets the front of a note through before it clamps.", shortcut: None },
    MixCompSidechain => Tip { title: "COMP SIDECHAIN", what: "Which track this compressor listens to instead of its own sound. A click opens the list of tracks; SELF is its own, and the key is lit while another track keys it.", shortcut: None },
    CompMakeup => Tip { title: "COMP MAKEUP", what: "The compressor's output gain after the curve: unity at the left, +24 dB at the right, to bring a compressed signal back up without moving the fader.", shortcut: None },
    /// The vocoder's `SOURCE` key, its five dials across two pages and its `MOD` door: what the key cycles through, what
    /// the mix, shift, release, res and attack do, and where the door opens.
    VocoderSource => Tip { title: "VOCODER SOURCE", what: "Press to cycle DEVICE/SAMPLE: SAMPLE loops a WAV you loaded, and DEVICE listens to its key; pick SELF from the device list for the vocoder to listen to its own sound.", shortcut: None },
    VocoderMix => Tip { title: "VOCODER MIX", what: "How much of the vocoded carrier is heard against the dry input: fully dry at the left, fully vocoded at the right.", shortcut: None },
    VocoderShift => Tip { title: "VOCODER SHIFT", what: "Moves the analyser's sixteen bands up or down by up to an octave, so a modulator's formants sit higher or lower on the carrier.", shortcut: None },
    VocoderRelease => Tip { title: "VOCODER RELEASE", what: "The envelope follower's release: at the left it tracks the modulator tightly so consonants articulate, at the right it smooths the band levels into a legato smear.", shortcut: None },
    VocoderRes => Tip { title: "VOCODER RES", what: "The band-pass sharpness on page 2: at the left the wide bands let a single note leak through every band, and sharper narrows each band so a lone note is shaped instead; at the right the bands ring.", shortcut: None },
    VocoderAttack => Tip { title: "VOCODER ATTACK", what: "The envelope follower's attack on page 2: how fast it rises to a modulator's note, from a fast catch at the left to a slow swell at the right.", shortcut: None },
    VocoderMod => Tip { title: "VOCODER MOD", what: "The modulator's door. SAMPLE opens a WAV file picker, DEVICE opens the sidechain card to choose another track or SELF; the key is lit while SAMPLE has a file or DEVICE is keyed.", shortcut: None },
    /// The robot's `SOURCE` key, its two dials and its `MOD` door: the simplified one-page robot voice, with the setup
    /// hint on both the source key and the door.
    RobotSource => Tip { title: "ROBOT SOURCE", what: "Press to cycle DEVICE/SAMPLE: SAMPLE loops a WAV file, and DEVICE listens to its key; DEVICE with no key is SELF, the robot listening to its own sound. Best robot voice: SAMPLE with a dry spoken phrase, or DEVICE keyed to a voice-like track while you hold a chord on the carrier.", shortcut: None },
    RobotMix => Tip { title: "ROBOT MIX", what: "How much of the vocoded carrier is heard against the dry input: fully dry at the left, fully vocoded at the right.", shortcut: None },
    RobotShift => Tip { title: "ROBOT SHIFT", what: "Moves the analyser's sixteen bands up or down by up to an octave, so the robot's formants sit higher or lower on the carrier.", shortcut: None },
    RobotMod => Tip { title: "ROBOT MOD", what: "The modulator's door. SAMPLE opens a WAV file picker for a dry spoken phrase, DEVICE opens the sidechain card to choose another track or SELF; hold a chord on the carrier while the modulator speaks. The key is lit while SAMPLE has a file or DEVICE is keyed.", shortcut: None },
    /// The `1/2` or `1/3` key a multi-page effect shows: which page of three-knob pages is up.
    MixEffectPage => Tip { title: "EFFECT PAGE", what: "Steps through an effect's pages of three knobs, wrapping after the last page: a two-page effect shows 1/2 and a three-page effect shows 1/3, 2/3 and 3/3. The page is a view, not a saved setting and never a learn target, and returns to page one when the effect changes.", shortcut: None },
    /// The mutator's `ENV`/`GATE` key and the destination key that cycles where its LFO goes.
    MutatorEnvGate => Tip { title: "MUTATOR ENV/GATE", what: "Whether the envelope follower follows the sound's level (ENV) or switches fully on when it crosses the sensitivity threshold (GATE), shaping both the filter sweep and the VCA.", shortcut: None },
    MutatorDest => Tip { title: "MUTATOR LFO DEST", what: "Press to cycle where the LFO goes: VCF sweeps the filter cutoff, VCA swells the level for tremolo and stereo panning, and BOTH does both.", shortcut: None },
    /// One row of the sidechain card: a track the slot can listen to.
    SidechainSource => Tip { title: "SIDECHAIN SOURCE", what: "A track this compressor can listen to instead of its own sound. SELF is its own; any other row ducks this slot with that track's output, taken where the pair below the list says.", shortcut: None },
    /// The sidechain card's two mode keys: where the key is taken from the track that was picked.
    SidechainTap => Tip { title: "KEY TAP", what: "Where the key is taken from the track you picked. POST is after that track's fader, so pulling the fader down lets the duck go; PRE is before it, so the pump stays with the fader down. Either way the mute takes it away.", shortcut: None },
    MixTrackEq => Tip { title: "TRACK EQ", what: "The selected strip's own tone: LOW is a shelf under the bass, MID a bell on the boxy middle, HIGH a shelf over the bite, each 15 dB either side of flat, and ON to switch it off.", shortcut: None },
    MixGlobalEq => Tip { title: "GLOBAL EQ", what: "The rack's tone, after every return and before the master fader, so it shapes the rooms and the echoes too: LOW, MID and HIGH as the track's, and ON to switch it off.", shortcut: None },
    MixMaster => Tip { title: "MIX MASTER", what: "The whole rack's output level, after every strip and every return and before the ceiling: drag up for louder, down for quieter.", shortcut: None },
    MixClip => Tip { title: "MIX CLIP", what: "The output went over full scale before the limiter. The lamp holds briefly after a clipped block.", shortcut: None },
    Stop => Tip { title: "STOP", what: "Stops the transport where it is. Press STOP again while stopped to return to the loop start when LOOP is on, or the song start when it is off; once at the loop start, another press returns to the timeline start.", shortcut: None },
    TempoDown => Tip { title: "TEMPO -", what: "One BPM slower.", shortcut: Some("shift+down arrow: one BPM slower") },
    TempoUp => Tip { title: "TEMPO +", what: "One BPM faster.", shortcut: Some("shift+up arrow: one BPM faster") },
    Learn => Tip { title: "LEARN", what: "Teaches a control to follow a controller: click LEARN, then a face or mixer control or a PERFORMANCE action row, then move a fader, turn a knob or press a button or pad. Click LEARN again or press Shift+L to cancel; Escape closes a card first.", shortcut: Some("shift+L: toggle the learn session") },
    PerformanceNoteFocus => Tip { title: "NOTE FOCUS", what: "When on, notes from a port matching the active map play only the focused machine; when off, notes follow each device's own ports and channel.", shortcut: None },
    PerformanceRow => Tip { title: "PERFORMANCE ACTION", what: "An action with no face key. Click it to arm LEARN, then press or move a controller; click it again or press Shift+L to cancel, and Escape closes the card first.", shortcut: None },
    PerformanceTemplate => Tip { title: "CONTROLLER TEMPLATE", what: "Click to apply this shipped controller layout to the rack's performance map. It replaces the current map and marks the session unsaved.", shortcut: None },
    PerformanceClear => Tip { title: "CLEAR PERFORMANCE MAP", what: "Removes every binding, clears the template name and port match, and turns note focus off.", shortcut: None },
    PerformanceMappings => Tip { title: "MAPPINGS", what: "Lists every binding in the performance map. Re-learn an input from a controller, change a target by picking a face or mixer control, or delete one binding.", shortcut: None },
    Tooltips => Tip { title: "TOOLTIPS", what: "Turns these hover hints on and off. They are on unless you say otherwise.", shortcut: None },
    OctaveDown => Tip { title: "OCT -", what: "Moves the whole pattern an octave down. Notes below the range play as rests.", shortcut: None },
    OctaveUp => Tip { title: "OCT +", what: "Moves the whole pattern an octave up. Notes above the range play as rests.", shortcut: None },
    Shuffle => Tip { title: "SHUFFLE", what: "Pushes every second step late as the knob comes up. LEARN can give it a controller.", shortcut: None },
    Randomise => Tip { title: "NOW", what: "Generate a random pattern now: steps on the 303 and sampler, slices on the CHOPPER, hit masks on the DRUM machine, and on the roll faces a chord progression in POLY or a single-note lead line in MONO. Accents and slides stay.", shortcut: Some("shift+R: generate a random pattern now") },
    Density => Tip { title: "DENSITY", what: "How full NOW makes a pattern: sparse at the left, dense at the right. On a roll face in POLY it runs from a couple of chords up to one per grid cell; in MONO it sets how many cells hold a note; on drums it is ignored while SWAP is lit.", shortcut: None },
    Scale => Tip { title: "SCALE", what: "Which notes NOW may use, rooted on C. Turning it never changes the pattern in front of you.", shortcut: None },
    /// The top band's `KEY` picker: `OFF` or one of the twenty-four `ROOT MODE` keys. Not learnable: no
    /// `PerformanceTarget` reaches it.
    SongKey => Tip { title: "SONG KEY", what: "The song's key: OFF, or one of 24 Major/Minor keys rooted on C through B. A set key highlights its notes in the piano roll and is available to the RANDOM box's KEY toggle.", shortcut: None },
    /// The RANDOM box's `FORCE NOW` key, which stands in for the scale picker while KEY is on. The live tooltip uses
    /// this wording for every scale-bearing face and overrides it only on DRUMS/CHOPPER, which have no KEY toggle.
    ForceNow => Tip { title: "FORCE NOW", what: "Snaps every pitch in the current pattern to the nearest note in the song key, keeping timing, lengths, accents, slides, velocities and rests; the pattern is untouched until you click.", shortcut: None },
    /// The BPM readout.
    Tempo => Tip { title: "TEMPO", what: "How fast the sequencer runs, in BPM. Click it while LEARN is picking to teach a controller.", shortcut: Some("shift+up / down arrow: one BPM faster or slower") },
    Pattern => Tip { title: "PATTERN", what: "Which pattern is playing, bank and slot. Click it while LEARN is picking to teach a controller; the swap waits for the bar.", shortcut: Some("shift + left / right arrow: the previous or next pattern, at once") },
    /// The AUTOSAVE switch in the settings card: whether the session saves itself.
    Autosave => Tip { title: "AUTOSAVE", what: "Whether the session writes itself as you work. Off by default: the SAVE key and the lamp are how you know where you stand.", shortcut: None },
    /// A device's cell in the strip: put that device on the panel, or drag it to another slot.
    DeviceCell => Tip { title: "DEVICE", what: "Click: that device on the panel, with its knobs, its pattern and the step you were editing. Drag: move it to another slot in the rack.", shortcut: Some("ctrl + 1..8: the same, from the keyboard") },
    /// That cell's MUTE key.
    DeviceMute => Tip { title: "MUTE", what: "Silences that device without stopping it, so unmuting rejoins on the beat. Click toggles that device's mute without changing the other muted devices; Shift-click isolates it: it unmutes every other muted device, or clears it when it is the only one muted.", shortcut: None },
    /// That cell's SOLO key.
    DeviceSolo => Tip { title: "SOLO", what: "Hears that device and silences the others without changing their manual mutes. Click isolates that device, or clears it when it is the only one soloed; Shift-click adds it to the solo chain, or removes it from the chain when it is already in it. A soloed device plays even when muted by hand, and clearing solo restores every manual mute.", shortcut: None },
    /// That cell's keyboard-lock key.
    DeviceKeyLock => Tip { title: "KEY LOCK", what: "Notes from an open MIDI port and the computer keyboard play every device in this chain, whatever cell is selected or NOTE FOCUS says. Click isolates that device, or clears it when it is the only one locked; Shift-click adds it to the keyboard chain, or removes it from the chain when it is already in it. CTRL ONLY machines still ignore notes.", shortcut: None },
    /// That cell's automation-lock key.
    DeviceAutoLock => Tip { title: "AUTO LOCK", what: "Focused controller mappings drive every device in this chain, whatever cell is selected; explicit DEV n bindings and rack or global targets stay on their own. Click isolates that device, or clears it when it is the only one locked; Shift-click adds it to the automation chain, or removes it from the chain when it is already in it.", shortcut: None },
    /// The strip's `+`: another device in the rack.
    DeviceAdd => Tip { title: "ADD DEVICE", what: "Another machine in the rack, up to eight. Every machine, and its name, is saved with the song.", shortcut: None },
    /// The caret on the selected cell: the way into that device's card. The cell says which device is on the panel, and the
    /// caret says how to open it, which are two questions.
    DeviceCaret => Tip { title: "DEVICE CARD", what: "The device you are looking at: its name, what it hears, and the way to remove it.", shortcut: Some("F3: the same, from the keyboard") },
    /// The deck's BACK key: steps the song playhead back a bar.
    TapeBack => Tip { title: "BACK", what: "Step the song playhead back a bar.", shortcut: Some(",") },
    /// The deck's PAUSE key: silent, with the bar kept.
    TapePause => Tip { title: "PAUSE", what: "Stop the clock and keep the bar. A play carries on from the step it kept.", shortcut: Some("space") },
    /// The deck's FORWARD key: steps the song playhead forward a bar.
    TapeForward => Tip { title: "FORWARD", what: "Step the song playhead forward a bar.", shortcut: Some(".") },
    /// The deck's RECORD key: arms, cancels or ends a record pass.
    TapeRecord => Tip { title: "RECORD", what: "Arms recording into the armed clip or song target; recording begins at the next bar line. Press again or STOP to finish the pass, and UNDO REC drops the last pass.", shortcut: Some("R / F9") },
    /// The deck's PLAY key. The transport row's `RUN` is a different key with a different job, so it has its own words; the
    /// deck's STOP is the same key's job as the row's and shares its row.
    TapePlay => Tip { title: "PLAY", what: "Start the bar again from a stop, or carry on from the step a pause kept.", shortcut: Some("SPACE: play or pause, same as PLAY / PAUSE") },
    /// The deck's PANIC key: the danger key that cuts all sound now.
    Panic => Tip { title: "PANIC", what: "Stops every machine and cuts all sound immediately, including held notes and effect tails. The transport goes to STOP and Play starts a clean bar.", shortcut: None },
    /// The row's REVERSE key: this device's line, backwards, from the next bar.
    Reverse => Tip { title: "REVERSE", what: "Runs this device's line backwards. It takes effect at the next bar, so the bar keeps its own time.", shortcut: Some("shift+V: reverse this device at the next bar") },
    /// The row's GRID key: cycles this pattern's grid, and the well beside it shows which one the pattern is on.
    Grid => Tip { title: "GRID", what: "Sets this pattern's grid: sixteenths, thirty-seconds or eighth-note triplets.", shortcut: Some("shift+I: cycle this pattern's grid") },
    /// The row's TRANS -: this device down a semitone, as a performance control.
    TransposeDown => Tip { title: "TRANS -", what: "Moves this device down a semitone. A performance control: the TUNING knobs are untouched, the other devices stay put, and nothing is saved.", shortcut: None },
    /// The row's TRANS +: this device up a semitone.
    TransposeUp => Tip { title: "TRANS +", what: "Moves this device up a semitone. A performance control: the TUNING knobs are untouched, the other devices stay put, and nothing is saved.", shortcut: None },
    /// The row's COPY: the pattern on the panel onto the clipboard, as text.
    Copy => Tip { title: "COPY", what: "Copies the pattern on the panel to the clipboard as text, so it can go into another slot, another device, or another window.", shortcut: Some("CTRL+C") },
    /// The row's PASTE: whatever pattern the clipboard holds onto the pattern on the panel.
    Paste => Tip { title: "PASTE", what: "Pastes the clipboard's pattern into the pattern on the panel. A pattern is text, so this works across windows. Live only while the clipboard holds a pattern.", shortcut: Some("CTRL+V") },
    /// The drum face's seven dials, the filter picker and `HIT` — the same slots the 303 spends on its knobs and keys,
    /// carrying the selected voice's words instead of the 303's; the titles are `VOICE …` because `CUT OFF`, `RESONANCE` and
    /// `DECAY` are already the 303's knobs' names.
    DrumAttack => Tip { title: "VOICE ATTACK", what: "How fast the voice reaches full level after a hit.", shortcut: None },
    DrumDecay => Tip { title: "VOICE DECAY", what: "How fast a hit falls from its peak towards SUSTAIN.", shortcut: None },
    DrumSustain => Tip { title: "VOICE SUSTAIN", what: "The level the voice holds while its gate is open. A drum arrives at 0, so a hit falls unless you raise it.", shortcut: None },
    DrumRelease => Tip { title: "VOICE RELEASE", what: "How long the voice takes to fade once the gate closes.", shortcut: None },
    DrumCutoff => Tip { title: "VOICE CUT OFF", what: "The filter's corner, in the 303's own knob positions.", shortcut: None },
    DrumResonance => Tip { title: "VOICE RESONANCE", what: "How much the corner is emphasised.", shortcut: None },
    DrumTune => Tip { title: "VOICE TUNE", what: "The voice's pitch, in semitones either way.", shortcut: None },
    DrumFilter => Tip { title: "VOICE FILTER", what: "Which side of the voice's filter the sample passes: low, band or high.", shortcut: Some("L / B / P: pick a side") },
    DrumHit => Tip { title: "HIT", what: "Strikes the selected voice, stopped or running. Writing a step is enter.", shortcut: Some("H") },
    /// The grid row's group button: hovered and clickable, but not learnable, so no `PerformanceTarget` reaches it.
    DrumGroup => Tip { title: "GROUP", what: "Which drum group this voice chokes with: OFF leaves it alone, and a hit in a group fades the other voices in the same group. Click to cycle OFF, 1, 2, 3 and 4.", shortcut: None },
    /// The `BANKS` card's strip: the song's own save and copy, and the bank's and the rack's. The card's song key is `SAVE
    /// SONG` because the panel's `SAVE` already owns that title, and the catalogue's titles are distinct on purpose.
    SongSave => Tip { title: "SAVE SONG", what: "Writes the session's song: in place when the field names it, as a new file when it names another. A blank field keeps the song you are on.", shortcut: None },
    SongCopy => Tip { title: "SAVE A COPY", what: "Writes a second song under the field's name and leaves the one you are on where it is.", shortcut: None },
    BankSave => Tip { title: "SAVE BANK", what: "Writes the selected device's whole bank under the field's name; the bank's own name rewrites that file, and a blank field keeps it.", shortcut: None },
    RackSave => Tip { title: "SAVE RACK", what: "Writes every machine in the session under the field's name, as one rack file.", shortcut: None },
    /// The card's footer: a new song, the two doors to the file system, and the cross on a row that is a file.
    CardNew => Tip { title: "NEW SONG", what: "Throws the session away and starts from the starter phrase. Asks twice while the session is unsaved.", shortcut: None },
    SongImport => Tip { title: "IMPORT", what: "Copies a song file from your own disk into the library and loads it; a taken name lands beside, never over.", shortcut: None },
    SongExport => Tip { title: "EXPORT", what: "Writes the session out to a file you choose, in the library's own format.", shortcut: None },
    CardDelete => Tip { title: "DELETE", what: "Deletes the file this cross belongs to. Takes two clicks, because a delete has no undo.", shortcut: None },
    /// The one `CLOSE`, shared by every card: it does one thing wherever it stands.
    CardClose => Tip { title: "CLOSE", what: "Puts this card away; Escape and a click outside do the same.", shortcut: None },
    CardPrev => Tip { title: "PREV PAGE", what: "Turns the card's list back one page; the page readout says which page is up.", shortcut: None },
    CardNext => Tip { title: "NEXT PAGE", what: "Turns the card's list forward one page; the page readout says which page is up.", shortcut: None },
    /// The device card's own keys. `MUTE` is not here — mute is on the strip cell and mixer strip, and the card has no
    /// mute key.
    DeviceKind => Tip { title: "TYPE", what: "Which kind of machine this slot is. A click opens the eleven kinds; changing kind keeps the slot's number, name, colour and routing, keeps compatible patterns, converts step patterns to notes for the roll synths, and warns before clearing any pattern the new kind cannot play.", shortcut: None },
    DeviceRole => Tip { title: "ROLE", what: "Whether the machine plays notes as well as answering a controller: PLAY + CTRL, or CTRL ONLY.", shortcut: None },
    DevicePorts => Tip { title: "PORTS", what: "Which of the machine's own ports it listens on; ALL PORTS takes every one.", shortcut: None },
    DeviceChannel => Tip { title: "CHANNEL", what: "Which MIDI channel it answers: CH ANY, or one to sixteen.", shortcut: None },
    DeviceColour => Tip { title: "COLOUR", what: "The theme the device wears; a click opens the list of twenty-two.", shortcut: None },
    DeviceKit => Tip { title: "KIT", what: "The drum kit the machine plays; a click opens the kit browser.", shortcut: None },
    DeviceRemove => Tip { title: "REMOVE", what: "Takes the machine out of the rack. Asks once more before it goes.", shortcut: None },
    /// The kit browser's `IMPORT`, and the picker's one key per kind.
    KitsImport => Tip { title: "IMPORT KIT", what: "Copies a kit folder from your own disk into the library and loads it.", shortcut: None },
    PickerKind => Tip { title: "DEVICE KIND", what: "One kind per row: adds a machine of that kind to the rack, up to eight.", shortcut: None },
    EffectKind => Tip { title: "EFFECT KIND", what: "One row per effect. Picking a row makes this slot that effect and the slot keeps its three knob positions; the effect it was holding is cut, tail and all.", shortcut: None },
    /// The picker's routing key: where a slot's sound goes. A track row's card has one; the rack's has none, because the rack's
    /// two slots are fed at the master and have no channel to sit in.
    Routing => Tip { title: "ROUTING", what: "Where this slot sits. SEND runs it beside the channel: the knob is how much of the strip goes into a fully wet effect, returned at the master. INSERT puts it in the channel after the EQ and before the mute, so the fader rides it and the knob becomes its wet/dry mix. The rack's two slots only ever send.", shortcut: None },
    /// The device card's `DUPLICATE`: a second machine of the one the card is about, placed last under a name the rack makes
    /// distinct.
    DeviceDuplicate => Tip { title: "DUPLICATE", what: "A second machine of this one: the same bank, patch, kit, colour and routing, placed last under a name the rack makes distinct. Eight machines is the limit. The rack's performance map is shared, not copied.", shortcut: None },
    /// The sampler's own controls: its `ZONE` selector, the door to its patch card, and the row of two LFOs. The six tone
    /// dials beside them borrow the 303's entries, because they are the same knobs on the same atomics.
    SamplerZone => Tip { title: "ZONE", what: "Which sample of the patch a key outside its map plays. Click the well or its arrows, then the up and down keys walk the patch's zones, wrapping at the ends; they shape nothing.", shortcut: None },
    SamplerPatch => Tip { title: "PATCH", what: "The patch this machine plays. A click opens the card where you choose a bank, then one of its patches; picking one loads its samples and its six launch positions. NEW PATCH FROM A SAMPLE adds a recording of yours; every patch row has the pencil, and a factory patch's pencil copies it into Your Patches first.", shortcut: None },
    SamplerBank => Tip { title: "SAMPLER BANK", what: "Chooses which bank the sampler card lists: TakkaSampler's sixteen, the seven other factory banks (Acoustic, Electronic, Vocal, Orchestral, Percussion, Crazy and Forro), or Your Patches for the patches you made, imported or copied from a factory patch.", shortcut: None },
    FmAlgo => Tip { title: "ALGO", what: "Chooses which of the thirty-two DX7 algorithms wires the six operators together. Click the well or its arrows, then the up and down keys step through them one at a time, wrapping at the ends.", shortcut: None },
    FmPatch => Tip { title: "FM PATCH", what: "The FM voice this machine plays. A click opens the card: choose a bank, then one of its voices.", shortcut: None },
    FmBank => Tip { title: "FM BANK", what: "Chooses which bank the FM card lists: TakkaAcid, the twenty bundled banks (eight DX7 factory ROMs and twelve DX7II VRC cartridges), or a bank imported from SysEx.", shortcut: None },
    FmImportSysex => Tip { title: "IMPORT SYSEX", what: "Loads a DX7 single-voice or thirty-two-voice SysEx file from disk and adds its bank after the bundled banks.", shortcut: None },
    SamplerLfoDest => Tip { title: "LFO DEST", what: "What this LFO moves: PITCH bends the note, CUTOFF sweeps the filter, AMP swings the level like a tremolo, PAN moves the stereo position, RESO moves the filter's resonance, ENV MOD moves the filter envelope's amount, DECAY lengthens or shortens the decay, and LFO 2 moves the other LFO's rate. LFO 2 is offered on LFO 1 only. A click takes the next one.", shortcut: None },
    SamplerLfoRate => Tip { title: "LFO RATE", what: "How fast this LFO moves: a slow drift at the bottom of the travel, a shimmer at the top. It runs free unless RETRIG is set, so a note never restarts it. LFO 2 can be moved by LFO 1's LFO 2 route.", shortcut: None },
    SamplerLfoShape => Tip { title: "LFO SHAPE", what: "The shape this LFO sweeps: sine, triangle, square or saw. A click takes the next one.", shortcut: None },
    SamplerLfoDepth => Tip { title: "LFO DEPTH", what: "How far this LFO moves its destination. Each destination has its own idea of all the way: an octave either side of the pitch, four octaves of cut-off, half the level or hard left to hard right, half the resonance, env-mod or decay travel, or half LFO 2's rate travel.", shortcut: None },
    SamplerLfoRetrig => Tip { title: "RETRIG", what: "Restarts this LFO every N clock steps: at step 1 and again on steps N+1, 2N+1 and so on. OFF lets it run free; the count keeps going across pattern changes.", shortcut: None },
    SamplerLfoOn => Tip { title: "LFO ON", what: "Switches this LFO on or off. While off it outputs no modulation, whatever its depth or route; its phase keeps running, so switching it back on resumes from the same point in the cycle.", shortcut: None },
    /// The edit card: the pencil on every patch row, its keys and the zone editor's doors.
    SamplerEdit => Tip { title: "EDIT", what: "Every patch has the pencil. Opens the edit card for this patch: a factory patch is copied to Your Patches first, RENAME can name it before SAVE, and the card edits its zones' root, level and key range and trims the selected zone on its wave.", shortcut: None },
    SamplerRename => Tip { title: "RENAME", what: "Types a new name for this patch. Enter or clicking elsewhere in the card folds it into the draft; a taken name lands beside it as (2). SAVE moves the folder and document together; clicking outside or closing throws a pending rename away.", shortcut: None },
    SamplerSave => Tip { title: "SAVE PATCH", what: "Writes every edit in this card to the patch folder at once. SAVE is lit while the draft is dirty, and the card stays open clean.", shortcut: None },
    SamplerCancel => Tip { title: "CANCEL EDIT", what: "Throws away every edit in this card, removes any sample added while drafting, and restores the patch as it was saved.", shortcut: None },
    SamplerPreview => Tip { title: "PREVIEW", what: "Plays the note in the NOTE field through the published draft while held; Enter in the field does the same while held.", shortcut: None },
    SamplerAudition => Tip { title: "AUDITION", what: "Loops the selected patch's sample through the output while the headphone button is lit; a second click silences it.", shortcut: None },
    RePlayerStart => Tip { title: "START", what: "Where each note starts in the loaded sample, in seconds: all the way left plays from the beginning, all the way right starts at the sample's end. It applies to the next note and is clamped to the sample's length.", shortcut: None },
    RePlayerRepitch => Tip { title: "REPITCH", what: "When on, each key plays the sample faster or slower around C3, an octave up at C4; with STRETCH on, keys change pitch only and tempo sets duration. When off, every key plays the sample at its native speed and only TUNING and transpose move its pitch; with STRETCH on, duration still follows tempo.", shortcut: None },
    RePlayerRestart => Tip { title: "RESTART", what: "When on, every new note starts again from START and restarts the amp and filter envelopes. When off, a new note while the sample is still advancing keeps its read position and only retunes the sound.", shortcut: None },
    RePlayerSample => Tip { title: "SAMPLE", what: "The sample this machine plays. A click opens the sample card: the waveform, START, LOAD and CLOSE. NO SAMPLE means nothing is loaded; MISSING means the saved file could not be found.", shortcut: None },
    RePlayerLoad => Tip { title: "LOAD SAMPLE", what: "Chooses an audio file to play: the whole recording is imported into the sounds store, replaces this machine's sample and marks the song unsaved.", shortcut: None },
    RePlayerStartField => Tip { title: "START TIME", what: "The start offset in seconds, from zero to the sample's end. Type a value and press Enter or leave the field; an invalid or out-of-range value is refused with a notice.", shortcut: None },
    RePlayerWave => Tip { title: "SAMPLE WAVE", what: "The whole sample drawn left to right. Drag the start line to set START directly on the waveform; it clamps to the sample's length.", shortcut: None },
    ChopperBreak => Tip { title: "BREAK", what: "The break this CHOPPER slices into one section per grid step. A click opens the break card: the waveform, START and END, LOAD and CLOSE. NO BREAK means nothing is loaded; MISSING means the saved file could not be found.", shortcut: None },
    ChopperLoad => Tip { title: "LOAD BREAK", what: "Chooses an audio file to slice: the whole recording is decoded, normalised, imported into the breaks store and replaces this machine's break, marking the song unsaved.", shortcut: None },
    ChopperBanks => Tip { title: "BREAK BANKS", what: "Opens the break-bank picker: a genre dropdown over the nine bundled banks of eight breaks each, then your own imported breaks, with selecting one replacing this machine's break.", shortcut: None },
    ChopperStartField => Tip { title: "BAR START TIME", what: "Where the bar starts in the break, in seconds. Type a value and press Enter or leave the field; an invalid or out-of-range value is refused with a notice.", shortcut: None },
    ChopperEndField => Tip { title: "BAR END TIME", what: "Where the bar ends in the break, in seconds. Type a value and press Enter or leave the field; an invalid or out-of-range value is refused with a notice.", shortcut: None },
    ChopperWave => Tip { title: "BREAK WAVE", what: "The whole break drawn left to right. Drag the START and END lines to set the bar's span directly on the waveform; each clamps to the other marker and the break's length.", shortcut: None },
    ChopperSpeed => Tip { title: "SPEED", what: "How fast the slices play: HALF, NORM and DOUBLE. With STRETCH off, SPEED and the tempo repitch the break like a tape, so the note you play picks the slice rather than its pitch; with STRETCH on they change duration at the same pitch.", shortcut: None },
    ChopperStretch => Tip { title: "STRETCH", what: "STRETCH mode: SPEED and tempo change the break's duration while its pitch stays put; TRANS and TUNING shift the pitch without changing duration. The QUALITY key beside it chooses HI-Q or LIVE. Click to switch to tape-style SPEED.", shortcut: None },
    ChopperQualityHiQ => Tip { title: "HI-Q", what: "HI-Q stretch quality: the break is prepared with Signalsmith on the UI thread for the best sound, so tempo and SPEED changes apply to the next note and notes take the tape-speed fallback until the rendering is ready. Click to switch to LIVE.", shortcut: None },
    ChopperQualityLive => Tip { title: "LIVE", what: "LIVE stretch quality: each sounding voice runs the WSOLA stretch engine in the audio callback, with no pre-render or extra copy, so tempo, SPEED, TUNING, TRANS and the pitch LFO move a slice already sounding. Click to switch to HI-Q.", shortcut: None },
    SampleQualityHiQ => Tip { title: "HI-Q STRETCH", what: "HI-Q stretch quality: a spectral stretch engine per sounding voice, with the main benefit for sustained strings and pads. The performance hit is more CPU per sounding voice and reserved memory: a spectral workspace per sample-player voice (~0.6 MB each, ~6 MB for a ten-voice sampler) even while LIVE plays; short percussive one-shots may not benefit. With STRETCH off the sample plays as tape in either quality. Click to switch to LIVE.", shortcut: None },
    SampleQualityLive => Tip { title: "LIVE STRETCH", what: "LIVE stretch quality: the default and lighter-in-use WSOLA stretch engine per voice in the audio callback. The spectral workspace memory is still reserved per sample-player voice once the option exists (~0.6 MB each), so pick HI-Q when strings and pads matter more than CPU. With STRETCH off the sample plays as tape in either quality. Click to switch to HI-Q.", shortcut: None },
    SampleStretch => Tip { title: "STRETCH MODE", what: "When on, tempo sets the sample's duration while the keyboard, TUNING and transpose set its pitch, so a 1/16th sample stays a 1/16th at every tempo. The key reads TAPE while off and STRETCH while lit. The QUALITY key beside it picks LIVE or HI-Q; with STRETCH off the sample plays like tape in either quality: pitch and speed move together.", shortcut: None },
    ChopperSpeedMode => Tip { title: "SPEED MODE", what: "Tape-style SPEED mode: SPEED and the tempo repitch the break like a tape, so the note you play picks the slice rather than its pitch. Click to switch to STRETCH.", shortcut: None },
    RepeatRandom => Tip { title: "REPEAT RANDOM", what: "When on, every BARS bars re-rolls the live pattern: the CHOPPER re-chops slices by AMOUNT, the DRUM machine rolls its hit masks at DENSITY or reshuffles its voice mapping while SWAP is lit, and the 303, sampler and roll faces roll a fresh pattern from the RANDOM box's DENSITY and SCALE, chords or a lead line by the roll mode. Bars in between play unchanged. Turning it off commits the evolved pattern like a hand edit, so it saves.", shortcut: Some("shift+N: toggle REPEAT RANDOM") },
    RepeatRandomBars => Tip { title: "BARS", what: "How many bars pass between REPEAT RANDOM's rolls: one fires every bar, sixteen every sixteenth. Click the arrows to step from 1 to 16.", shortcut: None },
    ChopperAmount => Tip { title: "AMOUNT", what: "How much the RANDOM box's REPEAT RANDOM changes when it fires: at the left nothing moves, at the right every step re-rolls its slice and gate.", shortcut: None },
    ChopperReset => Tip { title: "RESET PATTERN", what: "Puts the pattern back to the whole break playing in order: slice 1 on cell 1, slice 2 on cell 2, and so on.", shortcut: None },
    BreakBank => Tip { title: "BREAK BANK", what: "Chooses which bank the break picker lists: one of the nine bundled genre banks, or your own breaks imported into the breaks store. Factory banks are read-only.", shortcut: None },
    BreakChoice => Tip { title: "BREAK CHOICE", what: "One break in the chosen bank. Clicking it loads the break's samples and bar markers into this CHOPPER and marks the song unsaved.", shortcut: None },
    BreakImport => Tip { title: "IMPORT BREAK", what: "Opens the file browser on the breaks store so an audio file can be imported, decoded, normalised and listed under your own breaks.", shortcut: None },
    SamplerAddZone => Tip { title: "ADD A ZONE", what: "Adds another recording to this patch as a new zone; the map re-lays from the roots and keeps any key split you set.", shortcut: None },
    SamplerDeleteZone => Tip { title: "DELETE ZONE", what: "Removes the selected zone from the patch document. Takes two clicks, because a delete has no undo; the WAV stays in the folder.", shortcut: None },
    SamplerDeletePatch => Tip { title: "DELETE PATCH", what: "Deletes this patch's folder and every file in it. Takes two clicks, because a delete has no undo.", shortcut: None },
    /// The zone editor's range, root and level steppers and its two AUTO keys.
    RangeLowMinus => Tip { title: "RANGE LOW -", what: "Moves the low edge of this zone's key range one key down; the previous zone shares the boundary. The first zone's low is fixed at key 0.", shortcut: None },
    RangeLowPlus => Tip { title: "RANGE LOW +", what: "Moves the low edge of this zone's key range one key up; the previous zone shares the boundary. The first zone's low is fixed at key 0.", shortcut: None },
    RangeLowAuto => Tip { title: "RANGE LOW AUTO", what: "Returns the low edge to the auto map's geometric split. The high edge's override stays where it is.", shortcut: None },
    RangeHighMinus => Tip { title: "RANGE HIGH -", what: "Moves the high edge of this zone's key range one key down; the next zone shares the boundary. The last zone's high is fixed at key 127.", shortcut: None },
    RangeHighPlus => Tip { title: "RANGE HIGH +", what: "Moves the high edge of this zone's key range one key up; the next zone shares the boundary. The last zone's high is fixed at key 127.", shortcut: None },
    RangeHighAuto => Tip { title: "RANGE HIGH AUTO", what: "Returns the high edge to the auto map's geometric split. The low edge's override stays where it is.", shortcut: None },
    RootMinus => Tip { title: "ROOT -", what: "Moves this zone's root down a semitone, keeping its measured cents; the map re-lays from the roots.", shortcut: None },
    RootPlus => Tip { title: "ROOT +", what: "Moves this zone's root up a semitone, keeping its measured cents; the map re-lays from the roots.", shortcut: None },
    RootDetect => Tip { title: "ROOT DETECT", what: "Re-measures this zone's root from its current playback region, not the whole file, and sets it; if no pitch is found the root is left unchanged.", shortcut: None },
    LevelMinus => Tip { title: "LEVEL -", what: "Lowers this zone's level by five percent.", shortcut: None },
    LevelPlus => Tip { title: "LEVEL +", what: "Raises this zone's level by five percent.", shortcut: None },
    TrimMinus => Tip { title: "TRIM -", what: "Moves the selected handle one period of the zone's own root backwards.", shortcut: None },
    TrimPlus => Tip { title: "TRIM +", what: "Moves the selected handle one period of the zone's own root forwards.", shortcut: None },
    TrimSnap => Tip { title: "SNAP", what: "Moves the selected handle to the nearest rising zero crossing within one period of the wave.", shortcut: None },
    TrimLoop => Tip { title: "LOOP", what: "Turns the sustain loop on or off. Turning it on again while the card is open restores the pair it had.", shortcut: None },
    TrimReset => Tip { title: "RESET", what: "Restores the region the import recorded for this whole file, discarding the trim.", shortcut: None },
    TrimMash => Tip { title: "MASH", what: "Rolls a new random start, end and sustain loop across this recording, turning the loop on or off, and keeping a substantial span that begins in the body so the sample still sounds.", shortcut: None },
    NormaliseStd => Tip { title: "NORM STD", what: "Peak-normalises the stored sample to 0.89 in place: the selected zone of a sampler patch, or the whole RE-PLAYER sound, with no copy or rename.", shortcut: None },
    NormaliseMax => Tip { title: "NORM MAX", what: "Peak-normalises to 0.89 then lifts a quiet body to an RMS of 0.25 under that ceiling, rewriting the stored sample in place: the selected zone, or the whole RE-PLAYER sound, with no copy or rename.", shortcut: None },
    TrimStart => Tip { title: "TRIM START", what: "Selects the region's start handle; drag it on the wave, step it, or type its time in seconds.", shortcut: None },
    TrimEnd => Tip { title: "TRIM END", what: "Selects the region's end handle; drag it on the wave, step it, or type its time in seconds.", shortcut: None },
    TrimSustainStart => Tip { title: "SUSTAIN START", what: "Selects the sustain loop's start handle; drag it on the wave, step it, or type its time in seconds. Turn LOOP on first.", shortcut: None },
    TrimSustainEnd => Tip { title: "SUSTAIN END", what: "Selects the sustain loop's end handle; drag it on the wave, step it, or type its time in seconds. Turn LOOP on first.", shortcut: None },
    /// The song timeline face and its controls.
    Timeline => Tip { title: "TIMELINE", what: "Opens the timeline view: lanes of one-bar pattern clips over bars, with a ruler, loop region and playhead.", shortcut: Some("shift+Q: toggle the timeline view") },
    TimelineSource => Tip { title: "TIMELINE SOURCE", what: "Chooses what PLAY runs: PATTERN plays the bank patterns, SONG plays the arrangement.", shortcut: Some("Ctrl+P: toggle PATTERN and SONG") },
    TimelineLoop => Tip { title: "TIMELINE LOOP", what: "Loops the loop region while the SONG source plays. Drag the loop handles on the bar ruler to set its start and end.", shortcut: Some("Ctrl+L: toggle the loop") },
    TimelineSeek => Tip { title: "SEEK", what: "Click the bar ruler to move the song playhead to that bar. Drag the two loop handles on the ruler to set the loop region.", shortcut: None },
    TimelineClip => Tip { title: "TIMELINE CLIP", what: "A one-bar pattern placed on a lane. Drag it to move it, drag its right edge to repeat it, or DELETE the selected clip.", shortcut: None },
    TimelineDelete => Tip { title: "DELETE CLIP", what: "Removes the selected clip from its lane. The bank pattern it links to stays where it is.", shortcut: Some("Ctrl+B: delete the selected clip") },
    TimelinePlace => Tip { title: "PLACE CLIP", what: "Places the selected device's current bank pattern as a one-bar clip at the selected bar on the timeline.", shortcut: Some("Ctrl+G: place the selected pattern") },
    TimelineEdit => Tip { title: "EDIT BAR", what: "Opens the selected bar in the machine's own editor; left and right move to another covered bar.", shortcut: Some("Ctrl+E or double-click: open the selected bar") },
    TimelineFollow => Tip { title: "FOLLOW", what: "Keeps the playing bar in view while the song plays; the view pages when the playhead leaves the window.", shortcut: Some("Ctrl+F: toggle FOLLOW") },
    TimelineSplit => Tip { title: "SPLIT CLIP", what: "Splits the selected clip at the selected bar into two placements sharing its pattern.", shortcut: Some("Ctrl+T: split the selected clip") },
    TimelineDuplicate => Tip { title: "DUPLICATE CLIP", what: "Copies the selected clip at its immediate end, or refuses when that bar is occupied.", shortcut: Some("Ctrl+D: duplicate the selected clip") },
    TimelineMakeUnique => Tip { title: "MAKE UNIQUE", what: "Gives the selected bar its own owned copy so editing it leaves linked or repeated bars alone.", shortcut: Some("Ctrl+M: make the selected clip unique") },
    TimelineCapture => Tip { title: "CAPTURE PATTERN", what: "Writes the selected bar's pattern into the device's selected bank slot.", shortcut: Some("Ctrl+K: capture the selected bar's pattern") },
    TimelineUndoEdit => Tip { title: "UNDO EDIT", what: "Undoes the last timeline or bar edit.", shortcut: Some("Ctrl+Z: undo the last timeline or bar edit") },
    TimelineBack => Tip { title: "BACK TO TIMELINE", what: "Returns from the bar editor to the timeline view, keeping the selection and scroll.", shortcut: Some("Escape") },
    TimelineClipEnv => Tip { title: "CLIP ENVELOPE", what: "Opens or edits the selected bar clip's one-bar looping automation envelopes in pattern and song playback.", shortcut: Some("Ctrl+J: toggle the clip envelope view") },
    TimelineSnap => Tip { title: "AUTO SNAP", what: "Snaps automation point edits and record points to sixteenth-note ticks; off allows any tick.", shortcut: Some("Ctrl+N: toggle AUTO SNAP") },
    TimelineAutoMode => Tip { title: "AUTO MODE", what: "Chooses TOUCH: notes return to the lane after release; or LATCH: the last value holds.", shortcut: Some("Ctrl+H: switch TOUCH and LATCH") },
    TimelineAutomation => Tip { title: "AUTOMATION LANE", what: "Opens the target picker or edits a lane's points and switches.", shortcut: Some("Ctrl+A: open the lane picker") },
    TimelineRackAuto => Tip { title: "RACK AUTO ARM", what: "Arms the RACK automation row for recording master and rack effect moves.", shortcut: None },
    TimelineCurve => Tip { title: "CURVE", what: "Cycles the selected automation point's curve between HOLD, LINEAR and SMOOTH.", shortcut: None },
    TimelineDeletePoint => Tip { title: "DELETE POINT", what: "Removes the selected automation point from its lane.", shortcut: None },
    TimelineAutoMax => Tip { title: "TIMELINE AUTOMATION MAX", what: "Maximises the automation strip over the device lanes for a taller lane list and curve editor; press again to restore the strip.", shortcut: None },
    TimelineTrack => Tip { title: "AUTOMATION TRACK", what: "Cycles the automation editor through the tracks that have automation lanes, then the RACK row; press again to move to the next owner.", shortcut: None },
    RecordClip => Tip { title: "CLIP RECORD TARGET", what: "Arms recording into each armed track's selected bank pattern, folded to its one bar.", shortcut: Some("Ctrl+I: toggle the CLIP record target") },
    RecordSong => Tip { title: "SONG RECORD TARGET", what: "RECORD captures the arrangement timeline; the pattern plays wherever the timeline is empty", shortcut: Some("Ctrl+O: toggle the SONG record target") },
    RecordMode => Tip { title: "RECORD MODE", what: "Cycles OVERDUB and REPLACE for the next record pass. Replace replaces notes in a bar when it is touched (and clears a clip target on its first event); a pass that writes nothing changes nothing.", shortcut: Some("Ctrl+R: cycle OVERDUB and REPLACE") },
    UndoRecord => Tip { title: "UNDO REC", what: "Drops the last recorded pass, notes and automation together; during a pass it cancels the pass. A manual edit clears this stack.", shortcut: Some("Ctrl+U or Ctrl+Backspace: undo the last recorded pass") },
    RecordNoteArm => Tip { title: "RECORD NOTE ARM", what: "Arms this track to record notes into the clip or song target.", shortcut: Some("Shift+F9") },
    RecordAutoArm => Tip { title: "RECORD AUTO ARM", what: "Arms this track to record automation alongside notes.", shortcut: Some("Ctrl+Shift+F9") },
    AmpAttack => Tip { title: "AMP ATTACK", what: "How long the amp envelope takes to rise from silence to full level after a note starts.", shortcut: None },
    AmpDecay => Tip { title: "AMP DECAY", what: "How long the amp envelope takes to fall from its peak to the sustain level.", shortcut: None },
    AmpSustain => Tip { title: "AMP SUSTAIN", what: "The level the amp envelope holds while a note is held, as a percentage of full level.", shortcut: None },
    AmpRelease => Tip { title: "AMP RELEASE", what: "How long the amp envelope takes to fade to silence after a note is released.", shortcut: None },
    /// The JUNIOR face's own controls. Every title is `JUNIOR ...` because the 303's `CUT OFF`, `RESONANCE` and `DECAY`
    /// are the ladder's and the JUNIOR's filter is not, so the catalogue cannot share those words.
    JuniorPwm => Tip { title: "JUNIOR PWM", what: "The DCO pulse's width: how far the PULSE wave sits from a square, which changes its tone.", shortcut: None },
    JuniorSub => Tip { title: "JUNIOR SUB", what: "How much of the sub-oscillator, one octave below the note, is mixed in for weight.", shortcut: None },
    JuniorNoise => Tip { title: "JUNIOR NOISE", what: "How much white noise is mixed into the oscillator: at the top it is a hiss instead of a pitch.", shortcut: None },
    JuniorCutoff => Tip { title: "JUNIOR CUT OFF", what: "Where the JUNIOR's low-pass filter starts to close: low is dark and muffled, high is open.", shortcut: None },
    JuniorRes => Tip { title: "JUNIOR RES", what: "How hard the filter rings at its cut-off. High values whistle and thin the bass.", shortcut: None },
    JuniorEnv => Tip { title: "JUNIOR ENV", what: "How far the envelope sweeps the filter's cut-off on every note.", shortcut: None },
    JuniorLfoRate => Tip { title: "JUNIOR RATE", what: "How fast the patch's LFO moves; it bends the pitch and the filter together.", shortcut: None },
    JuniorLfoDelay => Tip { title: "JUNIOR DELAY", what: "How long after a note starts the LFO fades in: short for immediate vibrato, long for a swell.", shortcut: None },
    JuniorToDco => Tip { title: "JUNIOR TO DCO", what: "How far the LFO bends the oscillator's pitch.", shortcut: None },
    JuniorToVcf => Tip { title: "JUNIOR TO VCF", what: "How far the LFO sweeps the filter's cut-off.", shortcut: None },
    JuniorKeyTrack => Tip { title: "JUNIOR KEY TRACK", what: "How much the filter's cut-off follows the keyboard, so high notes stay as bright as low ones.", shortcut: None },
    JuniorLevel => Tip { title: "JUNIOR LEVEL", what: "The JUNIOR's VCA level: how loud the patch speaks before the strip fader.", shortcut: None },
    JuniorWave => Tip { title: "JUNIOR WAVE", what: "Chooses the oscillator's waveform, SAW or PULSE. Click the well or its arrows, then the up and down keys step through them, wrapping at the ends.", shortcut: None },
    JuniorChorus => Tip { title: "JUNIOR CHORUS", what: "Switches the JUNIOR's stereo chorus: CHORUS I or CHORUS II adds a slow shimmer, and clicking the lit key again turns it off.", shortcut: None },
    JuniorPatch => Tip { title: "JUNIOR PATCH", what: "The JUNIOR patch this machine plays. A click opens the card: choose a bank, then one of its voices.", shortcut: None },
    JuniorBank => Tip { title: "JUNIOR BANK", what: "Chooses which bank the JUNIOR card lists: TakkaJunior, the self-authored starter bank, or a bank imported from SysEx.", shortcut: None },
    JuniorImportSysex => Tip { title: "JUNIOR IMPORT SYSEX", what: "Loads a Juno-106 single-patch or librarian SysEx file from disk and adds its bank after the starter bank.", shortcut: None },
    /// The TEXZY face's own controls: its `ALGO` selector, the patch heading and its card. The six dials borrow the 303's
    /// entries, because they are the same knobs on the same atomics.
    TexzyAlgo => Tip { title: "TEXZY ALGO", what: "Chooses which of the eight TEXZY algorithms wires the four operators together. Click the well or its arrows, then the up and down keys step through them one at a time, wrapping at the ends.", shortcut: None },
    TexzyPatch => Tip { title: "TEXZY PATCH", what: "The TEXZY voice this machine plays. A click opens the card: choose a bank, then one of its voices.", shortcut: None },
    TexzyBank => Tip { title: "TEXZY BANK", what: "Chooses which bank the TEXZY card lists: TakkaTexzy, the self-authored starter bank, or a bank imported from SysEx.", shortcut: None },
    TexzyImportSysex => Tip { title: "TEXZY IMPORT SYSEX", what: "Loads a TX81Z SysEx file from disk and adds its bank after the starter bank.", shortcut: None },
    /// The CEAZY face's own controls: four dials, nine pickers, four keys, the patch heading and its card. Every title
    /// is `CEAZY ...` because none of these controls is the 303's, so the catalogue cannot share its words.
    CeazyVibRate => Tip { title: "CEAZY VIB RATE", what: "How fast the vibrato moves the pitch: slow at the left, a fast waver at the right.", shortcut: None },
    CeazyVibDepth => Tip { title: "CEAZY VIB DEPTH", what: "How far the vibrato bends the pitch: off at the left, a wide waver at the right.", shortcut: None },
    CeazyVibDelay => Tip { title: "CEAZY VIB DELAY", what: "How long after a note starts the vibrato fades in: short for immediate vibrato, long for a late swell.", shortcut: None },
    CeazyVibWave => Tip { title: "CEAZY VIB WAVE", what: "Chooses the vibrato's shape: triangle, saw up, saw down or square. Click the well or its arrows, then up and down step through them, wrapping at the ends; audible when VIB DEPTH is above zero.", shortcut: None },
    CeazyDcaKey => Tip { title: "CEAZY DCA KEY", what: "Chooses how much the active line's DCA envelope speeds up on higher notes, 0 to 9: line 2 in mode 2, otherwise line 1. Click the well or its arrows, then up and down step through them, wrapping at the ends.", shortcut: None },
    CeazyDcwKey => Tip { title: "CEAZY DCW KEY", what: "Chooses how much the active line's DCW phase bend follows the keyboard, 0 to 9: line 2 in mode 2, otherwise line 1. Click the well or its arrows, then up and down step through them, wrapping at the ends.", shortcut: None },
    CeazyWave1 => Tip { title: "CEAZY WAVE 1", what: "Line 1's waveform: saw, square, pulse, double sine, saw pulse or one of the three resonances. Click the well or its arrows to step through them, wrapping at the ends.", shortcut: None },
    CeazyWave2 => Tip { title: "CEAZY WAVE 2", what: "Line 2's waveform: the same eight choices as line 1, heard in the paired line modes. Click the well or its arrows to step through them, wrapping at the ends.", shortcut: None },
    CeazyOctave => Tip { title: "CEAZY OCTAVE", what: "Shifts the whole voice one octave down, off or up. Click the well or its arrows to step through them, wrapping at the ends.", shortcut: None },
    CeazyDetuneOct => Tip { title: "CEAZY DETUNE OCT", what: "Detunes the paired line by whole octaves, from none up to three. Click the well or its arrows to step through them, wrapping at the ends.", shortcut: None },
    CeazyDetuneNote => Tip { title: "CEAZY DETUNE NOTE", what: "Detunes the paired line by semitones within its octave, from 0 to 11. Click the well or its arrows to step through them, wrapping at the ends.", shortcut: None },
    CeazyDetuneFine => Tip { title: "CEAZY DETUNE FINE", what: "Fine detune for the paired line, in 1/60-semitone steps up to a full semitone.", shortcut: None },
    CeazyLine => Tip { title: "CEAZY LINE", what: "Chooses which lines play: 1, 2, 1+1' (line 1 with a detuned copy) or 1+2' (line 1 with detuned line 2). Click the well or its arrows, then up and down step through them, wrapping at the ends.", shortcut: None },
    CeazyRing => Tip { title: "CEAZY RING", what: "Turns ring modulation on or off. The key lights while RING is stored; it is heard only in the paired line modes and never switches LINE.", shortcut: None },
    CeazyNoise => Tip { title: "CEAZY NOISE", what: "Turns noise modulation on or off. The key lights while NOISE is stored; it is heard only in the paired line modes and never switches LINE.", shortcut: None },
    CeazyDetuneDown => Tip { title: "CEAZY DETUNE DOWN", what: "Detunes the paired line downwards; clicking DOWN lights it and turns UP off.", shortcut: None },
    CeazyDetuneUp => Tip { title: "CEAZY DETUNE UP", what: "Detunes the paired line upwards; clicking UP lights it and turns DOWN off.", shortcut: None },
    CeazyPatch => Tip { title: "CEAZY PATCH", what: "The CEAZY voice this machine plays. A click opens the card: choose a bank, then one of its voices.", shortcut: None },
    CeazyBank => Tip { title: "CEAZY BANK", what: "Chooses which bank the CEAZY card lists: TakkaCeazy, the ten bundled SynthLib banks, or a bank imported from SysEx.", shortcut: None },
    CeazyImportSysex => Tip { title: "CEAZY IMPORT SYSEX", what: "Loads a Casio CZ SysEx file from disk and adds its bank after the bundled banks.", shortcut: None },
    /// The CORGY face's own controls: seven dials, six pickers, four keys, the patch heading and its card. Every title
    /// is `CORGY ...` because none of these controls is the 303's, so the catalogue cannot share its words.
    CorgyCutoff => Tip { title: "CORGY CUTOFF", what: "Where OSC1's non-resonant low-pass filter starts to close: low is dark and muffled, high is open.", shortcut: None },
    CorgyVdfEg => Tip { title: "CORGY VDF EG", what: "How far OSC1's filter envelope sweeps the cutoff on every note.", shortcut: None },
    CorgyKeyTrack => Tip { title: "CORGY KEY TRACK", what: "How much OSC1's cutoff follows the keyboard: negative closes high notes, positive keeps them bright.", shortcut: None },
    CorgyVelSens => Tip { title: "CORGY VEL SENS", what: "How much playing velocity changes OSC1's loudness: negative softens hard notes, positive lifts them.", shortcut: None },
    CorgyPitchMg => Tip { title: "CORGY P MG INT", what: "How far the pitch modulation generator bends the oscillators: off at the left, wide vibrato at the right.", shortcut: None },
    CorgyVdfMg => Tip { title: "CORGY V MG INT", what: "How far the filter modulation generator sweeps the cutoff: off at the left, a deep wobble at the right.", shortcut: None },
    CorgyDetune => Tip { title: "CORGY DETUNE", what: "Detunes OSC2 against OSC1 in cents, from 50 cents flat through zero to 50 cents sharp; heard in DOUBLE mode.", shortcut: None },
    CorgyMode => Tip { title: "CORGY MODE", what: "Chooses SINGLE or DOUBLE oscillator mode: SINGLE plays OSC1 alone with sixteen voices, DOUBLE layers OSC2 with eight. Click the arrows or well to step, wrapping at the ends.", shortcut: None },
    CorgyOsc1 => Tip { title: "CORGY OSC 1", what: "Chooses OSC1's multisound from the sample bank. Click the arrows or well to step through the sounds, wrapping at the ends.", shortcut: None },
    CorgyOsc2 => Tip { title: "CORGY OSC 2", what: "Chooses OSC2's multisound from the sample bank, heard in DOUBLE mode. Click the arrows or well to step through the sounds, wrapping at the ends.", shortcut: None },
    CorgyInterval => Tip { title: "CORGY INTERVAL", what: "Shifts OSC2's pitch against OSC1 in semitones, from an octave down through unison to an octave up, wrapping at the ends.", shortcut: None },
    CorgyOct1 => Tip { title: "CORGY OCT 1", what: "Sets OSC1's octave to 16, 8 or 4 foot. Click the arrows or well to step through them, wrapping at the ends.", shortcut: None },
    CorgyOct2 => Tip { title: "CORGY OCT 2", what: "Sets OSC2's octave to 16, 8 or 4 foot, heard in DOUBLE mode. Click the arrows or well to step through them, wrapping at the ends.", shortcut: None },
    CorgyMono => Tip { title: "CORGY MONO", what: "Switches the voice assignment to MONO: one note at a time, last-note priority. The key lights while MONO is on.", shortcut: None },
    CorgyHold => Tip { title: "CORGY HOLD", what: "Keeps note-offs from releasing notes until PANIC clears them. The key lights while HOLD is on.", shortcut: None },
    CorgyPitchSync => Tip { title: "CORGY P SYNC", what: "Restarts the pitch modulation generator on each new note. The key lights while key sync is on.", shortcut: None },
    CorgyVdfSync => Tip { title: "CORGY V SYNC", what: "Restarts the filter modulation generator on each new note. The key lights while key sync is on.", shortcut: None },
    CorgyPatch => Tip { title: "CORGY PATCH", what: "The CORGY voice this machine plays. A click opens the card: choose a bank, then one of its voices.", shortcut: None },
    CorgyBank => Tip { title: "CORGY BANK", what: "Chooses which bank the CORGY card lists: TakkaCorgy, the self-authored starter bank, or a bank imported from SysEx.", shortcut: None },
    CorgyImportSysex => Tip { title: "CORGY IMPORT SYSEX", what: "Loads a Korg M1-style program SysEx file from disk and adds its bank after the starter bank; independent and not affiliated with Korg.", shortcut: None },
}

impl Control {
    pub fn for_knob(knob: crate::knobs::Knob) -> Control {
        use crate::knobs::Knob;

        match knob {
            Knob::Waveform => Control::Waveform,
            Knob::Tuning => Control::Tuning,
            Knob::Cutoff => Control::Cutoff,
            Knob::Resonance => Control::Resonance,
            Knob::EnvMod => Control::EnvMod,
            Knob::Decay => Control::Decay,
            Knob::Accent => Control::Accent,
        }
    }

    /// The help for one of the Junior's twelve dials, beside [`Control::for_knob`] and for its reason: the catalogue names no
    /// view type, and the arms are written out so a dial added to the face fails to compile here.
    pub fn for_junior_knob(knob: crate::junior_knobs::JuniorKnob) -> Control {
        use crate::junior_knobs::JuniorKnob;

        match knob {
            JuniorKnob::Pwm => Control::JuniorPwm,
            JuniorKnob::Sub => Control::JuniorSub,
            JuniorKnob::Noise => Control::JuniorNoise,
            JuniorKnob::Cutoff => Control::JuniorCutoff,
            JuniorKnob::Res => Control::JuniorRes,
            JuniorKnob::Env => Control::JuniorEnv,
            JuniorKnob::LfoRate => Control::JuniorLfoRate,
            JuniorKnob::LfoDelay => Control::JuniorLfoDelay,
            JuniorKnob::ToDco => Control::JuniorToDco,
            JuniorKnob::ToVcf => Control::JuniorToVcf,
            JuniorKnob::KeyTrack => Control::JuniorKeyTrack,
            JuniorKnob::Level => Control::JuniorLevel,
        }
    }

    /// The help for one of the CEAZY's four dials, beside [`Control::for_knob`] and for its reason: the catalogue names
    /// no view type, and the arms are written out so a dial added to the face fails to compile here.
    pub fn for_ceazy_knob(knob: crate::ceazy_knobs::CeazyKnob) -> Control {
        use crate::ceazy_knobs::CeazyKnob;

        match knob {
            CeazyKnob::VibRate => Control::CeazyVibRate,
            CeazyKnob::VibDepth => Control::CeazyVibDepth,
            CeazyKnob::VibDelay => Control::CeazyVibDelay,
            CeazyKnob::DetuneFine => Control::CeazyDetuneFine,
        }
    }

    /// The help for one of the CEAZY's nine pickers, written out for the same reason as the dials.
    pub fn for_ceazy_picker(picker: crate::ceazy_knobs::CeazyPicker) -> Control {
        use crate::ceazy_knobs::CeazyPicker;

        match picker {
            CeazyPicker::VibWave => Control::CeazyVibWave,
            CeazyPicker::DcaKey => Control::CeazyDcaKey,
            CeazyPicker::DcwKey => Control::CeazyDcwKey,
            CeazyPicker::Line => Control::CeazyLine,
            CeazyPicker::Wave1 => Control::CeazyWave1,
            CeazyPicker::Wave2 => Control::CeazyWave2,
            CeazyPicker::Octave => Control::CeazyOctave,
            CeazyPicker::DetuneOct => Control::CeazyDetuneOct,
            CeazyPicker::DetuneNote => Control::CeazyDetuneNote,
        }
    }

    /// The help for one of the CEAZY's four box keys, written out for the same reason as the dials.
    pub fn for_ceazy_key(key: crate::ceazy_knobs::CeazyKey) -> Control {
        use crate::ceazy_knobs::CeazyKey;

        match key {
            CeazyKey::Ring => Control::CeazyRing,
            CeazyKey::Noise => Control::CeazyNoise,
            CeazyKey::DetuneDown => Control::CeazyDetuneDown,
            CeazyKey::DetuneUp => Control::CeazyDetuneUp,
        }
    }

    /// The help for one of the CORGY's seven dials, written out for the same reason as the CEAZY dials.
    pub fn for_corgy_knob(knob: crate::corgy_knobs::CorgyKnob) -> Control {
        use crate::corgy_knobs::CorgyKnob;

        match knob {
            CorgyKnob::Cutoff => Control::CorgyCutoff,
            CorgyKnob::VdfEg => Control::CorgyVdfEg,
            CorgyKnob::KeyTrack => Control::CorgyKeyTrack,
            CorgyKnob::VelSens => Control::CorgyVelSens,
            CorgyKnob::PitchMg => Control::CorgyPitchMg,
            CorgyKnob::VdfMg => Control::CorgyVdfMg,
            CorgyKnob::Detune => Control::CorgyDetune,
        }
    }

    /// The help for one of the CORGY's six pickers, written out for the same reason as the dials.
    pub fn for_corgy_picker(picker: crate::corgy_knobs::CorgyPicker) -> Control {
        use crate::corgy_knobs::CorgyPicker;

        match picker {
            CorgyPicker::Mode => Control::CorgyMode,
            CorgyPicker::Osc1 => Control::CorgyOsc1,
            CorgyPicker::Osc2 => Control::CorgyOsc2,
            CorgyPicker::Interval => Control::CorgyInterval,
            CorgyPicker::Oct1 => Control::CorgyOct1,
            CorgyPicker::Oct2 => Control::CorgyOct2,
        }
    }

    /// The help for one of the CORGY's four box keys, written out for the same reason as the dials.
    pub fn for_corgy_key(key: crate::corgy_knobs::CorgyKey) -> Control {
        use crate::corgy_knobs::CorgyKey;

        match key {
            CorgyKey::Mono => Control::CorgyMono,
            CorgyKey::Hold => Control::CorgyHold,
            CorgyKey::PitchSync => Control::CorgyPitchSync,
            CorgyKey::VdfSync => Control::CorgyVdfSync,
        }
    }

    /// The help for one of the drum face's dials, beside [`Control::for_knob`] and for its reason: the catalogue names no view
    /// type, and the arms are written out so a dial added to the face fails to compile here.
    pub fn for_dial(dial: crate::ui::drum_panel::Dial) -> Control {
        use crate::ui::drum_panel::Dial;

        match dial {
            Dial::Attack => Control::DrumAttack,
            Dial::Decay => Control::DrumDecay,
            Dial::Sustain => Control::DrumSustain,
            Dial::Release => Control::DrumRelease,
            Dial::Cutoff => Control::DrumCutoff,
            Dial::Resonance => Control::DrumResonance,
            Dial::Tune => Control::DrumTune,
        }
    }

    /// The help for one of the drum face's keys: the filter picker and `HIT` each have their own words.
    pub fn for_drum_key(key: crate::ui::drum_panel::DrumKey) -> Control {
        use crate::ui::drum_panel::DrumKey;

        match key {
            DrumKey::Filter => Control::DrumFilter,
            DrumKey::Hit => Control::DrumHit,
        }
    }

    /// The help for one of the `BANKS` card's strip keys. Beside [`Control::for_knob`] and for its reason: the catalogue names
    /// no view type, and the arms are written out so a fourth kind fails to compile here. `SAVE A COPY` is not a strip key —
    /// it is the song's strip only — so the card asks for it by name; a demo has no file of its own, so its strip is the
    /// song's and it answers with the song's help.
    pub fn for_door(kind: crate::ui::banks::Kind) -> Control {
        use crate::ui::banks::Kind;

        match kind {
            Kind::Song | Kind::Demo => Control::SongSave,
            Kind::Bank => Control::BankSave,
            Kind::Rack => Control::RackSave,
        }
    }
}

/// The help for `control`, or nothing at all when the player has turned the hints off.
///
/// `wants_help` rather than `&PanelState`: the settings card is painted with the two flags it needs, not with the whole
/// panel, and its two switches are the controls the deleted TIPS and AUTO keys were. One mapping, `Control::tip`, serves
/// every surface.
pub fn text_for(wants_help: bool, control: Control) -> Option<String> {
    text_with(wants_help, control, None)
}

/// The same text with one computed line after the sentence that says what the control does and before its key: the fact only
/// the surface that draws the control can know — which document a key would write, or which file it would delete. `None` and
/// an empty line say the same thing, so a caller with nothing to add leaves no blank line.
pub fn text_with(wants_help: bool, control: Control, detail: Option<&str>) -> Option<String> {
    wants_help.then(|| control.tip().text_with(detail))
}

/// Attach a control's help to its response, if the player wants help.
///
/// `Response::on_hover_text` is egui's own tooltip, so the hint appears after the usual hover delay, stays out of the
/// drag's way, and follows the panel's scale.
pub fn hover(response: &Response, wants_help: bool, control: Control) {
    hover_with(response, wants_help, control, None);
}

/// Attach a computed tip's help to its response, if the player wants help: for controls whose words depend on the
/// device or on a mode rather than on the one static catalogue entry.
pub fn hover_tip(response: &Response, wants_help: bool, tip: Tip) {
    hover_tip_with(response, wants_help, tip, None);
}

/// The same, with one computed line — see [`Tip::text_with`].
pub fn hover_tip_with(response: &Response, wants_help: bool, tip: Tip, detail: Option<&str>) {
    if wants_help {
        response.clone().on_hover_text(tip.text_with(detail));
    }
}

/// Attach a computed tip's help with a surface detail line and its current value on a `Value: ...` line. Nothing is
/// formatted when help is off.
pub fn hover_tip_with_value(
    response: &Response,
    wants_help: bool,
    tip: Tip,
    detail: Option<&str>,
    value: impl FnOnce() -> String,
) {
    if !wants_help {
        return;
    }
    let line = format!("Value: {}", value());
    let combined = match detail.filter(|line| !line.is_empty()) {
        Some(detail) => format!("{detail}\n{line}"),
        None => line,
    };
    response
        .clone()
        .on_hover_text(tip.text_with(Some(&combined)));
}

fn now_tip(what: &'static str) -> Tip {
    Tip {
        title: "NOW",
        what,
        shortcut: Control::Randomise.tip().shortcut,
    }
}

fn density_tip(what: &'static str) -> Tip {
    Tip {
        title: "DENSITY",
        what,
        shortcut: Control::Density.tip().shortcut,
    }
}

fn scale_tip(what: &'static str) -> Tip {
    Tip {
        title: "SCALE",
        what,
        shortcut: Control::Scale.tip().shortcut,
    }
}

fn repeat_tip(what: &'static str) -> Tip {
    Tip {
        title: "REPEAT RANDOM",
        what,
        shortcut: Control::RepeatRandom.tip().shortcut,
    }
}

/// The `NOW` key's words for `kind` in `mode`: steps, slices, a chord progression or a single-note lead line.
pub fn random_now_tip(kind: DeviceKind, mode: RandomMode) -> Tip {
    let what = match kind.pattern_language() {
        PatternLanguage::Steps => {
            "Generate a random step pattern now: which steps sound and what note each plays, in the SCALE's notes (or the song key while KEY is on). Accents and slides stay."
        }
        PatternLanguage::Slices => {
            "Generate a random slice pattern now: which cells trigger a slice and which slice each plays, as full as DENSITY says. Accents and slides stay."
        }
        PatternLanguage::Notes => match mode {
            RandomMode::Poly => {
                "Generate a chord progression now: fresh chords in the SCALE's notes (or the song key while KEY is on), up to one chord per grid cell at full DENSITY. Accents and slides stay."
            }
            RandomMode::Mono => {
                "Generate a single-note lead line now: one note per cell at most, in the SCALE's notes (or the song key while KEY is on), as full as DENSITY says. Accents and slides stay."
            }
        },
        PatternLanguage::Hits => {
            "Generate a random drum hit pattern now: every voice has DENSITY's chance to strike each step, and accents on surviving hits stay. With SWAP lit, NOW reshuffles the voice mapping instead and leaves the pattern alone."
        }
    };
    now_tip(what)
}

/// The `DENSITY` dial's words for `kind` in `mode`: how full the roll is, what full means on that face.
pub fn random_density_tip(kind: DeviceKind, mode: RandomMode) -> Tip {
    let what = match kind.pattern_language() {
        PatternLanguage::Steps => {
            "How full NOW makes a step pattern: sparse at the left, dense at the right; 0 leaves one guaranteed step and 100% sounds every step."
        }
        PatternLanguage::Slices => {
            "How full NOW and REPEAT RANDOM make a slice pattern: sparse at the left, dense at the right; 0 leaves one guaranteed slice and 100% triggers every cell."
        }
        PatternLanguage::Notes => match mode {
            RandomMode::Poly => {
                "How full NOW makes a chord progression in POLY: sparse at the left, dense at the right. Low settings give 2 or 4 chords; from there the count climbs to one chord per grid cell at 100%."
            }
            RandomMode::Mono => {
                "How full NOW makes a single-note lead line in MONO: sparse at the left, dense at the right; 0 leaves one guaranteed note and 100% puts a note on every grid cell."
            }
        },
        PatternLanguage::Hits => {
            "How full NOW and REPEAT RANDOM make a drum hit pattern: sparse at the left, dense at the right; 0 leaves one guaranteed KICK on step 1 and 100% strikes every voice on every step. Ignored while SWAP is lit."
        }
    };
    density_tip(what)
}

/// The `SCALE` dial's words for `kind` in `mode`: which notes the roll may use.
pub fn random_scale_tip(kind: DeviceKind, mode: RandomMode) -> Tip {
    let what = match kind.pattern_language() {
        PatternLanguage::Steps => {
            "Which notes NOW may use for the step line, rooted on C. Turning it never changes the pattern in front of you."
        }
        PatternLanguage::Slices => {
            "The CHOPPER has no SCALE dial: its RANDOM box's third cell holds AMOUNT."
        }
        PatternLanguage::Notes => match mode {
            RandomMode::Poly => {
                "Which notes NOW may use for the chord progression, rooted on C. Turning it never changes the pattern in front of you."
            }
            RandomMode::Mono => {
                "Which notes NOW may use for the single-note lead line, rooted on C. Turning it never changes the pattern in front of you."
            }
        },
        PatternLanguage::Hits => {
            "The DRUM machine has no SCALE: its RANDOM box's third cell holds SWAP instead."
        }
    };
    scale_tip(what)
}

/// The RANDOM box's `KEY` toggle's words: whether a song key is chosen, and whether following is on.
pub fn force_key_tip(active: bool, key_available: bool) -> Tip {
    let what = match (key_available, active) {
        (false, _) => {
            "Choose KEY in the top band first: this machine can follow the song key only while one is set."
        }
        (true, false) => {
            "Follow the song key: while KEY is on, NOW and REPEAT RANDOM roll in the song key, played notes follow it, and the SCALE picker is replaced by FORCE NOW."
        }
        (true, true) => {
            "KEY is on: NOW and REPEAT RANDOM roll in the song key, played notes follow it, and FORCE NOW replaces the SCALE picker. Click to turn KEY off."
        }
    };
    Tip {
        title: "KEY",
        what,
        shortcut: None,
    }
}

/// The `FORCE NOW` key's words for `kind`: the catalogue's one sentence on every face that has a song key, and a
/// refusal on the two faces whose hits/slices are not pitched.
pub fn force_now_tip(kind: DeviceKind) -> Tip {
    match kind.pattern_language() {
        PatternLanguage::Steps | PatternLanguage::Notes => Control::ForceNow.tip(),
        PatternLanguage::Slices => Tip {
            title: "FORCE NOW",
            what: "The CHOPPER has no KEY toggle: its slices are not pitched, so there is nothing to snap to the song key.",
            shortcut: None,
        },
        PatternLanguage::Hits => Tip {
            title: "FORCE NOW",
            what: "The DRUM machine has no KEY toggle: its hits are not pitched, so there is nothing to snap to the song key.",
            shortcut: None,
        },
    }
}

/// The `REPEAT RANDOM` key's words for `kind` in `mode`: what each bar wrap re-rolls on that face.
pub fn repeat_random_tip(kind: DeviceKind, mode: RandomMode) -> Tip {
    let what = match kind.pattern_language() {
        PatternLanguage::Steps => {
            "When on, every BARS bars re-rolls the live step pattern from the RANDOM box's DENSITY and SCALE (or the song key while KEY is on). Bars in between play unchanged. Turning it off commits the evolved pattern like a hand edit, so it saves."
        }
        PatternLanguage::Slices => {
            "When on, every BARS bars re-chops the live pattern's slices by AMOUNT. Bars in between play unchanged. Turning it off commits the evolved pattern like a hand edit, so it saves."
        }
        PatternLanguage::Notes => match mode {
            RandomMode::Poly => {
                "When on, every BARS bars re-rolls the live chord progression from the RANDOM box's DENSITY and SCALE (or the song key while KEY is on). Bars in between play unchanged. Turning it off commits the evolved pattern like a hand edit, so it saves."
            }
            RandomMode::Mono => {
                "When on, every BARS bars re-rolls the live single-note lead line from the RANDOM box's DENSITY and SCALE (or the song key while KEY is on). Bars in between play unchanged. Turning it off commits the evolved pattern like a hand edit, so it saves."
            }
        },
        PatternLanguage::Hits => {
            "When on, every BARS bars re-rolls the live drum hit pattern from DENSITY. Bars in between play unchanged. With SWAP lit, each cadence reshuffles the voice mapping instead and leaves the pattern alone; turning it off commits an evolved pattern like a hand edit, so it saves."
        }
    };
    repeat_tip(what)
}

/// The drum machine's `SWAP` key: what it does lit and unlit, and how it changes `NOW` and `REPEAT RANDOM`.
pub fn drum_swap_tip() -> Tip {
    Tip {
        title: "SWAP",
        what: "When lit, NOW and each REPEAT RANDOM bar reshuffle the drum machine's voice mapping instead of rolling hits, and DENSITY is ignored. Each row plays its mapped voice until RESET or a song or device load.",
        shortcut: None,
    }
}

/// The drum machine's `RESET` key: restores the identity voice mapping and leaves `SWAP` as set.
pub fn drum_swap_reset_tip() -> Tip {
    Tip {
        title: "SWAP RESET",
        what: "Puts every drum row back on its own voice. SWAP stays as set, the pattern is untouched, and the mapping is not saved.",
        shortcut: None,
    }
}

/// The MONO/POLY key's words for its current `mode`: what that mode writes and what a click switches to.
pub fn roll_mode_tip(mode: RandomMode) -> Tip {
    let what = match mode {
        RandomMode::Poly => {
            "In POLY, NOW and REPEAT RANDOM write a chord progression, up to one chord per grid cell at full DENSITY. Click to switch to MONO for a single-note lead line."
        }
        RandomMode::Mono => {
            "In MONO, NOW and REPEAT RANDOM write a single-note lead line, one note per cell at most. Click to switch to POLY for chord progressions up to the grid size."
        }
    };
    Tip {
        title: mode.label(),
        what,
        shortcut: None,
    }
}

/// The same, with one computed line — see [`text_with`].
pub fn hover_with(response: &Response, wants_help: bool, control: Control, detail: Option<&str>) {
    if let Some(text) = text_with(wants_help, control, detail) {
        response.clone().on_hover_text(text);
    }
}

/// Attach a knob's help with its current value on a `Value: ...` line. Nothing is formatted when help is off.
pub fn hover_value(
    response: &Response,
    wants_help: bool,
    control: Control,
    value: impl FnOnce() -> String,
) {
    hover_with_value(response, wants_help, control, None, value);
}

/// The same, after a surface-specific detail line: the detail stays first and the value follows it.
pub fn hover_with_value(
    response: &Response,
    wants_help: bool,
    control: Control,
    detail: Option<&str>,
    value: impl FnOnce() -> String,
) {
    if !wants_help {
        return;
    }
    let line = format!("Value: {}", value());
    let combined = match detail.filter(|line| !line.is_empty()) {
        Some(detail) => format!("{detail}\n{line}"),
        None => line,
    };
    response
        .clone()
        .on_hover_text(control.tip().text_with(Some(&combined)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knobs::Knob;
    use crate::ui::drum_panel::{Dial, DrumKey};

    #[test]
    fn the_catalogue_gives_every_control_words_and_no_two_the_same_title() {
        // No positional assertion lives here any more: the enum, `ALL` and `tip` are generated from one list, so a control
        // cannot be missing from one of them and no arm can point at another control's words. A repeated entry is a repeated
        // variant, which does not compile — so there is nothing to check there. What the generation cannot state is that every
        // entry answers, and that no two controls wear one title: a knob and a card key that both said "CUTOFF" would be a
        // help nothing could tell apart.
        let mut titles: Vec<&str> = Vec::new();
        for &control in Control::ALL {
            let title = control.tip().title;
            assert!(!title.is_empty(), "{control:?} has no title");
            assert!(!titles.contains(&title), "{title:?} is two controls' title");
            titles.push(title);
        }
        assert_eq!(titles.len(), Control::ALL.len());
        // A relation, not a position: the knob that drives a control is the mapping worth pinning, and it is named on both sides.
        assert_eq!(Control::for_knob(Knob::Waveform), Control::Waveform);
    }

    #[test]
    fn the_fm_controls_explain_themselves() {
        assert_eq!(Control::FmAlgo.tip().title, "ALGO");
        assert_eq!(Control::FmPatch.tip().title, "FM PATCH");
        assert_eq!(Control::FmBank.tip().title, "FM BANK");
        assert_eq!(Control::FmImportSysex.tip().title, "IMPORT SYSEX");
        for control in [
            Control::FmAlgo,
            Control::FmPatch,
            Control::FmBank,
            Control::FmImportSysex,
        ] {
            let tip = control.tip();
            assert!(
                !tip.what.contains("ZONE"),
                "{control:?} borrows ZONE wording"
            );
            assert!(tip.what.split_whitespace().count() >= 3, "{control:?}");
        }
        assert_ne!(
            Control::FmPatch.tip().title,
            Control::SamplerPatch.tip().title
        );
    }

    #[test]
    fn the_junior_controls_explain_themselves() {
        assert_eq!(Control::JuniorWave.tip().title, "JUNIOR WAVE");
        assert_eq!(Control::JuniorChorus.tip().title, "JUNIOR CHORUS");
        assert_eq!(Control::JuniorPatch.tip().title, "JUNIOR PATCH");
        assert_eq!(Control::JuniorBank.tip().title, "JUNIOR BANK");
        assert_eq!(
            Control::JuniorImportSysex.tip().title,
            "JUNIOR IMPORT SYSEX"
        );
        for control in [
            Control::JuniorWave,
            Control::JuniorChorus,
            Control::JuniorPatch,
            Control::JuniorBank,
            Control::JuniorImportSysex,
            Control::JuniorPwm,
            Control::JuniorCutoff,
        ] {
            let tip = control.tip();
            assert!(tip.what.split_whitespace().count() >= 3, "{control:?}");
            assert!(
                tip.title.starts_with("JUNIOR "),
                "{control:?} should name the Junior it belongs to"
            );
        }
        let mapped: Vec<&str> = crate::junior_knobs::JuniorKnob::ALL
            .iter()
            .map(|knob| Control::for_junior_knob(*knob).tip().title)
            .collect();
        assert_eq!(mapped.len(), crate::junior_knobs::JuniorKnob::ALL.len());
        for (slot, knob) in crate::junior_knobs::JuniorKnob::ALL.iter().enumerate() {
            for other in &crate::junior_knobs::JuniorKnob::ALL[slot + 1..] {
                assert_ne!(
                    Control::for_junior_knob(*knob),
                    Control::for_junior_knob(*other),
                    "{knob:?} and {other:?} drive one control"
                );
            }
        }
    }

    #[test]
    fn the_texzy_controls_explain_themselves() {
        assert_eq!(Control::TexzyAlgo.tip().title, "TEXZY ALGO");
        assert_eq!(Control::TexzyPatch.tip().title, "TEXZY PATCH");
        assert_eq!(Control::TexzyBank.tip().title, "TEXZY BANK");
        assert_eq!(Control::TexzyImportSysex.tip().title, "TEXZY IMPORT SYSEX");
        for control in [
            Control::TexzyAlgo,
            Control::TexzyPatch,
            Control::TexzyBank,
            Control::TexzyImportSysex,
        ] {
            let tip = control.tip();
            assert!(tip.what.split_whitespace().count() >= 3, "{control:?}");
            assert!(
                tip.title.starts_with("TEXZY "),
                "{control:?} should name the TEXZY it belongs to"
            );
        }
    }

    #[test]
    fn the_ceazy_controls_explain_themselves() {
        assert_eq!(Control::CeazyLine.tip().title, "CEAZY LINE");
        assert_eq!(Control::CeazyVibWave.tip().title, "CEAZY VIB WAVE");
        assert_eq!(Control::CeazyPatch.tip().title, "CEAZY PATCH");
        assert_eq!(Control::CeazyBank.tip().title, "CEAZY BANK");
        assert_eq!(Control::CeazyImportSysex.tip().title, "CEAZY IMPORT SYSEX");
        for control in [
            Control::CeazyLine,
            Control::CeazyVibWave,
            Control::CeazyRing,
            Control::CeazyNoise,
            Control::CeazyDetuneDown,
            Control::CeazyDetuneUp,
            Control::CeazyPatch,
            Control::CeazyBank,
            Control::CeazyImportSysex,
            Control::CeazyVibRate,
            Control::CeazyWave1,
            Control::CeazyDetuneFine,
        ] {
            let tip = control.tip();
            assert!(tip.what.split_whitespace().count() >= 3, "{control:?}");
            assert!(tip.title.is_ascii(), "{control:?} title is not ASCII");
            assert!(tip.what.is_ascii(), "{control:?} text is not ASCII");
            assert!(
                tip.title.starts_with("CEAZY "),
                "{control:?} should name the CEAZY it belongs to"
            );
        }
        let mapped: Vec<&str> = crate::ceazy_knobs::CeazyKnob::ALL
            .iter()
            .map(|knob| Control::for_ceazy_knob(*knob).tip().title)
            .collect();
        assert_eq!(mapped.len(), crate::ceazy_knobs::CeazyKnob::ALL.len());
        for (slot, knob) in crate::ceazy_knobs::CeazyKnob::ALL.iter().enumerate() {
            for other in &crate::ceazy_knobs::CeazyKnob::ALL[slot + 1..] {
                assert_ne!(
                    Control::for_ceazy_knob(*knob),
                    Control::for_ceazy_knob(*other),
                    "{knob:?} and {other:?} drive one control"
                );
            }
        }
        let keyed: Vec<&str> = crate::ceazy_knobs::CeazyKey::ALL
            .iter()
            .map(|key| Control::for_ceazy_key(*key).tip().title)
            .collect();
        assert_eq!(keyed.len(), crate::ceazy_knobs::CeazyKey::ALL.len());
        for (slot, key) in crate::ceazy_knobs::CeazyKey::ALL.iter().enumerate() {
            for other in &crate::ceazy_knobs::CeazyKey::ALL[slot + 1..] {
                assert_ne!(
                    Control::for_ceazy_key(*key),
                    Control::for_ceazy_key(*other),
                    "{key:?} and {other:?} drive one control"
                );
            }
        }
    }

    #[test]
    fn the_corgy_controls_explain_themselves() {
        assert_eq!(Control::CorgyMode.tip().title, "CORGY MODE");
        assert_eq!(Control::CorgyPatch.tip().title, "CORGY PATCH");
        assert_eq!(Control::CorgyBank.tip().title, "CORGY BANK");
        assert_eq!(Control::CorgyImportSysex.tip().title, "CORGY IMPORT SYSEX");
        for control in [
            Control::CorgyCutoff,
            Control::CorgyVdfEg,
            Control::CorgyKeyTrack,
            Control::CorgyVelSens,
            Control::CorgyPitchMg,
            Control::CorgyVdfMg,
            Control::CorgyDetune,
            Control::CorgyMode,
            Control::CorgyOsc1,
            Control::CorgyOsc2,
            Control::CorgyInterval,
            Control::CorgyOct1,
            Control::CorgyOct2,
            Control::CorgyMono,
            Control::CorgyHold,
            Control::CorgyPitchSync,
            Control::CorgyVdfSync,
            Control::CorgyPatch,
            Control::CorgyBank,
            Control::CorgyImportSysex,
        ] {
            let tip = control.tip();
            assert!(tip.what.split_whitespace().count() >= 3, "{control:?}");
            assert!(tip.title.is_ascii(), "{control:?} title is not ASCII");
            assert!(tip.what.is_ascii(), "{control:?} text is not ASCII");
            assert!(
                tip.title.starts_with("CORGY "),
                "{control:?} should name the CORGY it belongs to"
            );
        }
        let mapped: Vec<&str> = crate::corgy_knobs::CorgyKnob::ALL
            .iter()
            .map(|knob| Control::for_corgy_knob(*knob).tip().title)
            .collect();
        assert_eq!(mapped.len(), crate::corgy_knobs::CorgyKnob::ALL.len());
        for (slot, knob) in crate::corgy_knobs::CorgyKnob::ALL.iter().enumerate() {
            for other in &crate::corgy_knobs::CorgyKnob::ALL[slot + 1..] {
                assert_ne!(
                    Control::for_corgy_knob(*knob),
                    Control::for_corgy_knob(*other),
                    "{knob:?} and {other:?} drive one control"
                );
            }
        }
        let pickers: Vec<&str> = crate::corgy_knobs::CorgyPicker::ALL
            .iter()
            .map(|picker| Control::for_corgy_picker(*picker).tip().title)
            .collect();
        assert_eq!(pickers.len(), crate::corgy_knobs::CorgyPicker::ALL.len());
        for (slot, picker) in crate::corgy_knobs::CorgyPicker::ALL.iter().enumerate() {
            for other in &crate::corgy_knobs::CorgyPicker::ALL[slot + 1..] {
                assert_ne!(
                    Control::for_corgy_picker(*picker),
                    Control::for_corgy_picker(*other),
                    "{picker:?} and {other:?} drive one control"
                );
            }
        }
        let keys: Vec<&str> = crate::corgy_knobs::CorgyKey::ALL
            .iter()
            .map(|key| Control::for_corgy_key(*key).tip().title)
            .collect();
        assert_eq!(keys.len(), crate::corgy_knobs::CorgyKey::ALL.len());
        for (slot, key) in crate::corgy_knobs::CorgyKey::ALL.iter().enumerate() {
            for other in &crate::corgy_knobs::CorgyKey::ALL[slot + 1..] {
                assert_ne!(
                    Control::for_corgy_key(*key),
                    Control::for_corgy_key(*other),
                    "{key:?} and {other:?} drive one control"
                );
            }
        }
    }

    #[test]
    fn the_two_readouts_have_their_own_help() {
        // The pattern and tempo readouts can be hovered and can be taught, so both need a tip. A position is not the point:
        // the table above is the order, and asserting an index here would only restate it.
        assert_eq!(Control::Tempo.tip().title, "TEMPO");
        assert_eq!(Control::Pattern.tip().title, "PATTERN");
        assert!(
            Control::Tempo.tip().shortcut.is_some(),
            "shift + up / down nudge it"
        );
        assert!(
            Control::Pattern.tip().shortcut.is_some(),
            "shift + arrows move the pattern"
        );
    }

    #[test]
    fn every_control_says_what_it_does_in_ascii() {
        for &control in Control::ALL {
            let tip = control.tip();
            assert!(!tip.title.is_empty(), "{control:?} has no title");
            assert!(!tip.what.is_empty(), "{control:?} has no description");
            // Words, not bytes: "One BPM slower." is the shortest honest sentence a control needs.
            assert!(
                tip.what.split_whitespace().count() >= 3,
                "{control:?} says too little"
            );
            assert!(tip.title.is_ascii(), "{control:?} title is not ASCII");
            assert!(tip.what.is_ascii(), "{control:?} text is not ASCII");
            if let Some(key) = tip.shortcut {
                assert!(key.is_ascii(), "{control:?} shortcut is not ASCII");
                assert!(!key.is_empty());
            }
        }
    }

    #[test]
    fn the_titles_are_distinct_so_two_controls_cannot_be_confused() {
        let mut titles: Vec<&str> = Control::ALL.iter().map(|c| c.tip().title).collect();
        titles.sort_unstable();
        let count = titles.len();
        titles.dedup();
        assert_eq!(titles.len(), count, "two controls share a title");
    }

    #[test]
    fn the_text_names_the_control_its_job_and_only_a_real_shortcut() {
        // The space bar is claimed by the key that has it: the deck's PLAY. RUN's tip is gone with its key, which is why
        // there is no assertion here about a control the face does not draw.
        let play = Control::TapePlay.tip();
        assert!(play.text().starts_with("PLAY\n"));
        assert!(
            play.shortcut.is_some_and(|key| key.starts_with("SPACE")),
            "PLAY owns the space bar: {:?}",
            play.shortcut
        );

        // A knob has no key, and its text must not pretend otherwise.
        let knob = Control::Cutoff.tip();
        assert_eq!(knob.shortcut, None);
        assert_eq!(knob.text().lines().count(), 2);
    }

    #[test]
    fn every_knob_slot_names_its_own_control() {
        let knobbed: Vec<&str> = Knob::ALL
            .iter()
            .map(|knob| Control::for_knob(*knob).tip().title)
            .collect();
        assert_eq!(
            knobbed,
            [
                "TUNING",
                "CUT OFF",
                "RESONANCE",
                "ENV MOD",
                "DECAY",
                "ACCENT",
                "WAVE"
            ]
        );
        // What is left to check is that no two knobs share a control: the titles above are the table's, in `Knob::ALL` order,
        // and asking whether each one is listed once in `ALL` would restate the generation. Two knobs driving one control is
        // a real mistake — one of them would move the other's atomic — so the pair is what is compared.
        for (slot, knob) in Knob::ALL.iter().enumerate() {
            for other in &Knob::ALL[slot + 1..] {
                assert_ne!(
                    Control::for_knob(*knob),
                    Control::for_knob(*other),
                    "{knob:?} and {other:?} drive one control"
                );
            }
        }
    }

    #[test]
    fn the_tempo_tips_name_the_modifier() {
        // `shift` is the rack's for the arrows, so every tip that names the tempo's key has to say so: a player hovering
        // `TEMPO +` must not be told a key that now moves the selection.
        for control in [Control::TempoUp, Control::TempoDown, Control::Tempo] {
            let shortcut = control
                .tip()
                .shortcut
                .unwrap_or_else(|| panic!("{control:?} names its key"));
            assert!(
                shortcut.contains("shift"),
                "{control:?} teaches the wrong arrow: {shortcut:?}"
            );
        }
    }

    #[test]
    fn the_hints_stay_silent_when_the_player_turned_them_off() {
        // The switch, not the panel, is the question: the settings card paints with the two flags it needs, so this is
        // the whole contract between "help is on" and a tip.
        assert_eq!(
            text_for(true, Control::Cutoff),
            Some(Control::Cutoff.tip().text())
        );
        assert_eq!(
            text_for(false, Control::Cutoff),
            None,
            "a silent panel stays silent"
        );
    }

    #[test]
    fn the_drum_face_has_its_own_help_for_every_control() {
        // The drum face's nine teachable controls, named rather than sliced out of the table: what matters is that every one
        // of them is reached by the face's two mappings, not where they sit. The order is the face's own, below.
        //
        // The grid row's group button is the face's tenth hovered control and the one that is not a dial-row key: nothing in
        // the two mappings reaches it, so it has its own entry and is not learnable.
        let face = [
            Control::DrumAttack,
            Control::DrumDecay,
            Control::DrumSustain,
            Control::DrumRelease,
            Control::DrumCutoff,
            Control::DrumResonance,
            Control::DrumTune,
            Control::DrumFilter,
            Control::DrumHit,
        ];

        // The two mappings that cross into the face's catalogues, answered for every dial it draws and every key it has.
        let dials: Vec<&str> = Knob::ALL
            .iter()
            .map(|knob| Control::for_dial(Dial::for_knob(*knob)).tip().title)
            .collect();
        assert_eq!(
            dials,
            [
                "VOICE ATTACK",
                "VOICE DECAY",
                "VOICE SUSTAIN",
                "VOICE RELEASE",
                "VOICE CUT OFF",
                "VOICE RESONANCE",
                "VOICE TUNE",
            ]
        );
        assert_eq!(
            Control::for_drum_key(DrumKey::Filter).tip().title,
            "VOICE FILTER"
        );
        assert_eq!(Control::for_drum_key(DrumKey::Hit).tip().title, "HIT");

        // Every drum control is one of the nine, so no dial or key can be left wearing the 303's words.
        let mut reached: Vec<Control> = Knob::ALL
            .iter()
            .map(|knob| Control::for_dial(Dial::for_knob(*knob)))
            .collect();
        reached.extend(DrumKey::ALL.iter().map(|key| Control::for_drum_key(*key)));
        for control in face {
            assert!(
                reached.contains(&control),
                "{control:?} is in the catalogue but no drum control reaches it"
            );
        }
        // The group button explains itself on hover without being a dial-row key or a learn target.
        assert_eq!(Control::DrumGroup.tip().title, "GROUP");
        assert!(
            !reached.contains(&Control::DrumGroup),
            "the group button is not reachable through the face's two mappings"
        );
    }

    #[test]
    fn a_detail_lands_on_its_own_line_after_the_sentence() {
        // The line a card computes goes after the sentence that says what the key does, and before the key: a player reads
        // "what does this do", then "which one", then "how else".
        let text = text_with(true, Control::Cutoff, Some("Writes Acid 1 in place."))
            .expect("help is on and the control has words");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines,
            [
                "CUT OFF",
                Control::Cutoff.tip().what,
                "Writes Acid 1 in place."
            ]
        );
    }

    #[test]
    fn a_key_comes_after_the_detail() {
        let text = text_with(true, Control::Copy, Some("Copies A1.")).expect("COPY has words");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 4, "{lines:?}");
        assert_eq!(lines[2], "Copies A1.");
        assert_eq!(
            lines[3],
            Control::Copy.tip().shortcut.expect("COPY names its key")
        );
    }

    #[test]
    fn no_detail_is_the_text_the_panel_already_had() {
        // Every surface that passes no detail must read exactly as it did before this existed.
        for &control in Control::ALL {
            assert_eq!(
                text_with(true, control, None),
                text_for(true, control),
                "{control:?}"
            );
        }
    }

    #[test]
    fn an_empty_detail_is_no_detail() {
        assert_eq!(
            text_with(true, Control::Cutoff, Some("")),
            text_with(true, Control::Cutoff, None),
            "a builder with nothing to say must not leave a blank line"
        );
    }

    #[test]
    fn the_hint_stays_silent_when_help_is_off() {
        assert_eq!(
            text_with(false, Control::Cutoff, Some("Writes Acid 1 in place.")),
            None,
            "a hint the player turned off says nothing, detail or not"
        );
    }

    #[test]
    fn every_card_key_names_the_document_it_writes() {
        // The cards' nineteen keys, named rather than sliced out of the table. Their order is the faces' order and lives in
        // the table above; what a slice could still catch — that one of them was dropped — is caught by the tip itself.
        let keys = [
            (Control::SongSave, "SAVE SONG"),
            (Control::SongCopy, "SAVE A COPY"),
            (Control::BankSave, "SAVE BANK"),
            (Control::RackSave, "SAVE RACK"),
            (Control::CardNew, "NEW SONG"),
            (Control::SongImport, "IMPORT"),
            (Control::SongExport, "EXPORT"),
            (Control::CardDelete, "DELETE"),
            (Control::CardClose, "CLOSE"),
            (Control::DeviceKind, "TYPE"),
            (Control::DeviceRole, "ROLE"),
            (Control::DevicePorts, "PORTS"),
            (Control::DeviceChannel, "CHANNEL"),
            (Control::DeviceColour, "COLOUR"),
            (Control::DeviceKit, "KIT"),
            (Control::DeviceRemove, "REMOVE"),
            (Control::KitsImport, "IMPORT KIT"),
            (Control::PickerKind, "DEVICE KIND"),
            (Control::DeviceDuplicate, "DUPLICATE"),
        ];
        for (control, title) in keys {
            assert_eq!(control.tip().title, title, "{control:?}");
        }
    }

    #[test]
    fn every_door_names_its_own_control() {
        // The strip draws one save key per door, and the tip is the door's: three titles, and the copy key is the song's second
        // key rather than a fourth door.
        use crate::ui::banks::Kind;

        assert_eq!(Control::for_door(Kind::Song).tip().title, "SAVE SONG");
        assert_eq!(Control::for_door(Kind::Bank).tip().title, "SAVE BANK");
        assert_eq!(Control::for_door(Kind::Rack).tip().title, "SAVE RACK");
        assert_eq!(
            Control::for_door(Kind::Demo),
            Control::for_door(Kind::Song),
            "a demo has no file, so its strip is the song's"
        );
        assert_ne!(
            Control::for_door(Kind::Song),
            Control::SongCopy,
            "SAVE A COPY is the song's second key, not a door"
        );
    }

    #[test]
    fn the_strip_cell_says_both_things_it_does() {
        // The cell has two senses since round 05 — a click shows the device, a drag moves it — and a help that names one of
        // them is the half-truth round 06's premise is against. The drag has no key, so the shortcut stays the click's.
        let cell = Control::DeviceCell.tip();
        assert_eq!(cell.title, "DEVICE");
        assert!(
            cell.what.contains("Click"),
            "the click is not named: {}",
            cell.what
        );
        assert!(
            cell.what.contains("Drag"),
            "the drag is not named: {}",
            cell.what
        );
        assert_eq!(
            cell.shortcut,
            Some("ctrl + 1..8: the same, from the keyboard"),
            "ctrl + 1..8 and the click are the same job; the drag has no key"
        );
    }

    #[test]
    fn the_rack_tips_name_eight_machines() {
        assert!(
            Control::DeviceAdd.tip().what.contains("up to eight"),
            "the add tip names the capacity"
        );
        assert!(
            Control::PickerKind.tip().what.contains("up to eight"),
            "the picker row names the capacity"
        );
        assert!(
            Control::DeviceDuplicate
                .tip()
                .what
                .contains("Eight machines is the limit."),
            "the duplicate tip names the cap"
        );
    }

    /// The RENAME tip follows the draft model: Enter/clicking away folds the name into the draft, and SAVE is what
    /// moves the folder and document together.
    #[test]
    fn the_rename_tip_tells_the_draft_story() {
        let rename = Control::SamplerRename.tip();
        assert!(
            rename.what.contains("draft"),
            "the tip names the draft: {}",
            rename.what
        );
        assert!(
            rename.what.contains("SAVE"),
            "the tip says SAVE moves the folder: {}",
            rename.what
        );
        assert!(
            !rename.what.contains("clicking away lands it"),
            "clicking away no longer lands the rename: {}",
            rename.what
        );
    }

    #[test]
    fn the_lfo_on_tip_explains_off_and_the_running_phase() {
        let on = Control::SamplerLfoOn.tip();
        assert_eq!(on.title, "LFO ON");
        assert!(on.title.is_ascii() && on.what.is_ascii());
        assert!(on.what.contains("off") && on.what.contains("on"));
        assert!(on.what.contains("modulation"), "{}", on.what);
        assert!(on.what.contains("phase"), "{}", on.what);
        assert!(on.what.contains("keeps running"), "{}", on.what);
        assert_eq!(
            Control::ALL
                .iter()
                .filter(|control| control.tip().title == "LFO ON")
                .count(),
            1,
            "the LFO ON title is its own"
        );
    }

    #[test]
    fn the_lfo_dest_tip_explains_every_destination() {
        let dest = Control::SamplerLfoDest.tip();
        for name in [
            "PITCH", "CUTOFF", "AMP", "PAN", "RESO", "ENV MOD", "DECAY", "LFO 2",
        ] {
            assert!(
                dest.what.contains(name),
                "the destination tip omits {name}: {}",
                dest.what
            );
        }
        assert!(
            dest.what.contains("tremolo") && dest.what.contains("level"),
            "the AMP modulation has to be described, not just named: {}",
            dest.what
        );
        assert!(
            dest.what.contains("LFO 2 is offered on LFO 1 only"),
            "the tip says LFO 2 is LFO 1's route only: {}",
            dest.what
        );

        let depth = Control::SamplerLfoDepth.tip();
        assert!(
            depth.what.contains("resonance")
                && depth.what.contains("env-mod")
                && depth.what.contains("decay travel")
                && depth.what.contains("LFO 2's rate travel"),
            "the depth tip explains the new half-travel amounts: {}",
            depth.what
        );
        let rate = Control::SamplerLfoRate.tip();
        assert!(
            rate.what.contains("LFO 2 can be moved by LFO 1"),
            "the rate tip mentions LFO 1's LFO 2 route: {}",
            rate.what
        );
    }

    #[test]
    fn the_midi_effect_kinds_explain_themselves() {
        use crate::effects::EffectKind;
        for kind in [
            EffectKind::MidiDelay,
            EffectKind::Chord,
            EffectKind::Arpeggiator,
        ] {
            assert!(kind.says().len() > 20 && kind.says().is_ascii());
            assert!(kind.label().is_ascii());
        }
        for word in ["TIME", "FDBK", "GATE"] {
            assert!(EffectKind::MidiDelay.says().contains(word));
        }
        for word in ["TYPE", "SPREAD", "STRUM"] {
            assert!(EffectKind::Chord.says().contains(word));
        }
        for word in ["RATE", "GATE", "OCTAVES", "HOLD"] {
            assert!(EffectKind::Arpeggiator.says().contains(word));
        }
        assert!(Control::MixTrackSlots.tip().what.contains("MIDI"));
        for control in [Control::MixVerbSend, Control::MixSendDelay] {
            assert!(
                control.tip().what.contains("no audio send"),
                "{:?}: {}",
                control,
                control.tip().what
            );
        }
    }

    #[test]
    fn the_mutator_tips_name_their_keys_and_the_page_numbers() {
        let env_gate = Control::MutatorEnvGate.tip();
        assert_eq!(env_gate.title, "MUTATOR ENV/GATE");
        for word in ["ENV", "GATE", "sensitivity"] {
            assert!(
                env_gate.what.contains(word),
                "the ENV/GATE tip names {word}: {}",
                env_gate.what
            );
        }
        let dest = Control::MutatorDest.tip();
        assert_eq!(dest.title, "MUTATOR LFO DEST");
        for word in ["VCF", "BOTH", "VCA"] {
            assert!(
                dest.what.contains(word),
                "the destination tip names {word}: {}",
                dest.what
            );
        }
        let page = Control::MixEffectPage.tip();
        assert_eq!(page.title, "EFFECT PAGE");
        for word in ["1/3", "2/3", "3/3"] {
            assert!(
                page.what.contains(word),
                "the page tip names {word}: {}",
                page.what
            );
        }
    }

    #[test]
    fn the_chopper_speed_and_stretch_tips_describe_both_modes() {
        let speed = Control::ChopperSpeed.tip();
        assert!(
            speed.what.contains("STRETCH"),
            "SPEED's tip names STRETCH: {}",
            speed.what
        );
        let stretch = Control::ChopperStretch.tip();
        assert_eq!(stretch.title, "STRETCH");
        assert!(stretch.title.is_ascii());
        assert!(stretch.what.is_ascii());
        assert!(stretch.what.contains("pitch"), "{}", stretch.what);
        let speed_mode = Control::ChopperSpeedMode.tip();
        assert_eq!(speed_mode.title, "SPEED MODE");
        assert!(speed_mode.title.is_ascii() && speed_mode.what.is_ascii());
        assert!(
            speed_mode.what.contains("Click to switch to STRETCH"),
            "{}",
            speed_mode.what
        );
    }

    #[test]
    fn the_chopper_quality_tips_describe_live_and_hi_q() {
        let hi_q = Control::ChopperQualityHiQ.tip();
        assert_eq!(hi_q.title, "HI-Q");
        assert!(hi_q.title.is_ascii() && hi_q.what.is_ascii());
        assert!(hi_q.what.split_whitespace().count() >= 3);
        assert!(
            hi_q.what.contains("Click to switch to LIVE"),
            "{}",
            hi_q.what
        );
        assert!(
            hi_q.what.contains("Signalsmith") || hi_q.what.contains("prepared"),
            "{}",
            hi_q.what
        );
        assert!(hi_q.what.contains("fallback"), "{}", hi_q.what);

        let live = Control::ChopperQualityLive.tip();
        assert_eq!(live.title, "LIVE");
        assert!(live.title.is_ascii() && live.what.is_ascii());
        assert!(live.what.split_whitespace().count() >= 3);
        assert!(
            live.what.contains("Click to switch to HI-Q"),
            "{}",
            live.what
        );
        assert!(live.what.contains("WSOLA"), "{}", live.what);
        assert!(live.what.contains("audio callback"), "{}", live.what);

        assert!(
            Control::ChopperStretch.tip().what.contains("QUALITY"),
            "the STRETCH tip names the quality key: {}",
            Control::ChopperStretch.tip().what
        );
    }

    /// The top band's `KEY` picker: its well shows `OFF` or one of the twenty-four `ROOT MODE` keys, and the tip has to say
    /// so.
    #[test]
    fn the_song_key_tip_names_off_and_the_twenty_four_keys() {
        let tip = Control::SongKey.tip();
        assert_eq!(tip.title, "SONG KEY");
        assert!(tip.title.is_ascii(), "title is ASCII: {}", tip.title);
        assert!(tip.what.is_ascii(), "tip text is ASCII: {}", tip.what);
        assert!(tip.what.contains("OFF"), "{}", tip.what);
        assert!(tip.what.contains("24"), "{}", tip.what);
        assert!(
            tip.what.contains("Major") && tip.what.contains("Minor"),
            "{}",
            tip.what
        );
        assert_eq!(tip.shortcut, None, "the picker has no key of its own");
        assert!(
            tip.what.split_whitespace().count() >= 3,
            "a tip has to say something: {}",
            tip.what
        );
    }

    #[test]
    fn the_now_tip_names_the_renamed_button() {
        let now = Control::Randomise.tip();
        assert_eq!(now.title, "NOW");
        assert!(now.title.is_ascii() && now.what.is_ascii());
        assert!(
            now.what
                .to_lowercase()
                .contains("generate a random pattern now"),
            "{}",
            now.what
        );
        assert_eq!(now.shortcut, Some("shift+R: generate a random pattern now"));
        for control in [Control::Density, Control::Scale] {
            assert!(
                control.tip().what.contains("NOW"),
                "{control:?} should name NOW: {}",
                control.tip().what
            );
        }
        assert!(Control::RepeatRandom.tip().what.contains("RANDOM box"));
        assert!(Control::ChopperAmount.tip().what.contains("RANDOM box"));
    }

    #[test]
    fn the_repeat_random_tips_name_the_toggle_and_cadence() {
        assert_eq!(Control::RepeatRandom.tip().title, "REPEAT RANDOM");
        assert_eq!(Control::RepeatRandomBars.tip().title, "BARS");
        for control in [Control::RepeatRandom, Control::RepeatRandomBars] {
            let tip = control.tip();
            assert!(tip.title.is_ascii(), "{control:?} title is not ASCII");
            assert!(tip.what.is_ascii(), "{control:?} text is not ASCII");
            assert!(
                tip.what.split_whitespace().count() >= 3,
                "{control:?} says too little"
            );
        }
    }

    #[test]
    fn the_sample_quality_tips_describe_strings_pads_and_the_performance_hit() {
        let hi_q = Control::SampleQualityHiQ.tip();
        let live = Control::SampleQualityLive.tip();
        for control in [Control::SampleQualityHiQ, Control::SampleQualityLive] {
            let tip = control.tip();
            assert!(tip.title.is_ascii(), "{control:?} title is ASCII");
            assert!(tip.what.is_ascii(), "{control:?} text is ASCII");
            assert!(
                tip.what.split_whitespace().count() >= 3,
                "{control:?} says too little: {}",
                tip.what
            );
            for other in Control::ALL {
                if matches!(
                    other,
                    Control::SampleQualityHiQ | Control::SampleQualityLive
                ) {
                    continue;
                }
                assert_ne!(
                    tip.title,
                    other.tip().title,
                    "{control:?} title is distinct from {other:?}"
                );
            }
        }
        assert_ne!(
            hi_q.title, live.title,
            "the two sample quality tips have distinct titles"
        );
        for word in ["strings", "pads", "performance", "Click to switch to LIVE"] {
            assert!(
                hi_q.what.contains(word),
                "the HI-Q tip says {word:?}: {}",
                hi_q.what
            );
        }
        for word in [
            "default",
            "lighter",
            "strings",
            "pads",
            "Click to switch to HI-Q",
        ] {
            assert!(
                live.what.contains(word),
                "the LIVE tip says {word:?}: {}",
                live.what
            );
        }
        assert!(
            Control::SampleStretch.tip().what.contains("QUALITY"),
            "the sample STRETCH tip names the QUALITY key: {}",
            Control::SampleStretch.tip().what
        );
    }

    #[test]
    fn the_sample_stretch_tip_describes_tempo_duration_and_keyboard_pitch() {
        let tip = Control::SampleStretch.tip();
        assert_eq!(tip.title, "STRETCH MODE");
        assert_ne!(
            tip.title,
            Control::ChopperStretch.tip().title,
            "the pitched sample-player tip has its own title"
        );
        assert!(tip.title.is_ascii(), "title is ASCII");
        assert!(tip.what.is_ascii(), "tip text is ASCII");
        for word in [
            "tempo",
            "duration",
            "1/16",
            "pitch",
            "keyboard",
            "STRETCH off",
            "QUALITY",
        ] {
            assert!(
                tip.what.contains(word),
                "the STRETCH tip says {word:?}: {}",
                tip.what
            );
        }
    }

    #[test]
    fn the_random_box_tips_follow_device_and_mode() {
        use crate::device::DeviceKind;
        use crate::ui::randomise::RandomMode;

        for kind in DeviceKind::ALL {
            for mode in RandomMode::ALL {
                for tip in [
                    random_now_tip(kind, mode),
                    random_density_tip(kind, mode),
                    random_scale_tip(kind, mode),
                    repeat_random_tip(kind, mode),
                ] {
                    assert!(tip.title.is_ascii(), "{kind:?} {mode:?}: {tip:?}");
                    assert!(tip.what.is_ascii(), "{kind:?} {mode:?}: {tip:?}");
                    assert!(
                        tip.what.split_whitespace().count() >= 3,
                        "{kind:?} {mode:?}: {tip:?}"
                    );
                    assert!(!tip.what.contains("two, four or eight"));
                    assert!(!tip.what.contains("Polysampler"));
                }
            }
        }

        for kind in [
            DeviceKind::PolySampler,
            DeviceKind::Fm,
            DeviceKind::Junior,
            DeviceKind::Texzy,
            DeviceKind::RePlayer,
        ] {
            let poly_now = random_now_tip(kind, RandomMode::Poly);
            let mono_now = random_now_tip(kind, RandomMode::Mono);
            assert!(
                poly_now.what.contains("chord progression"),
                "{kind:?}: {poly_now:?}"
            );
            assert!(
                mono_now.what.contains("lead line"),
                "{kind:?}: {mono_now:?}"
            );
            assert_ne!(poly_now.what, mono_now.what);

            let poly_density = random_density_tip(kind, RandomMode::Poly);
            let mono_density = random_density_tip(kind, RandomMode::Mono);
            assert!(
                poly_density.what.contains("chord") && poly_density.what.contains("grid"),
                "{kind:?}: {poly_density:?}"
            );
            assert!(
                mono_density.what.contains("lead line"),
                "{kind:?}: {mono_density:?}"
            );
            assert_ne!(poly_density.what, mono_density.what);

            let poly_repeat = repeat_random_tip(kind, RandomMode::Poly);
            let mono_repeat = repeat_random_tip(kind, RandomMode::Mono);
            assert!(
                poly_repeat.what.contains("chord"),
                "{kind:?}: {poly_repeat:?}"
            );
            assert!(
                mono_repeat.what.contains("lead line"),
                "{kind:?}: {mono_repeat:?}"
            );
            assert_ne!(poly_repeat.what, mono_repeat.what);
        }

        for kind in [DeviceKind::Acid, DeviceKind::Sampler] {
            assert!(random_now_tip(kind, RandomMode::Poly).what.contains("step"));
            assert!(
                random_density_tip(kind, RandomMode::Poly)
                    .what
                    .contains("step")
            );
            assert!(
                repeat_random_tip(kind, RandomMode::Poly)
                    .what
                    .contains("step")
            );
            for mode in RandomMode::ALL {
                assert!(
                    !random_now_tip(kind, mode)
                        .what
                        .contains("chord progression")
                );
                assert!(!random_now_tip(kind, mode).what.contains("lead line"));
            }
        }

        let chopper_now = random_now_tip(DeviceKind::Chopper, RandomMode::Poly);
        assert!(chopper_now.what.contains("slice"), "{chopper_now:?}");
        assert!(
            random_density_tip(DeviceKind::Chopper, RandomMode::Poly)
                .what
                .contains("slice")
        );
        let chopper_repeat = repeat_random_tip(DeviceKind::Chopper, RandomMode::Poly);
        assert!(
            chopper_repeat.what.contains("slice") && chopper_repeat.what.contains("AMOUNT"),
            "{chopper_repeat:?}"
        );
        for kind in [DeviceKind::Acid, DeviceKind::Sampler] {
            let tip = random_scale_tip(kind, RandomMode::Poly);
            assert!(tip.what.contains("NOW"), "{kind:?}: {tip:?}");
        }

        for mode in RandomMode::ALL {
            let tip = roll_mode_tip(mode);
            assert!(tip.title.is_ascii() && tip.what.is_ascii());
            assert!(
                tip.what.split_whitespace().count() >= 3,
                "{mode:?}: {tip:?}"
            );
            assert!(
                tip.what.contains("POLY")
                    && tip.what.contains("MONO")
                    && tip.what.contains("Click to switch"),
                "{mode:?}: {tip:?}"
            );
        }
        let poly_mode = roll_mode_tip(RandomMode::Poly);
        let mono_mode = roll_mode_tip(RandomMode::Mono);
        assert_ne!(poly_mode.title, mono_mode.title);
        assert_ne!(poly_mode.what, mono_mode.what);

        let mut titles: Vec<&str> = vec![
            Control::Randomise.tip().title,
            Control::Density.tip().title,
            Control::Scale.tip().title,
            Control::RepeatRandom.tip().title,
            Control::ForceNow.tip().title,
            poly_mode.title,
            mono_mode.title,
        ];
        titles.sort_unstable();
        titles.dedup();
        assert_eq!(
            titles.len(),
            7,
            "the RANDOM box's tooltip titles are distinct: {titles:?}"
        );

        assert!(!Control::Density.tip().what.contains("two, four or eight"));
        assert!(Control::Randomise.tip().what.contains("MONO"));
        assert!(Control::RepeatRandom.tip().what.contains("roll mode"));
        assert!(Control::ChopperAmount.tip().what.contains("RANDOM box"));
    }

    #[test]
    fn the_key_and_force_now_tips_follow_the_song_key() {
        use crate::device::DeviceKind;

        let force_now = Control::ForceNow.tip();
        assert_eq!(force_now.title, "FORCE NOW");
        assert!(force_now.title.is_ascii() && force_now.what.is_ascii());
        assert!(
            force_now.what.split_whitespace().count() >= 3,
            "FORCE NOW says too little: {}",
            force_now.what
        );
        for word in [
            "timing",
            "lengths",
            "accents",
            "slides",
            "velocities",
            "rests",
            "song key",
        ] {
            assert!(
                force_now.what.contains(word),
                "FORCE NOW omits {word}: {}",
                force_now.what
            );
        }

        let unavailable = force_key_tip(false, false);
        assert_eq!(unavailable.title, "KEY");
        assert!(
            unavailable.what.contains("Choose KEY") && unavailable.what.contains("song key"),
            "the unavailable KEY tip says to choose the song key: {unavailable:?}"
        );
        let off = force_key_tip(false, true);
        assert!(
            off.what.contains("Follow") && off.what.contains("FORCE NOW"),
            "the available unlit KEY tip explains KEY and FORCE NOW: {off:?}"
        );
        let on = force_key_tip(true, true);
        assert!(
            on.what.contains("turn KEY off"),
            "the lit KEY tip says how to turn it off: {on:?}"
        );
        assert_ne!(unavailable.what, off.what);
        assert_ne!(off.what, on.what);
        for tip in [unavailable, off, on] {
            assert!(tip.title.is_ascii() && tip.what.is_ascii());
            assert!(tip.what.split_whitespace().count() >= 3);
        }

        for kind in DeviceKind::ALL {
            let tip = force_now_tip(kind);
            assert_eq!(tip.title, "FORCE NOW");
            assert!(
                tip.title.is_ascii() && tip.what.is_ascii(),
                "{kind:?}: {tip:?}"
            );
            assert!(
                tip.what.split_whitespace().count() >= 3,
                "{kind:?}: {tip:?}"
            );
            if kind.has_song_key() {
                assert_eq!(
                    tip, force_now,
                    "{kind:?}: every scale-bearing face shares the one FORCE NOW sentence"
                );
            } else {
                assert!(
                    tip.what.contains("no KEY"),
                    "{kind:?}: the refusal names the missing KEY toggle: {tip:?}"
                );
            }
        }

        for kind in DeviceKind::ALL {
            for mode in RandomMode::ALL {
                for tip in [random_now_tip(kind, mode), repeat_random_tip(kind, mode)] {
                    assert!(tip.what.is_ascii(), "{kind:?} {mode:?}: {tip:?}");
                }
            }
        }
        for kind in [DeviceKind::Acid, DeviceKind::Sampler] {
            let now = random_now_tip(kind, RandomMode::Poly);
            assert!(
                now.what.contains("SCALE") && now.what.contains("KEY"),
                "{kind:?}: NOW's tip mentions SCALE and KEY: {now:?}"
            );
            let repeat = repeat_random_tip(kind, RandomMode::Poly);
            assert!(
                repeat.what.contains("SCALE") && repeat.what.contains("KEY"),
                "{kind:?}: REPEAT RANDOM's tip mentions SCALE and KEY: {repeat:?}"
            );
        }
    }

    #[test]
    fn the_replayer_repitch_tip_names_stretch() {
        let tip = Control::RePlayerRepitch.tip();
        assert_eq!(tip.title, "REPITCH");
        assert!(
            tip.what.contains("STRETCH"),
            "REPITCH's tip explains its interplay with STRETCH: {}",
            tip.what
        );
        assert!(tip.what.is_ascii());
    }
}
