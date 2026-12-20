use acid_app::audio::mixer::Mixer;
use acid_app::audio::renderer::AudioRenderer;
use acid_app::device::{Device, DeviceKind, Rack, Transport};
use acid_app::effects::EffectKind;
use acid_app::fm_banks::{self, FmVoice};
use acid_app::fm_patches;
use acid_app::persist;
use acid_app::state::SharedState;
use acid_core::adsr::AmpEnvSettings;
use acid_core::param;
use acid_core::pattern::{Note, Pattern};
use acid_core::pitch::Pitch;
use std::sync::Arc;

const RATE: f32 = 48_000.0;

fn fm_state() -> Arc<SharedState> {
    let state = SharedState::for_kind(DeviceKind::Fm);
    assert!(fm_banks::fill_if_silent_with(&state, &[]));
    let patch = state.fm_patch().expect("default FM voice");
    state.set_fm_algo(patch.algorithm);
    state
}

fn roll_pattern() -> Arc<Pattern> {
    let mut pattern = Pattern::empty();
    pattern
        .add_note(Note::new(Pitch::C, 2, 110, false, 0, 4))
        .expect("room for a note");
    Arc::new(pattern)
}

#[test]
fn state_fm_algo_clamps_and_publishes_patches() {
    let state = SharedState::for_kind(DeviceKind::Fm);
    state.set_fm_algo(255);
    assert_eq!(state.fm_algo(), 31);
    assert_eq!(state.snapshot().fm_algo, 31);
    state.set_fm_algo(17);
    assert_eq!(state.snapshot().fm_algo, 17);

    assert!(state.fm_patch().is_none());
    state.set_want_fm_patch(Some(FmVoice::takka("GLASS EP")));
    assert!(fm_banks::fill_if_silent_with(&state, &[]));
    assert_eq!(state.fm_patch().unwrap().name, "GLASS EP");
    assert_eq!(
        state.fm_algo(),
        1,
        "selecting a voice resets ALGO to its algorithm"
    );
    assert!(!fm_banks::fill_if_silent_with(&state, &[]));
    state.set_want_fm_patch(Some(FmVoice::takka("MISSING VOICE")));
    assert!(fm_banks::fill_if_silent_with(&state, &[]));
    assert_eq!(state.fm_patch().unwrap().name, "FM INIT");
    assert!(!fm_banks::fill_if_silent_with(&state, &[]));
    state.set_fm_patch(fm_patches::takka_first(), FmVoice::takka("FM INIT"));
    assert_eq!(state.fm_patch().unwrap().name, "FM INIT");
}

#[test]
fn a_new_fm_device_is_named_has_lfos_midi_fx_and_roll_notes() {
    let device = Device::new(DeviceKind::Fm, 3);
    assert_eq!(device.name, "FM 3");
    assert_eq!(device.kind(), DeviceKind::Fm);
    assert!(DeviceKind::Fm.has_lfos());
    assert!(DeviceKind::Fm.has_roll());
    assert!(DeviceKind::Fm.accepts_midi_fx());
    assert!(!DeviceKind::Fm.has_patch());
    assert!(!DeviceKind::Fm.has_kit());
    let pattern = device.state.pattern();
    assert!(pattern.notes().next().is_some(), "FM opens on roll notes");
}

#[test]
fn renderer_and_mixer_play_fm_pattern_and_live_keys_with_midi_fx() {
    let state = fm_state();
    state.set_pattern(roll_pattern());
    state.set_transport(Transport::Playing);
    state.tempo_bpm.set(120.0);
    let mut renderer = AudioRenderer::new(RATE, 1, Arc::clone(&state), 2_048);
    let mut out = vec![0.0f32; 19_200];
    renderer.render_mono(&mut out);
    assert!(
        out.iter().any(|x| x.is_finite() && x.abs() > 0.0001),
        "FM pattern should make sound through the renderer"
    );
    assert!(out.iter().all(|x| x.is_finite() && x.abs() <= 1.0));

    // A live held key and an active MIDI effect chain on the FM track.
    state.slots[0].set_kind(EffectKind::Arpeggiator);
    state.slots[0].set_on(true);
    state.notes.press(60);
    let mut live = vec![0.0f32; 4_800];
    renderer.render_mono(&mut live);
    assert!(live.iter().any(|x| x.is_finite() && x.abs() > 0.0001));
    state.notes.release(60);

    // The same device through the rack mixer: FM is a normal stereo slot.
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack.add(DeviceKind::Fm).expect("room for FM");
    let fm = Arc::clone(&rack.devices()[index].state);
    assert!(fm_banks::fill_if_silent_with(&fm, &[]));
    fm.set_pattern(roll_pattern());
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, 2, rack.bus(), false);
    let mut left = vec![0.0f32; 9_600];
    let mut right = vec![0.0f32; 9_600];
    mixer.render(&mut left, &mut right);
    assert!(left.iter().any(|x| x.is_finite() && x.abs() > 0.0001));
    assert!(right.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
}

#[test]
fn fm_renderer_is_block_size_independent() {
    let render = |chunk: usize| {
        let state = fm_state();
        state.set_pattern(roll_pattern());
        state.set_transport(Transport::Playing);
        state.tempo_bpm.set(120.0);
        let mut renderer = AudioRenderer::new(RATE, 1, state, 64);
        let mut out = vec![0.0f32; 4_096];
        let mut pos = 0;
        while pos < out.len() {
            let take = chunk.min(out.len() - pos);
            renderer.render_mono(&mut out[pos..pos + take]);
            pos += take;
        }
        out
    };
    assert_eq!(render(4_096), render(17));
    assert_eq!(render(4_096), render(64));
    assert_eq!(render(4_096), render(1));
}

fn rms(buf: &[f32]) -> f32 {
    (buf.iter().map(|x| x * x).sum::<f32>() / buf.len() as f32).sqrt()
}

#[test]
fn the_fm_release_knob_shapes_the_default_patch_tail() {
    let render = |release_ms: f32| {
        let state = fm_state();
        state.set_amp_env(AmpEnvSettings {
            attack: 0.0,
            decay: 0.0,
            sustain: 1.0,
            release: param::amp_env_position_ms(release_ms),
        });
        state.notes.press(60);
        let mut renderer = AudioRenderer::new(RATE, 1, Arc::clone(&state), 2_048);
        let mut held = vec![0.0f32; 4_800];
        renderer.render_mono(&mut held);
        state.notes.release(60);
        let mut tail = vec![0.0f32; 24_000];
        renderer.render_mono(&mut tail);
        tail
    };
    let short = render(50.0);
    let long = render(500.0);
    let window = 14_400..19_200; // 300-400 ms after key-up
    let short_rms = rms(&short[window.clone()]);
    let long_rms = rms(&long[window]);
    assert!(
        long_rms > 0.001,
        "a 500 ms release should still sound 300-400 ms after key-up: {long_rms}"
    );
    assert!(
        short_rms < long_rms * 0.25,
        "the release knob should shape the tail: short {short_rms}, long {long_rms}"
    );
}
