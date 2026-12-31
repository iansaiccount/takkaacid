//! The real-time promise: once the pattern is loaded, the audio path allocates nothing.
//!
//! This binary installs a counting global allocator and renders 25 blocks with the counter
//! running. Any allocation in the callback — a `Vec`, a `String`, a boxed closure, a `Pattern` clone —
//! shows up as a non-zero count and fails the test.
//!
//! **The counter is per thread.** The process has threads this test does not own — the test harness's own bookkeeping among
//! them — and a process-wide count includes their allocations. It did: under a loaded `cargo test --workspace` this test failed
//! with "steady-state rendering allocated 4 times" in a window whose code had not changed, which measured the harness and not
//! the audio path. The thread that renders the blocks here is standing in for the callback thread, so it is the thread to
//! count.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use acid_app::amp_env::AmpEnvControl;
use acid_app::audio::mixer::Mixer;
use acid_app::audio::renderer::AudioRenderer;
use acid_app::device::{DeviceKind, Rack};
use acid_app::drum_dial::Dial;
use acid_app::effects::{EffectKind, Routing};
use acid_app::lfo_control::LfoControl;
use acid_app::midi::message::MidiEvent;
use acid_app::midi::performance::{
    self, Binding, DeviceScope, EffectScope, MidiInput, PerformanceMap, PerformanceTarget,
};
use acid_app::midi::route::InputFilter;
use acid_app::persist;
use acid_app::state::SharedState;
use acid_core::adsr::AmpEnvSettings;
use acid_core::drums::{Drum, Kit, default_kit};
use acid_core::lfo::{Dest, Setting, Shape};
use acid_core::pattern::{PATTERN_SLOTS, Pattern, Step};
use acid_core::pitch::Pitch;

mod common;
use common::{open_sampler_window, stretch_sample};

/// The rate the renderers are built at, so a kit's samples are the rate the machine reads them at.
const RATE: f32 = 48_000.0;

/// A kit whose every voice is a short sine: sixteen sample voices, which is what a drum block costs.
///
/// Built by the test and not by the callback: a kit is a load, and the whole point of this test is that the *block* is not.
fn stub_kit(amplitude: f32) -> Kit {
    let mut kit = default_kit();
    kit.name = "Stub".to_string();
    let len = (RATE * 0.4) as usize;
    let samples: Vec<f32> = (0..len)
        .map(|i| (std::f32::consts::TAU * 440.0 * i as f32 / RATE).sin() * amplitude)
        .collect();
    let sample: Arc<[f32]> = Arc::from(samples);
    for drum in Drum::ALL {
        kit.voices[drum.index()].sample = Arc::clone(&sample);
    }
    kit
}

/// A bar with all sixteen voices struck on the downbeat and on the backbeat, so the window is not spent on silence.
fn busy_bar() -> [Step; PATTERN_SLOTS] {
    let mut steps = [Step::rest(); PATTERN_SLOTS];
    for step in [0, 8] {
        for drum in Drum::ALL {
            steps[step].hit(drum, false);
        }
    }
    steps
}

thread_local! {
    /// Allocations this thread made. `const`-initialised and holdable in a register, so reaching it from inside `alloc` cannot
    /// itself allocate — which a lazily-initialised thread-local could.
    static COUNT: Cell<usize> = const { Cell::new(0) };
}

struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        // `try_with`, not `with`: during thread teardown the slot is gone, and an allocator may not panic.
        let _ = COUNT.try_with(|count| count.set(count.get() + 1));
        unsafe { System.alloc(l) }
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static A: Counting = Counting;

/// The allocations this thread has made since the last [`reset`].
fn count() -> usize {
    COUNT.with(|count| count.get())
}

fn reset() {
    COUNT.with(|count| count.set(0));
}

/// The renderer rig: shared state with a playing pattern and one renderer. The counter is per
/// thread, so windows that share a rig run inside one test; different tests run in parallel safely.
fn renderer_rig() -> (Arc<SharedState>, AudioRenderer, Vec<f32>) {
    let s = SharedState::new();
    s.set_transport(acid_app::device::Transport::Playing);
    s.set_pattern(std::sync::Arc::new(Pattern::from_steps(
        [Step::note(Pitch::A, -1); 16],
    )));
    let r = AudioRenderer::new(48_000.0, 2, s.clone(), 1_024);
    let out = vec![0.0f32; 2_048];
    (s, r, out)
}

/// The mix rig the effect windows share: two 303s, both strips' reverbs, EQs, delays and sends open,
/// the rack's own delay and master EQ on, and a warmed-up mixer so `reconcile`'s one allocation sits
/// before any measured window.
fn mix_rig() -> (Rack, Mixer, Vec<f32>, Vec<f32>) {
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    rack.add(DeviceKind::Acid)
        .expect("room for a second device");
    rack.set_transport(acid_app::device::Transport::Playing);
    rack.publish();
    // Both reverbs, both EQs and both delays running from the first measured block, with every send open: the strip
    // reverbs' delay lines, the EQs' biquads, the delay lines and the orphan pass are all on the audio path, and a window
    // with the effects off would measure none of them. The transport is running, so each strip is genuinely feeding its
    // sends.
    for device in rack.devices() {
        device.state.slots[0].set_on(true);
        device.state.sends[0].set(1.0);
        device.state.global_sends[0].set(1.0);
        device.state.eq_on.store(true, Ordering::Relaxed);
        device.state.eq_low.set(1.0);
        device.state.eq_high.set(0.0);
        device.state.slots[1].set_on(true);
        device.state.sends[1].set(1.0);
        device.state.global_sends[1].set(1.0);
    }
    // And the rack's own delay, with the master's EQ engaged, so the second line and the two master biquads are in the
    // window as well.
    rack.global_arc().slots[0].set_on(true);
    rack.global_arc().slots[1].set_on(true);
    rack.global_arc().eq_on.store(true, Ordering::Relaxed);
    rack.global_arc().eq_mid.set(1.0);
    let mut mixer = Mixer::new(48_000.0, 2, rack.bus(), false);
    let mut mix = vec![0.0f32; 2_048];
    let mut mix_r = vec![0.0f32; 2_048];
    mixer.render(&mut mix, &mut mix_r); // warm-up: the first block builds a slot per device
    (rack, mixer, mix, mix_r)
}

/// Render 25 blocks through the mixer and assert the thread allocated nothing in them. The caller
/// renders the warm-up block before this, so `reconcile`'s allowed allocation is outside the window.
/// A steady-state allocation shows up in the first blocks; 25 blocks is still ~1.1 s of audio.
fn assert_mix_allocates_nothing(mixer: &mut Mixer, mix: &mut [f32], mix_r: &mut [f32], what: &str) {
    reset();
    for _ in 0..25 {
        mixer.render(mix, mix_r);
    }
    let allocated = count();
    assert_eq!(
        allocated, 0,
        "{what} allocated {allocated} times in the mix path"
    );
}

#[test]
fn the_renderer_audio_path_never_allocates() {
    let (s, mut r, mut out) = renderer_rig();
    r.render_into(&mut out); // warm-up: the first block may swap in the pattern Arc

    reset();
    for _ in 0..25 {
        r.render_into(&mut out);
    }
    let steady = count();
    assert_eq!(steady, 0, "steady-state rendering allocated {steady} times");

    // A knob sweep must not allocate either: the callback reads atomics, it does not queue messages.
    reset();
    for step in 0..25usize {
        let knob = (step * 4) as f32 / 100.0;
        s.cutoff.set(knob);
        s.resonance.set(1.0 - knob);
        s.tempo_bpm.set(120.0 + ((step * 4) % 40) as f32);
        r.render_into(&mut out);
    }
    let swept = count();
    assert_eq!(
        swept, 0,
        "a knob sweep allocated {swept} times in the audio path"
    );

    // A pattern switch is the one allowed exception, and even then the cost belongs to the UI. The fixture `Arc` is built
    // *before* the counter resets, so this window measures only what the audio thread does — otherwise the fixture's own
    // allocation sat inside it and a real audio-path allocation went unnoticed.
    let switched = std::sync::Arc::new(Pattern::from_steps([Step::note(Pitch::C, 0); 16]));
    reset();
    s.set_pattern(switched);
    r.render_into(&mut out);
    let swap = count();
    assert!(
        swap <= 1,
        "a pattern swap allocated {swap} times in the audio path"
    );
}

#[test]
fn a_steady_rack_and_its_drums_allocate_nothing_in_the_mix_path() {
    let (mut rack, mut mixer, mut mix, mut mix_r) = mix_rig();
    let built = mixer.rebuilds();

    assert_mix_allocates_nothing(&mut mixer, &mut mix, &mut mix_r, "a steady rack");
    assert_eq!(
        mixer.rebuilds(),
        built,
        "and it still reused its two machines while doing it"
    );

    // The second kind of machine on the same path. A drum slot renders sixteen sample voices and reads its kit, its mask and
    // any `HIT` waiting — all of it per block, none of it allocating.
    let index = rack
        .add(DeviceKind::Drums)
        .expect("room for a drum machine");
    let drum = Arc::clone(&rack.devices()[index].state);
    drum.adopt_kit(stub_kit(0.5));
    drum.set_pattern(Arc::new(Pattern::from_steps(busy_bar())));
    // A SWAP mapping is read once per block on the audio path too; a permuted one keeps every entry in play.
    let mut mapping = Drum::identity_mapping();
    mapping.rotate_left(3);
    drum.set_drum_mapping(mapping);
    mixer.render(&mut mix, &mut mix_r); // warm-up: builds the new slot and hands it the pattern
    let rebuilt = mixer.rebuilds();
    assert_eq!(
        rebuilt,
        built + 1,
        "the drum machine is one more machine, not a rebuilt rack"
    );

    reset();
    for step in 0..25usize {
        // The panel's `HIT`, every block: the drain is on the audio path, so a request is written here and served there.
        drum.request_audition(Drum::ALL[step % Drum::ALL.len()]);
        mixer.render(&mut mix, &mut mix_r);
    }
    let drummed = count();
    assert_eq!(
        drummed, 0,
        "a drum machine in the rack allocated {drummed} times in the mix path"
    );

    // A kit swapped while voices are sounding. The kit is built here, on this side of the counter, as the fixture `Arc`s
    // above are; what the window measures is the swap itself, which is one refcount and a pointer — not a decode.
    let swapped = Arc::new(stub_kit(0.2));
    drum.set_kit(Arc::clone(&swapped));
    assert_mix_allocates_nothing(&mut mixer, &mut mix, &mut mix_r, "a kit swapped mid-tail");
}

#[test]
fn every_effect_kind_allocates_nothing_in_the_mix_path() {
    let (rack, mut mixer, mut mix, mut mix_r) = mix_rig();
    for (kind, what) in [
        (EffectKind::Chorus, "a chorus in a slot"),
        (EffectKind::Drive, "a drive in a slot"),
        (EffectKind::Phaser, "a phaser in a slot"),
        (EffectKind::Crush, "a crush in a slot"),
        (EffectKind::Pump, "a pump in a slot"),
        (EffectKind::Mutator, "a mutator in a slot"),
    ] {
        rack.devices()[0].state.slots[0].set_kind(kind);
        mixer.render(&mut mix, &mut mix_r); // warm-up: `reconcile` builds the engine
        assert_mix_allocates_nothing(&mut mixer, &mut mix, &mut mix_r, what);
    }

    // And the robot voice, which wraps the vocoder's two 16-band banks behind fixed tuning: its slot builds on the warm-up
    // block, the loaded sample is handed over once, and the measured blocks only read and write the banks and envelopes.
    let robot_sample: Arc<[f32]> = Arc::from(
        (0..441)
            .map(|i| (std::f32::consts::TAU * 220.0 * i as f32 / 22_050.0).sin() * 0.5)
            .collect::<Vec<f32>>(),
    );
    rack.devices()[0].state.slots[0].set_kind(EffectKind::Robot);
    rack.devices()[0].state.slots[0].set_knob(0, 1.0);
    rack.devices()[0].state.slots[0].set_sample(Some(robot_sample));
    mixer.render(&mut mix, &mut mix_r); // warm-up: `reconcile` builds the robot and refreshes its sample
    assert_mix_allocates_nothing(&mut mixer, &mut mix, &mut mix_r, "a robot in a slot");

    // And the mutator, on at its launch controls with a destination byte, so the follower, LFO and both filters are
    // on the measured path.
    let mutator = &rack.devices()[0].state.slots[0];
    mutator.set_kind(EffectKind::Mutator);
    mutator.set_on(true);
    for (index, value) in EffectKind::Mutator.launch().iter().enumerate() {
        mutator.set_knob(index, *value);
    }
    mutator.set_mode(1);
    mixer.render(&mut mix, &mut mix_r); // warm-up: `reconcile` builds the mutator
    assert_mix_allocates_nothing(&mut mixer, &mut mix, &mut mix_r, "a mutator in a slot");
}

#[test]
fn keyed_and_routed_effects_allocate_nothing_in_the_mix_path() {
    let (rack, mut mixer, mut mix, mut mix_r) = mix_rig();

    // The same slot **inserted**, which is the second reading of that one send knob: the engine runs over the strip's
    // channel and its folded return is mixed back by the smoother the send path already had. Nothing new is laid out, so
    // what this window proves is that a routing is a byte and the insert is arithmetic on a block.
    rack.devices()[0].state.slots[0].set_kind(EffectKind::Crush);
    rack.devices()[0].state.slots[0].set_routing(Routing::Insert);
    mixer.render(&mut mix, &mut mix_r); // warm-up: the routing settles and the engine runs in the channel
    assert_mix_allocates_nothing(&mut mixer, &mut mix, &mut mix_r, "an inserted slot");

    // And the same inserted slot **keyed** to the rack's second machine, and holding the one kind that reads a key: the tap
    // copy, the double buffer and the detector are on the measured path now, and none of them may allocate.
    rack.devices()[0].state.slots[0].set_kind(EffectKind::Compressor);
    let source = rack.devices()[1].number;
    rack.devices()[0].state.slots[0].set_sidechain(source);
    mixer.render(&mut mix, &mut mix_r); // warm-up: the first block's key tap is silent
    assert_mix_allocates_nothing(&mut mixer, &mut mix, &mut mix_r, "a sidechained slot");

    // And a compressor in a **rack** slot, keyed to a track: `render_rack` takes a key too, and it reads the same taps. The
    // strip's own key is put back to `SELF` first, so what this window measures is the rack's key and not the strip's.
    rack.devices()[0].state.slots[0].set_sidechain(0);
    rack.global_arc().slots[0].set_kind(EffectKind::Compressor);
    rack.global_arc().slots[0].set_sidechain(rack.devices()[1].number);
    mixer.render(&mut mix, &mut mix_r); // warm-up: the rack slot's engine is built in `reconcile`
    assert_mix_allocates_nothing(&mut mixer, &mut mix, &mut mix_r, "a keyed rack compressor");

    // And the inserted slot keyed **pre-fader**: the other tap, written by the same per-sample loop, on the measured path.
    rack.devices()[0].state.slots[0].set_sidechain(rack.devices()[1].number);
    rack.devices()[0].state.slots[0].set_key_pre(true);
    mixer.render(&mut mix, &mut mix_r); // warm-up: the first block's pre-fader tap is silent too
    assert_mix_allocates_nothing(&mut mixer, &mut mix, &mut mix_r, "a pre-fader key");

    // And a pump in a **rack** slot, fed by every strip's global send: the rack path shares the pump's beat clock, so its
    // arithmetic is on the measured path too.
    rack.global_arc().slots[0].set_kind(EffectKind::Pump);
    rack.global_arc().slots[0].set_on(true);
    mixer.render(&mut mix, &mut mix_r); // warm-up: `reconcile` builds the rack pump
    assert_mix_allocates_nothing(&mut mixer, &mut mix, &mut mix_r, "a pump in a rack slot");
}

#[test]
fn the_sampler_and_midi_fx_allocate_nothing_in_the_mix_path() {
    let (mut rack, mut mixer, mut mix, mut mix_r) = mix_rig();
    // The third kind of machine, and the only one whose sound is a patch published through the state: ten voices, ten
    // samples being walked, two LFOs and a pan stage that reads one of them. The patch is compiled here, on this side of the
    // counter — a patch is a load, and what the window measures is a block that plays one.
    let index = rack.add(DeviceKind::Sampler).expect("room for a sampler");
    let sampler = Arc::clone(&rack.devices()[index].state);
    assert!(
        acid_app::sampler_patches::fill_if_silent(
            &sampler,
            RATE,
            std::path::Path::new(""),
            &mut Vec::new()
        ),
        "the app's own path gives the new sampler its patch"
    );
    sampler.notes.press(60);
    sampler.notes.press(64);
    sampler.notes.press(67);
    // Both LFOs moving: LFO 1 at the new cross-modulation route and LFO 2 at a new voice destination.
    rack.set_transport(acid_app::device::Transport::Playing);
    sampler.set_lfo(
        0,
        Setting {
            rate: 1.0,
            shape: Shape::Sine,
            dest: Dest::Lfo2Rate,
            depth: 1.0,
            retrigger: 4,
            on: true,
        },
    );
    sampler.set_lfo(
        1,
        Setting {
            rate: 0.5,
            shape: Shape::Triangle,
            dest: Dest::Resonance,
            depth: 1.0,
            retrigger: 0,
            on: true,
        },
    );
    sampler.set_amp_env(AmpEnvSettings {
        attack: 0.2,
        decay: 0.3,
        sustain: 0.4,
        release: 0.5,
    });
    mixer.render(&mut mix, &mut mix_r); // warm-up: builds the slot and swaps the patch in
    reset();
    for step in 0..25usize {
        sampler.set_amp_env_control(AmpEnvControl::Attack, (step * 4) as f32 / 100.0);
        mixer.render(&mut mix, &mut mix_r);
    }
    let sampled = count();
    assert_eq!(
        sampled, 0,
        "a sampler in the rack allocated {sampled} times in the mix path"
    );

    // MIDI effects in both track slots, on both a 303 and a sampler: fixed tables, no allocation while keys and
    // transport run.
    let acid = Arc::clone(&rack.devices()[0].state);
    acid.slots[0].set_kind(EffectKind::Chord);
    acid.slots[0].set_on(true);
    acid.slots[1].set_kind(EffectKind::Arpeggiator);
    acid.slots[1].set_on(true);
    acid.notes.press_with_velocity(60, 100);
    acid.notes.press_with_velocity(64, 100);
    sampler.slots[0].set_kind(EffectKind::MidiDelay);
    sampler.slots[0].set_on(true);
    sampler.slots[0].set_knob(1, 0.7);
    sampler.slots[1].set_kind(EffectKind::Arpeggiator);
    sampler.slots[1].set_on(true);
    mixer.render(&mut mix, &mut mix_r); // warm-up: chains configure and held keys seed
    assert_mix_allocates_nothing(
        &mut mixer,
        &mut mix,
        &mut mix_r,
        "MIDI effects in both track slots",
    );
}

/// The one genuinely new audio-path state a player's patch brings: a zone whose file has gone is an **empty `Arc`** where
/// a sample would be. The range is still there and the zone is still walked, so it must cost a block nothing to play.
#[test]
fn a_silent_zone_allocates_nothing() {
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack.add(DeviceKind::Sampler).expect("room for a sampler");
    let sampler = Arc::clone(&rack.devices()[index].state);
    // The patch a load publishes after the player deleted one of the files in their file manager.
    sampler.set_patch(Arc::new(acid_core::sampler::Patch {
        name: "HOLE".to_string(),
        zones: vec![acid_core::sampler::Zone {
            sample: Arc::from(Vec::new()),
            root_hz: 261.63,
            key_low: 0,
            key_high: 127,
            level: 1.0,
            region: acid_core::sampler::Region::whole(0),
        }],
        launch: acid_core::sampler::Tone::LAUNCH,
    }));
    sampler.notes.press(60);

    let mut mixer = Mixer::new(RATE, 2, rack.bus(), false);
    let mut mix = vec![0.0f32; 2_048];
    let mut mix_r = vec![0.0f32; 2_048];
    mixer.render(&mut mix, &mut mix_r); // warm-up: builds the slot and swaps the patch in
    reset();
    for _ in 0..25 {
        mixer.render(&mut mix, &mut mix_r);
    }
    let silent = count();
    assert_eq!(
        silent, 0,
        "a silent zone allocated {silent} times in the mix path"
    );
}

/// A looped zone with the wrap crossfade running: the one genuinely new audio-path state this phase adds reads the same
/// `Arc` the voice already holds, so 25 blocks spent across wraps and fades allocate nothing.
#[test]
fn a_looped_region_allocates_nothing() {
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack.add(DeviceKind::Sampler).expect("room for a sampler");
    let sampler = Arc::clone(&rack.devices()[index].state);
    let len = (RATE * 0.05) as usize;
    let sample: Arc<[f32]> = (0..len)
        .map(|i| (std::f32::consts::TAU * 220.0 * i as f32 / RATE).sin() * 0.5)
        .collect::<Vec<_>>()
        .into();
    // A 480-sample loop with its start clear of zero so the fade is non-empty: its last quarter runs the crossfade, and
    // every 2048-sample block crosses several wraps and fades.
    let region = acid_core::sampler::Region {
        start: 0.0,
        end: len as f32,
        sustain: Some(acid_core::sampler::Loop {
            start: RATE * 0.01,
            end: RATE * 0.02,
        }),
    };
    sampler.set_patch(Arc::new(acid_core::sampler::Patch {
        name: "LOOPED".to_string(),
        zones: vec![acid_core::sampler::Zone {
            sample,
            root_hz: 220.0,
            key_low: 0,
            key_high: 127,
            level: 1.0,
            region,
        }],
        launch: acid_core::sampler::Tone::LAUNCH,
    }));
    sampler.notes.press(60);

    let mut mixer = Mixer::new(RATE, 2, rack.bus(), false);
    let mut mix = vec![0.0f32; 2_048];
    let mut mix_r = vec![0.0f32; 2_048];
    mixer.render(&mut mix, &mut mix_r); // warm-up: builds the slot and swaps the patch in
    reset();
    for _ in 0..25 {
        mixer.render(&mut mix, &mut mix_r);
    }
    let looped = count();
    assert_eq!(
        looped, 0,
        "a looped, crossfading voice allocated {looped} times in the mix path"
    );
}

/// A poly sampler playing a chord across the whole bar with a same-pitch overlap and a keyboard note, then a patch
/// swapped under it: the pattern table, the countdown table and the shared voice pool are all fixed arrays, so neither
/// the steady state nor the swap allocates.
#[test]
fn the_audio_path_never_allocates_a_poly_sampler_chord() {
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack
        .add(DeviceKind::PolySampler)
        .expect("room for a poly sampler");
    let state = Arc::clone(&rack.devices()[index].state);
    assert!(
        acid_app::sampler_patches::fill_if_silent(
            &state,
            RATE,
            std::path::Path::new(""),
            &mut Vec::new()
        ),
        "the app's own path gives the poly sampler its patch"
    );
    let mut pattern = Pattern::empty();
    for (pitch, octave) in [(Pitch::C, 3), (Pitch::E, 3), (Pitch::G, 3)] {
        pattern
            .add_note(acid_core::pattern::Note::new(
                pitch, octave, 127, false, 0, 16,
            ))
            .expect("room in the note table");
    }
    pattern
        .add_note(acid_core::pattern::Note::new(
            Pitch::C,
            3,
            127,
            false,
            4,
            16,
        ))
        .expect("room for an overlapping same-pitch note");
    state.set_pattern(Arc::new(pattern));
    state.notes.press(60);
    rack.set_transport(acid_app::device::Transport::Playing);
    let mut mixer = Mixer::new(RATE, 2, rack.bus(), false);
    let mut mix = vec![0.0f32; 2_048];
    let mut mix_r = vec![0.0f32; 2_048];
    state.set_amp_env(AmpEnvSettings {
        attack: 0.2,
        decay: 0.3,
        sustain: 0.4,
        release: 0.5,
    });
    mixer.render(&mut mix, &mut mix_r); // warm-up: builds the slot and swaps the patch in

    reset();
    for step in 0..25usize {
        state.set_amp_env_control(AmpEnvControl::Release, (step * 4) as f32 / 100.0);
        mixer.render(&mut mix, &mut mix_r);
    }
    let chord = count();
    assert_eq!(
        chord, 0,
        "a poly sampler playing a chord allocated {chord} times in the mix path"
    );

    let swapped = Arc::new(acid_core::sampler::Patch {
        name: "SWAP".to_string(),
        zones: Vec::new(),
        launch: acid_core::sampler::Tone::LAUNCH,
    });
    reset();
    state.set_patch(swapped);
    mixer.render(&mut mix, &mut mix_r);
    let patch_swap = count();
    assert!(
        patch_swap <= 1,
        "a patch swapped under a sounding chord allocated {patch_swap} times in the mix path"
    );
}

/// An FM device playing a roll note and a live key with an active MIDI-effect chain: the
/// eight-voice pool and its control blocks are fixed arrays, so the mix path allocates nothing.
#[test]
fn the_audio_path_never_allocates_an_fm_machine() {
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack.add(DeviceKind::Fm).expect("room for an FM machine");
    let state = Arc::clone(&rack.devices()[index].state);
    assert!(acid_app::fm_banks::fill_if_silent_with(&state, &[]));
    let mut pattern = Pattern::empty();
    pattern
        .add_note(acid_core::pattern::Note::new(Pitch::C, 2, 110, false, 0, 8))
        .expect("room in the note table");
    state.set_pattern(Arc::new(pattern));
    state.slots[0].set_kind(acid_app::effects::EffectKind::Arpeggiator);
    state.slots[0].set_on(true);
    state.notes.press(60);
    rack.set_transport(acid_app::device::Transport::Playing);
    let mut mixer = Mixer::new(RATE, 2, rack.bus(), false);
    let mut mix = vec![0.0f32; 2_048];
    let mut mix_r = vec![0.0f32; 2_048];
    state.set_amp_env(AmpEnvSettings {
        attack: 0.2,
        decay: 0.3,
        sustain: 0.4,
        release: 0.5,
    });
    mixer.render(&mut mix, &mut mix_r); // warm-up
    reset();
    for step in 0..25usize {
        state.set_amp_env_control(AmpEnvControl::Sustain, (step * 4) as f32 / 100.0);
        mixer.render(&mut mix, &mut mix_r);
    }
    let fm = count();
    assert_eq!(
        fm, 0,
        "an FM machine with MIDI effects allocated {fm} times in the mix path"
    );
}

/// A CHOPPER playing slice triggers from its pattern and held slice keys: the slice table, the ten-voice pool and the
/// break `Arc` it was handed are all fixed or already loaded, so the mix path allocates nothing.
#[test]
fn the_audio_path_never_allocates_a_chopper_slice() {
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack.add(DeviceKind::Chopper).expect("room for a chopper");
    let state = Arc::clone(&rack.devices()[index].state);
    // A short synthetic break, built here on this side of the counter: a break is a load, and what the window measures
    // is a block that plays one. It only needs to be non-empty for the slices to have a span.
    let len = (RATE * 0.5) as usize;
    let sample: Arc<[f32]> = (0..len)
        .map(|i| (std::f32::consts::TAU * 220.0 * i as f32 / RATE).sin() * 0.5)
        .collect::<Vec<_>>()
        .into();
    state.set_chopper_break("STUB".to_string(), sample, 0.0, 0.5);
    // A slice trigger every other step, cycling through the slices, so the sequencer strikes by MIDI 36 + i for the
    // whole measured window and not only once.
    let mut pattern = Pattern::empty();
    for (step, slice) in (0..8u8).map(|at| (at * 2, at)) {
        let (pitch, octave) =
            acid_app::ui::edit::from_midi_note(acid_core::chopper::SLICE_BASE + slice);
        pattern
            .add_note(acid_core::pattern::Note::new(
                pitch, octave, 120, false, step, 1,
            ))
            .expect("room in the note table");
    }
    state.set_pattern(Arc::new(pattern));
    state.notes.press(acid_core::chopper::SLICE_BASE);
    state.notes.press(acid_core::chopper::SLICE_BASE + 4);
    state.notes.press(acid_core::chopper::SLICE_BASE + 11);
    rack.set_transport(acid_app::device::Transport::Playing);
    state.set_amp_env(AmpEnvSettings {
        attack: 0.2,
        decay: 0.3,
        sustain: 0.4,
        release: 0.5,
    });
    let mut mixer = Mixer::new(RATE, 2, rack.bus(), false);
    let mut mix = vec![0.0f32; 2_048];
    let mut mix_r = vec![0.0f32; 2_048];
    mixer.render(&mut mix, &mut mix_r); // warm-up: builds the slot, hands it the break and the pattern
    reset();
    let mut peak = 0.0f32;
    for step in 0..25usize {
        state.set_amp_env_control(AmpEnvControl::Decay, (step * 4) as f32 / 100.0);
        mixer.render(&mut mix, &mut mix_r);
        peak = mix
            .iter()
            .chain(mix_r.iter())
            .fold(peak, |most, sample| most.max(sample.abs()));
    }
    let chopped = count();
    // A silent window would pass the zero-allocation assertion without exercising a slice, so pin the sound first.
    assert!(peak > 0.0, "the chopper played no slice in the window");
    assert_eq!(
        chopped, 0,
        "a chopper playing slices allocated {chopped} times in the mix path"
    );
}

/// A CHOPPER in STRETCH mode playing the prepared half-speed renditions: the renditions are UI-thread work done before
/// the window, so the callback still only reads `Arc` sample buffers and allocates nothing.
#[test]
fn a_stretching_chopper_allocates_nothing_in_the_mix_path() {
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack.add(DeviceKind::Chopper).expect("room for a chopper");
    let state = Arc::clone(&rack.devices()[index].state);
    // A short synthetic break, built here on this side of the counter.
    let len = (RATE * 0.5) as usize;
    let sample: Arc<[f32]> = (0..len)
        .map(|i| (std::f32::consts::TAU * 220.0 * i as f32 / RATE).sin() * 0.5)
        .collect::<Vec<_>>()
        .into();
    state.set_chopper_break("STUB".to_string(), sample, 0.0, 0.5);
    state.set_chopper_speed(0);
    state.set_chopper_stretch(true);
    // The renditions are UI-thread work: prepare them before the measured window, as `main`'s frame pump does.
    assert!(
        acid_app::chopper_stretch::pump(&rack, RATE),
        "the stretching renditions are prepared before the window"
    );
    // A slice trigger every other step, cycling through the slices.
    let mut pattern = Pattern::empty();
    for (step, slice) in (0..8u8).map(|at| (at * 2, at)) {
        let (pitch, octave) =
            acid_app::ui::edit::from_midi_note(acid_core::chopper::SLICE_BASE + slice);
        pattern
            .add_note(acid_core::pattern::Note::new(
                pitch, octave, 120, false, step, 1,
            ))
            .expect("room in the note table");
    }
    state.set_pattern(Arc::new(pattern));
    state.notes.press(acid_core::chopper::SLICE_BASE);
    state.notes.press(acid_core::chopper::SLICE_BASE + 4);
    state.notes.press(acid_core::chopper::SLICE_BASE + 11);
    rack.set_transport(acid_app::device::Transport::Playing);
    state.set_amp_env(AmpEnvSettings {
        attack: 0.2,
        decay: 0.3,
        sustain: 0.4,
        release: 0.5,
    });
    let mut mixer = Mixer::new(RATE, 2, rack.bus(), false);
    let mut mix = vec![0.0f32; 2_048];
    let mut mix_r = vec![0.0f32; 2_048];
    mixer.render(&mut mix, &mut mix_r); // warm-up: builds the slot, hands it the break, its renditions and the pattern
    reset();
    let mut peak = 0.0f32;
    for step in 0..25usize {
        state.set_amp_env_control(AmpEnvControl::Decay, (step * 4) as f32 / 100.0);
        mixer.render(&mut mix, &mut mix_r);
        peak = mix
            .iter()
            .chain(mix_r.iter())
            .fold(peak, |most, sample| most.max(sample.abs()));
    }
    let stretched = count();
    // A silent window would pass the zero-allocation assertion without exercising a stretched slice.
    assert!(
        peak > 0.0,
        "the stretching chopper played no slice in the window"
    );
    assert_eq!(
        stretched, 0,
        "a stretching chopper allocated {stretched} times in the mix path"
    );
}

/// A CHOPPER in LIVE stretch mode playing half speed through the WSOLA engines each sample voice already owns: nothing is
/// prepared on the UI thread and the callback allocates nothing.
#[test]
fn a_live_stretching_chopper_allocates_nothing_in_the_mix_path() {
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack.add(DeviceKind::Chopper).expect("room for a chopper");
    let state = Arc::clone(&rack.devices()[index].state);
    // A short synthetic break, built here on this side of the counter.
    let len = (RATE * 0.5) as usize;
    let sample: Arc<[f32]> = (0..len)
        .map(|i| (std::f32::consts::TAU * 220.0 * i as f32 / RATE).sin() * 0.5)
        .collect::<Vec<_>>()
        .into();
    state.set_chopper_break("STUB".to_string(), sample, 0.0, 0.5);
    state.set_chopper_speed(0);
    state.set_chopper_stretch(true);
    state.set_chopper_live(true);
    // LIVE runs WSOLA on the callback, so the UI pump prepares no rendition.
    assert!(
        !acid_app::chopper_stretch::pump(&rack, RATE),
        "a LIVE chopper prepares no renditions"
    );
    assert!(
        state.chopper_break().stretch.is_none(),
        "nothing is prepared for a LIVE chopper"
    );
    // A slice trigger every other step, cycling through the slices.
    let mut pattern = Pattern::empty();
    for (step, slice) in (0..8u8).map(|at| (at * 2, at)) {
        let (pitch, octave) =
            acid_app::ui::edit::from_midi_note(acid_core::chopper::SLICE_BASE + slice);
        pattern
            .add_note(acid_core::pattern::Note::new(
                pitch, octave, 120, false, step, 1,
            ))
            .expect("room in the note table");
    }
    state.set_pattern(Arc::new(pattern));
    state.notes.press(acid_core::chopper::SLICE_BASE);
    state.notes.press(acid_core::chopper::SLICE_BASE + 4);
    state.notes.press(acid_core::chopper::SLICE_BASE + 11);
    rack.set_transport(acid_app::device::Transport::Playing);
    state.set_amp_env(AmpEnvSettings {
        attack: 0.2,
        decay: 0.3,
        sustain: 0.4,
        release: 0.5,
    });
    let mut mixer = Mixer::new(RATE, 2, rack.bus(), false);
    let mut mix = vec![0.0f32; 2_048];
    let mut mix_r = vec![0.0f32; 2_048];
    mixer.render(&mut mix, &mut mix_r); // warm-up: builds the slot, hands it the break and the pattern
    reset();
    let mut peak = 0.0f32;
    for step in 0..25usize {
        state.set_amp_env_control(AmpEnvControl::Decay, (step * 4) as f32 / 100.0);
        mixer.render(&mut mix, &mut mix_r);
        peak = mix
            .iter()
            .chain(mix_r.iter())
            .fold(peak, |most, sample| most.max(sample.abs()));
    }
    let live = count();
    // A silent window would pass the zero-allocation assertion without exercising a live-stretched slice.
    assert!(
        peak > 0.0,
        "the live-stretching chopper played no slice in the window"
    );
    assert_eq!(
        live, 0,
        "a live-stretching chopper allocated {live} times in the mix path"
    );
}

/// The performance map's MIDI thread applies scoped targets, cycles selectors and leaves drum kit edits in lock-free
/// mailboxes without allocating. The UI thread's kit seam is what later copies a kit and marks it dirty.
#[test]
fn the_performance_midi_path_never_allocates() {
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let drum_index = rack
        .add(DeviceKind::Drums)
        .expect("room for a drum machine");
    for index in 0..rack.devices().len() {
        rack.set_inputs(index, InputFilter::everything());
    }
    rack.publish();
    let drum = Arc::clone(&rack.devices()[drum_index].state);
    // A mapped trigger row exercises the selected-voice resolution on the MIDI path without allocating.
    let mut mapping = Drum::identity_mapping();
    mapping.rotate_left(3);
    drum.set_drum_mapping(mapping);
    let drum_scope = DeviceScope::Device(rack.devices()[drum_index].number);
    let acid_scope = DeviceScope::Device(rack.devices()[0].number);
    let acid = Arc::clone(&rack.devices()[0].state);
    let bind = |cc: u8, target: PerformanceTarget| Binding {
        input: MidiInput::Cc {
            channel: Some(0),
            cc,
        },
        target,
        source: None,
    };
    rack.performance().install(PerformanceMap {
        template: None,
        port_match: None,
        note_focus: false,
        bindings: vec![
            bind(
                20,
                PerformanceTarget::DrumDial {
                    device: drum_scope,
                    dial: Dial::Cutoff,
                },
            ),
            bind(21, PerformanceTarget::DrumFilter { device: drum_scope }),
            bind(22, PerformanceTarget::DrumVoice { device: drum_scope }),
            bind(23, PerformanceTarget::DrumHit { device: drum_scope }),
            bind(24, PerformanceTarget::DrumVoiceMute { device: drum_scope }),
            bind(25, PerformanceTarget::Algo { device: acid_scope }),
            bind(26, PerformanceTarget::Zone { device: acid_scope }),
            bind(
                27,
                PerformanceTarget::Lfo {
                    device: acid_scope,
                    lfo: 1,
                    control: LfoControl::Dest,
                },
            ),
            bind(
                28,
                PerformanceTarget::Lfo {
                    device: acid_scope,
                    lfo: 1,
                    control: LfoControl::Rate,
                },
            ),
            bind(
                29,
                PerformanceTarget::EffectKnob {
                    scope: EffectScope::TrackFx {
                        device: acid_scope,
                        slot: 0,
                    },
                    index: 0,
                },
            ),
            bind(
                30,
                PerformanceTarget::EffectOn {
                    scope: EffectScope::GlobalEq,
                },
            ),
            Binding {
                input: MidiInput::Note {
                    channel: Some(0),
                    note: 36,
                },
                target: PerformanceTarget::OctaveUp { device: acid_scope },
                source: None,
            },
            Binding {
                input: MidiInput::Note {
                    channel: Some(0),
                    note: 37,
                },
                target: PerformanceTarget::PatternNext { device: acid_scope },
                source: None,
            },
        ],
    });
    let bus = rack.hold();
    let cc = |cc: u8, value: u8| MidiEvent::ControlChange {
        channel: 0,
        cc,
        value,
    };
    let on = |note: u8| MidiEvent::NoteOn {
        channel: 0,
        note,
        velocity: 100,
    };
    let events = [
        cc(20, 127),
        cc(21, 0),
        cc(22, 127),
        cc(23, 127),
        cc(24, 127),
        cc(25, 127),
        cc(26, 127),
        cc(27, 96),
        cc(28, 96),
        cc(29, 96),
        cc(30, 127),
        on(36),
        on(37),
    ];
    let apply_all = || {
        for event in events {
            let _ = performance::apply(rack.performance(), &bus, "controller", event);
        }
    };
    apply_all();
    // Reset pickups, pressed edges and mailboxes before the measured window; the map itself is unchanged.
    let map = (*rack.performance().map()).clone();
    rack.performance().install(map);
    let _ = drum.take_drum_dial(Dial::Cutoff);
    let _ = drum.take_drum_filter();
    let _ = drum.take_audition();
    let _ = acid.take_octave_delta();
    reset();
    for _ in 0..25 {
        apply_all();
    }
    let allocated = count();
    assert_eq!(
        allocated, 0,
        "the performance MIDI path allocated {allocated} times"
    );
    assert!(
        drum.take_drum_dial(Dial::Cutoff).is_some(),
        "a learned drum dial reaches the UI's kit mailbox"
    );
    assert!(
        drum.take_drum_filter().is_some(),
        "a learned drum filter reaches the UI's kit mailbox"
    );
    assert_eq!(
        drum.take_audition(),
        Some(drum.drum_voice()),
        "HIT auditions the selected voice"
    );
    assert_eq!(
        acid.take_octave_delta(),
        1,
        "one press edge moved the pattern"
    );

    // Learn capture copies the controller port into its fixed atomic buffer; that path must not allocate either.
    rack.performance().learn_start(PerformanceTarget::Tempo);
    reset();
    let _ = performance::apply(rack.performance(), &bus, "controller", cc(40, 127));
    let capture_allocated = count();
    assert_eq!(
        capture_allocated, 0,
        "the learn capture path allocated {capture_allocated} times"
    );
    let captured = rack.performance().heard_capture().expect("captured");
    assert_eq!(captured.source.as_deref(), Some("controller"));
    rack.performance().cancel_learn();
    // Song playback: compiled-arrangement bar scheduling, bar swaps and a loop wrap allocate nothing
    // in the render path.
    let song_rack = Rack::from_saved(&persist::SavedState::default());
    let mut arrangement = acid_app::arrangement::Arrangement::default();
    assert!(arrangement.place_bank(1, 0, acid_core::pattern::PatternId { bank: 0, number: 0 }));
    arrangement.loop_in = 0;
    arrangement.loop_out = 1;
    arrangement.loop_on = true;
    {
        // The rack is immutable above; publish the compiled song from a mutable clone-like build.
        let mut song_rack = song_rack;
        *song_rack.arrangement_mut() = arrangement;
        song_rack
            .song_runtime()
            .set_source(acid_app::song::PlaybackSource::Song);
        let mut sync = acid_app::song::SongSync::new();
        sync.mark_dirty();
        sync.sync(&song_rack);
        song_rack.set_transport(acid_app::device::Transport::Playing);
        let mut song_mix = vec![0.0f32; 2_048];
        let mut song_mix_r = vec![0.0f32; 2_048];
        let mut song_mixer = Mixer::new(48_000.0, 2_048, song_rack.bus(), false);
        song_mixer.render(&mut song_mix, &mut song_mix_r); // warm-up builds slots and starts the song
        reset();
        for _ in 0..120 {
            song_mixer.render(&mut song_mix, &mut song_mix_r);
        }
        let song_allocated = count();
        assert_eq!(
            song_allocated, 0,
            "song playback allocated {song_allocated} times in the render path"
        );
    }

    // Clip envelopes in both sources: pattern source and song source allocate nothing in the render path.
    {
        let make = |source: acid_app::song::PlaybackSource| {
            let mut rack = Rack::from_saved(&persist::SavedState::default());
            rack.set_tempo_bpm(300.0);
            rack.device_mut()
                .state
                .set_pattern(Arc::new(Pattern::from_steps_in(
                    acid_core::pattern::Grid::Sixteenth,
                    [Step::note(Pitch::A, 0); 16],
                )));
            rack.device_mut().set_clip_envelopes(
                0,
                vec![acid_app::automation::ClipEnvelope {
                    target: acid_app::automation::AutomationTarget::Knob {
                        device: 1,
                        knob: acid_app::knobs::Knob::Cutoff,
                    },
                    points: vec![acid_app::automation::AutomationPoint {
                        tick: 0,
                        value: 0.05,
                        curve: acid_app::automation::Curve::Hold,
                    }],
                }],
            );
            let mut arrangement = acid_app::arrangement::Arrangement::default();
            assert!(arrangement.place_bank(
                1,
                0,
                acid_core::pattern::PatternId { bank: 0, number: 0 }
            ));
            *rack.arrangement_mut() = arrangement;
            let mut sync = acid_app::song::SongSync::new();
            sync.mark_dirty();
            sync.sync(&rack);
            rack.song_runtime().set_source(source);
            rack.song_runtime().publish_playhead(0);
            rack.set_transport(acid_app::device::Transport::Playing);
            rack
        };
        for source in [
            acid_app::song::PlaybackSource::Pattern,
            acid_app::song::PlaybackSource::Song,
        ] {
            let rack = make(source);
            let mut mixer = Mixer::new(48_000.0, 2_048, rack.bus(), false);
            let mut left = vec![0.0f32; 2_048];
            let mut right = vec![0.0f32; 2_048];
            mixer.render(&mut left, &mut right);
            reset();
            for _ in 0..60 {
                mixer.render(&mut left, &mut right);
            }
            let allocated = count();
            assert_eq!(
                allocated, 0,
                "clip-envelope playback ({source:?}) allocated {allocated} times"
            );
        }
    }
}

#[test]
fn a_stretching_sampler_chord_allocates_nothing_in_the_mix_path() {
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack
        .add(DeviceKind::PolySampler)
        .expect("room for a poly sampler");
    let state = Arc::clone(&rack.devices()[index].state);
    let sample = stretch_sample(600.0, 2.0);
    let len = sample.len();
    state.set_patch(Arc::new(acid_core::sampler::Patch {
        name: "STRETCH".to_string(),
        zones: vec![acid_core::sampler::Zone {
            sample,
            root_hz: acid_core::pitch::midi_to_hz(60.0),
            key_low: 0,
            key_high: 127,
            level: 1.0,
            region: acid_core::sampler::Region::whole(len),
        }],
        launch: acid_core::sampler::Tone::LAUNCH,
    }));
    open_sampler_window(&state);
    state.set_stretch(true);
    state.tempo_bpm.set(180.0);
    state.notes.press(60);
    state.notes.press(64);
    state.notes.press(67);
    rack.set_transport(acid_app::device::Transport::Playing);
    let mut mixer = Mixer::new(RATE, 2, rack.bus(), false);
    let mut mix = vec![0.0f32; 2_048];
    let mut mix_r = vec![0.0f32; 2_048];
    mixer.render(&mut mix, &mut mix_r); // warm-up: builds the slot and strikes the chord
    reset();
    let mut peak = 0.0f32;
    for _ in 0..25 {
        mixer.render(&mut mix, &mut mix_r);
        peak = peak.max(
            mix.iter()
                .chain(mix_r.iter())
                .fold(0.0f32, |most, sample| most.max(sample.abs())),
        );
    }
    let stretched = count();
    assert!(peak > 0.0, "the stretching poly sampler played no chord");
    assert_eq!(
        stretched, 0,
        "a stretching poly sampler chord allocated {stretched} times in the mix path"
    );
}

#[test]
fn a_stretching_replayer_allocates_nothing_in_the_mix_path() {
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack.add(DeviceKind::RePlayer).expect("room for a replayer");
    let state = Arc::clone(&rack.devices()[index].state);
    open_sampler_window(&state);
    state.set_replayer_sound("STUB".to_string(), stretch_sample(440.0, 2.0), 2.0);
    state.set_stretch(true);
    state.tempo_bpm.set(180.0);
    state.notes.press(48);
    rack.set_transport(acid_app::device::Transport::Playing);
    let mut mixer = Mixer::new(RATE, 2, rack.bus(), false);
    let mut mix = vec![0.0f32; 2_048];
    let mut mix_r = vec![0.0f32; 2_048];
    mixer.render(&mut mix, &mut mix_r); // warm-up: builds the slot and strikes the key
    reset();
    let mut peak = 0.0f32;
    for _ in 0..25 {
        mixer.render(&mut mix, &mut mix_r);
        peak = peak.max(
            mix.iter()
                .chain(mix_r.iter())
                .fold(0.0f32, |most, sample| most.max(sample.abs())),
        );
    }
    let stretched = count();
    assert!(peak > 0.0, "the stretching replayer played nothing");
    assert_eq!(
        stretched, 0,
        "a stretching replayer allocated {stretched} times in the mix path"
    );
}

#[test]
fn a_hi_q_sampler_allocates_nothing_in_the_mix_path() {
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack
        .add(DeviceKind::PolySampler)
        .expect("room for a poly sampler");
    let state = Arc::clone(&rack.devices()[index].state);
    // 0.25 s stretched at 180 BPM ends well inside the 25-block measured window, so the
    // one-shot Drain/Flush tail runs after the reset alongside the steady blocks.
    let sample = stretch_sample(600.0, 0.25);
    let len = sample.len();
    state.set_patch(Arc::new(acid_core::sampler::Patch {
        name: "STRETCH".to_string(),
        zones: vec![acid_core::sampler::Zone {
            sample,
            root_hz: acid_core::pitch::midi_to_hz(60.0),
            key_low: 0,
            key_high: 127,
            level: 1.0,
            region: acid_core::sampler::Region::whole(len),
        }],
        launch: acid_core::sampler::Tone::LAUNCH,
    }));
    open_sampler_window(&state);
    state.set_stretch(true);
    state.set_stretch_live(false);
    state.tempo_bpm.set(180.0);
    state.notes.press(60);
    state.notes.press(64);
    state.notes.press(67);
    rack.set_transport(acid_app::device::Transport::Playing);
    let mut mixer = Mixer::new(RATE, 2, rack.bus(), false);
    let mut mix = vec![0.0f32; 2_048];
    let mut mix_r = vec![0.0f32; 2_048];
    mixer.render(&mut mix, &mut mix_r); // warm-up: builds the slot and strikes the chord
    reset();
    let mut peak = 0.0f32;
    for _ in 0..25 {
        mixer.render(&mut mix, &mut mix_r);
        peak = peak.max(
            mix.iter()
                .chain(mix_r.iter())
                .fold(0.0f32, |most, sample| most.max(sample.abs())),
        );
    }
    let stretched = count();
    assert!(peak > 0.0, "the HI-Q poly sampler played no chord");
    assert_eq!(
        stretched, 0,
        "a HI-Q poly sampler chord allocated {stretched} times in the mix path"
    );
}

#[test]
fn a_hi_q_replayer_allocates_nothing_in_the_mix_path() {
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack.add(DeviceKind::RePlayer).expect("room for a replayer");
    let state = Arc::clone(&rack.devices()[index].state);
    open_sampler_window(&state);
    // Short enough that the HI-Q one-shot's Drain/Flush tail runs inside the measured window.
    state.set_replayer_sound("STUB".to_string(), stretch_sample(440.0, 0.25), 0.25);
    state.set_stretch(true);
    state.set_stretch_live(false);
    state.tempo_bpm.set(180.0);
    state.notes.press(48);
    rack.set_transport(acid_app::device::Transport::Playing);
    let mut mixer = Mixer::new(RATE, 2, rack.bus(), false);
    let mut mix = vec![0.0f32; 2_048];
    let mut mix_r = vec![0.0f32; 2_048];
    mixer.render(&mut mix, &mut mix_r); // warm-up: builds the slot and strikes the key
    reset();
    let mut peak = 0.0f32;
    for _ in 0..25 {
        mixer.render(&mut mix, &mut mix_r);
        peak = peak.max(
            mix.iter()
                .chain(mix_r.iter())
                .fold(0.0f32, |most, sample| most.max(sample.abs())),
        );
    }
    let stretched = count();
    assert!(peak > 0.0, "the HI-Q replayer played nothing");
    assert_eq!(
        stretched, 0,
        "a HI-Q replayer allocated {stretched} times in the mix path"
    );
}
