//! Loudness guard for the factory FM bank at launch tone.

use acid_app::fm_patches;
use acid_core::fm::FmMachine;
use acid_core::lfo::Setting;
use acid_core::sampler::Tone;
use std::sync::Arc;

#[test]
fn factory_fm_voices_are_audible_at_launch() {
    let mut levels: Vec<f32> = Vec::new();
    for name in fm_patches::factory_names() {
        let patch = Arc::new(fm_patches::factory_voice(name).unwrap());
        let algo = patch.algorithm;
        let mut machine = FmMachine::new(48_000.0, patch);
        machine.set_params(Tone::LAUNCH, [Setting::default(); 2], algo);
        machine.note_on(60, 1.0);
        let mut out = vec![0.0f32; 48_000];
        machine.render(&mut out);
        assert!(out.iter().all(|x| x.is_finite()));
        assert!(out.iter().all(|x| x.abs() <= 1.0));
        let rms = (out.iter().map(|x| x * x).sum::<f32>() / out.len() as f32).sqrt();
        assert!(rms > 0.01, "{name} is too quiet: rms {rms:.4}");
        levels.push(rms);
    }
    levels.sort_by(|a, b| a.total_cmp(b));
    let median = levels[levels.len() / 2];
    let init = {
        let patch = Arc::new(fm_patches::factory_voice("FM INIT").unwrap());
        let mut machine = FmMachine::new(48_000.0, patch.clone());
        machine.set_params(Tone::LAUNCH, [Setting::default(); 2], patch.algorithm);
        machine.note_on(60, 1.0);
        let mut out = vec![0.0f32; 48_000];
        machine.render(&mut out);
        (out.iter().map(|x| x * x).sum::<f32>() / out.len() as f32).sqrt()
    };
    assert!(init > 0.05, "FM INIT is too quiet: rms {init:.4}");
    assert!(
        median > 0.04,
        "factory bank is too quiet: median rms {median:.4}"
    );
}
