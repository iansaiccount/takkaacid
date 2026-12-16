use acid_core::delay::Division;
use acid_core::midi_fx::{
    ChordSpread, ChordType, EventBuffer, MAX_EVENT_BUFFER, NoteEvent, Setting, TrackFx,
};

struct Run {
    fx: TrackFx,
    now: u32,
}

impl Run {
    fn new(slots: [Option<Setting>; 2], bpm: f32, sample_rate: f32) -> Self {
        let mut fx = TrackFx::new();
        fx.configure(slots, bpm, sample_rate);
        Self { fx, now: 0 }
    }

    /// Process `n` samples and return events with offsets relative to the block start.
    fn block(&mut self, n: u32) -> Vec<(u32, NoteEvent)> {
        let mut out = EventBuffer::new();
        self.fx.process(n, &mut out);
        let mut events = Vec::with_capacity(out.len());
        for i in 0..out.len() {
            let timed = out.get(i).expect("index in range");
            events.push((timed.at, timed.event));
        }
        self.now += n;
        events
    }

    /// Process `n` samples and return events with absolute offsets since the run started.
    fn block_abs(&mut self, n: u32) -> Vec<(u32, NoteEvent)> {
        let start = self.now;
        self.block(n)
            .into_iter()
            .map(|(at, event)| (start + at, event))
            .collect()
    }

    /// Process `total` samples in chunks of `chunk`, collecting absolute event times.
    fn run_abs(&mut self, total: u32, chunk: u32, events: &mut Vec<(u32, NoteEvent)>) {
        let mut left = total;
        while left > 0 {
            let n = left.min(chunk);
            let block = self.block(n);
            for (at, event) in block {
                events.push((self.now - n + at, event));
            }
            left -= n;
        }
    }
}

#[test]
fn a_track_with_no_effect_passes_source_notes_through_unchanged() {
    let mut run = Run::new([None, None], 120.0, 48_000.0);
    run.fx.source_on(7, 60, 100, true, None);
    assert_eq!(
        run.block(128),
        vec![(
            0,
            NoteEvent {
                token: 7,
                note: 60,
                velocity: 100,
                accent: true,
                on: true,
            }
        )]
    );

    run.fx.source_off(7);
    assert_eq!(
        run.block(128),
        vec![(
            0,
            NoteEvent {
                token: 7,
                note: 60,
                velocity: 100,
                accent: true,
                on: false,
            }
        )]
    );

    run.fx.source_on(8, 64, 80, false, Some(50));
    assert_eq!(
        run.block(100),
        vec![
            (
                0,
                NoteEvent {
                    token: 8,
                    note: 64,
                    velocity: 80,
                    accent: false,
                    on: true,
                }
            ),
            (
                50,
                NoteEvent {
                    token: 8,
                    note: 64,
                    velocity: 80,
                    accent: false,
                    on: false,
                }
            ),
        ]
    );
}

#[test]
fn midi_delay_echoes_at_the_division_with_a_fixed_gate() {
    let setting = Setting::midi_delay(Division::Sixteenth, 0.9, 0.5);
    let mut run = Run::new([Some(setting), None], 120.0, 48_000.0);
    run.fx.source_on(1, 45, 127, true, None);
    let events = run.block(102_000);

    let dry = events[0].1;
    assert!(dry.on && dry.token == 1 && dry.note == 45 && dry.velocity == 127 && dry.accent);

    let mut echo_ons = Vec::new();
    for (at, event) in &events {
        if event.on && event.token != 1 {
            echo_ons.push((*at, *event));
        }
    }
    assert_eq!(echo_ons.len(), 16, "16 repeats before the return cap");
    for (k, (at, echo)) in echo_ons.iter().enumerate() {
        assert_eq!(*at, 6000 * (k as u32 + 1), "echo {} at the 1/16 grid", k);
        assert_eq!(echo.note, 45);
        let off = events
            .iter()
            .find(|(_, e)| !e.on && e.token == echo.token)
            .expect("every echo has an off");
        assert_eq!(off.0, *at + 3000, "echo lasts GATE x TIME");
    }
    for pair in echo_ons.windows(2) {
        assert!(
            pair[1].1.velocity <= pair[0].1.velocity,
            "each repeat is no louder than the last"
        );
    }
    assert!(echo_ons[0].1.velocity < 127);
    assert!(echo_ons[0].1.accent, "loud repeat keeps its accent");
    assert!(
        !echo_ons[2].1.accent,
        "a repeat below the accent threshold drops it"
    );
    for i in 0..echo_ons.len() {
        for j in i + 1..echo_ons.len() {
            assert_ne!(echo_ons[i].1.token, echo_ons[j].1.token);
        }
    }
}

#[test]
fn midi_delay_zero_feedback_has_no_echoes() {
    let setting = Setting::midi_delay(Division::Sixteenth, 0.0, 0.5);
    let mut run = Run::new([Some(setting), None], 120.0, 48_000.0);
    run.fx.source_on(1, 60, 127, false, None);
    let events = run.block(24_000);
    assert_eq!(
        events,
        vec![(
            0,
            NoteEvent {
                token: 1,
                note: 60,
                velocity: 127,
                accent: false,
                on: true,
            }
        )]
    );
}

#[test]
fn midi_delay_dry_note_off_leaves_scheduled_echoes_running() {
    let setting = Setting::midi_delay(Division::Sixteenth, 0.5, 0.5);
    let mut run = Run::new([Some(setting), None], 120.0, 48_000.0);
    run.fx.source_on(1, 60, 127, false, None);
    let first = run.block(100);
    assert!(first[0].1.on && first[0].1.token == 1);

    run.fx.source_off(1);
    let second = run.block(100);
    assert!(!second[0].1.on && second[0].1.token == 1);

    let third = run.block(12_000);
    let echo_ons: Vec<_> = third.iter().filter(|(_, e)| e.on).collect();
    assert_eq!(echo_ons.len(), 2, "echoes sound after the dry note is off");
    assert_eq!(echo_ons[0].0, 5800);
    assert_eq!(echo_ons[1].0, 11_800);
}

#[test]
fn flushing_a_delay_releases_every_sounding_echo_and_clears_pending() {
    let setting = Setting::midi_delay(Division::Sixteenth, 0.5, 0.5);
    let mut run = Run::new([Some(setting), None], 120.0, 48_000.0);
    run.fx.source_on(1, 60, 127, false, None);
    let _ = run.block(100);
    run.fx.source_off(1);
    let events = run.block(6000);
    let echo = events
        .iter()
        .find(|(_, e)| e.on && e.token != 1)
        .expect("first echo started");
    let echo_token = echo.1.token;

    let mut out = EventBuffer::new();
    run.fx.flush(&mut out);
    assert!(!out.is_empty());
    let flushed: Vec<_> = (0..out.len())
        .map(|i| out.get(i).expect("index in range"))
        .collect();
    assert!(flushed.iter().all(|timed| timed.at == 0));
    assert!(
        flushed
            .iter()
            .any(|timed| timed.event.token == echo_token && !timed.event.on),
        "flush released the sounding echo"
    );

    let later = run.block(30_000);
    assert!(later.is_empty(), "no pending repeats remain: {later:?}");
}

#[test]
fn processing_in_different_block_sizes_lands_events_on_the_same_samples() {
    fn render(chunk: u32) -> Vec<(u32, NoteEvent)> {
        let setting = Setting::midi_delay(Division::Sixteenth, 0.5, 0.5);
        let mut run = Run::new([Some(setting), None], 120.0, 48_000.0);
        run.fx.source_on(1, 60, 127, false, Some(1000));
        let mut events = Vec::new();
        run.run_abs(20_000, chunk, &mut events);
        events
    }

    let tiny = render(1);
    let odd = render(17);
    let block = render(64);
    assert_eq!(tiny, odd);
    assert_eq!(tiny, block);
    assert!(
        tiny.iter()
            .any(|(_, event)| event.on && event.token != 1 && event.note == 60),
        "an echo still lands after the dry note"
    );
    assert!(tiny.iter().any(|(_, event)| !event.on && event.token == 1));
}

#[test]
fn chord_types_emit_their_documented_intervals_and_drop_duplicate_and_out_of_range_pitches() {
    let cases: [(ChordType, &[u8]); 6] = [
        (ChordType::Fifth, &[60, 67]),
        (ChordType::Major, &[60, 64, 67]),
        (ChordType::Minor, &[60, 63, 67]),
        (ChordType::Suspended, &[60, 65, 67]),
        (ChordType::Seventh, &[60, 64, 67, 70]),
        (ChordType::MinorSeventh, &[60, 63, 67, 70]),
    ];
    for (chord, expected) in cases {
        let setting = Setting::chord(chord, ChordSpread::Close, 0.0, false);
        let mut run = Run::new([Some(setting), None], 120.0, 48_000.0);
        run.fx.source_on(1, 60, 100, true, None);
        let events = run.block(10);
        let ons: Vec<u8> = events
            .iter()
            .filter(|(_, e)| e.on)
            .map(|(_, e)| e.note)
            .collect();
        assert_eq!(ons, expected, "{chord:?}");
        assert!(events.iter().all(|(at, _)| *at == 0));
        assert!(
            events
                .iter()
                .all(|(_, e)| e.velocity == 100 && e.accent && e.token != 1)
        );
        let tokens: Vec<u32> = events.iter().map(|(_, e)| e.token).collect();
        for i in 0..tokens.len() {
            for j in i + 1..tokens.len() {
                assert_ne!(tokens[i], tokens[j]);
            }
        }
    }
    let setting = Setting::chord(ChordType::Seventh, ChordSpread::Close, 0.0, false);
    let mut run = Run::new([Some(setting), None], 120.0, 48_000.0);
    run.fx.source_on(1, 120, 100, false, None);
    let ons: Vec<u8> = run
        .block(10)
        .iter()
        .filter(|(_, e)| e.on)
        .map(|(_, e)| e.note)
        .collect();
    assert_eq!(ons, vec![120, 124, 127]);
}

#[test]
fn chord_spread_places_open_and_wide_voices() {
    let cases = [
        (ChordType::Major, ChordSpread::Close, vec![60, 64, 67]),
        (ChordType::Major, ChordSpread::Open, vec![60, 64, 79]),
        (ChordType::Major, ChordSpread::Wide, vec![60, 76, 79]),
        (ChordType::Fifth, ChordSpread::Open, vec![60, 79]),
        (ChordType::Fifth, ChordSpread::Wide, vec![60, 79]),
    ];
    for (chord, spread, expected) in cases {
        let setting = Setting::chord(chord, spread, 0.0, false);
        let mut run = Run::new([Some(setting), None], 120.0, 48_000.0);
        run.fx.source_on(1, 60, 100, false, None);
        let ons: Vec<u8> = run
            .block(10)
            .iter()
            .filter(|(_, e)| e.on)
            .map(|(_, e)| e.note)
            .collect();
        assert_eq!(ons, expected, "{chord:?} {spread:?}");
    }
}

#[test]
fn chord_strum_offsets_starts_and_note_off_covers_every_child() {
    let setting = Setting::chord(ChordType::Major, ChordSpread::Close, 10.0, false);
    let mut run = Run::new([Some(setting), None], 120.0, 48_000.0);
    run.fx.source_on(1, 60, 100, false, Some(300));
    let events = run.block(2000);
    let ons: Vec<(u32, u8)> = events
        .iter()
        .filter(|(_, e)| e.on)
        .map(|(at, e)| (*at, e.note))
        .collect();
    assert_eq!(ons, vec![(0, 60), (480, 64), (960, 67)]);
    let offs: Vec<(u32, u8)> = events
        .iter()
        .filter(|(_, e)| !e.on)
        .map(|(at, e)| (*at, e.note))
        .collect();
    assert_eq!(offs, vec![(300, 60), (780, 64), (1260, 67)]);

    let setting = Setting::chord(ChordType::Major, ChordSpread::Close, 10.0, true);
    let mut run = Run::new([Some(setting), None], 120.0, 48_000.0);
    run.fx.source_on(1, 60, 100, false, Some(300));
    let ons: Vec<(u32, u8)> = run
        .block(2000)
        .iter()
        .filter(|(_, e)| e.on)
        .map(|(at, e)| (*at, e.note))
        .collect();
    assert_eq!(ons, vec![(0, 67), (480, 64), (960, 60)]);

    let setting = Setting::chord(ChordType::Major, ChordSpread::Close, 100.0, false);
    let mut run = Run::new([Some(setting), None], 120.0, 48_000.0);
    run.fx.source_on(1, 60, 100, false, None);
    let first = run.block(1000);
    let root_token = first
        .iter()
        .find(|(_, e)| e.on)
        .expect("root started")
        .1
        .token;
    assert_eq!(first.iter().filter(|(_, e)| e.on).count(), 1);
    run.fx.source_off(1);
    let released = run.block(1000);
    assert!(
        released
            .iter()
            .any(|(at, e)| *at == 0 && !e.on && e.token == root_token)
    );
    let later = run.block(30_000);
    assert!(
        !later.iter().any(|(_, e)| e.on),
        "pending strummed starts were cancelled: {later:?}"
    );
}

#[test]
fn arp_walks_up_across_octaves_and_down_reverses_the_whole_list() {
    fn render(down: bool) -> Vec<(u32, u8)> {
        let setting = Setting::arpeggiator(Division::Sixteenth, 0.5, 2, down, false);
        let mut run = Run::new([Some(setting), None], 120.0, 48_000.0);
        run.fx.source_on(1, 60, 100, true, None);
        run.fx.source_on(2, 64, 90, false, None);
        run.block(30_000)
            .iter()
            .filter(|(_, e)| e.on)
            .map(|(at, e)| (*at, e.note))
            .collect()
    }
    assert_eq!(
        render(false),
        vec![
            (0, 60),
            (6000, 64),
            (12_000, 72),
            (18_000, 76),
            (24_000, 60)
        ]
    );
    assert_eq!(
        render(true),
        vec![
            (0, 76),
            (6000, 72),
            (12_000, 64),
            (18_000, 60),
            (24_000, 76)
        ]
    );
}

#[test]
fn arp_first_tick_fires_on_the_first_note_and_adding_notes_does_not_reset_phase() {
    let setting = Setting::arpeggiator(Division::Sixteenth, 0.5, 1, false, false);
    let mut run = Run::new([Some(setting), None], 120.0, 48_000.0);
    run.fx.source_on(1, 60, 100, false, None);
    let first = run.block_abs(100);
    let ons: Vec<(u32, u8)> = first
        .iter()
        .filter(|(_, e)| e.on)
        .map(|(at, e)| (*at, e.note))
        .collect();
    assert_eq!(ons, vec![(0, 60)]);

    let _ = run.block_abs(900);
    run.fx.source_on(2, 64, 100, false, None);
    let mid = run.block_abs(5000);
    assert!(
        !mid.iter().any(|(_, e)| e.on),
        "adding a note does not retrigger: {mid:?}"
    );
    let next = run.block_abs(1000);
    let ons: Vec<(u32, u8)> = next
        .iter()
        .filter(|(_, e)| e.on)
        .map(|(at, e)| (*at, e.note))
        .collect();
    assert_eq!(ons, vec![(6000, 64)]);
}

#[test]
fn arp_gate_ends_notes_before_the_next_tick_and_hold_latches_until_a_new_note() {
    let setting = Setting::arpeggiator(Division::Sixteenth, 1.0, 1, false, false);
    let mut run = Run::new([Some(setting), None], 120.0, 48_000.0);
    run.fx.source_on(1, 60, 100, false, None);
    let events = run.block(13_000);
    let ons: Vec<(u32, u8)> = events
        .iter()
        .filter(|(_, e)| e.on)
        .map(|(at, e)| (*at, e.note))
        .collect();
    assert_eq!(ons, vec![(0, 60), (6000, 60), (12_000, 60)]);
    let offs: Vec<u32> = events
        .iter()
        .filter(|(_, e)| !e.on)
        .map(|(at, _)| *at)
        .collect();
    assert_eq!(offs, vec![5999, 11_999]);

    let setting = Setting::arpeggiator(Division::Sixteenth, 0.5, 1, false, true);
    let mut run = Run::new([Some(setting), None], 120.0, 48_000.0);
    run.fx.source_on(1, 60, 100, false, None);
    let first = run.block_abs(100);
    assert!(first.iter().any(|(at, e)| *at == 0 && e.on && e.note == 60));
    run.fx.source_off(1);
    let _ = run.block_abs(5900);
    let latched = run.block_abs(100);
    let ons: Vec<(u32, u8)> = latched
        .iter()
        .filter(|(_, e)| e.on)
        .map(|(at, e)| (*at, e.note))
        .collect();
    assert_eq!(ons, vec![(6000, 60)], "HOLD keeps ticking after release");

    run.fx.source_on(2, 67, 100, false, None);
    let replaced = run.block_abs(100);
    let ons: Vec<(u32, u8)> = replaced
        .iter()
        .filter(|(_, e)| e.on)
        .map(|(at, e)| (*at, e.note))
        .collect();
    assert_eq!(ons, vec![(6100, 67)], "new note replaces the latch");
}

#[test]
fn chord_then_arp_in_two_slots_emits_a_sequence() {
    let chord = Setting::chord(ChordType::Major, ChordSpread::Close, 0.0, false);
    let arp = Setting::arpeggiator(Division::Sixteenth, 0.5, 1, false, false);
    let mut run = Run::new([Some(chord), Some(arp)], 120.0, 48_000.0);
    run.fx.source_on(1, 60, 100, false, None);
    let ons: Vec<(u32, u8)> = run
        .block_abs(25_000)
        .iter()
        .filter(|(_, e)| e.on)
        .map(|(at, e)| (*at, e.note))
        .collect();
    assert_eq!(
        ons,
        vec![
            (0, 60),
            (6000, 64),
            (12_000, 67),
            (18_000, 60),
            (24_000, 64)
        ]
    );
}

#[test]
fn bypass_passes_dry_notes_and_overflow_drops_without_growing() {
    let arp = Setting::arpeggiator(Division::Sixteenth, 0.5, 1, false, false);
    let mut run = Run::new([Some(arp), None], 120.0, 48_000.0);
    run.fx.source_on(1, 60, 100, false, None);
    let first = run.block(100);
    let generated_token = first.iter().find(|(_, e)| e.on).expect("arp tick").1.token;
    run.fx.configure([None, None], 120.0, 48_000.0);
    run.fx.source_on(2, 62, 90, true, None);
    let events = run.block(100);
    assert!(
        events
            .iter()
            .any(|(at, e)| *at == 0 && !e.on && e.token == generated_token),
        "bypass released the generated note: {events:?}"
    );
    assert!(
        events.iter().any(|(_, e)| e.on
            && e.token == 2
            && e.note == 62
            && e.velocity == 90
            && e.accent),
        "dry note passes through: {events:?}"
    );
    run.fx.source_off(2);
    let off = run.block(100);
    assert!(
        off.iter()
            .any(|(_, e)| !e.on && e.token == 2 && e.note == 62)
    );

    let chord = Setting::chord(ChordType::Seventh, ChordSpread::Close, 0.0, false);
    let mut run = Run::new([Some(chord), None], 120.0, 48_000.0);
    for i in 0..80u32 {
        run.fx
            .source_on(1000 + i, 40 + (i % 40) as u8, 100, false, None);
    }
    let events = run.block(10);
    assert!(events.len() <= MAX_EVENT_BUFFER);
    assert!(!events.is_empty());

    let arp = Setting::arpeggiator(Division::Sixteenth, 0.5, 4, false, false);
    let mut run = Run::new([Some(arp), None], 120.0, 48_000.0);
    for i in 0..40u32 {
        run.fx.source_on(2000 + i, i as u8, 100, false, None);
    }
    let events = run.block(100);
    assert!(events.len() <= MAX_EVENT_BUFFER);
}

#[test]
fn a_live_note_that_arrives_while_arp_runs_joins_without_retriggering() {
    let setting = Setting::arpeggiator(Division::Sixteenth, 0.5, 1, false, false);
    let mut run = Run::new([Some(setting), None], 120.0, 48_000.0);
    run.fx.source_on(1, 60, 100, false, None);
    let first = run.block_abs(100);
    assert!(first.iter().any(|(at, e)| *at == 0 && e.on && e.note == 60));
    run.fx.source_on(2, 67, 100, false, None);
    let events = run.block_abs(6000);
    let ons: Vec<(u32, u8)> = events
        .iter()
        .filter(|(_, e)| e.on)
        .map(|(at, e)| (*at, e.note))
        .collect();
    assert_eq!(ons, vec![(6000, 67)]);
}
