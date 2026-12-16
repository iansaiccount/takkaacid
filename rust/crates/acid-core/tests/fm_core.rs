use acid_core::fm::{
    ALGORITHMS, FmEnvelope, FmLfo, FmPatch, FmPitchEnvelope, FmVoiceCore, PackedVoice,
    algorithm_flags,
};
use std::fs;
use std::path::PathBuf;

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fm")
}

fn load_patch(name: &str) -> FmPatch {
    let hex = fs::read_to_string(fixture_dir().join(format!("{name}.hex"))).expect("fixture hex");
    let bytes: Vec<u8> = (0..hex.trim().len() / 2)
        .map(|i| u8::from_str_radix(&hex.trim()[i * 2..i * 2 + 2], 16).unwrap())
        .collect();
    let mut arr = [0u8; 128];
    arr.copy_from_slice(&bytes);
    FmPatch::from_packed(&PackedVoice(arr))
}

fn load_golden(name: &str) -> Vec<i32> {
    let raw = fs::read(fixture_dir().join(format!("{name}.i32"))).expect("fixture i32");
    raw.as_chunks::<4>()
        .0
        .iter()
        .map(|c| i32::from_le_bytes(*c))
        .collect()
}

fn render_fixture(name: &str, core: &mut FmVoiceCore) -> Vec<i32> {
    let patch = load_patch(name);
    core.set_patch(&patch);
    core.note_on(60, 100);
    let mut out = vec![0i32; 16 * 64];
    core.render_raw(&mut out);
    core.note_off();
    let mut tail = vec![0i32; 12 * 64];
    core.render_raw(&mut tail);
    out.extend_from_slice(&tail);
    out
}

#[test]
fn algorithm_tables_and_feedback_order_match_the_reference() {
    let expected: [[u8; 6]; 32] = [
        [0xc1, 0x11, 0x11, 0x14, 0x01, 0x14],
        [0x01, 0x11, 0x11, 0x14, 0xc1, 0x14],
        [0xc1, 0x11, 0x14, 0x01, 0x11, 0x14],
        [0x41, 0x11, 0x94, 0x01, 0x11, 0x14],
        [0xc1, 0x14, 0x01, 0x14, 0x01, 0x14],
        [0x41, 0x94, 0x01, 0x14, 0x01, 0x14],
        [0xc1, 0x11, 0x05, 0x14, 0x01, 0x14],
        [0x01, 0x11, 0xc5, 0x14, 0x01, 0x14],
        [0x01, 0x11, 0x05, 0x14, 0xc1, 0x14],
        [0x01, 0x05, 0x14, 0xc1, 0x11, 0x14],
        [0xc1, 0x05, 0x14, 0x01, 0x11, 0x14],
        [0x01, 0x05, 0x05, 0x14, 0xc1, 0x14],
        [0xc1, 0x05, 0x05, 0x14, 0x01, 0x14],
        [0xc1, 0x05, 0x11, 0x14, 0x01, 0x14],
        [0x01, 0x05, 0x11, 0x14, 0xc1, 0x14],
        [0xc1, 0x11, 0x02, 0x25, 0x05, 0x14],
        [0x01, 0x11, 0x02, 0x25, 0xc5, 0x14],
        [0x01, 0x11, 0x11, 0xc5, 0x05, 0x14],
        [0xc1, 0x14, 0x14, 0x01, 0x11, 0x14],
        [0x01, 0x05, 0x14, 0xc1, 0x14, 0x14],
        [0x01, 0x14, 0x14, 0xc1, 0x14, 0x14],
        [0xc1, 0x14, 0x14, 0x14, 0x01, 0x14],
        [0xc1, 0x14, 0x14, 0x01, 0x14, 0x04],
        [0xc1, 0x14, 0x14, 0x14, 0x04, 0x04],
        [0xc1, 0x14, 0x14, 0x04, 0x04, 0x04],
        [0xc1, 0x05, 0x14, 0x01, 0x14, 0x04],
        [0x01, 0x05, 0x14, 0xc1, 0x14, 0x04],
        [0x04, 0xc1, 0x11, 0x14, 0x01, 0x14],
        [0xc1, 0x14, 0x01, 0x14, 0x04, 0x04],
        [0x04, 0xc1, 0x11, 0x14, 0x04, 0x04],
        [0xc1, 0x14, 0x04, 0x04, 0x04, 0x04],
        [0xc4, 0x04, 0x04, 0x04, 0x04, 0x04],
    ];
    assert_eq!(ALGORITHMS, expected);
    for (i, row) in expected.iter().enumerate() {
        assert_eq!(algorithm_flags(i as u8), *row);
    }
}

#[test]
fn operator_envelopes_follow_dx7_four_rate_four_level_stages() {
    let mut env = FmEnvelope::default();
    env.set([99, 50, 50, 50], [99, 70, 40, 0], 99 << 5, 0, 44_100);
    assert_eq!(env.stage(), 0);
    let mut stages = vec![env.stage()];
    assert!(env.sample_block() > 0);
    for _ in 0..50_000 {
        env.sample_block();
        if *stages.last().unwrap() != env.stage() {
            stages.push(env.stage());
        }
        if env.stage() == 3 {
            break;
        }
    }
    assert_eq!(env.stage(), 3, "held envelope settles at its sustain stage");
    assert_eq!(stages, vec![0, 1, 2, 3]);
    let before_up = env.level();
    env.keyup();
    assert!(!env.is_down());
    for _ in 0..5_000 {
        env.sample_block();
        if env.is_finished() {
            break;
        }
    }
    assert!(env.level() <= before_up);
    assert!(env.is_finished());
}

#[test]
fn feedback_special_algorithms_four_six_and_thirty_two_differ_from_the_naive_loop() {
    for name in ["algo04_fb", "algo06_fb", "algo32_fb"] {
        let golden = load_golden(name);
        let mut core = FmVoiceCore::new(44_100.0);
        assert_eq!(render_fixture(name, &mut core), golden, "{name}");
        // Turning feedback off must change the golden signal (the special
        // feedback paths are exercised).
        let mut no_fb = load_patch(name);
        no_fb.feedback = 0;
        core.set_patch(&no_fb);
        core.note_on(60, 100);
        let mut out = vec![0i32; 16 * 64];
        core.render_raw(&mut out);
        assert_ne!(out, golden[..16 * 64], "{name} with no feedback");
    }
}

#[test]
fn ratio_fixed_modes_detune_and_key_scaling_change_frequency_as_expected() {
    let source = load_patch("fixed_mode");
    let mut base = FmVoiceCore::new(44_100.0);
    assert_eq!(
        render_fixture("fixed_mode", &mut base),
        load_golden("fixed_mode")
    );

    let mut changed = source.clone();
    changed.operators[0].freq_fine = 90;
    let mut core = FmVoiceCore::new(44_100.0);
    core.set_patch(&changed);
    core.note_on(60, 100);
    let mut out = vec![0i32; 8 * 64];
    core.render_raw(&mut out);
    assert_ne!(out, load_golden("fixed_mode")[..8 * 64]);

    let mut changed = source.clone();
    changed.operators[1].detune = 2;
    core.set_patch(&changed);
    core.note_on(60, 100);
    let mut out = vec![0i32; 8 * 64];
    core.render_raw(&mut out);
    assert_ne!(out, load_golden("fixed_mode")[..8 * 64]);

    let mut changed = source.clone();
    changed.operators[1].break_point = 80;
    changed.operators[1].right_curve = 2;
    changed.operators[1].right_depth = 99;
    core.set_patch(&changed);
    core.note_on(90, 100);
    let mut out = vec![0i32; 8 * 64];
    core.render_raw(&mut out);
    assert_ne!(out, load_golden("fixed_mode")[..8 * 64]);

    // A ratio-mode carrier doubled coarse should cross zero about twice as often.
    let mut ratio = load_patch("algo01_ratio");
    ratio.algorithm = 31;
    ratio.feedback = 0;
    for op in &mut ratio.operators {
        op.output_level = 0;
    }
    ratio.operators[5].output_level = 99;
    ratio.operators[5].osc_mode = 0;
    ratio.operators[5].freq_coarse = 1;
    ratio.operators[5].rates = [99, 99, 99, 99];
    ratio.operators[5].levels = [99, 99, 99, 99];
    ratio.operators[5].amp_mod_sensitivity = 0;
    let crossings = |coarse: u8| {
        let mut p = ratio.clone();
        p.operators[5].freq_coarse = coarse;
        let mut c = FmVoiceCore::new(44_100.0);
        c.set_patch(&p);
        c.note_on(60, 100);
        let mut out = vec![0i32; 2048];
        c.render_raw(&mut out);
        out.windows(2).filter(|w| w[0] <= 0 && w[1] > 0).count()
    };
    let c1 = crossings(1);
    let c2 = crossings(2);
    assert!(c1 > 2, "carrier should oscillate (got {c1})");
    let ratio_measured = c2 as f32 / c1 as f32;
    assert!(
        (1.7..2.3).contains(&ratio_measured),
        "got ratio {ratio_measured}"
    );
}

#[test]
fn lfo_and_pitch_envelope_shape_pitch_and_amplitude_with_delay_and_key_sync() {
    let golden = load_golden("pitch_env_lfo");
    let mut core = FmVoiceCore::new(44_100.0);
    assert_eq!(render_fixture("pitch_env_lfo", &mut core), golden);

    let mut flat = load_patch("pitch_env_lfo");
    flat.pitch_levels = [50, 50, 50, 50];
    flat.lfo_pmd = 0;
    flat.lfo_amd = 0;
    flat.pitch_mod_sensitivity = 0;
    core.set_patch(&flat);
    core.note_on(60, 100);
    let mut out = vec![0i32; 16 * 64];
    core.render_raw(&mut out);
    assert_ne!(out, golden[..16 * 64]);

    let mut lfo = FmLfo::default();
    let params = [99u8, 40, 0, 0, 1, 0]; // fast, with delay, key sync, triangle
    lfo.reset(&params, 44_100, 64);
    lfo.keydown();
    let mut delays = vec![];
    for _ in 0..200 {
        delays.push(lfo.delay());
    }
    assert!(delays.contains(&0), "delay should silence early blocks");
    assert!(
        delays.iter().any(|&d| d > 0 && d < (1 << 24)),
        "delay ramps in"
    );

    let mut lfo_a = FmLfo::default();
    let mut lfo_b = FmLfo::default();
    lfo_a.reset(&params, 44_100, 64);
    lfo_b.reset(&params, 44_100, 64);
    lfo_a.keydown();
    lfo_b.keydown();
    for _ in 0..7 {
        lfo_a.sample_block();
        lfo_b.sample_block();
    }
    lfo_a.keydown();
    lfo_b.keydown();
    assert_eq!(
        lfo_a.sample_block(),
        lfo_b.sample_block(),
        "key sync resets phase"
    );

    let mut pe = FmPitchEnvelope::new(44_100);
    pe.set([99, 99, 99, 99], [45, 62, 38, 50]);
    let start = pe.level();
    let mut moved = false;
    for _ in 0..10 {
        let next = pe.sample_block();
        if next != start {
            moved = true;
            break;
        }
    }
    assert!(moved, "pitch envelope should move the pitch level");
}

#[test]
fn render_block_size_does_not_change_output() {
    let patch = load_patch("algo01_ratio");
    let golden = load_golden("algo01_ratio");
    let total = golden.len();
    let down = 16 * 64;

    for chunk in [1usize, 17, 64, 100] {
        let mut core = FmVoiceCore::new(44_100.0);
        core.set_patch(&patch);
        core.note_on(60, 100);
        let mut out = vec![0i32; total];
        let mut pos = 0;
        while pos < total {
            let take = chunk.min(total - pos).min(down - pos.min(down)).max(1);
            let take = if pos < down {
                take.min(down - pos)
            } else {
                (total - pos).min(chunk)
            };
            core.render_raw(&mut out[pos..pos + take]);
            pos += take;
            if pos == down {
                core.note_off();
            }
        }
        assert_eq!(out, golden, "chunk {chunk}");
    }
}

#[test]
fn raw_render_matches_reference_golden_vectors_at_44k1() {
    for name in [
        "algo01_ratio",
        "algo04_fb",
        "algo06_fb",
        "algo32_fb",
        "fixed_mode",
        "pitch_env_lfo",
    ] {
        let mut core = FmVoiceCore::new(44_100.0);
        let got = render_fixture(name, &mut core);
        let want = load_golden(name);
        assert_eq!(got.len(), want.len());
        if got != want {
            let first = got
                .iter()
                .zip(want.iter())
                .position(|(a, b)| a != b)
                .unwrap();
            panic!(
                "{name}: first mismatch at sample {first} (block {}, offset {}): got {} want {}",
                first / 64,
                first % 64,
                got[first],
                want[first]
            );
        }
    }
}

#[test]
fn timing_at_48k_matches_the_44k1_reference_within_one_control_block() {
    // Envelope timing in seconds should match between host rates.
    let samples_until_finished = |fs: u32| -> usize {
        let mut env = FmEnvelope::default();
        env.set([99, 50, 40, 40], [99, 70, 40, 0], 99 << 5, 0, fs);
        for _ in 0..2000 {
            env.sample_block();
        }
        env.keyup();
        let mut blocks = 0usize;
        while !env.is_finished() && blocks < 200_000 {
            env.sample_block();
            blocks += 1;
        }
        blocks * 64
    };
    let a = samples_until_finished(44_100) as f64 / 44_100.0;
    let b = samples_until_finished(48_000) as f64 / 48_000.0;
    assert!(
        (a - b).abs() <= 64.0 / 44_100.0,
        "envelope seconds differ: {a} vs {b}"
    );

    // LFO delay ramp timing in seconds.
    let delay_blocks = |fs: u32| -> usize {
        let mut lfo = FmLfo::default();
        lfo.reset(&[99, 40, 0, 0, 1, 0], fs, 64);
        lfo.keydown();
        let mut blocks = 0;
        while lfo.delay() == 0 && blocks < 100_000 {
            blocks += 1;
        }
        blocks
    };
    let a = delay_blocks(44_100) as f64 * 64.0 / 44_100.0;
    let b = delay_blocks(48_000) as f64 * 64.0 / 48_000.0;
    assert!(
        (a - b).abs() <= 64.0 / 44_100.0 * 2.0 + 1.0 / 44_100.0,
        "LFO delay seconds differ: {a} vs {b}"
    );

    // Pitch envelope stage transition timing in seconds.
    let pe_stage_seconds = |fs: u32| -> f64 {
        let mut pe = FmPitchEnvelope::new(fs);
        pe.set([99, 99, 99, 99], [45, 62, 38, 50]);
        let mut blocks = 0;
        while pe.stage() == 0 && blocks < 100_000 {
            pe.sample_block();
            blocks += 1;
        }
        blocks as f64 * 64.0 / fs as f64
    };
    let a = pe_stage_seconds(44_100);
    let b = pe_stage_seconds(48_000);
    assert!(
        (a - b).abs() <= 64.0 / 44_100.0,
        "pitch env stage seconds differ: {a} vs {b}"
    );
}
