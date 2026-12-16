use acid_core::delay::Division;
use acid_core::fm::{Fm, FmMachine, FmPatch, PackedVoice};
use acid_core::lfo::{Dest, Setting};
use acid_core::midi_fx;
use acid_core::pattern::{Note, Pattern};
use acid_core::pitch::Pitch;
use acid_core::sampler::{PolySurface, Tone};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fm")
}

fn patch(name: &str) -> Arc<FmPatch> {
    let hex = fs::read_to_string(fixture_dir().join(format!("{name}.hex"))).unwrap();
    let hex = hex.trim();
    let bytes: Vec<u8> = (0..hex.len() / 2)
        .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap())
        .collect();
    let mut arr = [0u8; 128];
    arr.copy_from_slice(&bytes);
    Arc::new(FmPatch::from_packed(&PackedVoice(arr)))
}

fn lfos() -> [Setting; 2] {
    [Setting::default(), Setting::default()]
}

fn machine(patch: Arc<FmPatch>) -> FmMachine {
    let algo = patch.algorithm;
    let mut m = FmMachine::new(48_000.0, patch);
    m.set_params(Tone::LAUNCH, lfos(), algo);
    m
}

fn render_seconds(m: &mut FmMachine, seconds: f32) -> Vec<f32> {
    let mut out = vec![0.0f32; (48_000.0 * seconds) as usize];
    m.render(&mut out);
    out
}

fn finite_and_bounded(out: &[f32]) {
    assert!(out.iter().all(|x| x.is_finite()));
    assert!(out.iter().all(|x| x.abs() <= 1.0));
}

#[test]
fn fm_voices_allocate_steal_and_release_by_owner_without_clicks() {
    let p = patch("algo01_ratio");
    let mut m = machine(p.clone());
    let seq_id = m.strike(60, 0.8, false).expect("sequence voice");
    assert!(PolySurface::token_active(&m, seq_id));
    m.note_on(64, 0.8);
    assert_eq!(m.sounding(), 2);
    assert!(m.is_held(64));
    assert!(!m.is_held(60));

    m.release_note(seq_id);
    assert!(m.is_held(64));
    let _ = render_seconds(&mut m, 0.2);
    assert!(!PolySurface::token_active(&m, seq_id));
    assert!(m.is_held(64));

    // Fill the fixed pool; further strikes steal without growing the count.
    for i in 0..12 {
        let _ = m.strike(48 + i, 0.9, i % 2 == 0);
    }
    assert_eq!(m.sounding(), 8);
    let out = render_seconds(&mut m, 0.05);
    finite_and_bounded(&out);

    // Releasing a key does not release a sequence token on the same pitch.
    let mut m2 = machine(p);
    m2.note_on(60, 0.9);
    let id = m2.strike(60, 0.9, false).unwrap();
    m2.note_off(60);
    assert!(!m2.is_held(60));
    assert!(PolySurface::token_active(&m2, id));
    m2.release_note(id);
    let out = render_seconds(&mut m2, 2.0);
    finite_and_bounded(&out);
    assert_eq!(m2.sounding(), 0);
}

#[test]
fn fm_release_tail_is_governed_by_dx7_envelopes_not_a_vca_envelope() {
    let p = patch("algo01_ratio");
    let mut m = machine(p);
    m.note_on(60, 1.0);
    let _ = render_seconds(&mut m, 0.02);
    assert_eq!(m.sounding(), 1);
    m.note_off(60);
    assert!(!m.is_held(60));
    // The voice remains active through its DX7 release tail.
    let mut out = vec![0.0f32; 128];
    m.render(&mut out);
    assert_eq!(m.sounding(), 1, "release tail still sounding after key-up");
    let tail = render_seconds(&mut m, 2.0);
    finite_and_bounded(&tail);
    assert_eq!(m.sounding(), 0, "voice retires when its envelopes finish");
}

#[test]
fn fm_tone_stage_and_rack_lfos_apply_after_the_operator_sum() {
    let p = patch("algo01_ratio");
    let mut low = machine(p.clone());
    low.set_params(
        Tone {
            cutoff: 0.05,
            ..Tone::LAUNCH
        },
        lfos(),
        p.algorithm,
    );
    let mut high = machine(p.clone());
    high.set_params(
        Tone {
            cutoff: 0.95,
            ..Tone::LAUNCH
        },
        lfos(),
        p.algorithm,
    );
    low.note_on(60, 0.9);
    high.note_on(60, 0.9);
    let a = render_seconds(&mut low, 0.02);
    let b = render_seconds(&mut high, 0.02);
    finite_and_bounded(&a);
    finite_and_bounded(&b);
    assert_ne!(a, b, "CUT OFF changes the post-FM filter");

    let mut accented = machine(p.clone());
    let _ = accented.strike(60, 0.9, true);
    let mut plain = machine(p.clone());
    let _ = plain.strike(60, 0.9, false);
    let a = render_seconds(&mut accented, 0.02);
    let b = render_seconds(&mut plain, 0.02);
    assert_ne!(a, b, "ACCENT changes the post-FM stage");

    let mut tuned = machine(p.clone());
    tuned.set_params(
        Tone {
            tuning: 0.0,
            ..Tone::LAUNCH
        },
        lfos(),
        p.algorithm,
    );
    let mut tuned_up = machine(p.clone());
    tuned_up.set_params(
        Tone {
            tuning: 1.0,
            ..Tone::LAUNCH
        },
        lfos(),
        p.algorithm,
    );
    tuned.note_on(60, 0.9);
    tuned_up.note_on(60, 0.9);
    let a = render_seconds(&mut tuned, 0.02);
    let b = render_seconds(&mut tuned_up, 0.02);
    assert_ne!(a, b, "TUNING transposes the FM note");

    let mut with_lfo = machine(p.clone());
    let set = Setting {
        rate: 0.8,
        depth: 1.0,
        dest: Dest::Cutoff,
        ..Setting::default()
    };
    with_lfo.set_params(Tone::LAUNCH, [set, Setting::default()], p.algorithm);
    let mut no_lfo = machine(p.clone());
    with_lfo.note_on(60, 0.9);
    no_lfo.note_on(60, 0.9);
    let a = render_seconds(&mut with_lfo, 0.05);
    let b = render_seconds(&mut no_lfo, 0.05);
    assert_ne!(a, b, "rack LFO cutoff destination modulates the FM voice");

    let mut pitch_lfo = machine(p.clone());
    let pitch_set = Setting {
        rate: 0.5,
        depth: 1.0,
        dest: Dest::Pitch,
        ..Setting::default()
    };
    pitch_lfo.set_params(Tone::LAUNCH, [pitch_set, Setting::default()], p.algorithm);
    let mut no_pitch_lfo = machine(p.clone());
    pitch_lfo.note_on(60, 0.9);
    no_pitch_lfo.note_on(60, 0.9);
    let a = render_seconds(&mut pitch_lfo, 0.05);
    let b = render_seconds(&mut no_pitch_lfo, 0.05);
    assert_ne!(a, b, "rack LFO pitch destination modulates the FM voice");

    let mut panned = machine(p.clone());
    let pan_set = Setting {
        rate: 0.5,
        depth: 1.0,
        dest: Dest::Pan,
        ..Setting::default()
    };
    panned.set_params(Tone::LAUNCH, [pan_set, Setting::default()], 0);
    panned.note_on(60, 0.9);
    let _ = render_seconds(&mut panned, 0.05);
    assert!(
        panned.pan().abs() > 0.0,
        "PAN destination reaches the mixer"
    );
}

#[test]
fn fm_pattern_and_live_notes_play_through_poly_player_and_midi_fx() {
    let p = patch("algo01_ratio");
    let mut fm = Fm::new(48_000.0, p.clone());
    fm.set_params(Tone::LAUNCH, lfos(), p.algorithm);
    fm.set_bpm(120.0);
    let mut pattern = Pattern::empty();
    assert!(
        pattern
            .add_note(Note::new(Pitch::C, 4, 110, false, 0, 2))
            .is_some()
    );
    fm.set_pattern(Arc::new(pattern));
    fm.start();
    let mut out = vec![0.0f32; 4_800];
    fm.render(&mut out);
    finite_and_bounded(&out);
    assert!(out.iter().any(|x| *x != 0.0), "pattern note should sound");
    fm.stop();
    let mut tail = vec![0.0f32; 48_000];
    fm.render(&mut tail);
    finite_and_bounded(&tail);

    // Live note + arpeggiator MIDI effect + reverse/transpose on the FM performer.
    fm.set_midi_fx([
        Some(midi_fx::Setting::arpeggiator(
            Division::Sixteenth,
            0.5,
            2,
            false,
            false,
        )),
        None,
    ]);
    fm.set_transpose(12);
    fm.set_reverse(true);
    fm.note_on(60, 0.9);
    let mut live = vec![0.0f32; 4_800];
    fm.render(&mut live);
    finite_and_bounded(&live);
    assert!(live.iter().any(|x| *x != 0.0), "arp should output notes");
    fm.note_off(60);
    fm.stop();
    let mut flush = vec![0.0f32; 4_800];
    fm.render(&mut flush);
    finite_and_bounded(&flush);
}

#[test]
fn fm_render_is_block_size_independent_and_free_of_nan_or_clipping() {
    let p = patch("fixed_mode");
    let render = |chunks: &[usize]| {
        let mut m = machine(p.clone());
        m.set_params(Tone::LAUNCH, lfos(), p.algorithm);
        m.note_on(60, 0.9);
        let mut out = vec![0.0f32; 1_024];
        let mut pos = 0;
        let mut idx = 0;
        while pos < out.len() {
            let take = chunks[idx % chunks.len()].min(out.len() - pos);
            m.render(&mut out[pos..pos + take]);
            pos += take;
            idx += 1;
        }
        out
    };
    let one = render(&[1_024]);
    let split = render(&[1, 17, 64, 100, 7]);
    finite_and_bounded(&one);
    assert_eq!(
        one, split,
        "block size must not change the rendered samples"
    );
}

#[test]
fn algo_change_applies_to_the_holding_voice() {
    let p = patch("algo01_ratio");
    let mut m = machine(p.clone());
    m.note_on(60, 0.9);
    let first = render_seconds(&mut m, 0.02);
    m.set_params(Tone::LAUNCH, lfos(), 1);
    let second = render_seconds(&mut m, 0.02);
    assert_ne!(
        first, second,
        "set_params algorithm applies while a voice holds"
    );
}
