use acid_core::delay::Division;
use acid_core::midi_fx::{EventBuffer, NoteEvent, Setting, TrackFx};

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
