use std::sync::Arc;

use acid_core::analysis::{dominant_hz, rms};
use acid_core::delay::Division;
use acid_core::engine::Engine;
use acid_core::midi_fx::{ChordSpread, ChordType, Setting};
use acid_core::pattern::{Pattern, Step};
use acid_core::pitch::Pitch;

const SR: f32 = 48_000.0;

fn render_engine(engine: &mut Engine, total: usize, block: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(total);
    let mut buf = vec![0.0f32; block];
    let mut left = total;
    while left > 0 {
        let n = left.min(block);
        engine.render(&mut buf[..n]);
        out.extend_from_slice(&buf[..n]);
        left -= n;
    }
    out
}

fn one_note_pattern(pitch: Pitch, octave: i8) -> Arc<Pattern> {
    let mut steps = [Step::rest(); 16];
    steps[0] = Step::note(pitch, octave);
    Arc::new(Pattern::from_steps(steps))
}

fn varied_pattern() -> Arc<Pattern> {
    let mut steps = [Step::rest(); 16];
    steps[0] = Step::note(Pitch::A, 1);
    steps[0].accent = true;
    steps[0].velocity = 110;
    steps[0].slide = true;
    steps[2] = Step::note(Pitch::C, 1);
    steps[2].length = 2;
    steps[5] = Step::note(Pitch::E, 2);
    steps[5].velocity = 70;
    steps[9] = Step::note(Pitch::G, 1);
    steps[9].slide = true;
    steps[10] = Step::note(Pitch::A, 1);
    Arc::new(Pattern::from_steps(steps))
}

fn slide_pattern() -> Arc<Pattern> {
    let mut steps = [Step::rest(); 16];
    steps[0] = Step::note(Pitch::A, 1);
    steps[0].slide = true;
    steps[1] = Step::note(Pitch::A, 2);
    Arc::new(Pattern::from_steps(steps))
}

#[test]
fn a_303_with_no_midi_effect_is_unchanged() {
    let mut plain = Engine::new(SR);
    plain.set_pattern(varied_pattern());
    plain.start();
    let plain_out = render_engine(&mut plain, 24_000, 512);

    let mut bypassed = Engine::new(SR);
    bypassed.set_pattern(varied_pattern());
    bypassed.set_midi_fx([None, None]);
    bypassed.start();
    let mut out = Vec::with_capacity(24_000);
    let mut buf = vec![0.0f32; 512];
    let mut left = 24_000;
    while left > 0 {
        let n = left.min(512);
        bypassed.set_midi_fx([None, None]);
        bypassed.render(&mut buf[..n]);
        out.extend_from_slice(&buf[..n]);
        left -= n;
    }
    assert_eq!(plain_out, out);
}

#[test]
fn a_303_midi_delay_echoes_a_pattern_step() {
    fn run(feedback: f32) -> Vec<f32> {
        let mut engine = Engine::new(SR);
        engine.set_bpm(120.0);
        engine.set_pattern(one_note_pattern(Pitch::A, 1));
        engine.set_midi_fx([
            Some(Setting::midi_delay(Division::Sixteenth, feedback, 0.5)),
            None,
        ]);
        engine.start();
        render_engine(&mut engine, 18_000, 512)
    }
    let wet = run(0.8);
    let dry = run(0.0);
    assert!(rms(&wet[1000..5000]) > 0.005, "the dry step sounds");
    assert!(rms(&dry[1000..5000]) > 0.005);
    assert!(
        rms(&wet[7000..9000]) > 0.002,
        "an echo sounds at the division: {}",
        rms(&wet[7000..9000])
    );
    assert!(
        rms(&dry[7000..9000]) < 0.0005,
        "zero feedback has no echo: {}",
        rms(&dry[7000..9000])
    );
    assert!(
        rms(&wet[13_500..14_500]) > 0.0005,
        "a second echo arrives: {}",
        rms(&wet[13_500..14_500])
    );
}

#[test]
fn a_303_chord_then_arp_plays_the_chord_tones_in_turn() {
    let mut engine = Engine::new(SR);
    engine.set_bpm(120.0);
    engine.set_midi_fx([
        Some(Setting::chord(
            ChordType::Major,
            ChordSpread::Close,
            0.0,
            false,
        )),
        Some(Setting::arpeggiator(
            Division::Sixteenth,
            0.5,
            1,
            false,
            false,
        )),
    ]);
    engine.midi_note_on(33, 127, false);
    let out = render_engine(&mut engine, 18_000, 512);

    let hz0 = dominant_hz(&out[500..2500], SR);
    let hz1 = dominant_hz(&out[6500..8500], SR);
    let hz2 = dominant_hz(&out[12_500..14_500], SR);
    let expected = [
        acid_core::pitch::midi_to_hz(33.0),
        acid_core::pitch::midi_to_hz(37.0),
        acid_core::pitch::midi_to_hz(40.0),
    ];
    for (measured, target) in [(hz0, expected[0]), (hz1, expected[1]), (hz2, expected[2])] {
        assert!(
            (measured - target).abs() / target < 0.12,
            "expected {target:.2} Hz, measured {measured:.2} Hz"
        );
    }
    assert!(hz0 < hz1 && hz1 < hz2, "{hz0} {hz1} {hz2}");
    engine.midi_note_off(33);
}

#[test]
fn a_303_slide_is_ignored_while_a_midi_effect_is_active_and_restored_when_bypassed() {
    let mut plain = Engine::new(SR);
    plain.set_bpm(120.0);
    plain.set_pattern(slide_pattern());
    plain.start();
    let baseline = render_engine(&mut plain, 9000, 512);

    let mut bypassed = Engine::new(SR);
    bypassed.set_bpm(120.0);
    bypassed.set_pattern(slide_pattern());
    bypassed.set_midi_fx([
        Some(Setting::midi_delay(Division::Sixteenth, 0.0, 0.5)),
        None,
    ]);
    bypassed.set_midi_fx([None, None]);
    bypassed.start();
    let restored = render_engine(&mut bypassed, 9000, 512);
    assert_eq!(baseline, restored, "bypass restores the slide exactly");

    let mut active = Engine::new(SR);
    active.set_bpm(120.0);
    active.set_pattern(slide_pattern());
    active.set_midi_fx([
        Some(Setting::midi_delay(Division::Sixteenth, 0.0, 0.5)),
        None,
    ]);
    active.start();
    let processed = render_engine(&mut active, 9000, 512);
    assert_ne!(baseline, processed);

    let glide_hz = dominant_hz(&baseline[6050..7074], SR);
    let jump_hz = dominant_hz(&processed[6050..7074], SR);
    assert!(
        glide_hz < 85.0,
        "the untouched slide is still gliding: {glide_hz:.1}"
    );
    assert!(
        jump_hz > 95.0,
        "the active MIDI effect ignores SLIDE: {jump_hz:.1}"
    );
}

#[test]
fn stopping_or_pausing_the_303_flushes_delay_and_arp_notes() {
    // Delay: stopping cancels the scheduled echo.
    let mut delay = Engine::new(SR);
    delay.set_bpm(120.0);
    delay.set_pattern(one_note_pattern(Pitch::A, 1));
    delay.set_midi_fx([
        Some(Setting::midi_delay(Division::Sixteenth, 0.8, 0.5)),
        None,
    ]);
    delay.start();
    let _ = render_engine(&mut delay, 1000, 512);
    delay.stop();
    let after_stop = render_engine(&mut delay, 12_000, 512);
    assert!(
        rms(&after_stop[6000..9000]) < 1e-4,
        "no echo after stop: {}",
        rms(&after_stop[6000..9000])
    );

    // Arp: pausing stops the ticking and releases the sounding note.
    let mut arp = Engine::new(SR);
    arp.set_bpm(120.0);
    arp.set_pattern(one_note_pattern(Pitch::A, 1));
    arp.set_midi_fx([
        Some(Setting::arpeggiator(
            Division::Sixteenth,
            0.5,
            1,
            false,
            false,
        )),
        None,
    ]);
    arp.start();
    let _ = render_engine(&mut arp, 1000, 512);
    arp.pause();
    let after_pause = render_engine(&mut arp, 15_000, 512);
    assert!(
        rms(&after_pause[2000..14_000]) < 1e-4,
        "no arp ticks after pause: {}",
        rms(&after_pause[2000..14_000])
    );
}

#[test]
fn bypassing_or_changing_a_midi_slot_releases_its_scheduled_notes() {
    let arp = Setting::arpeggiator(Division::Sixteenth, 0.5, 1, false, false);

    // Bypass: release the sounding generated note and stop ticking.
    let mut bypass = Engine::new(SR);
    bypass.set_bpm(120.0);
    bypass.set_midi_fx([Some(arp), None]);
    bypass.midi_note_on(33, 127, false);
    let _ = render_engine(&mut bypass, 1000, 512);
    bypass.set_midi_fx([None, None]);
    let after_bypass = render_engine(&mut bypass, 14_000, 512);
    assert!(
        rms(&after_bypass[1000..12_000]) < 1e-4,
        "bypass released the sounding tick: {}",
        rms(&after_bypass[1000..12_000])
    );

    // Changing the kind while active also releases the old effect's note.
    let mut change = Engine::new(SR);
    change.set_bpm(120.0);
    change.set_midi_fx([Some(arp), None]);
    change.midi_note_on(33, 127, false);
    let _ = render_engine(&mut change, 1000, 512);
    change.set_midi_fx([
        Some(Setting::midi_delay(Division::Sixteenth, 0.0, 0.5)),
        None,
    ]);
    let after_change = render_engine(&mut change, 14_000, 512);
    assert!(
        rms(&after_change[1000..12_000]) < 1e-4,
        "changing kind released the old note: {}",
        rms(&after_change[1000..12_000])
    );
}
