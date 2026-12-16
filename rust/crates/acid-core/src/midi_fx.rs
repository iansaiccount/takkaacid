//! MIDI effects: note-event catalogues and processors.

use crate::delay::Division;

/// Most held notes the MIDI arpeggiator tracks at once.
pub const MAX_HELD_NOTES: usize = 32;
/// Most future events (echoes, chord children, arp ticks) pending at once.
pub const MAX_PENDING_EVENTS: usize = 64;
/// Most output events a single `TrackFx::process` call can carry.
pub const MAX_EVENT_BUFFER: usize = 64;

/// The chord shapes the CHORD effect offers, in picker order.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum ChordType {
    Fifth,
    Major,
    Minor,
    Suspended,
    Seventh,
    MinorSeventh,
}

impl ChordType {
    /// Every chord shape, in the order the picker passes them.
    pub const ALL: [ChordType; 6] = [
        ChordType::Fifth,
        ChordType::Major,
        ChordType::Minor,
        ChordType::Suspended,
        ChordType::Seventh,
        ChordType::MinorSeventh,
    ];

    /// Where this chord shape sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|chord| *chord == self)
            .expect("every chord type is in ALL")
    }

    /// The chord at `index` in [`Self::ALL`]; an out-of-range index clamps to the last one.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The panel's ASCII caption.
    pub fn label(self) -> &'static str {
        match self {
            ChordType::Fifth => "5TH",
            ChordType::Major => "MAJ",
            ChordType::Minor => "MIN",
            ChordType::Suspended => "SUS",
            ChordType::Seventh => "7TH",
            ChordType::MinorSeventh => "MIN7",
        }
    }

    /// The intervals above the root, in semitones.
    pub fn intervals(self) -> &'static [i8] {
        match self {
            ChordType::Fifth => &[0, 7],
            ChordType::Major => &[0, 4, 7],
            ChordType::Minor => &[0, 3, 7],
            ChordType::Suspended => &[0, 5, 7],
            ChordType::Seventh => &[0, 4, 7, 10],
            ChordType::MinorSeventh => &[0, 3, 7, 10],
        }
    }
}

/// How the CHORD effect spreads a chord's tones.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum ChordSpread {
    Close,
    Open,
    Wide,
}

impl ChordSpread {
    /// Every spread, in the order the picker passes them.
    pub const ALL: [ChordSpread; 3] = [ChordSpread::Close, ChordSpread::Open, ChordSpread::Wide];

    /// Where this spread sits in [`Self::ALL`].
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|spread| *spread == self)
            .expect("every chord spread is in ALL")
    }

    /// The spread at `index` in [`Self::ALL`]; an out-of-range index clamps to the last one.
    pub fn from_index(index: usize) -> Self {
        Self::ALL[index.min(Self::ALL.len() - 1)]
    }

    /// The panel's ASCII caption.
    pub fn label(self) -> &'static str {
        match self {
            ChordSpread::Close => "CLOSE",
            ChordSpread::Open => "OPEN",
            ChordSpread::Wide => "WIDE",
        }
    }

    /// `chord`'s intervals after this spread is applied.
    pub fn voicing(self, chord: ChordType) -> Voicing {
        let base = chord.intervals();
        let len = base.len().min(4);
        let mut intervals = [0i8; 4];
        for (i, &interval) in base.iter().take(len).enumerate() {
            intervals[i] = match self {
                ChordSpread::Close => interval,
                ChordSpread::Open => {
                    if i + 1 == len {
                        interval + 12
                    } else {
                        interval
                    }
                }
                ChordSpread::Wide => {
                    if i == 0 {
                        interval
                    } else {
                        interval + 12
                    }
                }
            };
        }
        Voicing { intervals, len }
    }
}

/// A chord's tones in semitones above the root, at most four.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Voicing {
    intervals: [i8; 4],
    len: usize,
}

impl Voicing {
    /// The tones as a slice, root first.
    pub fn as_slice(&self) -> &[i8] {
        &self.intervals[..self.len]
    }
}

/// One MIDI effect slot's settings, already clamped.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Setting {
    MidiDelay {
        time: Division,
        feedback: f32,
        gate: f32,
    },
    Chord {
        chord: ChordType,
        spread: ChordSpread,
        strum_ms: f32,
        down: bool,
    },
    Arpeggiator {
        rate: Division,
        gate: f32,
        octaves: u8,
        down: bool,
        hold: bool,
    },
}

impl Setting {
    /// The MIDI delay with `feedback` and `gate` clamped to `0..=1`.
    pub fn midi_delay(time: Division, feedback: f32, gate: f32) -> Self {
        Setting::MidiDelay {
            time,
            feedback: feedback.clamp(0.0, 1.0),
            gate: gate.clamp(0.0, 1.0),
        }
    }

    /// The chord generator with `strum_ms` clamped to `0..=100`.
    pub fn chord(chord: ChordType, spread: ChordSpread, strum_ms: f32, down: bool) -> Self {
        Setting::Chord {
            chord,
            spread,
            strum_ms: strum_ms.clamp(0.0, 100.0),
            down,
        }
    }

    /// The arpeggiator with `gate` clamped to `0..=1` and `octaves` clamped to `1..=4`.
    pub fn arpeggiator(rate: Division, gate: f32, octaves: u8, down: bool, hold: bool) -> Self {
        Setting::Arpeggiator {
            rate,
            gate: gate.clamp(0.0, 1.0),
            octaves: octaves.clamp(1, 4),
            down,
            hold,
        }
    }
}

/// Velocity at or above which an accented note keeps its accent through repeats.
pub const ACCENT_VELOCITY_THRESHOLD: u8 = 100;

/// A token identifies one note as it travels through the effect chain.
pub type Token = u32;

/// One note event at the MIDI-effect boundary.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct NoteEvent {
    pub token: Token,
    pub note: u8,
    pub velocity: u8,
    pub accent: bool,
    pub on: bool,
}

/// A note event with its sample offset inside the current block.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TimedNoteEvent {
    pub at: u32,
    pub event: NoteEvent,
}

const EMPTY_NOTE: NoteEvent = NoteEvent {
    token: 0,
    note: 0,
    velocity: 0,
    accent: false,
    on: false,
};

const EMPTY_TIMED: TimedNoteEvent = TimedNoteEvent {
    at: 0,
    event: EMPTY_NOTE,
};

/// A fixed-capacity list of output events for one `TrackFx::process` call.
pub struct EventBuffer {
    events: [TimedNoteEvent; MAX_EVENT_BUFFER],
    len: usize,
}

impl EventBuffer {
    pub fn new() -> Self {
        Self {
            events: [EMPTY_TIMED; MAX_EVENT_BUFFER],
            len: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn get(&self, index: usize) -> Option<TimedNoteEvent> {
        (index < self.len).then(|| self.events[index])
    }

    fn clear(&mut self) {
        self.len = 0;
    }

    fn push(&mut self, at: u32, event: NoteEvent) -> bool {
        if self.len >= MAX_EVENT_BUFFER {
            return false;
        }
        self.events[self.len] = TimedNoteEvent { at, event };
        self.len += 1;
        true
    }
}

impl Default for EventBuffer {
    fn default() -> Self {
        Self::new()
    }
}

/// The most repeats one note schedules from the MIDI delay.
const MAX_DELAY_ECHOES: usize = 16;
/// Fixed child-voice table for the CHORD effect.
const MAX_CHORD_CHILDREN: usize = MAX_PENDING_EVENTS;
/// Fixed buffer for events passed from slot 1 to slot 2 within a block.
const MAX_INTERMEDIATE: usize = MAX_EVENT_BUFFER * 2;
/// Fixed input queue between `source_on/off` calls and `process`.
const MAX_SOURCE_QUEUE: usize = MAX_PENDING_EVENTS;
/// Fixed arp sequence capacity: four octaves of every held note.
const MAX_ARP_SEQUENCE: usize = MAX_HELD_NOTES * 4;
const GENERATED_TOKEN_BASE: Token = 0x8000_0000;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum PendingKind {
    Emit(NoteEvent),
    ArpTick,
    ArpAutoOff(Token),
}

#[derive(Copy, Clone)]
struct Pending {
    at: u64,
    kind: PendingKind,
}

struct PendingQueue {
    entries: [Pending; MAX_PENDING_EVENTS],
    len: usize,
}

impl PendingQueue {
    fn new() -> Self {
        let entry = Pending {
            at: 0,
            kind: PendingKind::ArpTick,
        };
        Self {
            entries: [entry; MAX_PENDING_EVENTS],
            len: 0,
        }
    }

    fn len(&self) -> usize {
        self.len
    }

    fn clear(&mut self) {
        self.len = 0;
    }

    fn first_at(&self) -> Option<u64> {
        (self.len > 0).then(|| self.entries[0].at)
    }

    fn insert(&mut self, at: u64, kind: PendingKind) -> bool {
        if self.len >= MAX_PENDING_EVENTS {
            return false;
        }
        let mut pos = self.len;
        while pos > 0 && self.entries[pos - 1].at > at {
            self.entries[pos] = self.entries[pos - 1];
            pos -= 1;
        }
        self.entries[pos] = Pending { at, kind };
        self.len += 1;
        true
    }

    fn pop_first(&mut self) -> Pending {
        let first = self.entries[0];
        for i in 1..self.len {
            self.entries[i - 1] = self.entries[i];
        }
        self.len -= 1;
        first
    }

    fn remove_where<F: FnMut(&Pending) -> bool>(&mut self, mut predicate: F) {
        let mut write = 0;
        for read in 0..self.len {
            if !predicate(&self.entries[read]) {
                self.entries[write] = self.entries[read];
                write += 1;
            }
        }
        self.len = write;
    }
}

#[derive(Copy, Clone)]
struct StageInput {
    at: u64,
    event: NoteEvent,
    length: Option<u32>,
}

const EMPTY_STAGE_INPUT: StageInput = StageInput {
    at: 0,
    event: EMPTY_NOTE,
    length: None,
};

trait Sink {
    fn emit(&mut self, at: u64, event: NoteEvent);
}

#[derive(Copy, Clone)]
struct AbsEvent {
    at: u64,
    event: NoteEvent,
}

const EMPTY_ABS: AbsEvent = AbsEvent {
    at: 0,
    event: EMPTY_NOTE,
};

struct EventList<const N: usize> {
    entries: [AbsEvent; N],
    len: usize,
}

impl<const N: usize> EventList<N> {
    fn new() -> Self {
        Self {
            entries: [EMPTY_ABS; N],
            len: 0,
        }
    }
}

impl<const N: usize> Sink for EventList<N> {
    fn emit(&mut self, at: u64, event: NoteEvent) {
        if self.len < N {
            self.entries[self.len] = AbsEvent { at, event };
            self.len += 1;
        }
    }
}

#[derive(Copy, Clone)]
struct Sounding {
    token: Token,
    note: u8,
    velocity: u8,
    accent: bool,
}

const EMPTY_SOUNDING: Sounding = Sounding {
    token: 0,
    note: 0,
    velocity: 0,
    accent: false,
};

struct FinalSink<'a> {
    start: u64,
    buffer: &'a mut EventBuffer,
    sounding: &'a mut [Sounding; MAX_PENDING_EVENTS],
    sounding_len: &'a mut usize,
}

impl Sink for FinalSink<'_> {
    fn emit(&mut self, at: u64, event: NoteEvent) {
        let rel = at.saturating_sub(self.start) as u32;
        if event.on {
            if *self.sounding_len >= MAX_PENDING_EVENTS {
                return;
            }
            if !self.buffer.push(rel, event) {
                return;
            }
            self.sounding[*self.sounding_len] = Sounding {
                token: event.token,
                note: event.note,
                velocity: event.velocity,
                accent: event.accent,
            };
            *self.sounding_len += 1;
        } else if self.buffer.push(rel, event) {
            let found = self.sounding[..*self.sounding_len]
                .iter()
                .position(|sounded| sounded.token == event.token);
            if let Some(pos) = found {
                let last = *self.sounding_len - 1;
                self.sounding[pos] = self.sounding[last];
                *self.sounding_len = last;
            }
        }
    }
}

struct TokenGen {
    current: Token,
}

impl TokenGen {
    fn new() -> Self {
        Self {
            current: GENERATED_TOKEN_BASE,
        }
    }

    fn take(&mut self) -> Token {
        let token = self.current;
        self.current = self.current.wrapping_add(1);
        if self.current < GENERATED_TOKEN_BASE {
            self.current = GENERATED_TOKEN_BASE;
        }
        token
    }
}

fn division_samples(division: Division, bpm: f32, sample_rate: f32) -> u32 {
    (division.seconds(bpm) * sample_rate).round().max(1.0) as u32
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum SlotKind {
    None,
    Delay,
    Chord,
    Arp,
}

impl SlotKind {
    pub fn of(setting: Option<Setting>) -> Self {
        match setting {
            None => SlotKind::None,
            Some(Setting::MidiDelay { .. }) => SlotKind::Delay,
            Some(Setting::Chord { .. }) => SlotKind::Chord,
            Some(Setting::Arpeggiator { .. }) => SlotKind::Arp,
        }
    }
}

struct DelayState {
    time: Division,
    feedback: f32,
    gate: f32,
    bpm: f32,
    sample_rate: f32,
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum ChildState {
    Free,
    Pending,
    Sounding,
}

#[derive(Copy, Clone)]
struct ChordChild {
    parent: Token,
    token: Token,
    note: u8,
    velocity: u8,
    accent: bool,
    state: ChildState,
}

const EMPTY_CHILD: ChordChild = ChordChild {
    parent: 0,
    token: 0,
    note: 0,
    velocity: 0,
    accent: false,
    state: ChildState::Free,
};

struct ChordState {
    chord: ChordType,
    spread: ChordSpread,
    strum_ms: f32,
    down: bool,
    sample_rate: f32,
    children: [ChordChild; MAX_CHORD_CHILDREN],
}

#[derive(Copy, Clone)]
struct ArpHeld {
    token: Token,
    note: u8,
    velocity: u8,
    accent: bool,
}

const EMPTY_HELD: ArpHeld = ArpHeld {
    token: 0,
    note: 0,
    velocity: 0,
    accent: false,
};

#[derive(Copy, Clone)]
struct ArpNote {
    note: u8,
    velocity: u8,
    accent: bool,
}

const EMPTY_ARP_NOTE: ArpNote = ArpNote {
    note: 0,
    velocity: 0,
    accent: false,
};

struct ArpState {
    rate: Division,
    gate: f32,
    octaves: u8,
    down: bool,
    hold: bool,
    bpm: f32,
    sample_rate: f32,
    pressed: [ArpHeld; MAX_HELD_NOTES],
    pressed_len: usize,
    active: [ArpHeld; MAX_HELD_NOTES],
    active_len: usize,
    tick_count: u64,
}

impl ArpState {
    fn remove_pressed(&mut self, token: Token) {
        if let Some(pos) = self.pressed[..self.pressed_len]
            .iter()
            .position(|held| held.token == token)
        {
            let last = self.pressed_len - 1;
            self.pressed[pos] = self.pressed[last];
            self.pressed_len = last;
        }
    }

    fn remove_active(&mut self, token: Token) {
        if let Some(pos) = self.active[..self.active_len]
            .iter()
            .position(|held| held.token == token)
        {
            let last = self.active_len - 1;
            self.active[pos] = self.active[last];
            self.active_len = last;
        }
    }

    fn add_pressed(&mut self, held: ArpHeld) {
        if self.pressed_len < MAX_HELD_NOTES
            && !self.pressed[..self.pressed_len]
                .iter()
                .any(|existing| existing.token == held.token)
        {
            self.pressed[self.pressed_len] = held;
            self.pressed_len += 1;
        }
    }

    fn add_active(&mut self, held: ArpHeld) {
        if self.active_len < MAX_HELD_NOTES
            && !self.active[..self.active_len]
                .iter()
                .any(|existing| existing.token == held.token)
        {
            self.active[self.active_len] = held;
            self.active_len += 1;
        }
    }

    fn build_sequence(&self) -> ([ArpNote; MAX_ARP_SEQUENCE], usize) {
        let mut base = [EMPTY_HELD; MAX_HELD_NOTES];
        let mut base_len = 0usize;
        for held in &self.active[..self.active_len] {
            if base_len < MAX_HELD_NOTES && !base[..base_len].iter().any(|b| b.note == held.note) {
                base[base_len] = *held;
                base_len += 1;
            }
        }
        for i in 1..base_len {
            let key = base[i];
            let mut j = i;
            while j > 0 && base[j - 1].note > key.note {
                base[j] = base[j - 1];
                j -= 1;
            }
            base[j] = key;
        }
        let mut sequence = [EMPTY_ARP_NOTE; MAX_ARP_SEQUENCE];
        let mut len = 0usize;
        for octave in 0..self.octaves {
            for held in &base[..base_len] {
                let note = i32::from(held.note) + 12 * i32::from(octave);
                if (0..=127).contains(&note) && len < MAX_ARP_SEQUENCE {
                    sequence[len] = ArpNote {
                        note: note as u8,
                        velocity: held.velocity,
                        accent: held.accent,
                    };
                    len += 1;
                }
            }
        }
        (sequence, len)
    }
}

// The processor states hold their fixed tables inline so the audio thread never allocates to switch a slot.
#[allow(clippy::large_enum_variant)]
enum Processor {
    Pass,
    Delay(DelayState),
    Chord(ChordState),
    Arp(ArpState),
}

struct Stage {
    processor: Processor,
    pending: PendingQueue,
}

impl Stage {
    fn pass() -> Self {
        Self {
            processor: Processor::Pass,
            pending: PendingQueue::new(),
        }
    }

    fn for_setting(setting: Option<Setting>, bpm: f32, sample_rate: f32) -> Self {
        let processor = match setting {
            None => Processor::Pass,
            Some(Setting::MidiDelay {
                time,
                feedback,
                gate,
            }) => Processor::Delay(DelayState {
                time,
                feedback,
                gate,
                bpm,
                sample_rate,
            }),
            Some(Setting::Chord {
                chord,
                spread,
                strum_ms,
                down,
            }) => Processor::Chord(ChordState {
                chord,
                spread,
                strum_ms,
                down,
                sample_rate,
                children: [EMPTY_CHILD; MAX_CHORD_CHILDREN],
            }),
            Some(Setting::Arpeggiator {
                rate,
                gate,
                octaves,
                down,
                hold,
            }) => Processor::Arp(ArpState {
                rate,
                gate,
                octaves,
                down,
                hold,
                bpm,
                sample_rate,
                pressed: [EMPTY_HELD; MAX_HELD_NOTES],
                pressed_len: 0,
                active: [EMPTY_HELD; MAX_HELD_NOTES],
                active_len: 0,
                tick_count: 0,
            }),
        };
        Self {
            processor,
            pending: PendingQueue::new(),
        }
    }

    fn reset(&mut self) {
        self.pending.clear();
        match &mut self.processor {
            Processor::Pass => {}
            Processor::Delay(_) => {}
            Processor::Chord(state) => {
                for child in &mut state.children {
                    child.state = ChildState::Free;
                }
            }
            Processor::Arp(state) => {
                state.pressed_len = 0;
                state.active_len = 0;
                state.tick_count = 0;
            }
        }
    }

    fn update_params(&mut self, setting: Option<Setting>, bpm: f32, sample_rate: f32) {
        let Stage { processor, pending } = self;
        match setting {
            None => {}
            Some(Setting::MidiDelay {
                time,
                feedback,
                gate,
            }) => {
                if let Processor::Delay(state) = processor {
                    state.time = time;
                    state.feedback = feedback;
                    state.gate = gate;
                    state.bpm = bpm;
                    state.sample_rate = sample_rate;
                }
            }
            Some(Setting::Chord {
                chord,
                spread,
                strum_ms,
                down,
            }) => {
                if let Processor::Chord(state) = processor {
                    state.chord = chord;
                    state.spread = spread;
                    state.strum_ms = strum_ms;
                    state.down = down;
                    state.sample_rate = sample_rate;
                }
            }
            Some(Setting::Arpeggiator {
                rate,
                gate,
                octaves,
                down,
                hold,
            }) => {
                if let Processor::Arp(state) = processor {
                    let was_hold = state.hold;
                    state.rate = rate;
                    state.gate = gate;
                    state.octaves = octaves;
                    state.down = down;
                    state.hold = hold;
                    state.bpm = bpm;
                    state.sample_rate = sample_rate;
                    if was_hold && !hold {
                        let mut write = 0;
                        for read in 0..state.active_len {
                            let held = state.active[read];
                            if state.pressed[..state.pressed_len]
                                .iter()
                                .any(|pressed| pressed.token == held.token)
                            {
                                state.active[write] = held;
                                write += 1;
                            }
                        }
                        state.active_len = write;
                        if state.active_len == 0 {
                            pending.remove_where(|p| matches!(p.kind, PendingKind::ArpTick));
                            state.tick_count = 0;
                        }
                    }
                }
            }
        }
    }

    fn process<S: Sink>(
        &mut self,
        inputs: &[StageInput],
        end: u64,
        tokens: &mut TokenGen,
        sink: &mut S,
    ) {
        let mut index = 0usize;
        loop {
            let next_input = inputs
                .get(index)
                .map(|input| input.at)
                .filter(|at| *at < end);
            let next_pending = self.pending.first_at().filter(|at| *at < end);
            let at = match (next_input, next_pending) {
                (None, None) => break,
                (Some(next), None) => next,
                (None, Some(next)) => next,
                (Some(a), Some(b)) => a.min(b),
            };
            while let Some(input) = inputs.get(index) {
                if input.at != at || input.at >= end {
                    break;
                }
                self.on_input(at, *input, tokens, sink);
                index += 1;
            }
            while let Some(due) = self.pending.first_at() {
                if due > at {
                    break;
                }
                let pending = self.pending.pop_first();
                self.on_pending(due, pending, tokens, sink);
            }
        }
    }

    fn on_input<S: Sink>(
        &mut self,
        at: u64,
        input: StageInput,
        tokens: &mut TokenGen,
        sink: &mut S,
    ) {
        let Stage { processor, pending } = self;
        match processor {
            Processor::Pass => {
                if input.event.on {
                    sink.emit(at, input.event);
                    if let Some(length) = input.length {
                        pending.insert(
                            at + u64::from(length),
                            PendingKind::Emit(NoteEvent {
                                on: false,
                                ..input.event
                            }),
                        );
                    }
                } else {
                    pending.remove_where(
                        |p| matches!(p.kind, PendingKind::Emit(e) if e.token == input.event.token && !e.on),
                    );
                    sink.emit(at, input.event);
                }
            }
            Processor::Delay(state) => {
                if input.event.on {
                    sink.emit(at, input.event);
                    if let Some(length) = input.length {
                        pending.insert(
                            at + u64::from(length),
                            PendingKind::Emit(NoteEvent {
                                on: false,
                                ..input.event
                            }),
                        );
                    }
                    let period = division_samples(state.time, state.bpm, state.sample_rate);
                    let gate_len = (state.gate * period as f32).round().max(0.0) as u64;
                    if state.feedback > 0.0 && input.event.velocity > 0 {
                        let mut level = f32::from(input.event.velocity);
                        for repeat in 1..=MAX_DELAY_ECHOES {
                            level *= state.feedback;
                            let velocity = level.round().clamp(0.0, 127.0) as u8;
                            if velocity == 0 {
                                break;
                            }
                            if pending.len() + 2 > MAX_PENDING_EVENTS {
                                break;
                            }
                            let token = tokens.take();
                            let accent =
                                input.event.accent && velocity >= ACCENT_VELOCITY_THRESHOLD;
                            let on = NoteEvent {
                                token,
                                note: input.event.note,
                                velocity,
                                accent,
                                on: true,
                            };
                            let off = NoteEvent { on: false, ..on };
                            let due = at + u64::from(period) * repeat as u64;
                            pending.insert(due, PendingKind::Emit(on));
                            pending.insert(due + gate_len, PendingKind::Emit(off));
                        }
                    }
                } else {
                    pending.remove_where(
                        |p| matches!(p.kind, PendingKind::Emit(e) if e.token == input.event.token && !e.on),
                    );
                    sink.emit(at, input.event);
                }
            }
            Processor::Chord(state) => {
                if input.event.on {
                    let voicing = state.spread.voicing(state.chord);
                    let mut notes = [0u8; 4];
                    let mut count = 0usize;
                    for &interval in voicing.as_slice() {
                        let raw = i16::from(input.event.note) + i16::from(interval);
                        let note = raw.clamp(0, 127) as u8;
                        if !notes[..count].contains(&note) {
                            notes[count] = note;
                            count += 1;
                        }
                    }
                    let down = state.down;
                    let sample_rate = state.sample_rate;
                    let strum_ms = state.strum_ms;
                    for i in 0..count {
                        let note = if down { notes[count - 1 - i] } else { notes[i] };
                        let delay = (strum_ms * i as f32 / 1000.0 * sample_rate)
                            .round()
                            .max(0.0) as u64;
                        let start = at + delay;
                        let need = if input.length.is_some() { 2 } else { 1 };
                        if pending.len() + need > MAX_PENDING_EVENTS {
                            break;
                        }
                        let Some(slot) = state
                            .children
                            .iter()
                            .position(|child| child.state == ChildState::Free)
                        else {
                            break;
                        };
                        let token = tokens.take();
                        let on = NoteEvent {
                            token,
                            note,
                            velocity: input.event.velocity,
                            accent: input.event.accent,
                            on: true,
                        };
                        state.children[slot] = ChordChild {
                            parent: input.event.token,
                            token,
                            note,
                            velocity: on.velocity,
                            accent: on.accent,
                            state: ChildState::Pending,
                        };
                        pending.insert(start, PendingKind::Emit(on));
                        if let Some(length) = input.length {
                            pending.insert(
                                start + u64::from(length),
                                PendingKind::Emit(NoteEvent { on: false, ..on }),
                            );
                        }
                    }
                } else {
                    for i in 0..MAX_CHORD_CHILDREN {
                        let child = state.children[i];
                        if child.state == ChildState::Free || child.parent != input.event.token {
                            continue;
                        }
                        pending.remove_where(
                            |p| matches!(p.kind, PendingKind::Emit(e) if e.token == child.token),
                        );
                        if child.state == ChildState::Sounding {
                            sink.emit(
                                at,
                                NoteEvent {
                                    token: child.token,
                                    note: child.note,
                                    velocity: child.velocity,
                                    accent: child.accent,
                                    on: false,
                                },
                            );
                        }
                        state.children[i].state = ChildState::Free;
                    }
                }
            }
            Processor::Arp(state) => {
                if input.event.on {
                    let mut was_empty = state.active_len == 0;
                    if state.hold && state.pressed_len == 0 && !was_empty {
                        state.active_len = 0;
                        pending.remove_where(|p| matches!(p.kind, PendingKind::ArpTick));
                        was_empty = true;
                    }
                    let held = ArpHeld {
                        token: input.event.token,
                        note: input.event.note,
                        velocity: input.event.velocity,
                        accent: input.event.accent,
                    };
                    state.add_pressed(held);
                    state.add_active(held);
                    if was_empty && state.active_len > 0 {
                        state.tick_count = 0;
                        pending.remove_where(|p| matches!(p.kind, PendingKind::ArpTick));
                        pending.insert(at, PendingKind::ArpTick);
                    }
                    if let Some(length) = input.length {
                        pending.insert(
                            at + u64::from(length),
                            PendingKind::ArpAutoOff(input.event.token),
                        );
                    }
                } else {
                    pending.remove_where(
                        |p| matches!(p.kind, PendingKind::ArpAutoOff(t) if t == input.event.token),
                    );
                    arp_release(state, pending, input.event.token);
                }
            }
        }
    }

    fn on_pending<S: Sink>(
        &mut self,
        at: u64,
        pending: Pending,
        tokens: &mut TokenGen,
        sink: &mut S,
    ) {
        let Stage {
            processor,
            pending: queue,
        } = self;
        match pending.kind {
            PendingKind::Emit(event) => {
                match processor {
                    Processor::Pass => sink.emit(at, event),
                    Processor::Delay(_) => sink.emit(at, event),
                    Processor::Chord(state) => {
                        if let Some(child) = state.children.iter_mut().find(|child| {
                            child.token == event.token && child.state != ChildState::Free
                        }) {
                            if event.on {
                                if child.state == ChildState::Pending {
                                    child.state = ChildState::Sounding;
                                }
                            } else if child.state == ChildState::Sounding {
                                child.state = ChildState::Free;
                            }
                        }
                        sink.emit(at, event);
                    }
                    Processor::Arp(_) => sink.emit(at, event),
                }
            }
            PendingKind::ArpTick => {
                if let Processor::Arp(state) = processor {
                    arp_tick(state, queue, tokens, at, sink);
                }
            }
            PendingKind::ArpAutoOff(token) => {
                if let Processor::Arp(state) = processor {
                    arp_release(state, queue, token);
                }
            }
        }
    }
}

fn arp_release(state: &mut ArpState, queue: &mut PendingQueue, token: Token) {
    state.remove_pressed(token);
    if !state.hold {
        state.remove_active(token);
    }
    queue.remove_where(|p| matches!(p.kind, PendingKind::ArpAutoOff(t) if t == token));
    if state.active_len == 0 {
        queue.remove_where(|p| matches!(p.kind, PendingKind::ArpTick));
        state.tick_count = 0;
    }
}

fn arp_tick<S: Sink>(
    state: &mut ArpState,
    queue: &mut PendingQueue,
    tokens: &mut TokenGen,
    at: u64,
    sink: &mut S,
) {
    if state.active_len == 0 {
        return;
    }
    let period = division_samples(state.rate, state.bpm, state.sample_rate);
    let (sequence, seq_len) = state.build_sequence();
    if seq_len == 0 {
        return;
    }
    let step = state.tick_count as usize % seq_len;
    let position = if state.down { seq_len - 1 - step } else { step };
    state.tick_count = state.tick_count.wrapping_add(1);
    let chosen = sequence[position];
    let gate_len = ((state.gate * period as f32).round() as u32).min(period.saturating_sub(1));
    if queue.len() + 2 <= MAX_PENDING_EVENTS {
        let token = tokens.take();
        let on = NoteEvent {
            token,
            note: chosen.note,
            velocity: chosen.velocity,
            accent: chosen.accent,
            on: true,
        };
        let off = NoteEvent { on: false, ..on };
        sink.emit(at, on);
        queue.insert(at + u64::from(gate_len), PendingKind::Emit(off));
        queue.insert(at + u64::from(period), PendingKind::ArpTick);
    } else if queue.len() < MAX_PENDING_EVENTS {
        queue.insert(at + u64::from(period), PendingKind::ArpTick);
    }
}

#[derive(Copy, Clone)]
struct QueuedSource {
    event: NoteEvent,
    length: Option<u32>,
}

const EMPTY_QUEUED: QueuedSource = QueuedSource {
    event: EMPTY_NOTE,
    length: None,
};

struct SourceQueue {
    entries: [QueuedSource; MAX_SOURCE_QUEUE],
    len: usize,
}

impl SourceQueue {
    fn new() -> Self {
        Self {
            entries: [EMPTY_QUEUED; MAX_SOURCE_QUEUE],
            len: 0,
        }
    }

    fn push(&mut self, queued: QueuedSource) -> bool {
        if self.len >= MAX_SOURCE_QUEUE {
            return false;
        }
        self.entries[self.len] = queued;
        self.len += 1;
        true
    }

    fn clear(&mut self) {
        self.len = 0;
    }
}

#[derive(Copy, Clone)]
struct SourceNote {
    token: Token,
    note: u8,
    velocity: u8,
    accent: bool,
    active: bool,
    seq: u64,
}

const EMPTY_SOURCE_NOTE: SourceNote = SourceNote {
    token: 0,
    note: 0,
    velocity: 0,
    accent: false,
    active: false,
    seq: 0,
};

#[derive(Copy, Clone)]
struct SourceExpiry {
    at: u64,
    token: Token,
    seq: u64,
}

const EMPTY_EXPIRY: SourceExpiry = SourceExpiry {
    at: 0,
    token: 0,
    seq: 0,
};

struct ExpiryQueue {
    entries: [SourceExpiry; MAX_PENDING_EVENTS],
    len: usize,
}

impl ExpiryQueue {
    fn new() -> Self {
        Self {
            entries: [EMPTY_EXPIRY; MAX_PENDING_EVENTS],
            len: 0,
        }
    }

    fn insert(&mut self, expiry: SourceExpiry) -> bool {
        if self.len >= MAX_PENDING_EVENTS {
            return false;
        }
        let mut pos = self.len;
        while pos > 0 && self.entries[pos - 1].at > expiry.at {
            self.entries[pos] = self.entries[pos - 1];
            pos -= 1;
        }
        self.entries[pos] = expiry;
        self.len += 1;
        true
    }

    fn clear(&mut self) {
        self.len = 0;
    }

    fn cleanup(&mut self, notes: &mut [SourceNote; MAX_HELD_NOTES], until: u64) {
        let mut write = 0;
        for read in 0..self.len {
            let expiry = self.entries[read];
            if expiry.at <= until {
                if let Some(note) = notes.iter_mut().find(|note| {
                    note.token == expiry.token && note.active && note.seq == expiry.seq
                }) {
                    note.active = false;
                }
            } else {
                self.entries[write] = expiry;
                write += 1;
            }
        }
        self.len = write;
    }
}

/// The per-track MIDI-effect chain: up to two slots, sample-accurate and allocation-free.
pub struct TrackFx {
    slots: [Option<Setting>; 2],
    kinds: [SlotKind; 2],
    stages: [Stage; 2],
    pass: Stage,
    tokens: TokenGen,
    now: u64,
    source_queue: SourceQueue,
    source_notes: [SourceNote; MAX_HELD_NOTES],
    source_seq: u64,
    expiries: ExpiryQueue,
    sounding: [Sounding; MAX_PENDING_EVENTS],
    sounding_len: usize,
    release_queue: [NoteEvent; MAX_PENDING_EVENTS],
    release_len: usize,
}

impl TrackFx {
    pub fn new() -> Self {
        Self {
            slots: [None, None],
            kinds: [SlotKind::None, SlotKind::None],
            stages: std::array::from_fn(|_| Stage::pass()),
            pass: Stage::pass(),
            tokens: TokenGen::new(),
            now: 0,
            source_queue: SourceQueue::new(),
            source_notes: [EMPTY_SOURCE_NOTE; MAX_HELD_NOTES],
            source_seq: 0,
            expiries: ExpiryQueue::new(),
            sounding: [EMPTY_SOUNDING; MAX_PENDING_EVENTS],
            sounding_len: 0,
            release_queue: [EMPTY_NOTE; MAX_PENDING_EVENTS],
            release_len: 0,
        }
    }

    /// Set the two slots and the tempo/sample rate; the `None` slot is transparent.
    ///
    /// A slot changing kind, or being bypassed, releases every sounding note through the next `process` or `flush`
    /// and clears pending repeats, ticks and latches. Parameter changes within the same kind keep the phase going.
    pub fn configure(&mut self, slots: [Option<Setting>; 2], bpm: f32, sample_rate: f32) {
        let new_kinds = [SlotKind::of(slots[0]), SlotKind::of(slots[1])];
        let changed = new_kinds[0] != self.kinds[0] || new_kinds[1] != self.kinds[1];
        if changed {
            self.release_and_reset();
            self.stages = std::array::from_fn(|i| Stage::for_setting(slots[i], bpm, sample_rate));
            self.pass = Stage::pass();
        } else {
            for (i, setting) in slots.into_iter().enumerate() {
                self.stages[i].update_params(setting, bpm, sample_rate);
            }
        }
        self.slots = slots;
        self.kinds = new_kinds;
    }

    /// Queue a source note-on at the current sample. `length` is its duration in samples when known.
    pub fn source_on(
        &mut self,
        token: Token,
        note: u8,
        velocity: u8,
        accent: bool,
        length: Option<u32>,
    ) {
        let event = NoteEvent {
            token,
            note,
            velocity,
            accent,
            on: true,
        };
        if !self.source_queue.push(QueuedSource { event, length }) {
            return;
        }
        self.source_seq = self.source_seq.wrapping_add(1);
        let seq = self.source_seq;
        let slot = if let Some(pos) = self
            .source_notes
            .iter()
            .position(|stored| stored.active && stored.token == token)
        {
            pos
        } else if let Some(pos) = self.source_notes.iter().position(|stored| !stored.active) {
            pos
        } else {
            let mut oldest = 0;
            for i in 1..MAX_HELD_NOTES {
                if self.source_notes[i].seq < self.source_notes[oldest].seq {
                    oldest = i;
                }
            }
            oldest
        };
        self.source_notes[slot] = SourceNote {
            token,
            note,
            velocity,
            accent,
            active: true,
            seq,
        };
        if let Some(length) = length {
            self.expiries.insert(SourceExpiry {
                at: self.now + u64::from(length),
                token,
                seq,
            });
        }
    }

    /// Queue a source note-off at the current sample, if the token is active.
    pub fn source_off(&mut self, token: Token) {
        let Some(pos) = self
            .source_notes
            .iter()
            .position(|stored| stored.active && stored.token == token)
        else {
            return;
        };
        let stored = self.source_notes[pos];
        self.source_notes[pos].active = false;
        let event = NoteEvent {
            token,
            note: stored.note,
            velocity: stored.velocity,
            accent: stored.accent,
            on: false,
        };
        let _ = self.source_queue.push(QueuedSource {
            event,
            length: None,
        });
    }

    /// Run `samples` samples and collect the output events in `out`, in nondecreasing `at`.
    pub fn process(&mut self, samples: u32, out: &mut EventBuffer) {
        out.clear();
        if samples == 0 {
            return;
        }
        let start = self.now;
        let end = start + u64::from(samples);

        let mut source_inputs = [EMPTY_STAGE_INPUT; MAX_SOURCE_QUEUE];
        let mut source_len = 0usize;
        for i in 0..self.source_queue.len {
            if source_len >= MAX_SOURCE_QUEUE {
                break;
            }
            let queued = self.source_queue.entries[i];
            source_inputs[source_len] = StageInput {
                at: start,
                event: queued.event,
                length: queued.length,
            };
            source_len += 1;
        }
        self.source_queue.clear();

        let active0 = self.slots[0].is_some();
        let active1 = self.slots[1].is_some();

        let TrackFx {
            stages,
            pass,
            tokens,
            now,
            source_notes,
            expiries,
            sounding,
            sounding_len,
            release_queue,
            release_len,
            ..
        } = self;

        let mut sink = FinalSink {
            start,
            buffer: out,
            sounding,
            sounding_len,
        };
        for &event in release_queue.iter().take(*release_len) {
            sink.emit(start, event);
        }
        *release_len = 0;

        match (active0, active1) {
            (false, false) => {
                pass.process(&source_inputs[..source_len], end, tokens, &mut sink);
            }
            (true, false) => {
                stages[0].process(&source_inputs[..source_len], end, tokens, &mut sink);
            }
            (false, true) => {
                stages[1].process(&source_inputs[..source_len], end, tokens, &mut sink);
            }
            (true, true) => {
                let mut mid = EventList::<MAX_INTERMEDIATE>::new();
                stages[0].process(&source_inputs[..source_len], end, tokens, &mut mid);
                let mut mid_inputs = [EMPTY_STAGE_INPUT; MAX_INTERMEDIATE];
                for (i, entry) in mid.entries.iter().take(mid.len).enumerate() {
                    mid_inputs[i] = StageInput {
                        at: entry.at,
                        event: entry.event,
                        length: None,
                    };
                }
                stages[1].process(&mid_inputs[..mid.len], end, tokens, &mut sink);
            }
        }
        expiries.cleanup(source_notes, end);
        *now = end;
    }

    /// Release every sounding output note at `at = 0` and clear all pending and held state.
    pub fn flush(&mut self, out: &mut EventBuffer) {
        out.clear();
        for i in 0..self.release_len {
            let event = self.release_queue[i];
            if !out.push(0, event) {
                break;
            }
        }
        self.release_len = 0;
        for i in 0..self.sounding_len {
            let sounded = self.sounding[i];
            let event = NoteEvent {
                token: sounded.token,
                note: sounded.note,
                velocity: sounded.velocity,
                accent: sounded.accent,
                on: false,
            };
            if !out.push(0, event) {
                break;
            }
        }
        self.sounding_len = 0;
        self.pass.reset();
        for stage in &mut self.stages {
            stage.reset();
        }
        self.source_queue.clear();
        self.expiries.clear();
        for note in &mut self.source_notes {
            note.active = false;
        }
    }

    fn release_and_reset(&mut self) {
        for i in 0..self.sounding_len {
            if self.release_len >= MAX_PENDING_EVENTS {
                break;
            }
            let sounded = self.sounding[i];
            self.release_queue[self.release_len] = NoteEvent {
                token: sounded.token,
                note: sounded.note,
                velocity: sounded.velocity,
                accent: sounded.accent,
                on: false,
            };
            self.release_len += 1;
        }
        self.sounding_len = 0;
        self.pass.reset();
        for stage in &mut self.stages {
            stage.reset();
        }
        self.source_queue.clear();
        self.expiries.clear();
        for note in &mut self.source_notes {
            note.active = false;
        }
    }
}

impl Default for TrackFx {
    fn default() -> Self {
        Self::new()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::delay::Division;

    #[test]
    fn chord_types_pin_their_intervals() {
        assert_eq!(ChordType::Fifth.intervals(), &[0, 7][..]);
        assert_eq!(ChordType::Major.intervals(), &[0, 4, 7][..]);
        assert_eq!(ChordType::Minor.intervals(), &[0, 3, 7][..]);
        assert_eq!(ChordType::Suspended.intervals(), &[0, 5, 7][..]);
        assert_eq!(ChordType::Seventh.intervals(), &[0, 4, 7, 10][..]);
        assert_eq!(ChordType::MinorSeventh.intervals(), &[0, 3, 7, 10][..]);
    }

    #[test]
    fn chord_spread_lifts_the_expected_tones() {
        assert_eq!(
            ChordSpread::Close.voicing(ChordType::Major).as_slice(),
            &[0, 4, 7][..]
        );
        assert_eq!(
            ChordSpread::Open.voicing(ChordType::Major).as_slice(),
            &[0, 4, 19][..]
        );
        assert_eq!(
            ChordSpread::Wide.voicing(ChordType::Major).as_slice(),
            &[0, 16, 19][..]
        );
        assert_eq!(
            ChordSpread::Open.voicing(ChordType::Fifth).as_slice(),
            &[0, 19][..]
        );
        assert_eq!(
            ChordSpread::Wide.voicing(ChordType::Fifth).as_slice(),
            &[0, 19][..]
        );
    }

    #[test]
    fn settings_clamp_continuous_fields() {
        assert_eq!(
            Setting::midi_delay(Division::Eighth, 2.0, -0.5),
            Setting::MidiDelay {
                time: Division::Eighth,
                feedback: 1.0,
                gate: 0.0,
            }
        );
        assert_eq!(
            Setting::midi_delay(Division::Quarter, -1.0, 2.0),
            Setting::MidiDelay {
                time: Division::Quarter,
                feedback: 0.0,
                gate: 1.0,
            }
        );
        assert_eq!(
            Setting::chord(ChordType::Major, ChordSpread::Open, 150.0, true),
            Setting::Chord {
                chord: ChordType::Major,
                spread: ChordSpread::Open,
                strum_ms: 100.0,
                down: true,
            }
        );
        assert_eq!(
            Setting::chord(ChordType::Minor, ChordSpread::Wide, -5.0, false),
            Setting::Chord {
                chord: ChordType::Minor,
                spread: ChordSpread::Wide,
                strum_ms: 0.0,
                down: false,
            }
        );
        assert_eq!(
            Setting::arpeggiator(Division::Sixteenth, 1.5, 0, false, true),
            Setting::Arpeggiator {
                rate: Division::Sixteenth,
                gate: 1.0,
                octaves: 1,
                down: false,
                hold: true,
            }
        );
        assert_eq!(
            Setting::arpeggiator(Division::Eighth, -1.0, 9, true, false),
            Setting::Arpeggiator {
                rate: Division::Eighth,
                gate: 0.0,
                octaves: 4,
                down: true,
                hold: false,
            }
        );
    }

    #[test]
    fn catalogues_round_trip_and_are_named() {
        let mut labels: Vec<&str> = Vec::new();
        for (i, chord) in ChordType::ALL.into_iter().enumerate() {
            assert_eq!(chord.index(), i);
            assert_eq!(ChordType::from_index(i), chord);
            assert!(!chord.label().is_empty());
            assert!(chord.label().is_ascii());
            assert!(!labels.contains(&chord.label()));
            labels.push(chord.label());
        }
        assert_eq!(labels.len(), ChordType::ALL.len());

        let mut labels: Vec<&str> = Vec::new();
        for (i, spread) in ChordSpread::ALL.into_iter().enumerate() {
            assert_eq!(spread.index(), i);
            assert_eq!(ChordSpread::from_index(i), spread);
            assert!(!spread.label().is_empty());
            assert!(spread.label().is_ascii());
            assert!(!labels.contains(&spread.label()));
            labels.push(spread.label());
        }
        assert_eq!(labels.len(), ChordSpread::ALL.len());
    }
}
