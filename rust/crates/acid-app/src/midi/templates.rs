//! Shipped controller templates: immutable data tables a player can apply to the rack's one performance map.
//!
//! A template is data, not a special case in the router or in `main`. `TrackAt` is the one template-only placement: a
//! control addressing a rack strip by position, resolved to that strip's device number when the template is applied.

use crate::junior_knobs::JuniorKnob;
use crate::knobs::Knob;
use crate::midi::performance::{DeviceScope, EffectFocus, MidiInput, PerformanceTarget};

/// One shipped controller's factory or documented layout.
#[derive(Debug)]
pub struct ControllerTemplate {
    pub name: &'static str,
    /// Substring matched, case-insensitively, against the open port name; `None` matches every port.
    pub port_match: Option<&'static str>,
    pub note_focus: bool,
    pub bindings: &'static [TemplateBinding],
}

/// One row of a template table.
#[derive(Copy, Clone, Debug)]
pub struct TemplateBinding {
    /// The physical caption in the guide, e.g. `KNOB 1`.
    pub control: &'static str,
    pub input: MidiInput,
    pub target: TemplateTarget,
}

/// Where a template row lands: directly, or on the device currently sitting in a rack slot.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum TemplateTarget {
    Direct(PerformanceTarget),
    TrackAt {
        slot: usize,
        target: PerformanceTarget,
    },
}

const fn cc(cc: u8) -> MidiInput {
    MidiInput::Cc { channel: None, cc }
}

const fn cc_on(channel: u8, cc: u8) -> MidiInput {
    MidiInput::Cc {
        channel: Some(channel),
        cc,
    }
}

const fn note(note: u8) -> MidiInput {
    MidiInput::Note {
        channel: None,
        note,
    }
}

const fn note_on(channel: u8, note: u8) -> MidiInput {
    MidiInput::Note {
        channel: Some(channel),
        note,
    }
}

const fn direct(
    control: &'static str,
    input: MidiInput,
    target: PerformanceTarget,
) -> TemplateBinding {
    TemplateBinding {
        control,
        input,
        target: TemplateTarget::Direct(target),
    }
}

const fn track(
    control: &'static str,
    input: MidiInput,
    slot: usize,
    target: PerformanceTarget,
) -> TemplateBinding {
    TemplateBinding {
        control,
        input,
        target: TemplateTarget::TrackAt { slot, target },
    }
}

const fn focused_knob(knob: Knob) -> PerformanceTarget {
    PerformanceTarget::Knob {
        device: DeviceScope::Focused,
        knob,
    }
}

const fn focused_volume() -> PerformanceTarget {
    PerformanceTarget::Volume {
        device: DeviceScope::Focused,
    }
}

const fn focused_pan() -> PerformanceTarget {
    PerformanceTarget::Pan {
        device: DeviceScope::Focused,
    }
}

const fn focused_solo() -> PerformanceTarget {
    PerformanceTarget::Solo {
        device: DeviceScope::Focused,
    }
}

const fn focused_mute() -> PerformanceTarget {
    PerformanceTarget::Mute {
        device: DeviceScope::Focused,
    }
}

const fn focused_send(slot: u8) -> PerformanceTarget {
    PerformanceTarget::Send {
        device: DeviceScope::Focused,
        slot,
    }
}

const fn focused_global_send(slot: u8) -> PerformanceTarget {
    PerformanceTarget::GlobalSend {
        device: DeviceScope::Focused,
        slot,
    }
}

const fn focused_fx_knob(index: u8) -> PerformanceTarget {
    PerformanceTarget::EffectKnob {
        scope: crate::midi::performance::EffectScope::Focused,
        index,
    }
}

const fn focused_fx_on() -> PerformanceTarget {
    PerformanceTarget::EffectOn {
        scope: crate::midi::performance::EffectScope::Focused,
    }
}

const fn focused_pattern_next() -> PerformanceTarget {
    PerformanceTarget::PatternNext {
        device: DeviceScope::Focused,
    }
}

const fn focused_pattern_prev() -> PerformanceTarget {
    PerformanceTarget::PatternPrev {
        device: DeviceScope::Focused,
    }
}

const fn focused_pattern_slot(slot: usize) -> PerformanceTarget {
    PerformanceTarget::PatternSlot {
        device: DeviceScope::Focused,
        slot,
    }
}

const fn focused_arm_note() -> PerformanceTarget {
    PerformanceTarget::ArmNote {
        device: DeviceScope::Focused,
    }
}

/// A Junior dial on the focused device. The Junior's tone stage is its own catalogue, so a Junior target cannot be written
/// with [`focused_knob`]'s 303 `Knob`; this keeps the Junior rows in a template or hand-written map expressible.
pub const fn focused_junior_knob(knob: JuniorKnob) -> PerformanceTarget {
    knob.learn_target(DeviceScope::Focused)
}

/// The Junior `WAVE` selector on the focused device.
pub const fn focused_junior_wave() -> PerformanceTarget {
    PerformanceTarget::JuniorWave {
        device: DeviceScope::Focused,
    }
}

/// The Junior chorus toggle on the focused device.
pub const fn focused_junior_chorus() -> PerformanceTarget {
    PerformanceTarget::JuniorChorus {
        device: DeviceScope::Focused,
    }
}
// 1. E-MU Xboard25 — programmable knobs assigned CC 21-36.
static XBOARD25_BINDINGS: [TemplateBinding; 16] = [
    direct("KNOB 1", cc(21), focused_knob(Knob::Waveform)),
    direct("KNOB 2", cc(22), focused_knob(Knob::Tuning)),
    direct("KNOB 3", cc(23), focused_knob(Knob::Cutoff)),
    direct("KNOB 4", cc(24), focused_knob(Knob::Resonance)),
    direct("KNOB 5", cc(25), focused_knob(Knob::EnvMod)),
    direct("KNOB 6", cc(26), focused_knob(Knob::Decay)),
    direct("KNOB 7", cc(27), focused_knob(Knob::Accent)),
    direct("KNOB 8", cc(28), focused_volume()),
    direct("KNOB 9", cc(29), focused_pan()),
    direct("KNOB 10", cc(30), focused_send(0)),
    direct("KNOB 11", cc(31), focused_send(1)),
    direct("KNOB 12", cc(32), focused_fx_knob(0)),
    direct("KNOB 13", cc(33), focused_fx_knob(1)),
    direct("KNOB 14", cc(34), focused_fx_knob(2)),
    direct(
        "KNOB 15",
        cc(35),
        PerformanceTarget::Swing {
            device: DeviceScope::Focused,
        },
    ),
    direct("KNOB 16", cc(36), PerformanceTarget::Tempo),
];

// 2. Korg nanoKONTROL2 — factory CC layout, CC mode, global channel 1.
static NANOKONTROL2_BINDINGS: [TemplateBinding; 40] = [
    track("FADER 1", cc(0), 0, focused_volume()),
    track("FADER 2", cc(1), 1, focused_volume()),
    track("FADER 3", cc(2), 2, focused_volume()),
    track("FADER 4", cc(3), 3, focused_volume()),
    direct("FADER 5", cc(4), PerformanceTarget::MasterVolume),
    direct("FADER 6", cc(5), focused_pan()),
    direct("FADER 7", cc(6), focused_send(0)),
    direct("FADER 8", cc(7), focused_send(1)),
    direct("KNOB 1", cc(16), focused_fx_knob(0)),
    direct("KNOB 2", cc(17), focused_fx_knob(1)),
    direct("KNOB 3", cc(18), focused_fx_knob(2)),
    direct("KNOB 4", cc(19), focused_knob(Knob::Cutoff)),
    direct("KNOB 5", cc(20), focused_knob(Knob::Resonance)),
    direct("KNOB 6", cc(21), focused_knob(Knob::EnvMod)),
    direct("KNOB 7", cc(22), focused_knob(Knob::Decay)),
    direct("KNOB 8", cc(23), focused_volume()),
    track("SOLO 1", cc(32), 0, focused_solo()),
    track("SOLO 2", cc(33), 1, focused_solo()),
    track("SOLO 3", cc(34), 2, focused_solo()),
    track("SOLO 4", cc(35), 3, focused_solo()),
    direct("SOLO 5", cc(36), focused_solo()),
    track("MUTE 1", cc(48), 0, focused_mute()),
    track("MUTE 2", cc(49), 1, focused_mute()),
    track("MUTE 3", cc(50), 2, focused_mute()),
    track("MUTE 4", cc(51), 3, focused_mute()),
    direct("MUTE 5", cc(52), focused_mute()),
    track("REC 1", cc(64), 0, focused_arm_note()),
    track("REC 2", cc(65), 1, focused_arm_note()),
    track("REC 3", cc(66), 2, focused_arm_note()),
    track("REC 4", cc(67), 3, focused_arm_note()),
    direct("REW", cc(43), PerformanceTarget::BarBack),
    direct("FF", cc(44), PerformanceTarget::BarForward),
    direct("REC", cc(45), PerformanceTarget::Record),
    direct("PLAY", cc(41), PerformanceTarget::Play),
    direct("STOP", cc(42), PerformanceTarget::Stop),
    direct("CYCLE", cc(46), PerformanceTarget::Pause),
    direct("PREV TRACK", cc(58), PerformanceTarget::FocusPrev),
    direct("NEXT TRACK", cc(59), PerformanceTarget::FocusNext),
    direct("PREV MARKER", cc(61), focused_pattern_prev()),
    direct("NEXT MARKER", cc(62), focused_pattern_next()),
];

// 3. Akai MPK mini — eight knobs CC 70-77 and eight pads notes 36-43.
static MPK_MINI_BINDINGS: [TemplateBinding; 16] = [
    direct("KNOB 1", cc(70), focused_fx_knob(0)),
    direct("KNOB 2", cc(71), focused_fx_knob(1)),
    direct("KNOB 3", cc(72), focused_fx_knob(2)),
    direct("KNOB 4", cc(73), focused_knob(Knob::Cutoff)),
    direct("KNOB 5", cc(74), focused_knob(Knob::Resonance)),
    direct("KNOB 6", cc(75), focused_knob(Knob::EnvMod)),
    direct("KNOB 7", cc(76), focused_knob(Knob::Decay)),
    direct("KNOB 8", cc(77), focused_volume()),
    direct("PAD 1", note(36), PerformanceTarget::FocusDevice(0)),
    direct("PAD 2", note(37), PerformanceTarget::FocusDevice(1)),
    direct("PAD 3", note(38), PerformanceTarget::FocusDevice(2)),
    direct("PAD 4", note(39), PerformanceTarget::FocusDevice(3)),
    direct("PAD 5", note(40), PerformanceTarget::EffectPrev),
    direct("PAD 6", note(41), PerformanceTarget::EffectNext),
    direct("PAD 7", note(42), focused_fx_on()),
    direct("PAD 8", note(43), PerformanceTarget::Panic),
];

// 4. Akai APC40 Mk1 — Communications Protocol Rev 1 (May 1, 2009). Channel-per-column clip grid.
static APC40_MK1_BINDINGS: [TemplateBinding; 62] = [
    // Faders 1-4 (CC 7, channels 0-3) -> rack strip volumes 1-4.
    track("FADER 1", cc_on(0, 7), 0, focused_volume()),
    track("FADER 2", cc_on(1, 7), 1, focused_volume()),
    track("FADER 3", cc_on(2, 7), 2, focused_volume()),
    track("FADER 4", cc_on(3, 7), 3, focused_volume()),
    // Faders 5-8 (CC 7, channels 4-7) -> focused sends.
    direct("FADER 5", cc_on(4, 7), focused_send(0)),
    direct("FADER 6", cc_on(5, 7), focused_send(1)),
    direct("FADER 7", cc_on(6, 7), focused_global_send(0)),
    direct("FADER 8", cc_on(7, 7), focused_global_send(1)),
    direct("MASTER FADER", cc(14), PerformanceTarget::MasterVolume),
    // Device knobs.
    direct("KNOB 1", cc(16), focused_fx_knob(0)),
    direct("KNOB 2", cc(17), focused_fx_knob(1)),
    direct("KNOB 3", cc(18), focused_fx_knob(2)),
    direct("KNOB 4", cc(19), focused_knob(Knob::Cutoff)),
    direct("KNOB 5", cc(20), focused_knob(Knob::Resonance)),
    direct("KNOB 6", cc(21), focused_knob(Knob::EnvMod)),
    direct("KNOB 7", cc(22), focused_knob(Knob::Decay)),
    direct("KNOB 8", cc(23), focused_knob(Knob::Accent)),
    // Clip grid: row 1 note 0x35 channels 0-3 -> device focus.
    direct(
        "GRID ROW 1 COL 1",
        note_on(0, 0x35),
        PerformanceTarget::FocusDevice(0),
    ),
    direct(
        "GRID ROW 1 COL 2",
        note_on(1, 0x35),
        PerformanceTarget::FocusDevice(1),
    ),
    direct(
        "GRID ROW 1 COL 3",
        note_on(2, 0x35),
        PerformanceTarget::FocusDevice(2),
    ),
    direct(
        "GRID ROW 1 COL 4",
        note_on(3, 0x35),
        PerformanceTarget::FocusDevice(3),
    ),
    // Row 2 note 0x36 channels 0-3 -> track mutes slots 1-4.
    track("GRID ROW 2 COL 1", note_on(0, 0x36), 0, focused_mute()),
    track("GRID ROW 2 COL 2", note_on(1, 0x36), 1, focused_mute()),
    track("GRID ROW 2 COL 3", note_on(2, 0x36), 2, focused_mute()),
    track("GRID ROW 2 COL 4", note_on(3, 0x36), 3, focused_mute()),
    // Row 3 note 0x37 channels 0-7 -> pattern slots 1-8.
    direct(
        "GRID ROW 3 COL 1",
        note_on(0, 0x37),
        focused_pattern_slot(0),
    ),
    direct(
        "GRID ROW 3 COL 2",
        note_on(1, 0x37),
        focused_pattern_slot(1),
    ),
    direct(
        "GRID ROW 3 COL 3",
        note_on(2, 0x37),
        focused_pattern_slot(2),
    ),
    direct(
        "GRID ROW 3 COL 4",
        note_on(3, 0x37),
        focused_pattern_slot(3),
    ),
    direct(
        "GRID ROW 3 COL 5",
        note_on(4, 0x37),
        focused_pattern_slot(4),
    ),
    direct(
        "GRID ROW 3 COL 6",
        note_on(5, 0x37),
        focused_pattern_slot(5),
    ),
    direct(
        "GRID ROW 3 COL 7",
        note_on(6, 0x37),
        focused_pattern_slot(6),
    ),
    direct(
        "GRID ROW 3 COL 8",
        note_on(7, 0x37),
        focused_pattern_slot(7),
    ),
    // Row 4 note 0x38 channels 0-3 -> effect transport.
    direct(
        "GRID ROW 4 COL 1",
        note_on(0, 0x38),
        PerformanceTarget::EffectPrev,
    ),
    direct(
        "GRID ROW 4 COL 2",
        note_on(1, 0x38),
        PerformanceTarget::EffectNext,
    ),
    direct("GRID ROW 4 COL 3", note_on(2, 0x38), focused_fx_on()),
    direct(
        "GRID ROW 4 COL 4",
        note_on(3, 0x38),
        PerformanceTarget::Panic,
    ),
    // Row 5 note 0x39 channels 0-3 -> effect focus.
    direct(
        "GRID ROW 5 COL 1",
        note_on(0, 0x39),
        PerformanceTarget::FocusEffect(EffectFocus::TrackFx0),
    ),
    direct(
        "GRID ROW 5 COL 2",
        note_on(1, 0x39),
        PerformanceTarget::FocusEffect(EffectFocus::TrackFx1),
    ),
    direct(
        "GRID ROW 5 COL 3",
        note_on(2, 0x39),
        PerformanceTarget::FocusEffect(EffectFocus::GlobalFx0),
    ),
    direct(
        "GRID ROW 5 COL 4",
        note_on(3, 0x39),
        PerformanceTarget::FocusEffect(EffectFocus::GlobalFx1),
    ),
    // Track-select buttons note 0x33 channels 0-3 -> device focus.
    direct(
        "TRACK SELECT 1",
        note_on(0, 0x33),
        PerformanceTarget::FocusDevice(0),
    ),
    direct(
        "TRACK SELECT 2",
        note_on(1, 0x33),
        PerformanceTarget::FocusDevice(1),
    ),
    direct(
        "TRACK SELECT 3",
        note_on(2, 0x33),
        PerformanceTarget::FocusDevice(2),
    ),
    direct(
        "TRACK SELECT 4",
        note_on(3, 0x33),
        PerformanceTarget::FocusDevice(3),
    ),
    // Record-arm row note 0x30 channels 0-3 -> rack strip note arms slots 1-4.
    track("RECORD ARM 1", note_on(0, 0x30), 0, focused_arm_note()),
    track("RECORD ARM 2", note_on(1, 0x30), 1, focused_arm_note()),
    track("RECORD ARM 3", note_on(2, 0x30), 2, focused_arm_note()),
    track("RECORD ARM 4", note_on(3, 0x30), 3, focused_arm_note()),
    // Clip-stop buttons note 0x34 channels 0-3 -> track mutes.
    track("CLIP STOP 1", note_on(0, 0x34), 0, focused_mute()),
    track("CLIP STOP 2", note_on(1, 0x34), 1, focused_mute()),
    track("CLIP STOP 3", note_on(2, 0x34), 2, focused_mute()),
    track("CLIP STOP 4", note_on(3, 0x34), 3, focused_mute()),
    // Scene launches notes 0x52-0x56.
    direct("SCENE 1", note(0x52), PerformanceTarget::Pause),
    direct("SCENE 2", note(0x53), PerformanceTarget::Panic),
    direct("SCENE 3", note(0x54), focused_pattern_prev()),
    direct("SCENE 4", note(0x55), focused_pattern_next()),
    direct("SCENE 5", note(0x56), focused_fx_on()),
    // Transport Play/Stop/Record, Shift.
    direct("PLAY", note(0x5B), PerformanceTarget::Play),
    direct("STOP", note(0x5C), PerformanceTarget::Stop),
    direct("RECORD", note(0x5D), PerformanceTarget::Record),
    direct("SHIFT", note(0x62), PerformanceTarget::NoteFocus),
];

// 5. Akai APC40 Mk2 — APC40 MkII Communications Protocol v1.2. Sequential grid notes.
static APC40_MK2_BINDINGS: [TemplateBinding; 62] = [
    track("FADER 1", cc_on(0, 7), 0, focused_volume()),
    track("FADER 2", cc_on(1, 7), 1, focused_volume()),
    track("FADER 3", cc_on(2, 7), 2, focused_volume()),
    track("FADER 4", cc_on(3, 7), 3, focused_volume()),
    direct("FADER 5", cc_on(4, 7), focused_send(0)),
    direct("FADER 6", cc_on(5, 7), focused_send(1)),
    direct("FADER 7", cc_on(6, 7), focused_global_send(0)),
    direct("FADER 8", cc_on(7, 7), focused_global_send(1)),
    direct("MASTER FADER", cc(14), PerformanceTarget::MasterVolume),
    direct("KNOB 1", cc(16), focused_fx_knob(0)),
    direct("KNOB 2", cc(17), focused_fx_knob(1)),
    direct("KNOB 3", cc(18), focused_fx_knob(2)),
    direct("KNOB 4", cc(19), focused_knob(Knob::Cutoff)),
    direct("KNOB 5", cc(20), focused_knob(Knob::Resonance)),
    direct("KNOB 6", cc(21), focused_knob(Knob::EnvMod)),
    direct("KNOB 7", cc(22), focused_knob(Knob::Decay)),
    direct("KNOB 8", cc(23), focused_knob(Knob::Accent)),
    direct("PAD 0x00", note(0x00), PerformanceTarget::FocusDevice(0)),
    direct("PAD 0x01", note(0x01), PerformanceTarget::FocusDevice(1)),
    direct("PAD 0x02", note(0x02), PerformanceTarget::FocusDevice(2)),
    direct("PAD 0x03", note(0x03), PerformanceTarget::FocusDevice(3)),
    track("PAD 0x08", note(0x08), 0, focused_mute()),
    track("PAD 0x09", note(0x09), 1, focused_mute()),
    track("PAD 0x0A", note(0x0A), 2, focused_mute()),
    track("PAD 0x0B", note(0x0B), 3, focused_mute()),
    direct("PAD 0x10", note(0x10), focused_pattern_slot(0)),
    direct("PAD 0x11", note(0x11), focused_pattern_slot(1)),
    direct("PAD 0x12", note(0x12), focused_pattern_slot(2)),
    direct("PAD 0x13", note(0x13), focused_pattern_slot(3)),
    direct("PAD 0x14", note(0x14), focused_pattern_slot(4)),
    direct("PAD 0x15", note(0x15), focused_pattern_slot(5)),
    direct("PAD 0x16", note(0x16), focused_pattern_slot(6)),
    direct("PAD 0x17", note(0x17), focused_pattern_slot(7)),
    direct("PAD 0x18", note(0x18), PerformanceTarget::EffectPrev),
    direct("PAD 0x19", note(0x19), PerformanceTarget::EffectNext),
    direct("PAD 0x1A", note(0x1A), focused_fx_on()),
    direct("PAD 0x1B", note(0x1B), PerformanceTarget::Panic),
    direct(
        "PAD 0x20",
        note(0x20),
        PerformanceTarget::FocusEffect(EffectFocus::TrackFx0),
    ),
    direct(
        "PAD 0x21",
        note(0x21),
        PerformanceTarget::FocusEffect(EffectFocus::TrackFx1),
    ),
    direct(
        "PAD 0x22",
        note(0x22),
        PerformanceTarget::FocusEffect(EffectFocus::GlobalFx0),
    ),
    direct(
        "PAD 0x23",
        note(0x23),
        PerformanceTarget::FocusEffect(EffectFocus::GlobalFx1),
    ),
    direct(
        "TRACK SELECT 1",
        note_on(0, 0x33),
        PerformanceTarget::FocusDevice(0),
    ),
    direct(
        "TRACK SELECT 2",
        note_on(1, 0x33),
        PerformanceTarget::FocusDevice(1),
    ),
    direct(
        "TRACK SELECT 3",
        note_on(2, 0x33),
        PerformanceTarget::FocusDevice(2),
    ),
    direct(
        "TRACK SELECT 4",
        note_on(3, 0x33),
        PerformanceTarget::FocusDevice(3),
    ),
    // Record-arm row note 0x30 channels 0-3 (protocol v1.2 RECORD ARM = 0x30, channels 0-7) -> rack strip note arms.
    track("RECORD ARM 1", note_on(0, 0x30), 0, focused_arm_note()),
    track("RECORD ARM 2", note_on(1, 0x30), 1, focused_arm_note()),
    track("RECORD ARM 3", note_on(2, 0x30), 2, focused_arm_note()),
    track("RECORD ARM 4", note_on(3, 0x30), 3, focused_arm_note()),
    track("CLIP STOP 1", note_on(0, 0x34), 0, focused_mute()),
    track("CLIP STOP 2", note_on(1, 0x34), 1, focused_mute()),
    track("CLIP STOP 3", note_on(2, 0x34), 2, focused_mute()),
    track("CLIP STOP 4", note_on(3, 0x34), 3, focused_mute()),
    direct("SCENE 1", note(0x52), PerformanceTarget::Pause),
    direct("SCENE 2", note(0x53), PerformanceTarget::Panic),
    direct("SCENE 3", note(0x54), focused_pattern_prev()),
    direct("SCENE 4", note(0x55), focused_pattern_next()),
    direct("SCENE 5", note(0x56), focused_fx_on()),
    direct("PLAY", note(0x5B), PerformanceTarget::Play),
    direct("STOP", note(0x5C), PerformanceTarget::Stop),
    direct("RECORD", note(0x5D), PerformanceTarget::Record),
    direct("SHIFT", note(0x62), PerformanceTarget::NoteFocus),
];

// 6. Traktor Kontrol F1 — programmed in Controller Editor: faders CC 21-24, knobs CC 25-28,
// mute/STOP notes 60-63, pads notes 36-51.
static KONTROL_F1_BINDINGS: [TemplateBinding; 28] = [
    track("FADER 1", cc(21), 0, focused_volume()),
    track("FADER 2", cc(22), 1, focused_volume()),
    track("FADER 3", cc(23), 2, focused_volume()),
    track("FADER 4", cc(24), 3, focused_volume()),
    track("FILTER KNOB 1", cc(25), 0, focused_pan()),
    track("FILTER KNOB 2", cc(26), 1, focused_pan()),
    track("FILTER KNOB 3", cc(27), 2, focused_pan()),
    track("FILTER KNOB 4", cc(28), 3, focused_pan()),
    track("MUTE 1", note(60), 0, focused_mute()),
    track("MUTE 2", note(61), 1, focused_mute()),
    track("MUTE 3", note(62), 2, focused_mute()),
    track("MUTE 4", note(63), 3, focused_mute()),
    direct(
        "PAD ROW 1 COL 1",
        note(36),
        PerformanceTarget::FocusDevice(0),
    ),
    direct(
        "PAD ROW 1 COL 2",
        note(37),
        PerformanceTarget::FocusDevice(1),
    ),
    direct(
        "PAD ROW 1 COL 3",
        note(38),
        PerformanceTarget::FocusDevice(2),
    ),
    direct(
        "PAD ROW 1 COL 4",
        note(39),
        PerformanceTarget::FocusDevice(3),
    ),
    direct(
        "PAD ROW 2 COL 1",
        note(40),
        PerformanceTarget::FocusEffect(EffectFocus::TrackFx0),
    ),
    direct(
        "PAD ROW 2 COL 2",
        note(41),
        PerformanceTarget::FocusEffect(EffectFocus::TrackFx1),
    ),
    direct(
        "PAD ROW 2 COL 3",
        note(42),
        PerformanceTarget::FocusEffect(EffectFocus::GlobalFx0),
    ),
    direct(
        "PAD ROW 2 COL 4",
        note(43),
        PerformanceTarget::FocusEffect(EffectFocus::GlobalFx1),
    ),
    direct("PAD ROW 3 COL 1", note(44), PerformanceTarget::EffectPrev),
    direct("PAD ROW 3 COL 2", note(45), PerformanceTarget::EffectNext),
    direct("PAD ROW 3 COL 3", note(46), focused_fx_on()),
    direct("PAD ROW 3 COL 4", note(47), PerformanceTarget::StepMode),
    direct("PAD ROW 4 COL 1", note(48), PerformanceTarget::Play),
    direct("PAD ROW 4 COL 2", note(49), PerformanceTarget::Pause),
    direct("PAD ROW 4 COL 3", note(50), PerformanceTarget::Stop),
    direct("PAD ROW 4 COL 4", note(51), PerformanceTarget::Panic),
    // The encoder, SHIFT, SYNC/QUANT/CAPTURE/REVERSE/TYPE/SIZE and BROWSE buttons are deliberately unmapped.
];

// 7. GENERIC 8K/8P — fallback 8 knobs CC 21-28 and 8 pads notes 36-43.
static GENERIC_8K8P_BINDINGS: [TemplateBinding; 16] = [
    direct("KNOB 1", cc(21), focused_knob(Knob::Waveform)),
    direct("KNOB 2", cc(22), focused_knob(Knob::Tuning)),
    direct("KNOB 3", cc(23), focused_knob(Knob::Cutoff)),
    direct("KNOB 4", cc(24), focused_knob(Knob::Resonance)),
    direct("KNOB 5", cc(25), focused_knob(Knob::EnvMod)),
    direct("KNOB 6", cc(26), focused_knob(Knob::Decay)),
    direct("KNOB 7", cc(27), focused_knob(Knob::Accent)),
    direct("KNOB 8", cc(28), focused_volume()),
    direct("PAD 1", note(36), PerformanceTarget::FocusDevice(0)),
    direct("PAD 2", note(37), PerformanceTarget::FocusDevice(1)),
    direct("PAD 3", note(38), PerformanceTarget::FocusDevice(2)),
    direct("PAD 4", note(39), PerformanceTarget::FocusDevice(3)),
    direct("PAD 5", note(40), PerformanceTarget::EffectPrev),
    direct("PAD 6", note(41), PerformanceTarget::EffectNext),
    direct("PAD 7", note(42), focused_fx_on()),
    direct("PAD 8", note(43), PerformanceTarget::Panic),
];

static TEMPLATES: [ControllerTemplate; 7] = [
    ControllerTemplate {
        name: "E-MU Xboard25",
        port_match: Some("Xboard25"),
        note_focus: true,
        bindings: &XBOARD25_BINDINGS,
    },
    ControllerTemplate {
        name: "Korg nanoKONTROL2",
        port_match: Some("nanoKONTROL2"),
        note_focus: false,
        bindings: &NANOKONTROL2_BINDINGS,
    },
    ControllerTemplate {
        name: "Akai MPK mini",
        port_match: Some("MPK mini"),
        note_focus: true,
        bindings: &MPK_MINI_BINDINGS,
    },
    ControllerTemplate {
        name: "Akai APC40 Mk1",
        port_match: Some("APC40"),
        note_focus: false,
        bindings: &APC40_MK1_BINDINGS,
    },
    ControllerTemplate {
        name: "Akai APC40 Mk2",
        port_match: Some("APC40 mkII"),
        note_focus: false,
        bindings: &APC40_MK2_BINDINGS,
    },
    ControllerTemplate {
        name: "Traktor Kontrol F1",
        port_match: Some("Kontrol F1"),
        note_focus: false,
        bindings: &KONTROL_F1_BINDINGS,
    },
    ControllerTemplate {
        name: "GENERIC 8K/8P",
        port_match: None,
        note_focus: true,
        bindings: &GENERIC_8K8P_BINDINGS,
    },
];

/// Every shipped template, in the order the settings card lists them.
pub fn templates() -> &'static [ControllerTemplate] {
    &TEMPLATES
}

/// The template named `name`, if one ships under that caption.
pub fn by_name(name: &str) -> Option<&'static ControllerTemplate> {
    TEMPLATES.iter().find(|template| template.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_template_catalogue_has_unique_names_ports_and_complete_bindings() {
        let names: Vec<&str> = templates().iter().map(|template| template.name).collect();
        assert_eq!(
            names,
            vec![
                "E-MU Xboard25",
                "Korg nanoKONTROL2",
                "Akai MPK mini",
                "Akai APC40 Mk1",
                "Akai APC40 Mk2",
                "Traktor Kontrol F1",
                "GENERIC 8K/8P",
            ]
        );
        let focus: Vec<bool> = templates()
            .iter()
            .map(|template| template.note_focus)
            .collect();
        assert_eq!(focus, vec![true, false, true, false, false, false, true]);
        for (index, template) in templates().iter().enumerate() {
            for other in templates().iter().skip(index + 1) {
                if let (Some(a), Some(b)) = (template.port_match, other.port_match) {
                    assert_ne!(a.to_ascii_lowercase(), b.to_ascii_lowercase());
                }
            }
            let mut inputs = Vec::new();
            for binding in template.bindings {
                assert!(binding.control.is_ascii(), "{:?}", binding.control);
                let target = match binding.target {
                    TemplateTarget::Direct(target) | TemplateTarget::TrackAt { target, .. } => {
                        target
                    }
                };
                assert!(
                    !matches!(target, PerformanceTarget::AmpEnv { .. }),
                    "{} must not map an amp-envelope control",
                    template.name
                );
                assert!(
                    !inputs.contains(&binding.input),
                    "{} repeats input {:?}",
                    template.name,
                    binding.input
                );
                inputs.push(binding.input);
            }
            assert!(
                template.bindings.len() <= crate::midi::performance::MAX_BINDINGS,
                "{} exceeds MAX_BINDINGS",
                template.name
            );
        }
        assert!(by_name("Akai APC40 Mk1").is_some());
        assert!(by_name("none").is_none());
    }

    #[test]
    fn the_xboard_template_uses_the_documented_sixteen_knobs_and_note_focus() {
        let template = by_name("E-MU Xboard25").unwrap();
        assert_eq!(template.port_match, Some("Xboard25"));
        assert!(template.note_focus);
        let targets: Vec<PerformanceTarget> = template
            .bindings
            .iter()
            .map(|binding| match binding.target {
                TemplateTarget::Direct(target) => target,
                TemplateTarget::TrackAt { .. } => panic!("unexpected track placement"),
            })
            .collect();
        assert_eq!(
            targets,
            vec![
                focused_knob(Knob::Waveform),
                focused_knob(Knob::Tuning),
                focused_knob(Knob::Cutoff),
                focused_knob(Knob::Resonance),
                focused_knob(Knob::EnvMod),
                focused_knob(Knob::Decay),
                focused_knob(Knob::Accent),
                focused_volume(),
                focused_pan(),
                focused_send(0),
                focused_send(1),
                focused_fx_knob(0),
                focused_fx_knob(1),
                focused_fx_knob(2),
                PerformanceTarget::Swing {
                    device: DeviceScope::Focused,
                },
                PerformanceTarget::Tempo,
            ]
        );
        for (index, binding) in template.bindings.iter().enumerate() {
            assert_eq!(binding.input, cc(21 + index as u8));
        }
    }

    #[test]
    fn the_f1_template_maps_four_faders_four_pans_four_mutes_and_sixteen_pads() {
        let template = by_name("Traktor Kontrol F1").unwrap();
        assert_eq!(template.port_match, Some("Kontrol F1"));
        assert!(!template.note_focus);
        for (index, binding) in template.bindings.iter().take(8).enumerate() {
            match binding.target {
                TemplateTarget::TrackAt { slot, target } => {
                    assert_eq!(slot, index % 4);
                    if index < 4 {
                        assert_eq!(binding.input, cc(21 + index as u8));
                        assert_eq!(target, focused_volume());
                    } else {
                        assert_eq!(binding.input, cc(25 + (index - 4) as u8));
                        assert_eq!(target, focused_pan());
                    }
                }
                _ => panic!("fader knob should track a slot"),
            }
        }
        for (index, binding) in template.bindings.iter().skip(8).take(4).enumerate() {
            assert_eq!(binding.input, note(60 + index as u8));
            match binding.target {
                TemplateTarget::TrackAt { slot, target } => {
                    assert_eq!(slot, index);
                    assert_eq!(target, focused_mute());
                }
                _ => panic!("mute should track a slot"),
            }
        }
    }

    #[test]
    fn the_generic_and_mpk_templates_consume_their_pads_without_playing_notes() {
        for name in ["GENERIC 8K/8P", "Akai MPK mini"] {
            let template = by_name(name).unwrap();
            let pads: Vec<PerformanceTarget> = template
                .bindings
                .iter()
                .filter_map(|binding| match binding.input {
                    MidiInput::Note {
                        channel: None,
                        note,
                    } if (36..=43).contains(&note) => match binding.target {
                        TemplateTarget::Direct(target) => Some(target),
                        TemplateTarget::TrackAt { .. } => None,
                    },
                    _ => None,
                })
                .collect();
            assert_eq!(pads.len(), 8, "{name}");
            assert_eq!(pads[0], PerformanceTarget::FocusDevice(0));
            assert_eq!(pads[7], PerformanceTarget::Panic);
        }
    }
}
