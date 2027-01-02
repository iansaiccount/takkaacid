//! The mixer: every device rendered through one stream, summed, and held under one ceiling.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use acid_app::arrangement::Arrangement;
use acid_app::audio::MAX_BLOCK;
use acid_app::audio::mixer::Mixer;
use acid_app::audio::renderer::AudioRenderer;
use acid_app::automation::{self, AutomationLane, AutomationTarget, Curve};
use acid_app::device::{BusState, DeviceKind, MAX_DEVICES, Rack, Transport};
use acid_app::effects::{EffectKind, Routing};
use acid_app::midi::route::InputFilter;
use acid_app::persist;
use acid_app::song::{PlaybackSource, SongSync};
use acid_app::state::{DEFAULT_VOLUME, SharedState};
use acid_core::bank::PatternBank;
use acid_core::drums::{DEFAULT_KIT_NAME, Drum, Drums, Kit, default_kit};
use acid_core::limiter::Limiter;
use acid_core::param::master_volume;
use acid_core::pattern::{Grid, PATTERN_SLOTS, Pattern, Step};
use acid_core::pitch::Pitch;

/// The rate every renderer here is built at, so a drum machine's samples and the bare `Drums` beside it are the same rate.
const RATE: f32 = 48_000.0;

/// One block from `mixer`, on the left channel alone.
///
/// Every test in this file that predates the stereo bus keeps its pan centred, where the two channels are the same samples —
/// so the left channel is the whole block, and a test about what a device does does not have to carry a second buffer.
fn monaural(mixer: &mut Mixer, out: &mut [f32]) {
    let mut right = vec![0.0; out.len()];
    mixer.render(out, &mut right);
}

/// The peak of a block: what a meter shows, and what most of these tests measure.
fn peak_of(block: &[f32]) -> f32 {
    block.iter().fold(0.0f32, |m, s| m.max(s.abs()))
}

fn rack_of(n: usize) -> Rack {
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    for _ in 1..n {
        rack.add(DeviceKind::Acid).expect("room");
    }
    rack.publish();
    rack
}

/// A kit whose every voice is the same sine, at `amplitude` — one buffer, sixteen voices.
///
/// A test does not decode the factory kits' WAVs to ask what sixteen voices do to a sum: the same sample in every
/// voice is the worst case a ceiling has to hold (sixteen in phase), and it is the easiest to recognise in a mix.
fn stub_kit(seconds: f32, amplitude: f32) -> Kit {
    let mut kit = default_kit();
    kit.name = "Stub".to_string();
    let len = (RATE * seconds) as usize;
    let samples: Vec<f32> = (0..len)
        .map(|i| (std::f32::consts::TAU * 440.0 * i as f32 / RATE).sin() * amplitude)
        .collect();
    let sample: Arc<[f32]> = Arc::from(samples);
    for drum in Drum::ALL {
        kit.voices[drum.index()].sample = Arc::clone(&sample);
    }
    kit
}

/// A held envelope, for the ceiling test: sustain at the top so sixteen voices struck together stay at their worst instead
/// of decaying away from it.
fn sustained(mut kit: Kit) -> Kit {
    for voice in &mut kit.voices {
        voice.sustain = 1.0;
        voice.decay_ms = 500.0;
    }
    kit
}

/// One kick on the downbeat and one on the backbeat.
fn kick_bar() -> [Step; PATTERN_SLOTS] {
    let mut steps = [Step::rest(); PATTERN_SLOTS];
    steps[0].hit(Drum::Kick, false);
    steps[8].hit(Drum::Kick, false);
    steps
}

/// All sixteen voices struck on one step.
fn every_voice_bar() -> [Step; PATTERN_SLOTS] {
    let mut steps = [Step::rest(); PATTERN_SLOTS];
    for drum in Drum::ALL {
        steps[0].hit(drum, false);
    }
    steps
}

/// Give the drum device at `index` a kit and a bar: what a test does after `Rack::add`, which opens a drum machine on the
/// default kit and the 303's starter pattern — silence, because a drum step sounds from its masks.
fn dress_drums(rack: &Rack, index: usize, kit: Kit, steps: [Step; PATTERN_SLOTS]) {
    let state = &rack.devices()[index].state;
    state.adopt_kit(kit);
    state.set_pattern(Arc::new(Pattern::from_steps(steps)));
}

/// A rack of one 303 and one drum machine, both playing, the drum machine holding `kit` and `steps`.
fn rack_with_drums(kit: Kit, steps: [Step; PATTERN_SLOTS]) -> Rack {
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack.add(DeviceKind::Drums).expect("a drum machine fits");
    dress_drums(&rack, index, kit, steps);
    rack.set_transport(Transport::Playing);
    rack
}

/// Mute every voice the way the drum face does — the state's mask, one bit per voice — and leave the steps alone.
fn mute_every_voice(state: &SharedState) {
    let mut mask = 0u32;
    for drum in Drum::ALL {
        mask |= 1 << drum.index();
    }
    state.drum_mute.store(mask, Ordering::Relaxed);
}

#[test]
fn one_device_through_the_mixer_is_the_device_it_was() {
    // The regression that makes this whole phase safe: nothing about the sound of a single device may change. The fader is
    // the machine's `VOLUME`, and since task 1 of this phase it is applied by the *mixer* — so the comparison is at unity,
    // where the two gains are one, rather than at the launch knob, where the bare renderer no longer has a gain at all.
    let rack = rack_of(1);
    rack.device().state.volume.set(1.0);
    let state = rack.state_arc();
    rack.set_transport(acid_app::device::Transport::Playing);

    let mut mixer = Mixer::new(48_000.0, MAX_BLOCK, rack.bus(), false);
    let mut mixed = vec![0.0; 4_096];
    monaural(&mut mixer, &mut mixed);

    // The renderer this replaces, driven from the same state and a fresh engine: both start on step 0.
    let mut bare = AudioRenderer::new(48_000.0, 1, state, MAX_BLOCK);
    let mut alone = vec![0.0; 4_096];
    bare.render_mono(&mut alone);

    assert!(
        mixed.iter().any(|sample| sample.abs() > 0.01),
        "the mixer must not be silent"
    );
    for (a, b) in mixed.iter().zip(&alone) {
        assert!((a - b).abs() < 1e-6, "mixed {a} differs from bare {b}");
    }
    assert_eq!(mixer.slots(), 1);
}

#[test]
fn two_devices_sum_to_something_louder_than_one() {
    // Quieten both devices so the sum stays under the ceiling: once the master limiter engages it holds *both* cases at
    // CEILING, and a test written against full volume would be measuring the limiter rather than the sum.
    let rack = rack_of(2);
    for device in rack.devices() {
        device.state.volume.set(0.3);
    }
    rack.set_transport(acid_app::device::Transport::Playing);
    let mut mixer = Mixer::new(48_000.0, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; 4_096];
    monaural(&mut mixer, &mut out);
    let both = out.iter().fold(0.0f32, |acc, sample| acc.max(sample.abs()));

    let one = rack_of(1);
    one.devices()[0].state.volume.set(0.3);
    one.set_transport(acid_app::device::Transport::Playing);
    let mut single = Mixer::new(48_000.0, MAX_BLOCK, one.bus(), false);
    let mut out = vec![0.0; 4_096];
    monaural(&mut single, &mut out);
    let alone = out.iter().fold(0.0f32, |acc, sample| acc.max(sample.abs()));

    assert!(
        both > alone * 1.5,
        "two identical devices should sum, not replace: {both} vs {alone}"
    );
}

#[test]
fn solo_silences_neighbours_and_restores_manual_mutes() {
    let mut rack = rack_of(2);
    rack.set_transport(Transport::Playing);
    let a = Arc::clone(&rack.devices()[0].state);
    let b = Arc::clone(&rack.devices()[1].state);
    let a_number = rack.devices()[0].number;
    let b_number = rack.devices()[1].number;
    a.set_mute(true);
    assert!(a.is_silenced(), "a manually muted strip is silent");
    assert!(!b.is_silenced());

    rack.click_solo(0, false);
    assert_eq!(rack.soloed(), vec![a_number]);
    assert!(
        !a.is_silenced(),
        "the soloed strip plays even if it was muted by hand"
    );
    assert!(b.is_silenced(), "the neighbour is gated by solo");
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    mixer.render(&mut l, &mut r);
    assert!(a.peak.get() > 0.01, "the soloed strip is heard");
    assert_eq!(b.peak.get(), 0.0, "the gated strip meters zero");

    rack.click_solo(0, false);
    assert!(rack.soloed().is_empty());
    assert!(a.is_silenced(), "clearing solo restores the manual mute");
    assert!(!b.is_silenced());

    rack.click_solo(1, false);
    assert_eq!(rack.soloed(), vec![b_number]);
    assert!(a.is_silenced());
    assert!(!b.is_silenced());
    assert!(rack.move_device(1, 0));
    assert_eq!(
        rack.soloed(),
        vec![b_number],
        "solo follows the device number"
    );
    assert!(!rack.devices()[0].state.is_silenced());
    assert!(rack.devices()[1].state.is_silenced());
    rack.remove(0).expect("a rack of two may give one up");
    assert!(
        rack.soloed().is_empty(),
        "removing the soloed device clears solo"
    );
    assert!(!rack.devices()[0].state.solo_active());
}

#[test]
fn solo_and_mute_chains_follow_the_click_rule() {
    let mut rack = rack_of(3);
    let numbers: Vec<usize> = rack.devices().iter().map(|device| device.number).collect();
    let (a, b, c) = (numbers[0], numbers[1], numbers[2]);

    rack.click_solo(1, false);
    assert_eq!(
        rack.soloed(),
        vec![b],
        "a normal solo click isolates one device"
    );
    rack.click_solo(1, true);
    assert!(
        rack.soloed().is_empty(),
        "a shift-click on the only soloed device removes it from the chain"
    );
    rack.click_solo(0, false);
    rack.click_solo(1, true);
    assert_eq!(rack.soloed(), vec![a, b], "shift adds to the solo chain");
    rack.click_solo(2, false);
    assert_eq!(
        rack.soloed(),
        vec![c],
        "a normal click on a multi chain leaves just the clicked device"
    );
    rack.click_solo(0, false);
    rack.click_solo(1, true);
    rack.click_solo(2, true);
    assert_eq!(
        rack.soloed(),
        vec![a, b, c],
        "shift builds a three-device chain"
    );
    rack.click_solo(1, true);
    assert_eq!(
        rack.soloed(),
        vec![a, c],
        "shift on a member removes only that member"
    );
    rack.click_solo(1, true);
    assert_eq!(rack.soloed(), vec![a, b, c], "shift adds it back");
    rack.click_solo(0, true);
    rack.click_solo(2, true);
    assert_eq!(rack.soloed(), vec![b], "shift removes one member at a time");
    rack.click_solo(1, false);
    assert!(
        rack.soloed().is_empty(),
        "a normal click on the sole member clears it"
    );

    rack.click_mute(0, false);
    assert!(rack.devices()[0].state.is_muted());
    assert!(!rack.devices()[1].state.is_muted());
    assert!(!rack.devices()[2].state.is_muted());
    rack.click_mute(1, false);
    assert!(
        rack.devices()[0].state.is_muted() && rack.devices()[1].state.is_muted(),
        "a normal click mutes the second device and leaves the first muted"
    );
    assert!(!rack.devices()[2].state.is_muted());
    rack.click_mute(0, false);
    assert!(!rack.devices()[0].state.is_muted());
    assert!(rack.devices()[1].state.is_muted());
    assert!(
        !rack.devices()[2].state.is_muted(),
        "a normal click again unmutes only the clicked device"
    );
    rack.click_mute(1, true);
    assert!(
        rack.devices().iter().all(|device| !device.state.is_muted()),
        "a shift-click on the only muted device clears it"
    );
    rack.click_mute(0, false);
    rack.click_mute(1, false);
    assert!(rack.devices()[0].state.is_muted());
    assert!(rack.devices()[1].state.is_muted());
    rack.click_mute(1, true);
    assert!(
        !rack.devices()[0].state.is_muted(),
        "a shift-click isolates the clicked device and unmutes the others"
    );
    assert!(rack.devices()[1].state.is_muted());
    assert!(!rack.devices()[2].state.is_muted());
    rack.click_mute(2, true);
    assert!(!rack.devices()[0].state.is_muted());
    assert!(!rack.devices()[1].state.is_muted());
    assert!(
        rack.devices()[2].state.is_muted(),
        "a shift-click on an unmuted device isolates it"
    );
    rack.click_mute(2, true);
    assert!(
        rack.devices().iter().all(|device| !device.state.is_muted()),
        "a shift-click on the sole muted device clears it again"
    );

    // A data path write is not a click: two manual mutes stay a two-device chain.
    rack.devices()[0].state.set_mute(true);
    rack.devices()[1].state.set_mute(true);
    assert!(rack.devices()[0].state.is_muted());
    assert!(rack.devices()[1].state.is_muted());
    assert!(!rack.devices()[2].state.is_muted());
}

#[test]
fn a_multi_solo_chain_hears_every_soloed_device() {
    let mut rack = rack_of(3);
    rack.set_transport(Transport::Playing);
    let a_number = rack.devices()[0].number;
    let b_number = rack.devices()[1].number;
    let states: Vec<Arc<SharedState>> = rack
        .devices()
        .iter()
        .map(|device| Arc::clone(&device.state))
        .collect();
    states[0].set_mute(true);

    rack.click_solo(0, false);
    rack.click_solo(1, true);
    assert_eq!(rack.soloed(), vec![a_number, b_number]);

    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    mixer.render(&mut l, &mut r);
    assert!(states[0].peak.get() > 0.01, "soloed device 0 is heard");
    assert!(states[1].peak.get() > 0.01, "soloed device 1 is heard");
    assert_eq!(states[2].peak.get(), 0.0, "device 2 is gated by solo");

    rack.click_solo(0, true);
    assert_eq!(
        rack.soloed(),
        vec![b_number],
        "shift removes only the clicked member"
    );
    rack.click_solo(1, true);
    assert!(
        rack.soloed().is_empty(),
        "shift on the last member clears the chain"
    );
    assert!(states[0].is_silenced(), "manual mute is restored");
    // The mute ramps down, so render past its fade before listening for silence.
    for _ in 0..8 {
        mixer.render(&mut l, &mut r);
    }
    assert_eq!(states[0].peak.get(), 0.0, "device 0 is silent again");
    assert!(states[1].peak.get() > 0.01, "device 1 plays without solo");
    assert!(states[2].peak.get() > 0.01, "device 2 plays without solo");
}

#[test]
fn removing_one_soloed_device_keeps_the_rest_of_the_solo_chain() {
    let mut rack = rack_of(4);
    let numbers: Vec<usize> = rack.devices().iter().map(|device| device.number).collect();
    let (a, b) = (numbers[0], numbers[1]);

    rack.click_solo(0, false);
    rack.click_solo(1, true);
    assert_eq!(rack.soloed(), vec![a, b]);

    assert!(rack.move_device(1, 0));
    assert_eq!(
        rack.soloed(),
        vec![b, a],
        "membership follows device numbers across a reorder"
    );

    rack.remove(1).expect("a rack of four may give one up");
    assert_eq!(
        rack.soloed(),
        vec![b],
        "removing one soloed device leaves the rest of the chain"
    );

    rack.remove(0).expect("a rack of three may give one up");
    assert!(rack.soloed().is_empty(), "removing the last solo clears it");
    assert!(
        rack.devices()
            .iter()
            .all(|device| !device.state.solo_active())
    );
}

#[test]
fn a_device_added_or_duplicated_during_solo_starts_gated() {
    let mut rack = rack_of(1);
    rack.click_solo(0, false);
    let added = rack.add(DeviceKind::Acid).expect("room for another");
    assert!(
        rack.devices()[added].state.is_silenced(),
        "a device added while another is soloed is gated"
    );
    let copy = rack.duplicate(0).expect("room for a copy");
    assert!(
        rack.devices()[copy].state.is_silenced(),
        "a duplicate made while another is soloed is gated"
    );
    assert!(!rack.devices()[0].state.is_silenced());
}

#[test]
fn unmuting_a_running_device_is_audible_and_it_kept_time_meanwhile() {
    // Two racks built the same way render the same samples, so the only difference between these mixes is the mute.
    // Comparing one mixer against itself across two windows proved nothing: the pattern moved on between them, so any
    // difference satisfied the assertion — which is how a mutation that muted nothing survived this test.
    let loud = rack_of(2);
    let quiet = rack_of(2);
    for rack in [&loud, &quiet] {
        rack.set_transport(acid_app::device::Transport::Playing);
    }
    quiet.devices()[1].state.set_mute(true);
    let loud_b = std::sync::Arc::clone(&loud.devices()[1].state);
    let quiet_b = std::sync::Arc::clone(&quiet.devices()[1].state);

    let mut loud_mixer = Mixer::new(48_000.0, MAX_BLOCK, loud.bus(), false);
    let mut quiet_mixer = Mixer::new(48_000.0, MAX_BLOCK, quiet.bus(), false);
    // The ramp is 10 ms, so render past it before listening: what is measured is the mute, not the fade into it.
    let mut out = vec![0.0; 4_096];
    for _ in 0..8 {
        monaural(&mut loud_mixer, &mut out);
        monaural(&mut quiet_mixer, &mut out);
    }

    let before = quiet_b.position.load(std::sync::atomic::Ordering::Relaxed);
    let mut with_b = vec![0.0; 4_096];
    let mut without_b = vec![0.0; 4_096];
    for _ in 0..8 {
        monaural(&mut loud_mixer, &mut with_b);
        monaural(&mut quiet_mixer, &mut without_b);
    }
    let difference = with_b
        .iter()
        .zip(&without_b)
        .fold(0.0f32, |most, pair| most.max((pair.0 - pair.1).abs()));
    assert!(
        difference > 1e-3,
        "muting a running device must be audible: over the same window the mix moved by only {difference}"
    );

    // Mute is a gain, not a stop: the muted device's clock is the audible one's, step for step, over the same eight
    // blocks — so unmuting rejoins in time instead of repeating the step it was muted on.
    let a = quiet_b.position.load(std::sync::atomic::Ordering::Relaxed);
    assert_ne!(
        before, a,
        "a muted device keeps counting steps so unmuting rejoins in time"
    );
    assert_eq!(
        loud_b.position.load(std::sync::atomic::Ordering::Relaxed),
        a,
        "the muted device must be on the same step as the audible one it is twinned with"
    );
}

#[test]
fn a_device_born_muted_does_not_click_on_its_first_block() {
    let rack = rack_of(1);
    let state = std::sync::Arc::clone(&rack.devices()[0].state);
    rack.set_transport(acid_app::device::Transport::Playing);
    state.set_mute(true);
    let mut mixer = Mixer::new(48_000.0, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; 512];
    monaural(&mut mixer, &mut out);
    let peak = out.iter().fold(0.0f32, |acc, sample| acc.max(sample.abs()));
    assert!(
        peak < 1e-6,
        "a slot built for a muted device must start on the muted value: {peak}"
    );
}

#[test]
fn two_devices_cannot_reach_twice_the_ceiling() {
    let rack = rack_of(2);
    for device in rack.devices() {
        device.state.volume.set(1.0);
    }
    rack.set_transport(acid_app::device::Transport::Playing);
    let mut mixer = Mixer::new(48_000.0, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; 48_000];
    monaural(&mut mixer, &mut out);
    let peak = out.iter().fold(0.0f32, |acc, sample| acc.max(sample.abs()));
    assert!(
        peak <= acid_core::limiter::CEILING + 1e-6,
        "the sum must not leave above the ceiling: {peak}"
    );
    assert!(peak > 0.1, "and it must not be silent either");
}

#[test]
fn a_steady_rack_rebuilds_no_machine() {
    let rack = rack_of(2);
    let mut mixer = Mixer::new(48_000.0, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; 1_024];
    monaural(&mut mixer, &mut out);
    let built = mixer.rebuilds();
    assert_eq!(built, 2, "each device is built once");

    for _ in 0..16 {
        monaural(&mut mixer, &mut out);
    }
    assert_eq!(mixer.rebuilds(), built, "a steady rack reuses its engines");
}

#[test]
fn a_bus_of_the_same_length_with_a_different_device_is_not_treated_as_unchanged() {
    // `Rack` never swaps a device in place — `add` and `remove` both change the length — so this is the one bus that the
    // fast path must not mistake for "nothing changed": the same count, with one device that is not the one before. It is
    // the `Arc::ptr_eq` half of the fast path, and a mutation that drops it survives every other test here.
    let rack = rack_of(2);
    let published = rack.bus();
    let mut mixer = Mixer::new(
        48_000.0,
        MAX_BLOCK,
        std::sync::Arc::clone(&published),
        false,
    );
    let mut out = vec![0.0; 256];
    monaural(&mut mixer, &mut out);
    assert_eq!(mixer.rebuilds(), 2, "each device is built once");

    let kept = std::sync::Arc::clone(&rack.devices()[1].state);
    let routes = vec![InputFilter::everything(); 2];
    published.store(std::sync::Arc::new(BusState {
        slots: vec![SharedState::new(), kept],
        routes,
        global: std::sync::Arc::new(acid_app::device::GlobalMix::default()),
        numbers: vec![1, 2],
        performance: std::sync::Arc::new(acid_app::midi::performance::PerformanceState::new()),
        song: acid_app::song::SongRuntime::new(),
    }));
    monaural(&mut mixer, &mut out);

    assert_eq!(mixer.slots(), 2);
    assert_eq!(
        mixer.rebuilds(),
        3,
        "the swapped-in device needs its own engine; the one that stayed keeps the engine it had"
    );
}

#[test]
fn a_third_device_joins_without_disturbing_the_first_two() {
    let mut rack = rack_of(2);
    rack.set_transport(acid_app::device::Transport::Playing);
    let mut mixer = Mixer::new(48_000.0, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; 4_096];
    for _ in 0..8 {
        monaural(&mut mixer, &mut out);
    }
    let built = mixer.rebuilds();

    // `add` fans the transport out, so the new device is already playing; only its engine is new.
    rack.add(DeviceKind::Acid).expect("a third");
    monaural(&mut mixer, &mut out);

    assert_eq!(mixer.slots(), 3);
    assert_eq!(
        mixer.rebuilds(),
        built + 1,
        "only the new device is built; the two already playing are kept"
    );
}

#[test]
fn removing_a_device_stops_its_sound() {
    let mut rack = rack_of(2);
    rack.set_transport(acid_app::device::Transport::Playing);
    let mut mixer = Mixer::new(48_000.0, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; 4_096];
    for _ in 0..8 {
        monaural(&mut mixer, &mut out);
    }
    rack.remove(1).expect("a second of two may go");
    monaural(&mut mixer, &mut out);
    assert_eq!(mixer.slots(), 1);
}

fn position(rack: &Rack, index: usize) -> usize {
    rack.devices()[index]
        .state
        .position
        .load(std::sync::atomic::Ordering::Relaxed)
}

/// A device added mid-bar makes no sound and does not start until the rack's bar line, then begins on that sample in step
/// with everyone. Started where the others were, its clock would be a step out of phase until the bar wrapped — which is what
/// this test used to assert, before the player asked for the wait.
#[test]
fn a_device_added_mid_bar_waits_for_the_bar_and_lands_on_it() {
    let mut rack = rack_of(1);
    rack.set_transport(acid_app::device::Transport::Playing);
    rack.set_tempo_bpm(300.0); // a sixteenth every 2_400 samples, so a bar passes in a few blocks of 480
    let mut mixer = Mixer::new(48_000.0, MAX_BLOCK, rack.bus(), false);
    // 500-sample blocks against a 2 400-sample step, so a bar line falls *inside* a block rather than on its edge — the case
    // the delayed start exists for.
    let mut out = vec![0.0; 500];
    for _ in 0..20 {
        monaural(&mut mixer, &mut out);
    }
    let at_join = position(&rack, 0);
    assert!(at_join > 1, "the reference should be mid-bar: {at_join}");

    rack.add(DeviceKind::Acid).expect("a second");

    let mut landed = None;
    // Two bars' worth of blocks: a sixteenth at 300 BPM is 2 400 samples, so a bar is 77 blocks of 500.
    for block in 0..160 {
        monaural(&mut mixer, &mut out);
        let reference = position(&rack, 0);
        let joined = position(&rack, 1);
        if landed.is_none() {
            // Waiting: the joiner's engine has never run, so its step is still the one it was built on.
            assert_eq!(
                joined, 0,
                "block {block}: the joiner started before the bar line"
            );
            if reference == 0 {
                landed = Some(block);
                assert_eq!(
                    joined, 0,
                    "block {block}: the joiner begins on the bar line"
                );
            }
            continue;
        }
        assert_eq!(
            joined, reference,
            "block {block}: the rack fell out of step after the join"
        );
    }
    let landed = landed.expect("the bar must turn within a bar's worth of blocks");
    assert!(
        landed > 1,
        "the joiner waited for the bar, not for one block: {landed}"
    );
}

/// Waiting is silence, not a device that is there and muted: the mix of a rack with a device waiting to join is the mix of
/// the same rack without it.
#[test]
fn a_device_waiting_for_the_bar_adds_nothing_to_the_mix() {
    let mut alone = rack_of(1);
    let mut rack = rack_of(1);
    for r in [&mut alone, &mut rack] {
        r.set_transport(acid_app::device::Transport::Playing);
        r.set_tempo_bpm(300.0);
    }
    let mut thin = Mixer::new(48_000.0, MAX_BLOCK, alone.bus(), false);
    let mut full = Mixer::new(48_000.0, MAX_BLOCK, rack.bus(), false);
    let mut thin_out = vec![0.0; 1_024];
    let mut full_out = vec![0.0; 1_024];
    // The premise, checked rather than assumed: the two racks are byte-identical while they are the same rack.
    for _ in 0..4 {
        monaural(&mut thin, &mut thin_out);
        monaural(&mut full, &mut full_out);
        assert_eq!(
            full_out, thin_out,
            "the two racks must be in lockstep before the add"
        );
    }

    rack.add(DeviceKind::Acid).expect("a second");
    monaural(&mut thin, &mut thin_out);
    monaural(&mut full, &mut full_out);
    assert_eq!(
        position(&rack, 1),
        0,
        "a waiting device has not started at all — this is a skip, not a muted note"
    );
    assert_eq!(
        full_out, thin_out,
        "a device waiting for the bar line must not be heard before it"
    );
}

/// A paused rack has no bar line to wait for, so a device that joins one still takes the step the resume will use — the rule
/// this mixer kept from the review that found a paused rack leaking a running device.
#[test]
fn a_device_added_to_a_paused_rack_joins_the_step_it_is_holding() {
    let mut rack = rack_of(1);
    rack.set_transport(acid_app::device::Transport::Playing);
    rack.set_tempo_bpm(300.0);
    let mut mixer = Mixer::new(48_000.0, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; 480];
    for _ in 0..20 {
        monaural(&mut mixer, &mut out);
    }
    rack.set_transport(acid_app::device::Transport::Paused);
    monaural(&mut mixer, &mut out);
    let held = position(&rack, 0);
    assert!(
        held > 1,
        "the pause should keep a step that is not the bar's: {held}"
    );

    rack.add(DeviceKind::Acid).expect("a second");
    monaural(&mut mixer, &mut out);
    assert_eq!(
        position(&rack, 1),
        held,
        "the joiner takes the step the resume will use"
    );
}

/// A device that is still waiting when the rack stops and plays again is let in on the *new* downbeat: a start on step 0 is
/// a bar line, so the restart releases it rather than leaving it to wait a whole bar of the new run.
#[test]
fn a_waiting_device_joins_the_restart_on_the_downbeat() {
    let mut rack = rack_of(1);
    rack.set_transport(acid_app::device::Transport::Playing);
    rack.set_tempo_bpm(300.0);
    let mut mixer = Mixer::new(48_000.0, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; 500];
    for _ in 0..20 {
        monaural(&mut mixer, &mut out);
    }
    rack.add(DeviceKind::Acid).expect("a second");
    monaural(&mut mixer, &mut out);
    assert_eq!(position(&rack, 1), 0, "it is still waiting");

    rack.set_transport(acid_app::device::Transport::Stopped);
    monaural(&mut mixer, &mut out);
    rack.set_transport(acid_app::device::Transport::Playing);
    monaural(&mut mixer, &mut out);

    assert_eq!(
        position(&rack, 1),
        position(&rack, 0),
        "the restart is a bar line: the waiting device must begin on it"
    );
}

/// A release that arrives while the device's own transport says stopped is not thrown away: the slot goes back to waiting and
/// joins on the next bar line. Dropped, the device would start at step 0 the moment its mirror played again, under a rack that
/// was mid-bar — the out-of-phase bug the whole waiting path exists to prevent.
#[test]
fn a_release_that_arrives_while_the_device_is_stopped_keeps_it_waiting() {
    let mut rack = rack_of(1);
    rack.set_transport(acid_app::device::Transport::Playing);
    rack.set_tempo_bpm(300.0);
    let mut mixer = Mixer::new(48_000.0, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; 500];
    for _ in 0..20 {
        monaural(&mut mixer, &mut out);
    }

    rack.add(DeviceKind::Acid).expect("a second");
    // The race, made deterministic: the device's own mirror says stopped while the rack plays on, so its release arrives for a
    // device that is not playing.
    rack.devices()[1]
        .state
        .set_transport(acid_app::device::Transport::Stopped);
    for _ in 0..160 {
        monaural(&mut mixer, &mut out);
    }
    assert_eq!(
        position(&rack, 1),
        0,
        "a stopped device cannot be let in, however many bar lines pass"
    );

    // Its mirror plays again. A dropped release would start it at once, mid-bar; a kept one holds it for the next bar line.
    rack.devices()[1]
        .state
        .set_transport(acid_app::device::Transport::Playing);
    let mut joined_on_the_bar = false;
    for block in 0..160 {
        monaural(&mut mixer, &mut out);
        let reference = position(&rack, 0);
        let joined = position(&rack, 1);
        if !joined_on_the_bar {
            if reference != 0 {
                assert_eq!(joined, 0, "block {block}: it started before the bar line");
                continue;
            }
            joined_on_the_bar = true;
            assert_eq!(joined, 0, "block {block}: it begins on the bar line");
            continue;
        }
        assert_eq!(
            joined, reference,
            "block {block}: the rack fell out of step after the join"
        );
    }
    assert!(joined_on_the_bar, "it must join, and on a bar line");
}

/// A drum device is a machine of its own, not the 303 wearing a grid: what the renderer produces for it is what
/// `acid_core::drums::Drums` produces for the same kit and the same pattern, sample for sample, and the mixer passes that on
/// unchanged. In a rack beside the 303 its bar is the rack's: it joins on the reference device's bar line like every other
/// device and then stays on the reference's step.
///
/// Sample for sample is the half that bites: a renderer still holding an `Engine` for every kind would answer with a bass
/// line, and a bass line is not this kit.
#[test]
fn a_drum_device_sounds_through_the_mixer() {
    // A strike on every step, so the shuffle's longer first step moves step 1's onset: one block of step 0 alone would be
    // the same samples with the swing and without it.
    let mut every_step = [Step::rest(); PATTERN_SLOTS];
    for step in &mut every_step {
        step.hit(Drum::Kick, false);
    }

    // The drum machine on its own — the mixer, a bare renderer built from the same state, and `Drums` itself, one block each.
    let mut solo = rack_with_drums(stub_kit(0.1, 0.3), every_step);
    solo.remove(0).expect("a rack of two may give one up");
    let state = Arc::clone(&solo.devices()[0].state);
    // Unity gain, so the renderer's master gain is a multiplication by one and the three blocks compare exactly.
    state.volume.set(1.0);
    // A transpose and a shuffle the device asked for: the machine the renderer owns has to hear each of them exactly as the
    // one built beside it does, or the two blocks would differ.
    state.set_transpose(5);
    state.swing.set(0.4);

    // Two steps' worth at 130 BPM, which is past the first step boundary: a swung bar's step 1 begins later than a straight
    // one's, so a machine that never heard the shuffle shows up inside this window.
    let mut bare = AudioRenderer::new(RATE, 1, Arc::clone(&state), MAX_BLOCK);
    let mut alone = vec![0.0; 8_000];
    bare.render_mono(&mut alone);

    let mut mixer = Mixer::new(RATE, MAX_BLOCK, solo.bus(), false);
    let mut mixed = vec![0.0; 8_000];
    monaural(&mut mixer, &mut mixed);

    let mut machine = Drums::new(RATE, state.kit());
    machine.set_pattern(state.pattern());
    machine.set_mute_mask(state.drum_mute.load(Ordering::Relaxed) as u16);
    machine.set_transpose(state.transpose());
    machine.set_swing(state.swing.get());
    machine.start();
    let mut theirs = vec![0.0; 8_000];
    machine.render(&mut theirs);

    let peak = |samples: &[f32]| samples.iter().fold(0.0f32, |most, s| most.max(s.abs()));
    let heard = peak(&theirs);
    assert!(heard > 0.05, "the stub kit must be audible at all: {heard}");
    for (at, (rendered, wanted)) in alone.iter().zip(&theirs).enumerate() {
        assert!(
            (rendered - wanted).abs() < 1e-6,
            "sample {at}: the renderer gave {rendered}, the drum machine {wanted}"
        );
    }
    for (at, (mixed, rendered)) in mixed.iter().zip(&alone).enumerate() {
        assert!(
            (mixed - rendered).abs() < 1e-6,
            "sample {at}: the mixer gave {mixed}, the device {rendered}"
        );
    }
    assert_eq!(
        state.position.load(Ordering::Relaxed),
        machine.position(),
        "the step the panel chases is the drum machine's"
    );

    // The same machine beside a 303, joining a rack that is already playing. It waits for the rack's bar line — silence, not a
    // device that is there and muted — and afterwards the two are on the same step: a drum bar and a bass bar begun on the
    // same frame are the same bar.
    //
    // The two racks are one 303 each, and the drum machine is added to one of them *after a bar has gone by*: added before the
    // mixer was built, it would be released on the first block's own downbeat (the reference's first step announces the bar
    // line), and neither the wait nor the join would be exercised at all.
    let mut shared = rack_of(1);
    let thin = rack_of(1);
    for rack in [&shared, &thin] {
        rack.set_tempo_bpm(300.0); // a sixteenth every 2_400 samples, so a bar turns inside a few blocks of 500
        rack.set_transport(Transport::Playing);
    }
    let mut with_drums = Mixer::new(RATE, MAX_BLOCK, shared.bus(), false);
    let mut bass_only = Mixer::new(RATE, MAX_BLOCK, thin.bus(), false);
    let mut full = vec![0.0; 500];
    let mut bass = vec![0.0; 500];
    for _ in 0..20 {
        monaural(&mut with_drums, &mut full);
        monaural(&mut bass_only, &mut bass);
        assert_eq!(
            full, bass,
            "the two racks are the same 303 until the drum machine is added"
        );
    }
    assert!(
        position(&shared, 0) > 1,
        "the rack should be mid-bar before the drum machine joins: {}",
        position(&shared, 0)
    );
    let index = shared
        .add(DeviceKind::Drums)
        .expect("room for a drum machine");
    dress_drums(&shared, index, stub_kit(0.3, 0.3), kick_bar());

    let mut difference = 0.0f32;
    // The published step has to *move*: every equality below is satisfied by two devices stuck on zero, which is what a
    // renderer that never stores its machine's position would give.
    let mut furthest = 0usize;
    // How many blocks the drum machine was seen waiting: the branch below is worth nothing if it never runs, which is exactly
    // how the first version of this test passed without exercising the wait.
    let mut waited = 0usize;
    let mut joined = false;
    for block in 0..160 {
        monaural(&mut with_drums, &mut full);
        monaural(&mut bass_only, &mut bass);
        let drum = position(&shared, 1);
        let rack = position(&shared, 0);
        if drum == 0 && rack != 0 {
            assert_eq!(
                full, bass,
                "block {block}: a drum device waiting for the bar must not be heard"
            );
            waited += 1;
            continue;
        }
        joined = true;
        furthest = furthest.max(rack);
        assert_eq!(
            drum, rack,
            "block {block}: the drum machine's bar line is the rack's"
        );
        difference = difference.max(
            full.iter()
                .zip(&bass)
                .fold(0.0f32, |most, (a, b)| most.max((a - b).abs())),
        );
    }
    assert!(
        joined,
        "the drum device must join within a bar's worth of blocks"
    );
    assert!(
        waited > 0,
        "the drum machine joined a playing rack, so it had to wait for the bar first"
    );
    assert!(
        furthest > 0,
        "the published step must move: two devices stuck on 0 pass every equality above"
    );
    assert!(
        difference > 0.02,
        "a bar of the stub kit must be heard through the mixer: {difference}"
    );
}

/// Review Focus 5's second half: sixteen voices struck on one step, each clamped to ±1 and none of them limited, sum to about
/// sixteen. `Drums` clamps each voice and does not limit the sum on purpose — the spec puts the ceiling in the mixer's
/// limiter — so this asserts both halves: the sum leaves the device *above* the ceiling, and the mixer holds it there.
#[test]
fn all_sixteen_voices_struck_at_once_do_not_exceed_the_ceiling() {
    let ceiling = acid_core::limiter::CEILING;
    let rack = rack_with_drums(sustained(stub_kit(0.4, 1.0)), every_voice_bar());
    for device in rack.devices() {
        device.state.volume.set(1.0);
    }
    let state = Arc::clone(&rack.devices()[1].state);

    let peak = |samples: &[f32]| samples.iter().fold(0.0f32, |most, s| most.max(s.abs()));

    let mut bare = AudioRenderer::new(RATE, 1, Arc::clone(&state), MAX_BLOCK);
    let mut alone = vec![0.0; 4_096];
    bare.render_mono(&mut alone);
    let sum = peak(&alone);
    assert!(
        sum > ceiling,
        "sixteen voices at once must reach past the ceiling before it is applied: {sum}"
    );

    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let mut mixed = vec![0.0; 4_096];
    monaural(&mut mixer, &mut mixed);
    let held = peak(&mixed);
    assert!(
        held <= ceiling + 1e-6,
        "the mixer's ceiling must hold the sum: {held}"
    );
    assert!(held > 0.1, "and it must not be silence either: {held}");
}

/// Review Focus 5's first half: sixteen voices muted is silence with the steps still on. The mask silences the machine; it
/// does not edit the pattern, and it is read every block, so clearing it is heard at the next one.
#[test]
fn every_voice_muted_is_silence() {
    let mut rack = rack_with_drums(stub_kit(0.4, 0.6), every_voice_bar());
    rack.remove(0).expect("a rack of two may give one up");
    let state = Arc::clone(&rack.devices()[0].state);
    mute_every_voice(&state);
    let pattern = state.pattern();
    for drum in Drum::ALL {
        assert!(
            pattern.steps[0].is_hit(drum),
            "{drum:?} is still struck: a mute is not an edit"
        );
    }

    let peak = |samples: &[f32]| samples.iter().fold(0.0f32, |most, s| most.max(s.abs()));
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; 1_024];
    // Past the attack and into the sample, or "silence" would only prove the block was too short to hear anything.
    let mut muted = 0.0f32;
    for _ in 0..8 {
        monaural(&mut mixer, &mut out);
        muted = muted.max(peak(&out));
    }
    assert!(
        muted < 1e-6,
        "every voice muted is silence with the steps still on: {muted}"
    );

    // The control, and the proof that the mask is read per block rather than once at open.
    state.drum_mute.store(0, Ordering::Relaxed);
    monaural(&mut mixer, &mut out);
    let audible = peak(&out);
    assert!(
        audible > 0.05,
        "the same rack with the mask cleared must be loud: {audible}"
    );
}

/// A kit swapped in while a voice is sounding is handed over on the audio thread; the block that is still playing keeps the
/// `Arc` it started with, and nothing panics.
///
/// A kit with no samples makes "the renderer took it" visible: the voice is mid-tail on a 0.4 s sample, and the block after
/// the swap is silent. A kit that never reached the machine would keep the old sample playing to its end.
#[test]
fn a_kit_swapped_while_a_voice_sounds_keeps_the_renderer_legal() {
    let mut rack = rack_with_drums(stub_kit(0.4, 0.6), kick_bar());
    rack.remove(0).expect("a rack of two may give one up");
    let state = Arc::clone(&rack.devices()[0].state);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; 512];
    monaural(&mut mixer, &mut out);
    let sounding = out.iter().fold(0.0f32, |most, s| most.max(s.abs()));
    assert!(
        sounding > 0.05,
        "the hit must be sounding before the swap: {sounding}"
    );

    state.adopt_kit(default_kit());
    monaural(&mut mixer, &mut out);
    assert_eq!(
        state.kit().name,
        DEFAULT_KIT_NAME,
        "the panel's kit is what the state now holds"
    );
    let after = out.iter().fold(0.0f32, |most, s| most.max(s.abs()));
    assert!(
        after < 1e-6,
        "the swapped-in kit must be what plays mid-tail: {after}"
    );
}

/// The `HIT` key's request reaches the sound, with no transport under it: the panel writes `request_audition`, the renderer
/// drains it once a block, and the voice is heard. Down a request is silence, and a polled request would still be sitting in
/// the slot after the block that served it. `request_audition` itself queues the trigger-row bit, and the renderer
/// republishes it after the block; the renderer's own publish for a pattern hit and a GM note is isolated by
/// `a_pattern_hit_and_a_midi_note_publish_their_trigger_rows`.
#[test]
fn a_hit_is_heard_with_the_transport_stopped() {
    let mut rack = rack_with_drums(stub_kit(0.4, 0.6), kick_bar());
    rack.remove(0).expect("a rack of two may give one up");
    rack.set_transport(Transport::Stopped);
    let state = Arc::clone(&rack.devices()[0].state);

    let peak = |samples: &[f32]| samples.iter().fold(0.0f32, |most, s| most.max(s.abs()));
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; 512];
    monaural(&mut mixer, &mut out);
    assert_eq!(
        peak(&out),
        0.0,
        "a stopped transport with nothing asked for is silence"
    );
    assert_eq!(
        state.take_drum_hits(),
        0,
        "nothing has been struck yet, so no row is published"
    );

    state.request_audition(Drum::Kick);
    monaural(&mut mixer, &mut out);
    assert!(
        peak(&out) > 0.05,
        "HIT must be heard with the transport stopped: {}",
        peak(&out)
    );
    assert!(
        state.take_drum_hits() & Drum::Kick.bit() != 0,
        "the audition publishes its trigger row for the grid"
    );
    assert_eq!(
        state.take_drum_hits(),
        0,
        "the hit mask is drained once, not polled"
    );
    assert_eq!(
        state.take_audition(),
        None,
        "the renderer drains the request; it does not poll it"
    );
}

/// The hit mask reaches the state from the audio thread for the sequenced and the played rows alike: the pattern's Kick
/// on the downbeat publishes the Kick bit, and a GM Snare note pressed after that is drained publishes the Snare bit.
#[test]
fn a_pattern_hit_and_a_midi_note_publish_their_trigger_rows() {
    let mut rack = rack_with_drums(stub_kit(0.4, 0.6), kick_bar());
    rack.remove(0).expect("a rack of two may give one up");
    let state = Arc::clone(&rack.devices()[0].state);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; 512];
    monaural(&mut mixer, &mut out);
    assert!(
        state.take_drum_hits() & Drum::Kick.bit() != 0,
        "the downbeat Kick publishes its row"
    );
    assert_eq!(state.take_drum_hits(), 0, "a take drains the mask");

    state.notes.press(Drum::Snare.midi_note());
    monaural(&mut mixer, &mut out);
    assert!(
        state.take_drum_hits() & Drum::Snare.bit() != 0,
        "a GM note on the channel publishes the row it played"
    );
}

/// The paused half of the joining rule, for the second kind: a paused rack has no bar line to wait for, so a drum device that
/// joins one takes the step the resume will use — the same `seek` the 303 takes, because `Machine` is the only thing that
/// differs between the two.
#[test]
fn a_drum_device_added_to_a_paused_rack_joins_the_step_it_is_holding() {
    let mut rack = rack_of(1);
    rack.set_transport(Transport::Playing);
    rack.set_tempo_bpm(300.0);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; 480];
    for _ in 0..20 {
        monaural(&mut mixer, &mut out);
    }
    rack.set_transport(Transport::Paused);
    monaural(&mut mixer, &mut out);
    let held = position(&rack, 0);
    assert!(
        held > 1,
        "the pause should keep a step that is not the bar's: {held}"
    );

    rack.add(DeviceKind::Drums).expect("a drum machine");
    monaural(&mut mixer, &mut out);
    assert_eq!(
        position(&rack, 1),
        held,
        "the drum machine takes the step the resume will use"
    );
}

/// Slot 0 is the reference the mixer releases every waiting device on, and a player can remove the 303 that started there — so
/// a drum machine has to answer with its own bar line, or the device that joins it never starts at all.
#[test]
fn a_303_joining_a_drum_machine_finds_its_bar_line() {
    let mut rack = rack_with_drums(stub_kit(0.3, 0.3), kick_bar());
    rack.remove(0).expect("a rack of two may give one up");
    rack.set_tempo_bpm(300.0); // a sixteenth every 2_400 samples, so a bar turns inside a few blocks of 500
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; 500];
    for _ in 0..20 {
        monaural(&mut mixer, &mut out);
    }
    assert!(
        position(&rack, 0) > 1,
        "the drum machine should be mid-bar: {}",
        position(&rack, 0)
    );

    rack.add(DeviceKind::Acid).expect("a 303");
    let mut joined = false;
    for block in 0..160 {
        monaural(&mut mixer, &mut out);
        let reference = position(&rack, 0);
        let joiner = position(&rack, 1);
        if !joined {
            if reference != 0 {
                assert_eq!(
                    joiner, 0,
                    "block {block}: the 303 started before the bar line"
                );
                continue;
            }
            joined = true;
            assert_eq!(joiner, 0, "block {block}: it begins on the bar line");
            continue;
        }
        assert_eq!(
            joiner, reference,
            "block {block}: the rack fell out of step after the join"
        );
    }
    assert!(joined, "the 303 must join on the drum machine's bar line");
}

/// The grid's edits reach the machine one block at a time: a cell clicked, a pattern switched, and the bar the drum device is
/// playing is the state's next `Arc`. `Machine::of` hands the pattern over at open, so this is the test for the *other* path —
/// the one a hand on the grid uses — and without it a drum device could draw a bar it never plays.
#[test]
fn a_pattern_published_to_a_playing_drum_device_is_heard() {
    let mut rack = rack_with_drums(stub_kit(0.4, 0.6), [Step::rest(); PATTERN_SLOTS]);
    rack.remove(0).expect("a rack of two may give one up");
    rack.set_tempo_bpm(300.0); // a sixteenth every 2_400 samples, so a boundary falls inside six blocks of 512
    let state = Arc::clone(&rack.devices()[0].state);

    let peak = |samples: &[f32]| samples.iter().fold(0.0f32, |most, s| most.max(s.abs()));
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; 512];
    let mut empty = 0.0f32;
    for _ in 0..4 {
        monaural(&mut mixer, &mut out);
        empty = empty.max(peak(&out));
    }
    assert_eq!(empty, 0.0, "a bar with no hits on it is silence");

    // A bar struck on every step: within a step of the publish, the next boundary strikes one.
    let mut struck = [Step::rest(); PATTERN_SLOTS];
    for step in &mut struck {
        step.hit(Drum::Kick, false);
    }
    state.set_pattern(Arc::new(Pattern::from_steps(struck)));

    let mut heard = 0.0f32;
    for _ in 0..6 {
        monaural(&mut mixer, &mut out);
        heard = heard.max(peak(&out));
    }
    assert!(
        heard > 0.05,
        "the machine plays the pattern the panel published while it was running: {heard}"
    );
}

/// The 303's master VOLUME is drawn in the top strip of **every** face, the drum machine's included, so a drum device has to
/// hear it: the engine holds the 303's gain and a drum machine has no engine, so a drum block's gain is the renderer's.
#[test]
fn the_volume_knob_sets_a_drum_devices_level() {
    // A held envelope, so the level measured in a block is the gain the renderer applies and not a sample decaying out from
    // under it.
    let mut rack = rack_with_drums(sustained(stub_kit(0.4, 0.6)), kick_bar());
    rack.remove(0).expect("a rack of two may give one up");
    let state = Arc::clone(&rack.devices()[0].state);
    state.volume.set(0.0);

    let peak = |samples: &[f32]| samples.iter().fold(0.0f32, |most, s| most.max(s.abs()));
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; 512];
    monaural(&mut mixer, &mut out);
    assert_eq!(
        peak(&out),
        0.0,
        "volume 0 is a mute, so it is exact silence and not an asymptote"
    );

    // The knob comes up. 512 samples is 10.7 ms against a 10 ms time constant, so the block it lands in holds a gain still
    // climbing (about two thirds of the way) and the blocks after it hold the level the knob asked for: a knob that stepped
    // instead of ramping would show it here, and would click in the player's ears.
    state.volume.set(1.0);
    monaural(&mut mixer, &mut out);
    let rising = peak(&out);
    for _ in 0..3 {
        monaural(&mut mixer, &mut out);
    }
    let settled = peak(&out);
    assert!(
        settled > 0.05,
        "a drum device must hear the VOLUME knob: {settled}"
    );
    assert!(
        rising < 0.9 * settled,
        "the gain ramps over its 10 ms rather than stepping: {rising} against {settled}"
    );
    // And back to zero while the hit is still sounding: a mute is exact silence, not a decay towards it.
    state.volume.set(0.0);
    monaural(&mut mixer, &mut out);
    assert_eq!(
        peak(&out),
        0.0,
        "volume 0 mid-hit is exact silence, not an asymptote"
    );

    // And a device *opened* with the knob down starts at that level instead of ramping down to it: the same rack at half the
    // knob is a quarter as loud (`param::master_volume` is a square taper) from its very first block, and a gain seeded at 1.0
    // would show up as a first block four times too loud.
    let at = |knob: f32| {
        let mut rack = rack_with_drums(sustained(stub_kit(0.4, 0.6)), kick_bar());
        rack.remove(0).expect("a rack of two may give one up");
        rack.devices()[0].state.volume.set(knob);
        let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
        let mut out = vec![0.0; 512];
        monaural(&mut mixer, &mut out);
        peak(&out)
    };
    let full = at(1.0);
    let half = at(0.5);
    assert!(full > 0.05, "the control has to sound: {full}");
    assert!(
        (half / full - 0.25).abs() < 0.02,
        "a device opens at the level its knob is at: {half} against {full}"
    );
}

/// A key pressed on a drum device's channel sounds nothing this phase — the gate is the 303's, and a drum machine's voices
/// belong to the grid — while the same key on a 303 beside it sounds. Both devices are given the same gate and the same pitch,
/// so the silence is the drum machine's decision and not a message that went missing.
#[test]
fn a_note_on_a_drum_device_is_silent_and_on_a_303_is_not() {
    let mut drums = rack_with_drums(stub_kit(0.4, 0.6), [Step::rest(); PATTERN_SLOTS]);
    drums.remove(0).expect("a rack of two may give one up");
    // Both transports stopped, so the only sound either machine can make in this test is the key.
    drums.set_transport(Transport::Stopped);
    let drum = Arc::clone(&drums.devices()[0].state);
    drum.notes.press(57); // A3

    let bass = rack_of(1);
    bass.set_transport(Transport::Stopped);
    let acid = Arc::clone(&bass.devices()[0].state);
    acid.notes.press(57);

    let peak = |samples: &[f32]| samples.iter().fold(0.0f32, |most, s| most.max(s.abs()));
    let mut drum_mixer = Mixer::new(RATE, MAX_BLOCK, drums.bus(), false);
    let mut acid_mixer = Mixer::new(RATE, MAX_BLOCK, bass.bus(), false);
    let mut out = vec![0.0; 1_024];

    drum.notes.press(57);
    let mut heard = 0.0f32;
    for _ in 0..4 {
        monaural(&mut drum_mixer, &mut out);
        heard = heard.max(peak(&out));
    }
    assert_eq!(
        heard, 0.0,
        "a key on a drum device sounds nothing this phase: {heard}"
    );

    acid.notes.press(57);
    for _ in 0..4 {
        monaural(&mut acid_mixer, &mut out);
    }
    let sounding = peak(&out);
    assert!(
        sounding > 0.01,
        "the same key on a 303 sounds — the machinery works: {sounding}"
    );
}

/// The 303 is monophonic and always takes the newest note: press two in one block and the newer one sounds, which is what
/// the single note pair it used to hold did too — through a different door now that the set holds both.
#[test]
fn the_303_plays_the_last_note_of_a_chord() {
    let rack = rack_of(1);
    rack.set_transport(Transport::Stopped);
    let acid = Arc::clone(&rack.devices()[0].state);
    acid.notes.press(57); // A3, 220 Hz
    acid.notes.press(60); // C4, 261.6 Hz — pressed in the same block, so the newer one wins
    assert_eq!(acid.notes.last(), Some(60));

    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let mut buf = vec![0.0f32; 16_384];
    monaural(&mut mixer, &mut buf);
    let hz = acid_core::analysis::dominant_hz(&buf[4_096..], RATE);
    assert!(
        (hz - 261.63).abs() < 6.0,
        "the acid should sound the newer note, C4, measured {hz}"
    );

    // Releasing the newer note hands the voice back to the one still held: last-note priority, not silence.
    acid.notes.release(60);
    let mut buf = vec![0.0f32; 16_384];
    monaural(&mut mixer, &mut buf);
    let hz = acid_core::analysis::dominant_hz(&buf[4_096..], RATE);
    assert!(
        (hz - 220.0).abs() < 5.0,
        "with C4 released the held A3 should sound, measured {hz}"
    );
}

/// A drum device follows the rack's transport through every one of the three states, and the three are not the same call:
/// a pause keeps the step for the resume, a stop silences now and plays the bar again next time. `settle_transport` exists
/// because the machine cannot tell those apart, so this is the test that the drum arm of it is the drum machine's rule and not
/// a copy of a neighbour's.
#[test]
fn a_paused_drum_device_keeps_its_step_and_a_stopped_one_plays_the_bar_again() {
    let mut rack = rack_with_drums(stub_kit(0.4, 0.3), kick_bar());
    rack.remove(0).expect("a rack of two may give one up");
    rack.set_tempo_bpm(300.0); // a sixteenth every 2_400 samples, so a 512-sample block is a fifth of a step
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; 512];
    let peak = |samples: &[f32]| samples.iter().fold(0.0f32, |most, s| most.max(s.abs()));
    for _ in 0..8 {
        monaural(&mut mixer, &mut out);
    }
    assert!(
        position(&rack, 0) > 0,
        "the drum machine should be past the downbeat: {}",
        position(&rack, 0)
    );

    // Pause: the tail folds away inside its release, and the step it was on is kept. Measured over a whole bar, so a machine
    // that kept playing — and struck again on the next step it reached — is heard, rather than merely not heard in the block
    // the pause landed in.
    rack.set_transport(Transport::Paused);
    for _ in 0..3 {
        monaural(&mut mixer, &mut out);
    }
    let mut paused = 0.0f32;
    for _ in 0..80 {
        monaural(&mut mixer, &mut out);
        paused = paused.max(peak(&out));
    }
    let held = position(&rack, 0);
    assert!(
        paused < 1e-4,
        "a paused drum device is silent, not merely quiet: {paused}"
    );
    assert_eq!(position(&rack, 0), held, "a pause keeps the step it was on");

    // Resume: it carries on from that step rather than from the bar.
    rack.set_transport(Transport::Playing);
    monaural(&mut mixer, &mut out);
    assert_eq!(
        position(&rack, 0),
        held,
        "a resume carries on from the step the pause kept"
    );
    for _ in 0..4 {
        monaural(&mut mixer, &mut out);
    }
    assert_ne!(position(&rack, 0), held, "and then the bar goes on");

    // Stop: silent again — over a bar, as the pause was — and the next play is the bar: the same silence, a different step.
    rack.set_transport(Transport::Stopped);
    for _ in 0..3 {
        monaural(&mut mixer, &mut out);
    }
    let mut stopped = 0.0f32;
    for _ in 0..80 {
        monaural(&mut mixer, &mut out);
        stopped = stopped.max(peak(&out));
    }
    assert!(stopped < 1e-4, "a stopped drum device is silent: {stopped}");
    rack.set_transport(Transport::Playing);
    monaural(&mut mixer, &mut out);
    assert_eq!(
        position(&rack, 0),
        0,
        "a play out of a stop is the bar again"
    );
}

/// REVERSE is the rack's, and it has to reach a drum machine's clock: a hit written on step 15 is what step 0 sounds when the
/// line runs backwards. Asked for while the rack is stopped, the direction is taken at once — and then the first play is the
/// last step of the bar, which is why this is a sound and not a position.
#[test]
fn a_drum_device_plays_the_bar_backwards_when_the_rack_asks() {
    let mut steps = [Step::rest(); PATTERN_SLOTS];
    steps[15].hit(Drum::Kick, false);
    let mut rack = rack_with_drums(stub_kit(0.4, 0.6), steps);
    rack.remove(0).expect("a rack of two may give one up");
    let state = Arc::clone(&rack.devices()[0].state);
    rack.set_transport(Transport::Stopped);
    state.set_reversed(true);

    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; 512];
    // A block with the rack stopped, so the direction reaches the machine before it starts: a running clock takes a
    // direction at the bar line, which is a bar away.
    monaural(&mut mixer, &mut out);
    assert_eq!(
        out.iter().fold(0.0f32, |most, s| most.max(s.abs())),
        0.0,
        "nothing sounds before the transport starts"
    );

    rack.set_transport(Transport::Playing);
    monaural(&mut mixer, &mut out);
    let heard = out.iter().fold(0.0f32, |most, s| most.max(s.abs()));
    assert!(
        heard > 0.05,
        "step 15 is the first step of a backwards bar: {heard}"
    );
}

/// The peak of one block, on a one-device rack at `volume`, with the line playing.
fn peak_at(volume: f32) -> f32 {
    let rack = rack_of(1);
    rack.device().state.volume.set(volume);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; MAX_BLOCK];
    monaural(&mut mixer, &mut out);
    out.iter().fold(0.0f32, |m, s| m.max(s.abs()))
}

#[test]
fn the_fader_is_applied_once_and_a_full_fader_is_unity() {
    // master_volume(0.5) is 0.25 (k²). Applied twice — engine and mixer — the ratio would be 0.0625.
    let ratio = peak_at(0.5) / peak_at(1.0);
    assert!(
        (ratio - 0.25).abs() < 0.02,
        "the fader must be one gain, not two: ratio {ratio}"
    );
}

#[test]
fn a_fader_moved_on_a_stopped_303_reaches_the_next_hit_at_once() {
    // The snap. With the line stopped, a fader move must arrive at the next hit whole, not faded in over
    // VOLUME_MS — so the first 64 samples after PLAY at fader 0.5 are a quarter of the same samples at 1.0, because
    // `master_volume` is the square taper (0.5² = 0.25). A ramp instead would start near unity.
    let run = |volume: f32| {
        let rack = rack_of(1);
        rack.device().state.volume.set(1.0);
        rack.set_transport(Transport::Stopped);
        let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
        let mut warm = vec![0.0; MAX_BLOCK];
        monaural(&mut mixer, &mut warm); // settle the smoother at unity with nothing sounding
        rack.device().state.volume.set(volume);
        rack.set_transport(Transport::Playing);
        let mut after = vec![0.0; MAX_BLOCK];
        monaural(&mut mixer, &mut after);
        after[..64].iter().fold(0.0f32, |m, s| m.max(s.abs()))
    };
    let ratio = run(0.5) / run(1.0);
    assert!(
        (ratio - 0.25).abs() < 0.02,
        "a ramp instead of a snap would start near unity: ratio {ratio}"
    );
}

#[test]
fn a_fader_at_zero_is_exact_silence_on_a_303() {
    // Volume 0 is a mute, so it must be exact silence rather than an asymptote. The rule moved out of the engine with the
    // gain, and a ramp towards zero instead of a snap would leave a decaying tail instead of nothing.
    let rack = rack_of(1);
    rack.device().state.volume.set(0.0);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; 4_096];
    monaural(&mut mixer, &mut out);
    assert!(
        out.iter().all(|sample| *sample == 0.0),
        "fader 0 is exact silence"
    );
}

#[test]
fn a_fader_jump_while_a_303_plays_ramps_rather_than_stepping() {
    // The smoother the engine used to hold, now held by the strip: a jump from silence to full must not step the output.
    // Two racks built the same way render the same block, so the only difference between these blocks is the ramp. Against the
    // same block at a steady unity: a step instead of a ramp would make the first samples identical and this would fail.
    let peak = |samples: &[f32]| samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let run = |jump: bool| {
        let rack = rack_of(1);
        let state = Arc::clone(&rack.devices()[0].state);
        state.volume.set(if jump { 0.0 } else { 1.0 });
        rack.set_transport(Transport::Playing);
        let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
        let mut warm = vec![0.0; 4_800];
        monaural(&mut mixer, &mut warm);
        if jump {
            state.volume.set(1.0);
        }
        let mut out = vec![0.0; 4_800];
        monaural(&mut mixer, &mut out);
        out
    };
    let jumped = run(true);
    let steady = run(false);
    let first = peak(&jumped[..96]);
    assert!(
        first < peak(&steady[..96]) * 0.5,
        "the first samples after the jump should ramp, not leap: {first} against {}",
        peak(&steady[..96])
    );
    // And the ramp is essentially over within a few time constants: past 2400 samples the two blocks are the same block to
    // within a percent. A one-pole never quite arrives, so this is a band and not an equality.
    let settled = peak(&steady[2_400..]);
    assert!(
        (peak(&jumped[2_400..]) - settled).abs() < settled * 0.01,
        "the ramp must settle: {} against {settled}",
        peak(&jumped[2_400..]),
    );
}

#[test]
fn a_centred_strip_is_unity_in_both_channels() {
    // A centred strip sums exactly as it did when the bus was mono: no 3 dB dip, no difference between the sides.
    let rack = rack_of(1);
    rack.device().state.pan.set(0.0);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    mixer.render(&mut l, &mut r);
    assert!(l.iter().any(|s| s.abs() > 0.01), "the strip must sound");
    assert_eq!(l, r, "centre is unity in both channels");
}

#[test]
fn a_hard_left_strip_is_silent_on_the_right() {
    let rack = rack_of(1);
    rack.device().state.pan.set(-1.0);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    mixer.render(&mut l, &mut r);
    assert!(l.iter().any(|s| s.abs() > 0.01));
    assert!(
        r.iter().all(|s| *s == 0.0),
        "a hard-left strip is silent on the right"
    );
}

#[test]
fn a_strips_meter_reads_its_post_mute_peak() {
    let rack = rack_of(1);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    mixer.render(&mut l, &mut r);
    let peak = rack.devices()[0].state.peak.get();
    assert!(peak > 0.01, "a playing strip has a meter: {peak}");
    assert_eq!(
        peak,
        l.iter().fold(0.0f32, |m, s| m.max(s.abs())),
        "the meter is the dry peak, taken after the mute and before the pan"
    );
}

#[test]
fn a_muted_strip_meters_zero_and_the_master_still_moves() {
    let rack = rack_of(2);
    rack.set_transport(Transport::Playing);
    rack.devices()[0].state.set_mute(true);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    mixer.render(&mut l, &mut r);
    assert_eq!(rack.devices()[0].state.peak.get(), 0.0);
    assert!(rack.devices()[1].state.peak.get() > 0.01);
    assert!(
        rack.global_arc().master_peak.get() > 0.01,
        "the master meter follows what leaves the bus"
    );
}

#[test]
fn a_pre_send_follows_the_mute_and_not_the_fader() {
    // `PRE` is the strip before its **fader**: a fader move does not take the send with it, and that is the whole of what the
    // pair is for. The mute is not the fader — it is the switch that says this strip is silent — so it takes the send as well.
    // The player's ruling: "The pre fade send should not send if the mute is selected."
    let rack = rack_of(1);
    let state = Arc::clone(&rack.devices()[0].state);
    rack.set_transport(Transport::Playing);
    state.sends_pre.store(true, Ordering::Relaxed);
    state.sends[0].set(1.0);
    state.slots[0].set_on(true);
    state.slots[0].set_knob(0, 0.9);
    // The fader at zero: the dry is exact silence, so what is heard is the return and nothing else.
    state.volume.set(0.0);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..8 {
        mixer.render(&mut l, &mut r);
    }
    assert!(
        l.iter().any(|s| s.abs() > 1e-4),
        "a PRE send keeps feeding with the fader down"
    );

    // And the mute does take it away: the tail that is already in the room dies, and nothing new is fed.
    state.set_mute(true);
    for _ in 0..100 {
        mixer.render(&mut l, &mut r);
    }
    let peak = l.iter().chain(r.iter()).fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(
        peak == 0.0,
        "a muted strip feeds nothing, PRE or POST: {peak}"
    );
}

#[test]
fn a_pre_delay_send_throws_with_the_fader_down() {
    // The delay has the pair's choice as well, which it did not before: a throw with the fader down is the reason a pre send
    // exists on a console. The dry is exact silence here, so every sample is the echoes.
    let rack = rack_of(1);
    let state = Arc::clone(&rack.devices()[0].state);
    rack.set_transport(Transport::Playing);
    state.sends_pre.store(true, Ordering::Relaxed);
    state.slots[1].set_on(true);
    state.sends[1].set(1.0);
    // A modest feedback, so the tail is gone by the end of the test: "exactly zero" has to be a statement about the mute and
    // not about how long the echoes happened to ring.
    state.slots[1].set_knob(1, 0.3);
    state.volume.set(0.0);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..8 {
        mixer.render(&mut l, &mut r);
    }
    state.set_transport(Transport::Stopped);
    let mut heard = 0.0f32;
    for _ in 0..8 {
        mixer.render(&mut l, &mut r);
        heard = heard.max(peak_of(&l));
    }
    assert!(
        heard > 1e-4,
        "a PRE delay send throws with the fader down; heard {heard}"
    );

    // Muted, it throws nothing — the same rule as the reverb's.
    state.set_transport(Transport::Playing);
    state.set_mute(true);
    for _ in 0..100 {
        mixer.render(&mut l, &mut r);
    }
    assert_eq!(
        peak_of(&l).max(peak_of(&r)),
        0.0,
        "a muted strip's echoes stop arriving"
    );
}

#[test]
fn a_post_fader_send_dies_with_the_mute() {
    // The same setup with `sends_pre` cleared: the send is taken after the mute, so muting the strip stops feeding the reverb and
    // the tail decays to nothing. Exact silence, not a small number — a muted strip is a strip nobody hears.
    let rack = rack_of(1);
    let state = Arc::clone(&rack.devices()[0].state);
    rack.set_transport(Transport::Playing);
    state.sends_pre.store(false, Ordering::Relaxed);
    state.sends[0].set(1.0);
    state.slots[0].set_on(true);
    state.slots[0].set_knob(0, 0.9);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    mixer.render(&mut l, &mut r);
    state.set_mute(true);
    for _ in 0..100 {
        mixer.render(&mut l, &mut r);
    }
    let peak = l.iter().chain(r.iter()).fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(
        peak == 0.0,
        "a POST send dies with the mute, and the block after it is silence: {peak}"
    );
}

#[test]
fn a_removed_devices_reverb_fades_in_fifty_ms_without_a_click() {
    // One strip, ringing. Remove it and the fade is a ramp, not a chop: the biggest step across the boundary is no bigger
    // than the steps the same tail was already making. A rack cannot be emptied, so the ringing machine is the second of two and
    // the first is turned down to exact silence — otherwise its dry sound would be what the boundary measures.
    let mut rack = rack_of(2);
    rack.set_transport(Transport::Playing);
    rack.devices()[0].state.volume.set(0.0);
    let ringing = Arc::clone(&rack.devices()[1].state);
    ringing.slots[0].set_on(true);
    ringing.sends[0].set(1.0);
    ringing.slots[0].set_knob(0, 0.9);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..40 {
        mixer.render(&mut l, &mut r); // build a tail
    }
    ringing.set_transport(Transport::Stopped);
    mixer.render(&mut l, &mut r);
    let step = |samples: &[f32]| {
        samples
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0f32, f32::max)
    };
    let alive = step(&l);

    rack.remove(1).expect("the second of two may go");
    mixer.render(&mut l, &mut r);
    let boundary = step(&l);
    assert!(
        boundary <= alive * 1.5 + 1e-6,
        "the removal chopped the tail: {boundary} against {alive}"
    );

    // Past the fade there is nothing left to hear.
    for _ in 0..30 {
        mixer.render(&mut l, &mut r);
    }
    assert!(
        l.iter().all(|s| s.abs() < 1e-4),
        "the removed strip's reverb is gone after its fade"
    );
}

#[test]
fn the_orphan_pool_is_sized_once() {
    // A removed device's reverb is *moved* into the pool, never allocated there: the pool is what the mixer was built with, and a
    // removal is a few `Vec` pointers rather than a `Vec` on the audio thread.
    let mixer = Mixer::new(RATE, MAX_BLOCK, rack_of(1).bus(), false);
    assert_eq!(mixer.orphan_capacity(), acid_app::device::MAX_DEVICES);
}

#[test]
fn a_global_send_puts_every_strip_into_one_shared_reverb() {
    // Every strip's post-fader send goes into the *same* reverb, and its return is one tail on the master. With the sends shut
    // there is no tail at all, which is the half that proves the send is what feeds it.
    let tail_energy = |global_send: f32| {
        let rack = rack_of(2);
        for device in rack.devices() {
            device.state.set_transport(Transport::Playing);
            device.state.global_sends[0].set(global_send);
        }
        let global = rack.global_arc();
        global.slots[0].set_on(true);
        global.slots[0].set_knob(0, 0.9);
        let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
        let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
        mixer.render(&mut l, &mut r);
        for device in rack.devices() {
            device.state.set_transport(Transport::Stopped);
        }
        let mut energy = 0.0f32;
        for _ in 0..200 {
            mixer.render(&mut l, &mut r);
            energy += l.iter().map(|s| s * s).sum::<f32>();
        }
        energy
    };
    assert!(
        tail_energy(1.0) > tail_energy(0.0) * 10.0,
        "the global send must feed one shared tail: {} against {}",
        tail_energy(1.0),
        tail_energy(0.0)
    );
}

#[test]
fn the_master_fader_scales_both_channels_and_is_not_a_second_strip_gain() {
    let peak_at = |master: f32| {
        let rack = rack_of(1);
        rack.set_transport(Transport::Playing);
        rack.global_arc().master.set(master);
        let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
        let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
        mixer.render(&mut l, &mut r);
        (
            l.iter().fold(0.0f32, |m, s| m.max(s.abs())),
            r.iter().fold(0.0f32, |m, s| m.max(s.abs())),
        )
    };
    let (l1, r1) = peak_at(1.0);
    let (l2, r2) = peak_at(0.5);
    assert!(
        l1 > 0.01,
        "the control has to sound before it can be measured: {l1}"
    );
    assert!(
        (l2 / l1 - 0.25).abs() < 0.02,
        "master_volume(0.5) is 0.25: {}",
        l2 / l1
    );
    assert!((r2 / r1 - 0.25).abs() < 0.02, "both channels, one gain");
}

#[test]
fn the_master_clip_flag_watches_the_pre_limiter_sum() {
    let loud = rack_with_drums(sustained(stub_kit(0.4, 1.0)), every_voice_bar());
    for device in loud.devices() {
        device.state.volume.set(1.0);
    }
    let global = loud.global_arc();
    global.master.set(1.0);
    assert!(!global.take_clip(), "no clip before a block");
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, loud.bus(), false);
    let mut out = vec![0.0; 4_096];
    monaural(&mut mixer, &mut out);
    assert!(
        global.take_clip(),
        "a sum over full scale before the limiter marks the clip flag"
    );
    assert!(!global.take_clip(), "taking the flag clears it");
    assert!(
        peak_of(&out) <= acid_core::limiter::CEILING + 1e-6,
        "the limiter still holds the ceiling: {}",
        peak_of(&out)
    );

    let quiet = rack_with_drums(sustained(stub_kit(0.4, 1.0)), every_voice_bar());
    for device in quiet.devices() {
        device.state.volume.set(1.0);
    }
    let quiet_global = quiet.global_arc();
    quiet_global.master.set(0.01);
    let mut quiet_mixer = Mixer::new(RATE, MAX_BLOCK, quiet.bus(), false);
    let mut quiet_out = vec![0.0; 4_096];
    monaural(&mut quiet_mixer, &mut quiet_out);
    assert!(
        !quiet_global.take_clip(),
        "a quiet master fader keeps the pre-limiter sum under full scale"
    );
}

#[test]
fn a_strips_eq_shapes_its_dry_and_what_it_sends() {
    // The EQ is the *first* thing the strip does — before the pre tap, before the fader — so a low shelf at the rail has to
    // move the dry and the send alike. Two measurements, because a sum in which the dry dominates cannot show the send.
    //
    // Four blocks before the measurement: a band slews at `MAX_STEP_DB_PER_BLOCK`, so the first block is spent arriving and
    // a peak taken there would be of a band that is not yet at its knob.
    let peak_with = |shelf: f32, volume: f32| -> f32 {
        let rack = rack_of(1);
        let device = rack.device();
        device
            .state
            // A1, 55 Hz: under the shelf's 120 Hz corner, and inside the instrument's range. `(A, -2)` is MIDI -3, which
            // the catalogue calls inaudible and the engine plays as a rest — see ruling T3b.
            .set_pattern(Arc::new(Pattern::from_steps([Step::note(Pitch::A, 1); 16])));
        device.state.eq_on.store(true, Ordering::Relaxed);
        device.state.eq_low.set(shelf);
        device.state.volume.set(volume);
        // The tap is `PRE` so the send is the machine whichever the fader does — which is what lets the send be measured
        // with the fader at zero and only the return left.
        device.state.sends_pre.store(true, Ordering::Relaxed);
        device.state.sends[0].set(1.0);
        device.state.slots[0].set_on(true);
        rack.set_transport(Transport::Playing);
        let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
        let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
        for _ in 0..4 {
            mixer.render(&mut l, &mut r);
        }
        peak_of(&l)
    };

    // A 55 Hz line with the shelf at +15 dB: about five times at the bottom. The floor comes first, because a pair of
    // silent measurements passes any ratio test — phase 10's lesson, and the reason this test was green for nothing on its
    // first run (ruling T3c).
    let dry_up = peak_with(1.0, DEFAULT_VOLUME);
    let dry_flat = peak_with(0.5, DEFAULT_VOLUME);
    assert!(
        dry_flat > 0.01,
        "the strip has to sound before a ratio means anything: {dry_flat}"
    );
    assert!(
        dry_up > dry_flat * 1.5,
        "the shelf must move the strip's dry: {dry_up} against {dry_flat}"
    );

    // And with the fader at zero there is no dry left, so what is measured is the reverb being fed the EQ'd machine.
    let send_up = peak_with(1.0, 0.0);
    let send_flat = peak_with(0.5, 0.0);
    assert!(
        send_flat > 1e-4,
        "the return has to be audible before a ratio means anything: {send_flat}"
    );
    assert!(
        send_up > send_flat * 1.5,
        "the shelf must move what the strip sends: {send_up} against {send_flat}"
    );
}

#[test]
fn a_default_console_is_the_instrument_it_was() {
    // The regression the whole phase is judged by. The reference chain is the one the console replaced: machine, fader,
    // limiter — nothing else. With every band at 0 dB and both delays off the mixer must write those samples *exactly*,
    // so this is `assert_eq!` and not a tolerance: the two paths are supposed to be the same arithmetic.
    let rack = rack_of(1);
    rack.set_transport(Transport::Playing);
    let state = rack.state_arc();
    let volume = state.volume.get();
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    mixer.render(&mut l, &mut r);
    assert!(
        l.iter().any(|sample| sample.abs() > 0.01),
        "the mixer must not be silent, or nothing below measures anything"
    );

    // A fresh renderer over the same state, so the same machine starts on the same step.
    let mut reference = AudioRenderer::new(RATE, 1, state, MAX_BLOCK);
    let mut mono = vec![0.0f32; MAX_BLOCK];
    reference.render_mono(&mut mono);
    let gain = master_volume(volume);
    let mut limiter = Limiter::new(RATE);
    // Into its own buffer: writing the reference *over* the mixer's block and then comparing the two would compare the
    // reference with itself, which is what the plan's sketch did — see ruling T3a.
    let held: Vec<f32> = mono
        .iter()
        .map(|sample| limiter.process(*sample * gain))
        .collect();
    assert_eq!(
        l, held,
        "a flat console must write the machine's own samples"
    );
}

#[test]
fn the_delay_send_dies_with_the_mute() {
    // Post-fader, post-mute: a muted strip feeds no echoes, and the tail already in the line keeps ringing until it decays.
    let rack = rack_of(1);
    let device = rack.device();
    device.state.slots[1].set_on(true);
    device.state.sends[1].set(1.0);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    let mut energy = 0.0f32;
    for _ in 0..8 {
        mixer.render(&mut l, &mut r);
        energy += l.iter().map(|s| s * s).sum::<f32>();
    }
    assert!(peak_of(&l) > 0.01, "the strip has to sound first");

    // And the echoes have to be *there*: without this, "no echoes after the mute" is also true of a delay that makes no
    // echoes at all, which is how this test was green for nothing on its first run.
    let shut = {
        let rack = rack_of(1);
        rack.device().state.slots[1].set_on(true);
        rack.device().state.sends[1].set(0.0);
        rack.set_transport(Transport::Playing);
        let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
        let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
        let mut energy = 0.0f32;
        for _ in 0..8 {
            mixer.render(&mut l, &mut r);
            energy += l.iter().map(|s| s * s).sum::<f32>();
        }
        energy
    };
    assert!(
        energy > shut * 1.2,
        "the send has to put echoes in the mix: {energy} against {shut} with it shut"
    );
    // The reference is the strip *before* the mute: with the send shut and the tail dead, the delay is skipped and its return
    // is exactly zero, so a threshold taken after the mute would be measuring zero against zero.
    let playing = peak_of(&l);
    assert!(
        playing > 0.01,
        "the strip has to be audible before the mute"
    );
    device.state.set_mute(true);
    for _ in 0..40 {
        mixer.render(&mut l, &mut r);
    }
    device.state.set_transport(Transport::Stopped);
    for _ in 0..40 {
        mixer.render(&mut l, &mut r);
    }
    assert!(
        peak_of(&l) < playing * 0.01,
        "a muted strip fed no echoes: {} after {playing}",
        peak_of(&l)
    );
}

#[test]
fn the_delay_pool_is_sized_once() {
    // One line per slot, one for the rack's own delay, and one for every device that can go — so four strips can be
    // throwing echoes while four others fade behind them. All of it laid out at open, so a device joining a rack moves a
    // line instead of allocating a megabyte and a fifth inside the callback.
    let rack = rack_of(1);
    let mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    assert_eq!(
        mixer.delay_pool_len(),
        // Two lines per strip, two for the rack, and two per device for the tails of devices that go.
        MAX_DEVICES * 2 + 2 + MAX_DEVICES * 2
    );
}

/// The tail a rack leaves behind: eight blocks playing, then a stopped transport and two blocks for it to ring, and the
/// peak of that last block.
fn tail_of(rack: &Rack) -> f32 {
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..8 {
        mixer.render(&mut l, &mut r);
    }
    rack.set_transport(Transport::Stopped);
    mixer.render(&mut l, &mut r);
    mixer.render(&mut l, &mut r);
    peak_of(&l)
}

#[test]
fn the_global_eq_sits_after_the_returns() {
    // The master's EQ is after **every** return, the rack's own reverb included — that is what makes it the master's tone
    // rather than a fifth strip EQ. The strip's reverb is off and the transport is stopped, so what is measured once the
    // machine's own decay has gone is the rack's return and nothing else; an EQ in front of that return could not move it.
    let tail_energy = |shelf: f32| -> f32 {
        let rack = rack_of(1);
        let device = rack.device();
        device.state.global_sends[0].set(1.0);
        let global = rack.global_arc();
        global.slots[0].set_on(true);
        global.slots[0].set_knob(0, 0.95);
        global.eq_on.store(true, Ordering::Relaxed);
        global.eq_low.set(shelf);
        rack.set_transport(Transport::Playing);
        let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
        let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
        for _ in 0..8 {
            mixer.render(&mut l, &mut r);
        }
        rack.set_transport(Transport::Stopped);
        let mut energy = 0.0f32;
        for _ in 0..40 {
            mixer.render(&mut l, &mut r);
            energy += l.iter().map(|s| s * s).sum::<f32>();
        }
        energy
    };
    let up = tail_energy(1.0);
    let flat = tail_energy(0.5);
    assert!(
        flat > 1e-2,
        "the return has to sound before a ratio means anything: {flat}"
    );
    assert!(
        up > flat * 1.2,
        "the master's shelf must reach the returns: {up} against {flat}"
    );
}

#[test]
fn a_global_send_puts_every_strip_into_one_shared_delay() {
    // One line for the rack, fed by every strip's post-fader send: two strips' echoes are the sum, so the tail is louder
    // than one strip's on the same line.
    let with = |devices: usize| -> f32 {
        let rack = rack_of(devices);
        let global = rack.global_arc();
        global.slots[1].set_on(true);
        // A knob position, not a time: `0.2` is near the short end of the division catalogue.
        global.slots[1].set_knob(0, 0.2);
        global.slots[1].set_knob(1, 0.6);
        for device in rack.devices() {
            device.state.global_sends[1].set(1.0);
        }
        tail_of(&rack)
    };
    let two = with(2);
    let one = with(1);
    assert!(
        one > 1e-4,
        "one strip's throw has to sound before two can be compared: {one}"
    );
    assert!(
        two > one * 1.4,
        "two strips feed one line, so the echo is the sum: {two} against {one}"
    );
}

#[test]
fn a_removed_devices_delay_fades_in_fifty_ms_without_a_click() {
    // The shape of phase 10's reverb test: two devices, the first faded to nothing so its dry cannot be what the boundary
    // measures, the second throwing echoes. Remove the throwing one and the tail must not jump, and must be gone after it.
    let mut rack = rack_of(2);
    rack.devices()[0].state.volume.set(0.0);
    let ringing = Arc::clone(&rack.devices()[1].state);
    ringing.slots[1].set_on(true);
    ringing.sends[1].set(1.0);
    ringing.slots[1].set_knob(0, 0.5);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..8 {
        mixer.render(&mut l, &mut r);
    }
    let before = peak_of(&l);
    assert!(before > 0.01, "the second device has to be throwing");
    rack.remove(1).expect("the rack keeps one device");
    mixer.render(&mut l, &mut r);
    let during = peak_of(&l);
    // The line moved rather than being dropped: the block after the removal still carries the echoes fading, which is what
    // makes this a removal and not a cut. Measured at 0.37 of `before`, so the floor is a fifth of that.
    assert!(
        during > before * 0.05,
        "the tail must survive the removal: {during} against {before}"
    );
    // And it does not jump on the way: the removal is a ramp, not a chop.
    assert!(
        during <= before * 1.5,
        "the removal jumped the tail: {during} against {before}"
    );
    for _ in 0..40 {
        mixer.render(&mut l, &mut r);
    }
    assert_eq!(peak_of(&l), 0.0, "and past the fade there is nothing");
}

#[test]
fn eco_sizes_the_lines_and_nothing_else() {
    // The only difference between the two consoles is how much memory the delay lines take: the synced detents narrow with it,
    // because `affordable` refuses to promise a division a two-second line cannot play.
    let rack = rack_of(1);
    let full = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let eco = Mixer::new(RATE, MAX_BLOCK, rack.bus(), true);
    assert!(
        (full.delay_seconds() - 3.2).abs() < 1e-6,
        "{}",
        full.delay_seconds()
    );
    assert!(
        (eco.delay_seconds() - 2.0).abs() < 1e-6,
        "{}",
        eco.delay_seconds()
    );
    // Nine lines either way: eco changes their length, not how many the rack can need.
    assert_eq!(full.delay_pool_len(), eco.delay_pool_len());
    // And the detents: seven divisions at 3.2 s, five at 2.0 (ruling T2a).
    assert_eq!(acid_core::delay::affordable(full.delay_seconds()).len(), 7);
    assert_eq!(acid_core::delay::affordable(eco.delay_seconds()).len(), 5);
}

/// Where the committed fixture of the default console's samples lives.
const CONSOLE_FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/console_default.bin"
);

/// Four blocks of a fixed pattern through a console nobody has touched, as the `f32` bits the mixer wrote.
///
/// The default starter pattern, one device, transport playing: the same rack `rack_of(1)` builds, so the fixture is a fact about
/// the *mixer* and not about a test's own arrangement.
fn console_blocks(blocks: usize) -> Vec<f32> {
    let rack = rack_of(1);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    let mut out = Vec::new();
    for _ in 0..blocks {
        mixer.render(&mut l, &mut r);
        out.extend_from_slice(&l);
        out.extend_from_slice(&r);
    }
    out
}

fn console_fixture_bytes() -> Vec<u8> {
    console_blocks(4)
        .iter()
        .flat_map(|sample| sample.to_bits().to_le_bytes())
        .collect()
}

#[test]
fn the_console_still_writes_these_bytes() {
    // The second pin on "nothing at defaults moves the sound". `a_default_console_is_the_instrument_it_was` compares the mixer
    // against a hand-rolled reference chain, which says *why* the console cannot drift — but a change to both the mixer and the
    // reference together would pass it. This one compares against committed bytes, and only fails.
    //
    // **Where the bytes came from.** The fixture was checked against the *previous* build rather than trusted to its own
    // regeneration: `git worktree add /tmp/p10 main` (50134b4, phase 10's console), the same four blocks rendered through
    // `Mixer::new(48_000.0, MAX_BLOCK, rack.bus())` there, dumped as `f32` bits — and the two files are byte for byte identical
    // (`sha256 15fcad06…3b858`). So this is phase 10's own output, and the round did not move the default sound. Regenerate it
    // only when the sound is meant to change, and say so in the commit.
    let expected = std::fs::read(CONSOLE_FIXTURE).unwrap_or_else(|error| {
        panic!(
            "the fixture is missing ({error}); regenerate it deliberately with \
             `cargo test -p acid-app --test mixer -- --ignored regenerate_the_console_fixture`"
        )
    });
    let actual = console_fixture_bytes();
    assert_eq!(
        actual.len(),
        expected.len(),
        "the console writes a different number of samples"
    );
    let first_difference = actual
        .iter()
        .zip(&expected)
        .position(|(now, then)| now != then);
    assert_eq!(
        first_difference,
        None,
        "the default console no longer writes the bytes it did: {:?}",
        first_difference.map(|at| (
            at / 4,
            f32::from_le_bytes([
                actual[at / 4 * 4],
                actual[at / 4 * 4 + 1],
                actual[at / 4 * 4 + 2],
                actual[at / 4 * 4 + 3]
            ])
        ))
    );
}

#[test]
#[ignore = "writes the fixture; run it only when the sound is meant to change, and say so in the commit"]
fn regenerate_the_console_fixture() {
    let dir = std::path::Path::new(CONSOLE_FIXTURE).parent().unwrap();
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(CONSOLE_FIXTURE, console_fixture_bytes()).unwrap();
}

#[test]
fn a_reused_delay_line_does_not_play_the_removed_devices_throw() {
    // The pool's lines are moved, not made, so the line a new device is handed is one a device that has gone was using — and
    // what is left in it is the old machine's echoes, because the orphan only ever got fifty milliseconds of the loop's decay.
    // A line that went back into the pool without being emptied would play that throw under the new device.
    //
    // The new device is **muted**, so it can make no sound of its own: its dry is silent, its meter is zero and its sends are
    // taken after the mute. Anything in the block is the dead machine's line talking.
    let mut rack = rack_of(2);
    rack.devices()[0].state.volume.set(0.0);
    let ringing = Arc::clone(&rack.devices()[1].state);
    ringing.slots[1].set_on(true);
    ringing.sends[1].set(1.0);
    ringing.slots[1].set_knob(0, 0.5);
    ringing.slots[1].set_knob(1, 0.9);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..8 {
        mixer.render(&mut l, &mut r);
    }
    assert!(peak_of(&l) > 0.01, "the throw has to be ringing first");
    rack.remove(1).expect("the rack keeps one device");
    for _ in 0..40 {
        mixer.render(&mut l, &mut r);
    }
    assert_eq!(peak_of(&l), 0.0, "and it has faded out");

    // A new machine takes a line from the pool. Muted, it throws nothing of its own — so the block must be exactly silent.
    let added = rack.add(DeviceKind::Acid).expect("room");
    rack.devices()[added].state.set_mute(true);
    rack.publish();
    mixer.render(&mut l, &mut r);
    assert_eq!(
        peak_of(&l),
        0.0,
        "a reused line must not play the removed machine's throw"
    );
}

#[test]
fn the_rack_sends_follow_the_same_pair() {
    // The strip's one `PRE`/`POST` pair decides **all four** sends, the rack's two included: a pair that governed two of four
    // would be the hidden asymmetry that produced this round's bug report in the first place.
    //
    // The fader is at zero, so the dry tap is exact silence: what is measured is the rack's return and nothing else.
    /// Which rack return the strip is opening: the two were a `&str` with a `panic!` arm, which fails at run time where an enum
    /// fails to compile.
    #[derive(Copy, Clone, PartialEq, Eq)]
    enum Opening {
        GlobalReverb,
        GlobalDelay,
    }
    let heard = |pre: bool, opening: Opening| -> f32 {
        let rack = rack_of(1);
        let state = Arc::clone(&rack.devices()[0].state);
        rack.set_transport(Transport::Playing);
        state.sends_pre.store(pre, Ordering::Relaxed);
        state.volume.set(0.0);
        let global = rack.global_arc();
        match opening {
            Opening::GlobalReverb => {
                state.global_sends[0].set(1.0);
                global.slots[0].set_on(true);
                global.slots[0].set_knob(0, 0.9);
            }
            Opening::GlobalDelay => {
                state.global_sends[1].set(1.0);
                global.slots[1].set_on(true);
                global.slots[1].set_knob(1, 0.6);
            }
        }
        let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
        let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
        for _ in 0..8 {
            mixer.render(&mut l, &mut r);
        }
        rack.set_transport(Transport::Stopped);
        let mut peak = 0.0f32;
        for _ in 0..8 {
            mixer.render(&mut l, &mut r);
            peak = peak.max(peak_of(&l)).max(peak_of(&r));
        }
        peak
    };

    let pre_reverb = heard(true, Opening::GlobalReverb);
    let post_reverb = heard(false, Opening::GlobalReverb);
    assert!(
        pre_reverb > 1e-4,
        "a PRE GLB send feeds the rack's reverb with the fader down: {pre_reverb}"
    );
    assert_eq!(
        post_reverb, 0.0,
        "a POST GLB send is silent at a fader of zero"
    );
    // A delay that is switched on writes its denormal dither into an empty line, so the floor for the two delay halves is a
    // number rather than zero: 1e-12 is ten orders of magnitude under anything a speaker makes and ten above the dither.
    const SILENT: f32 = 1e-12;

    let pre_delay = heard(true, Opening::GlobalDelay);
    let post_delay = heard(false, Opening::GlobalDelay);
    assert!(
        pre_delay > 1e-4,
        "a PRE GDL send throws with the fader down: {pre_delay}"
    );
    assert!(
        post_delay < SILENT,
        "a POST GDL send is not fed at a fader of zero: {post_delay}"
    );
}

#[test]
fn a_delay_with_a_shut_send_is_not_processed() {
    // The gate the reverb has always had, made visible: a delay that is switched on but whose send is shut and whose tail has died
    // costs nothing at all. Nine lines is nine times the reason, and nothing else in the suite can tell a skipped delay from a
    // silent one — which is why the mixer counts the blocks it actually ran.
    let rack = rack_of(1);
    let state = Arc::clone(&rack.devices()[0].state);
    rack.set_transport(Transport::Playing);
    state.slots[1].set_on(true);
    state.sends[1].set(0.0);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    mixer.render(&mut l, &mut r); // the slot is built here
    let idle = mixer.delay_passes();
    for _ in 0..20 {
        mixer.render(&mut l, &mut r);
    }
    assert_eq!(
        mixer.delay_passes(),
        idle,
        "an ON delay with a shut send and a dead tail is skipped"
    );

    // Opening the send wakes it, and it runs from the first block that has something to do.
    state.sends[1].set(1.0);
    mixer.render(&mut l, &mut r);
    assert!(
        mixer.delay_passes() > idle,
        "the send opening must run the delay: {} still {}",
        mixer.delay_passes(),
        idle
    );
}

#[test]
fn a_fresh_slot_is_a_reverb_first_and_a_delay_second() {
    // The launch position, and the reason a song written before the picker still sounds the way it did: slot 0 is a room and
    // slot 1 is an echo, at the positions the two effects used to launch at.
    let shared = SharedState::new();
    assert_eq!(shared.slots[0].kind(), EffectKind::Reverb);
    assert_eq!(shared.slots[1].kind(), EffectKind::Delay);
    assert!(!shared.slots[0].is_on() && !shared.slots[1].is_on());
    assert_eq!(shared.slots[0].knob(0), 0.5, "SIZE at its old launch");
    let rack = rack_of(1);
    let global = rack.global_arc();
    assert_eq!(global.slots[0].kind(), EffectKind::Reverb);
    assert_eq!(global.slots[1].kind(), EffectKind::Delay);
}

#[test]
fn a_kind_change_leaves_no_ghost_in_the_line() {
    // A delay ringing, turned to a reverb and back: the line it gets on the way back comes from the pool emptied, so the old
    // throw cannot return. The drop is a cut, the one deliberate cut this console makes.
    let rack = rack_of(1);
    let state = Arc::clone(&rack.devices()[0].state);
    rack.set_transport(Transport::Playing);
    state.slots[1].set_on(true);
    state.sends[1].set(1.0);
    state.slots[1].set_knob(1, 0.9);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..8 {
        mixer.render(&mut l, &mut r);
    }
    assert!(
        peak_of(&l) > 0.01,
        "the throw is ringing first: {}",
        peak_of(&l)
    );
    state.slots[1].set_kind(EffectKind::Reverb);
    mixer.render(&mut l, &mut r);
    state.slots[1].set_kind(EffectKind::Delay);
    // The machine stops with the kind change, so the assertion is about the line and not about a tail: a fresh line holds
    // nothing, and the block it would have echoed from is silent on the very first sample it is fed.
    rack.set_transport(Transport::Stopped);
    for _ in 0..2 {
        mixer.render(&mut l, &mut r);
    }
    assert_eq!(peak_of(&l), 0.0, "the old line came back");
}

#[test]
fn every_slot_can_be_a_delay_at_once() {
    // The worst case the picker makes reachable: both slots of every strip and both of the rack's are delays — ten live lines —
    // and the parked ones are still there for the tails of devices that go.
    let rack = rack_of(MAX_DEVICES);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    assert_eq!(
        mixer.delay_pool_len(),
        MAX_DEVICES * 2 + 2 + MAX_DEVICES * 2
    );
    for device in rack.devices() {
        for slot in [0, 1] {
            device.state.slots[slot].set_kind(EffectKind::Delay);
            device.state.slots[slot].set_on(true);
            device.state.sends[slot].set(1.0);
            device.state.global_sends[slot].set(1.0);
        }
    }
    let global = rack.global_arc();
    for slot in [0, 1] {
        global.slots[slot].set_kind(EffectKind::Delay);
        global.slots[slot].set_on(true);
    }
    rack.set_transport(Transport::Playing);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..8 {
        mixer.render(&mut l, &mut r);
    }
    // Every slot got a line, so every slot echoed: ten delays fed for eight blocks is ten passes a block.
    assert!(
        mixer.delay_passes() >= 10 * 8,
        "a slot went without a line: {}",
        mixer.delay_passes()
    );
}

#[test]
fn every_new_kind_is_routed_by_the_pair_and_never_leaks_the_dry() {
    // These kinds were added after the send tap was written, and only their DSP was tested. What a player does with them is
    // send to them, so the routing is pinned here for all of them: at a fader of zero and `PRE` the block is the effect alone; a shut
    // send is exact silence with the fader down (a dry leak would show here, and nowhere else); and `POST` at a fader of zero is
    // silent too, because the post tap is after the fader.
    let block = |kind: EffectKind, fader: f32, send: f32, pre: bool| -> (f32, f32) {
        let rack = rack_of(1);
        let state = Arc::clone(&rack.devices()[0].state);
        rack.set_transport(Transport::Playing);
        state.volume.set(fader);
        state.sends_pre.store(pre, Ordering::Relaxed);
        state.sends[0].set(send);
        state.slots[0].set_kind(kind);
        state.slots[0].set_on(true);
        for (index, value) in kind.launch().iter().enumerate() {
            state.slots[0].set_knob(index, *value);
        }
        let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
        let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
        for _ in 0..16 {
            mixer.render(&mut l, &mut r); // settle the smoothers
        }
        (peak_of(&l), peak_of(&r))
    };

    for kind in [
        EffectKind::Chorus,
        EffectKind::Drive,
        EffectKind::Phaser,
        EffectKind::Crush,
        EffectKind::Mutator,
    ] {
        let (held, _) = block(kind, 0.0, 1.0, true);
        assert!(
            held > 0.005,
            "{} at a fader of zero and PRE must be the effect alone, and it is silent: {held}",
            kind.label()
        );
        let (shut, _) = block(kind, 0.0, 0.0, true);
        assert_eq!(
            shut,
            0.0,
            "{} leaks something through a shut send at a fader of zero — that is dry, and there is no dry on a PRE send",
            kind.label()
        );
        let (post, _) = block(kind, 0.0, 1.0, false);
        assert_eq!(
            post,
            0.0,
            "{} is fed by a POST send with the fader at zero, where a POST send must carry nothing",
            kind.label()
        );
        // And the dry is where it should be: a send at zero leaves the fader's dry untouched.
        let (dry, _) = block(kind, 0.9, 0.0, true);
        assert!(
            dry > 0.01,
            "{}: the dry must sound with a shut send",
            kind.label()
        );
    }
}

#[test]
fn mutator_is_routable_and_off_is_silent() {
    // A Mutator is wet-only, so its stored routing is honoured: on a `PRE` send at a fader of zero it is heard alone,
    // and switched off it returns exact silence. Its launch controls are the sound a fresh pick makes.
    let render = |on: bool| -> f32 {
        let rack = rack_of(1);
        let state = Arc::clone(&rack.device().state);
        rack.set_transport(Transport::Playing);
        state.volume.set(0.0);
        state.sends_pre.store(true, Ordering::Relaxed);
        state.sends[0].set(1.0);
        let slot = &state.slots[0];
        slot.set_kind(EffectKind::Mutator);
        slot.set_on(on);
        slot.set_routing(Routing::Send);
        for (index, value) in EffectKind::Mutator.launch().iter().enumerate() {
            slot.set_knob(index, *value);
        }
        assert_eq!(
            slot.play_routing(),
            Routing::Send,
            "a mutator is wet-only and follows its routing byte"
        );
        let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
        let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
        for _ in 0..16 {
            mixer.render(&mut l, &mut r);
        }
        peak_of(&l)
    };
    let on = render(true);
    assert!(
        on > 0.005,
        "a Mutator on a PRE send at a fader of zero must be heard: {on}"
    );
    let off = render(false);
    assert_eq!(off, 0.0, "an off Mutator returns exact silence: {off}");
}

#[test]
fn a_delay_switched_off_fades_its_return_rather_than_cutting_it() {
    // A delay's own `ON` off starts a fifty-millisecond fade, and that fade only happens if the mixer keeps feeding the engine.
    // The block after the switch must still carry the throw, and the fade must land on exact silence — this is the one place the
    // console fades a tail it was told to stop, and the book says so.
    let rack = rack_of(1);
    let state = Arc::clone(&rack.devices()[0].state);
    rack.set_transport(Transport::Playing);
    state.sends_pre.store(true, Ordering::Relaxed);
    state.slots[1].set_on(true);
    state.sends[1].set(1.0);
    state.slots[1].set_knob(1, 0.6); // a long throw, so the line is still ringing when it is switched off
    state.volume.set(0.0); // the dry is exact silence: what is left in the block is the return
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..8 {
        mixer.render(&mut l, &mut r);
    }
    assert!(peak_of(&l) > 0.001, "the throw has to be ringing first");

    state.slots[1].set_on(false);
    mixer.render(&mut l, &mut r);
    let after = peak_of(&l);
    assert!(
        after > 0.001,
        "the block after OFF must still return the tail, not cut it: {after}"
    );

    // Fifty milliseconds at 48 kHz is 2 400 samples: ten blocks of 256 and a margin.
    for _ in 0..20 {
        mixer.render(&mut l, &mut r);
    }
    assert!(
        peak_of(&l) < 1e-9,
        "and the fade must land on silence: {}",
        peak_of(&l)
    );
}

/// A strip with `slot` routed `routing` at `mix`, and nothing else touched: the shape every insert test below renders.
///
/// The engine is the slot's own, so a test says which kind it is and where its sound goes — `SEND` beside the channel, `INSERT`
/// in it — and the rendering after that is the console's business.
fn inserted(routing: Routing, kind: EffectKind, mix: f32, fader: f32) -> f32 {
    let rack = rack_of(1);
    let state = Arc::clone(&rack.devices()[0].state);
    rack.set_transport(Transport::Playing);
    state.sends_pre.store(true, Ordering::Relaxed);
    state.volume.set(fader);
    state.slots[0].set_kind(kind);
    state.slots[0].set_on(true);
    state.slots[0].set_routing(routing);
    state.sends[0].set(mix);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..12 {
        mixer.render(&mut l, &mut r);
    }
    peak_of(&l)
}

/// The same strip with its first slot never switched on and its send shut: the strip itself, for a test that says an insert must
/// leave it alone.
fn the_strip(fader: f32) -> f32 {
    let rack = rack_of(1);
    let state = Arc::clone(&rack.devices()[0].state);
    rack.set_transport(Transport::Playing);
    state.sends_pre.store(true, Ordering::Relaxed);
    state.volume.set(fader);
    state.slots[0].set_kind(EffectKind::Drive);
    state.slots[0].set_on(false);
    state.slots[0].set_routing(Routing::Send);
    state.sends[0].set(0.0);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..12 {
        mixer.render(&mut l, &mut r);
    }
    peak_of(&l)
}

#[test]
fn an_inserted_slot_replaces_the_dry_after_the_fader() {
    // The insert is in the channel before the mute and so **before the fader**: at a mix of 1 the strip *is* the effect, and a fader
    // of zero is silence. A `PRE` send is the one that still sounds at a fader of zero — that contrast is what this round is for.
    assert_eq!(
        inserted(Routing::Insert, EffectKind::Drive, 1.0, 0.0),
        0.0,
        "the fader is after the insert: a fader at zero is silence"
    );
    assert!(
        inserted(Routing::Send, EffectKind::Drive, 1.0, 0.0) > 0.01,
        "and a PRE send is the one that sounds there"
    );
    assert!(
        inserted(Routing::Insert, EffectKind::Drive, 1.0, 1.0) > 0.01,
        "at a normal fader the insert sounds"
    );
    assert!(
        inserted(Routing::Insert, EffectKind::Drive, 1.0, 0.5)
            < inserted(Routing::Insert, EffectKind::Drive, 1.0, 1.0),
        "and the fader rides the processed sound, not only the dry"
    );
}

#[test]
fn an_inserted_slot_that_is_off_is_a_bypass() {
    // `ON` off on an insert means "the strip without this effect", never silence: the wet gain is 0 and the dry passes at unity. The
    // mechanical wiring — `out = dry*(1-mix) + wet*mix` with the engine silenced — would mute the strip at a mix of 1, which is the
    // one thing an `ON` key must not do.
    let stopped = {
        let rack = rack_of(1);
        let state = Arc::clone(&rack.devices()[0].state);
        rack.set_transport(Transport::Playing);
        state.volume.set(1.0);
        state.slots[0].set_kind(EffectKind::Drive);
        state.slots[0].set_on(false);
        state.slots[0].set_routing(Routing::Insert);
        state.sends[0].set(1.0);
        let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
        let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
        for _ in 0..12 {
            mixer.render(&mut l, &mut r);
        }
        peak_of(&l)
    };
    let reference = the_strip(1.0);
    assert!(
        (stopped - reference).abs() < 1e-6,
        "an off insert is the strip itself: {stopped} against {reference}"
    );
    assert!(
        inserted(Routing::Insert, EffectKind::Drive, 1.0, 1.0) > stopped,
        "and switched on, it is heard"
    );
}

#[test]
fn robot_is_insert_only_and_vocodes_with_its_sample() {
    // A `ROBOT` slot ignores a stored `SEND` byte and always plays in the channel, like the vocoder. Loaded with a phrase
    // sample and fully wet, it vocodes the strip's carrier to something distinct from the dry strip; switched off it is the
    // same bypass every other inserted kind is.
    let sample: Arc<[f32]> = Arc::from(
        (0..441)
            .map(|i| (std::f32::consts::TAU * 220.0 * i as f32 / 22_050.0).sin() * 0.5)
            .collect::<Vec<f32>>(),
    );
    let render = |robot: bool, on: bool| -> Vec<f32> {
        let rack = rack_of(1);
        let state = Arc::clone(&rack.device().state);
        rack.set_transport(Transport::Playing);
        state.volume.set(0.25);
        state.set_pattern(Arc::new(Pattern::from_steps([Step::note(Pitch::A, 1); 16])));
        let slot = &state.slots[0];
        if robot {
            slot.set_kind(EffectKind::Robot);
            slot.set_on(on);
            slot.set_routing(Routing::Send);
            slot.set_knob(0, 1.0); // SOURCE = SAMPLE
            slot.set_knob(1, 1.0); // MIX fully wet
            slot.set_knob(2, 0.5);
            slot.set_sample(Some(Arc::clone(&sample)));
            assert_eq!(
                slot.play_routing(),
                Routing::Insert,
                "a robot is inserted whatever routing byte the slot stores"
            );
            state.sends[0].set(1.0);
        }
        const BLOCK: usize = 512;
        let mut mixer = Mixer::new(RATE, BLOCK, rack.bus(), false);
        let mut left = vec![0.0f32; BLOCK];
        let mut right = vec![0.0f32; BLOCK];
        let mut out = Vec::with_capacity(BLOCK * 32);
        for _ in 0..32 {
            mixer.render(&mut left, &mut right);
            out.extend_from_slice(&left);
        }
        out
    };
    let dry = render(false, false);
    let robot_off = render(true, false);
    assert_eq!(robot_off, dry, "an off robot insert is the strip itself");
    let robot_on = render(true, true);
    assert!(
        peak_of(&robot_on) > 0.005,
        "an inserted robot with a loaded sample must sound: {}",
        peak_of(&robot_on)
    );
    let diff = dry
        .iter()
        .zip(&robot_on)
        .fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
    assert!(
        diff > 0.01,
        "the robot's vocoded carrier must differ from the dry strip: {diff}"
    );
}

#[test]
fn an_inserts_mix_is_the_send_knob() {
    // At the left the dry is untouched, at the right the slot's processed sound replaces it, and in between the dry is **scaled by
    // `1 - mix`** — the law that makes a knob a wet/dry control and not a send. A send leaves the dry alone at every setting, so the
    // sample-by-sample check below is the difference between the two readings of this one knob.
    let block = |routing: Routing, on: bool, mix: f32| -> Vec<f32> {
        let rack = rack_of(1);
        let state = Arc::clone(&rack.devices()[0].state);
        rack.set_transport(Transport::Playing);
        // The master well down, so the ceiling never engages: past it the block is not a linear sum of its parts any more, and the
        // law below could not be compared sample for sample.
        rack.global_arc().master.set(0.5);
        state.volume.set(1.0);
        state.slots[0].set_kind(EffectKind::Drive);
        state.slots[0].set_on(on);
        state.slots[0].set_routing(routing);
        state.sends[0].set(mix);
        let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
        let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
        for _ in 0..12 {
            mixer.render(&mut l, &mut r);
        }
        l
    };
    let dry = block(Routing::Insert, true, 0.0);
    let wet = block(Routing::Insert, true, 1.0);
    let half = block(Routing::Insert, true, 0.5);
    let strip = block(Routing::Send, false, 0.0);
    assert!(
        (peak_of(&dry) - peak_of(&strip)).abs() < 1e-9,
        "mix at the left is the dry alone: {} against the strip's {}",
        peak_of(&dry),
        peak_of(&strip)
    );
    assert!(
        (peak_of(&wet) - peak_of(&dry)).abs() > 0.02,
        "and at the right the processed sound is what is heard"
    );
    let expected = |i: usize| 0.5 * dry[i] + 0.5 * wet[i];
    let worst = (0..half.len()).fold(0.0f32, |worst, i| worst.max((half[i] - expected(i)).abs()));
    assert!(
        worst < 1e-6,
        "at half the dry is halved and the wet added, not the dry plus half a send: worst {worst}"
    );
}

#[test]
fn the_mute_takes_an_insert() {
    // The mute is after the insert, so an inserted strip goes silent when it is muted — the dry *and* the wet, because the wet
    // arrived in the channel before the mute.
    let rack = rack_of(1);
    let state = Arc::clone(&rack.devices()[0].state);
    rack.set_transport(Transport::Playing);
    state.volume.set(1.0);
    state.slots[0].set_kind(EffectKind::Drive);
    state.slots[0].set_on(true);
    state.slots[0].set_routing(Routing::Insert);
    state.sends[0].set(1.0);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..8 {
        mixer.render(&mut l, &mut r);
    }
    assert!(peak_of(&l) > 0.01, "the inserted drive has to be heard");

    state.set_mute(true);
    for _ in 0..100 {
        mixer.render(&mut l, &mut r);
    }
    assert_eq!(
        peak_of(&l).max(peak_of(&r)),
        0.0,
        "and the mute takes it, dry and wet together"
    );
}

#[test]
fn the_insert_sits_after_the_eq() {
    // The EQ is at the top of the strip, so it shapes what the insert processes *and* the dry mixed with it: a cut moves both
    // readings of the block, which is what "the EQ is before the insert" means.
    let render = |eq_on: bool, mix: f32| -> f32 {
        let rack = rack_of(1);
        let state = Arc::clone(&rack.devices()[0].state);
        rack.set_transport(Transport::Playing);
        state.volume.set(1.0);
        state.eq_on.store(eq_on, Ordering::Relaxed);
        state.eq_low.set(0.0);
        state.eq_mid.set(0.0);
        state.eq_high.set(0.0);
        state.slots[0].set_kind(EffectKind::Drive);
        state.slots[0].set_on(true);
        state.slots[0].set_routing(Routing::Insert);
        state.sends[0].set(mix);
        let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
        let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
        for _ in 0..16 {
            mixer.render(&mut l, &mut r);
        }
        peak_of(&l)
    };
    let inserted_cut = render(true, 1.0);
    let inserted_flat = render(false, 1.0);
    assert!(
        (inserted_cut - inserted_flat).abs() > 0.01,
        "the EQ is inside the inserted path: {inserted_cut} against {inserted_flat}"
    );
    let dry_cut = render(true, 0.0);
    let dry_flat = render(false, 0.0);
    assert!(
        (dry_cut - dry_flat).abs() > 0.01,
        "and upstream of the dry as well: {dry_cut} against {dry_flat}"
    );
}

#[test]
fn an_insert_is_mono() {
    // The engine's return is folded to mono, so a centred strip's two channels are the same samples — the cost the design stated for
    // the stereo strip it did not build. Sent instead, the same chorus is wide: that contrast is what the fold gives up.
    let render = |routing: Routing| -> (f32, f32) {
        let rack = rack_of(1);
        let state = Arc::clone(&rack.devices()[0].state);
        rack.set_transport(Transport::Playing);
        state.volume.set(1.0);
        state.slots[0].set_kind(EffectKind::Chorus);
        state.slots[0].set_on(true);
        state.slots[0].set_routing(routing);
        state.sends[0].set(1.0);
        let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
        let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
        let mut widest = 0.0f32;
        for _ in 0..8 {
            mixer.render(&mut l, &mut r);
            widest = widest.max(
                l.iter()
                    .zip(&r)
                    .fold(0.0f32, |wide, (l, r)| wide.max((l - r).abs())),
            );
        }
        (peak_of(&l), widest)
    };
    let (signal, width) = render(Routing::Insert);
    assert!(signal > 0.01, "the chorus has to be heard: {signal}");
    assert_eq!(
        width, 0.0,
        "an inserted return is folded: the strip is mono until the pan"
    );
    let (_, sent_width) = render(Routing::Send);
    assert!(
        sent_width > 1e-4,
        "and sent, the same chorus is wide: {sent_width}"
    );
}

#[test]
fn a_send_taken_from_an_inserted_strip_carries_it() {
    // The tap is after the insert and after the mute, so a `PRE` send from an inserted strip carries the processed sound: with the
    // fader down the strip's own meter is silent and the rack's room is still fed.
    let rack = rack_of(1);
    let state = Arc::clone(&rack.devices()[0].state);
    rack.set_transport(Transport::Playing);
    state.sends_pre.store(true, Ordering::Relaxed);
    state.volume.set(0.0);
    state.slots[0].set_kind(EffectKind::Drive);
    state.slots[0].set_on(true);
    state.slots[0].set_routing(Routing::Insert);
    state.sends[0].set(1.0);
    state.global_sends[0].set(1.0);
    let global = rack.global_arc();
    global.slots[0].set_kind(EffectKind::Reverb);
    global.slots[0].set_on(true);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    let mut master_peak = 0.0f32;
    for _ in 0..24 {
        mixer.render(&mut l, &mut r);
        master_peak = master_peak.max(global.master_peak.get());
    }
    assert_eq!(
        state.peak.get(),
        0.0,
        "the strip's own meter is after the fader, and the fader is down"
    );
    assert!(
        master_peak > 0.001,
        "the rack's room is fed the inserted sound: {master_peak}"
    );
}

#[test]
fn an_inserts_engine_is_fed_with_the_fader_down() {
    // The engine is fed before the fader, so a fader move does not starve it: the line keeps being filled while the fader is down,
    // and is there when it comes back. Fed after the fader it would have been filled with silence for that whole window, and the
    // first blocks after the fader returns would be a hole.
    let rack = rack_of(1);
    let state = Arc::clone(&rack.devices()[0].state);
    rack.set_transport(Transport::Playing);
    state.volume.set(1.0);
    state.slots[1].set_on(true);
    state.slots[1].set_routing(Routing::Insert);
    state.slots[1].set_knob(1, 0.3); // a modest feedback, so the content from before the pull has decayed away
    state.sends[1].set(1.0);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..8 {
        mixer.render(&mut l, &mut r);
    }
    assert!(peak_of(&l) > 0.01, "the throw has to be ringing");

    state.volume.set(0.0);
    for _ in 0..200 {
        mixer.render(&mut l, &mut r);
    }
    assert_eq!(
        peak_of(&l).max(peak_of(&r)),
        0.0,
        "a fader at zero is silence on an inserted slot"
    );

    state.volume.set(1.0);
    let mut heard = 0.0f32;
    for _ in 0..4 {
        mixer.render(&mut l, &mut r);
        heard = heard.max(peak_of(&l));
    }
    assert!(
        heard > 0.01,
        "the line was filled while the fader was down: {heard}"
    );
}

#[test]
fn an_inserted_rack_slot_is_ignored() {
    // The rack has no channel to sit in: a routing byte of `INSERT` on one of its slots changes nothing, because `render_rack` reads
    // no routing at all. `sanitize` repairs the file too — this is the guard on the audio path.
    let render = |routing: Routing| -> f32 {
        let rack = rack_of(1);
        let state = Arc::clone(&rack.devices()[0].state);
        rack.set_transport(Transport::Playing);
        state.global_sends[0].set(1.0);
        let global = rack.global_arc();
        global.slots[0].set_kind(EffectKind::Drive);
        global.slots[0].set_on(true);
        global.slots[0].set_routing(routing);
        let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
        let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
        for _ in 0..8 {
            mixer.render(&mut l, &mut r);
        }
        peak_of(&l)
    };
    let sent = render(Routing::Send);
    assert!(sent > 0.01, "the rack's drive is heard as a send: {sent}");
    assert_eq!(
        render(Routing::Insert),
        sent,
        "a routing byte on a rack slot changes nothing"
    );
}

/// The largest jump between neighbouring samples of a run: what a click looks like in a block.
fn largest_step(stream: &[f32]) -> f32 {
    stream
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0f32, f32::max)
}

/// A strip whose own material is smooth, so a click cannot hide behind a step the waveform makes: a drum machine holding one
/// sine in every voice with a held envelope, and the 303 beside it muted so the measurement is that one strip.
///
/// A 303 would not do: its saw resets once a cycle, which is a step larger than the ones this test is looking for.
fn a_smooth_strip() -> (Rack, Arc<SharedState>) {
    let rack = rack_with_drums(sustained(stub_kit(2.0, 0.2)), kick_bar());
    rack.devices()[0].state.set_mute(true);
    let state = Arc::clone(&rack.devices()[1].state);
    (rack, state)
}

#[test]
fn a_routing_change_keeps_the_tail_and_moves_it() {
    // One engine, two destinations. Flipping a ringing send into the channel does not cut the throw — its repeats come back at the
    // insert's mix — and it does not click: the engine's input switches at the block boundary and its output is taken `1 - gain` to
    // the return and `gain` to the channel, over the mute's ramp. A *kind* change is what clears, in `reconcile`.
    let (rack, state) = a_smooth_strip();
    state.sends_pre.store(true, Ordering::Relaxed);
    state.slots[1].set_on(true);
    state.slots[1].set_knob(1, 0.6); // a long throw
    state.sends[1].set(1.0);
    state.volume.set(1.0);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    let mut previous = Vec::new();
    let mut steady = 0.0f32;
    // Past a quarter-note throw at 130 bpm, so the repeats are back and the engine has a tail worth keeping.
    for _ in 0..60 {
        mixer.render(&mut l, &mut r);
        steady = steady.max(largest_step(&l));
        previous = l.clone();
    }
    assert!(peak_of(&previous) > 0.01, "the throw has to be ringing");

    state.slots[1].set_routing(Routing::Insert);
    let mut seam = 0.0f32;
    let mut tail = 0.0f32;
    for _ in 0..4 {
        mixer.render(&mut l, &mut r);
        // The click lives *between* blocks, where a block-at-a-time measurement would look straight past it.
        seam = seam.max((l[0] - previous[previous.len() - 1]).abs());
        tail = tail.max(peak_of(&l));
        previous = l.clone();
    }
    assert!(
        tail > 0.01,
        "the throw must survive the flip, not be cut: {tail}"
    );
    assert!(
        seam <= steady * 1.5,
        "and it must not click: the largest step in the material is {steady}, and the seam is {seam}"
    );
}

#[test]
fn a_routing_change_back_to_send_keeps_it_too() {
    // The other direction. A slot walking out of `INSERT` keeps its engine fed from the channel until the gain has finished moving,
    // so the sound crosses to the return instead of vanishing from the channel at the seam.
    let (rack, state) = a_smooth_strip();
    state.sends_pre.store(true, Ordering::Relaxed);
    state.slots[1].set_on(true);
    state.slots[1].set_routing(Routing::Insert);
    state.slots[1].set_knob(1, 0.6);
    state.sends[1].set(1.0);
    state.volume.set(1.0);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    let mut previous = Vec::new();
    let mut steady = 0.0f32;
    for _ in 0..60 {
        mixer.render(&mut l, &mut r);
        steady = steady.max(largest_step(&l));
        previous = l.clone();
    }
    assert!(
        peak_of(&previous) > 0.01,
        "the inserted throw has to be ringing"
    );

    state.slots[1].set_routing(Routing::Send);
    let mut seam = 0.0f32;
    let mut tail = 0.0f32;
    for _ in 0..4 {
        mixer.render(&mut l, &mut r);
        seam = seam.max((l[0] - previous[previous.len() - 1]).abs());
        tail = tail.max(peak_of(&l));
        previous = l.clone();
    }
    assert!(tail > 0.01, "the throw must survive the way back: {tail}");
    assert!(
        seam <= steady * 1.5,
        "and it must not click on the way out either: the material steps {steady}, the seam {seam}"
    );
}

#[test]
fn two_inserts_chain_in_column_order() {
    // Slot 1 then slot 2, the band's left-to-right order: a drive before a crush is not the same sound as a crush before a drive,
    // so a pre-pass that walked the slots backwards — or that fed both from the same dry block — would be heard here.
    let render = |first: EffectKind, second: EffectKind| -> Vec<f32> {
        let rack = rack_of(1);
        let state = Arc::clone(&rack.devices()[0].state);
        rack.set_transport(Transport::Playing);
        state.volume.set(1.0);
        state.slots[0].set_kind(first);
        state.slots[0].set_on(true);
        state.slots[0].set_routing(Routing::Insert);
        state.sends[0].set(1.0);
        state.slots[1].set_kind(second);
        state.slots[1].set_on(true);
        state.slots[1].set_routing(Routing::Insert);
        state.sends[1].set(1.0);
        let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
        let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
        for _ in 0..12 {
            mixer.render(&mut l, &mut r);
        }
        l
    };
    let drive_crush = render(EffectKind::Drive, EffectKind::Crush);
    let crush_drive = render(EffectKind::Crush, EffectKind::Drive);
    assert!(peak_of(&drive_crush) > 0.01 && peak_of(&crush_drive) > 0.01);
    let difference = drive_crush
        .iter()
        .zip(&crush_drive)
        .fold(0.0f32, |wide, (a, b)| wide.max((a - b).abs()));
    assert!(
        difference > 0.01,
        "the two orders must not be the same sound: they differ by {difference}"
    );
}

#[test]
fn an_inserted_delays_off_clears_the_line() {
    // An inserted delay whose `ON` goes off is a **bypass** — the strip is itself — and its line must still fade out and clear while
    // it bypasses. The fade lives in the engine's `process`, so a bypass that skipped the engine would freeze the line at full gain
    // and switching back on would replay the tail it was holding, which is the one thing the delay's own contract forbids. This is the
    // insert's mirror of `a_delay_switched_off_fades_its_return_rather_than_cutting_it`.
    let (rack, state) = a_smooth_strip();
    state.volume.set(1.0);
    state.slots[1].set_on(true);
    state.slots[1].set_routing(Routing::Insert);
    state.slots[1].set_knob(1, 0.6); // a long throw, so the line is still full when it is switched off
    state.sends[1].set(1.0);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..60 {
        mixer.render(&mut l, &mut r);
    }
    assert!(peak_of(&l) > 0.01, "the throw has to be ringing first");

    state.slots[1].set_on(false);
    for _ in 0..40 {
        mixer.render(&mut l, &mut r);
    }
    assert!(
        peak_of(&l) > 0.01,
        "a bypassed insert is the strip itself, not silence"
    );

    state.slots[1].set_on(true);
    mixer.render(&mut l, &mut r);
    let replayed = peak_of(&l);
    assert!(
        replayed < 0.01,
        "the line was cleared while it bypassed: switching back on replayed it at {replayed}"
    );
}

#[test]
fn a_routing_change_on_an_instantaneous_effect_does_not_click() {
    // `a_routing_change_keeps_the_tail_and_moves_it` flips a delay, whose wet is content from a delay ago — so the engine's input
    // switching at the block boundary cannot show. A drive's wet is *this* sample's, so the switch itself is the risk, and `POST`
    // with the fader below unity is where the tap and the channel differ most. If this seam holds, the flip is safe for both kinds
    // of wet; if it does not, the input has to move under the gain too.
    let (rack, state) = a_smooth_strip();
    state.sends_pre.store(false, Ordering::Relaxed);
    state.slots[1].set_kind(EffectKind::Drive);
    state.slots[1].set_on(true);
    state.sends[1].set(1.0);
    state.volume.set(0.5);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    let mut previous = Vec::new();
    let mut steady = 0.0f32;
    for _ in 0..60 {
        mixer.render(&mut l, &mut r);
        steady = steady.max(largest_step(&l));
        previous = l.clone();
    }
    assert!(peak_of(&previous) > 0.01, "the sent drive has to be heard");

    state.slots[1].set_routing(Routing::Insert);
    let mut seam = 0.0f32;
    for _ in 0..4 {
        mixer.render(&mut l, &mut r);
        seam = seam.max((l[0] - previous[previous.len() - 1]).abs());
        previous = l.clone();
    }
    assert!(
        seam <= steady * 1.5,
        "the input switch must not be heard: the material steps {steady}, the seam {seam}"
    );
}

/// A rack of two acid strips where the first carries an **inserted compressor** at a hard setting, keyed to `key` (a device number;
/// `0` is its own sound), rendered for `blocks` blocks. Returns the first strip's meter peak, which is the compressor's output: the
/// fader is at unity and the pan centred, so nothing else touches it.
///
/// `source` is what happens to the second strip — its fader, whether its line plays, whether it is muted, and an inserted compressor of
/// its own — because every one of those has to reach the key.
struct Ducking {
    key: usize,
    fader: f32,
    playing: bool,
    muted: bool,
    source_squashed: bool,
    /// Where the listener takes its key: before the source's fader, or after it.
    key_pre: bool,
}

impl Default for Ducking {
    fn default() -> Self {
        Self {
            key: 2,
            fader: 1.0,
            playing: true,
            muted: false,
            source_squashed: false,
            key_pre: false,
        }
    }
}

fn ducked_peak(how: Ducking, blocks: usize) -> f32 {
    let rack = rack_of(2);
    let state = Arc::clone(&rack.devices()[0].state);
    let source = Arc::clone(&rack.devices()[1].state);
    rack.set_transport(Transport::Playing);
    source.volume.set(how.fader);
    source.set_mute(how.muted);
    if !how.playing {
        source.set_pattern(Arc::new(Pattern::from_steps([Step::rest(); 16])));
    }
    if how.source_squashed {
        source.slots[0].set_kind(EffectKind::Compressor);
        source.slots[0].set_on(true);
        source.slots[0].set_routing(Routing::Insert);
        source.slots[0].set_knob(0, 0.7);
        source.slots[0].set_knob(1, 1.0);
        source.sends[0].set(1.0);
    }
    state.volume.set(1.0);
    let slot = &state.slots[0];
    slot.set_kind(EffectKind::Compressor);
    slot.set_on(true);
    slot.set_routing(Routing::Insert);
    slot.set_knob(0, 0.6); // threshold about −29 dBFS: a normal line crosses it
    slot.set_knob(1, 0.9); // hard
    slot.set_knob(2, 0.1); // a short release, so the duck follows the notes
    slot.set_switch(0, true);
    // The insert's mix is the slot's own send knob: at 1 it is the compressor alone, which is what the measurement wants.
    // The strip's own signal is cut **before** the insert, so at `SELF` the detector barely moves: what is measured from here on is
    // the key. Without this the strip compresses itself and the two cases cannot be told apart.
    state.eq_on.store(true, Ordering::Relaxed);
    state.eq_low.set(0.0);
    state.eq_mid.set(0.0);
    state.eq_high.set(0.0);
    state.sends[0].set(1.0);
    slot.set_sidechain(how.key);
    slot.set_key_pre(how.key_pre);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    // The first blocks are the key charging — the mixer's key taps start silent, and the detector needs its attack — so the window
    // measured is the one after the duck has settled.
    for _ in 0..8 {
        mixer.render(&mut l, &mut r);
    }
    let mut peak = 0.0f32;
    for _ in 0..blocks {
        mixer.render(&mut l, &mut r);
        peak = peak.max(state.peak.get());
    }
    peak
}

#[test]
fn a_keyed_compressor_ducks_when_the_key_plays() {
    // The strip's own signal is loud enough to compress itself, so the comparison is the **key**: with the source's line cleared the
    // detector has nothing to follow and the strip passes; with it playing the strip is held down.
    let playing = ducked_peak(Ducking::default(), 16);
    let silent = ducked_peak(
        Ducking {
            playing: false,
            ..Ducking::default()
        },
        16,
    );
    assert!(
        playing < silent * 0.9,
        "the key must duck the strip: {playing} against {silent}"
    );
}

#[test]
fn the_key_follows_its_sources_fader() {
    // The key is taken after the source's fader: pulling it down ducks less, which is how a player rides the trigger.
    let loud = ducked_peak(Ducking::default(), 16);
    let quiet = ducked_peak(
        Ducking {
            fader: 0.2,
            ..Ducking::default()
        },
        16,
    );
    assert!(
        quiet > loud,
        "a quieter source must duck less: {quiet} against {loud}"
    );
}

#[test]
fn the_key_carries_its_source_before_the_mute() {
    // The key is taken before the mute: a muted source still ducks, so a modulation source does not have to be heard.
    let playing = ducked_peak(Ducking::default(), 16);
    let muted = ducked_peak(
        Ducking {
            muted: true,
            ..Ducking::default()
        },
        16,
    );
    let silent = ducked_peak(
        Ducking {
            playing: false,
            ..Ducking::default()
        },
        16,
    );
    assert!(
        muted < silent * 0.9,
        "a muted source still keys: {muted} against {silent}"
    );
    assert!(
        (muted - playing).abs() < playing * 0.1,
        "muting the source leaves the key where it was: {muted} against {playing}"
    );
}

#[test]
fn the_keys_insert_is_in_the_key() {
    // The tap is at the end of the source's channel, so a compressor inserted in the *source* lowers the key it gives: its own dirt is
    // in what ducks this strip.
    let plain = ducked_peak(Ducking::default(), 16);
    let squashed = ducked_peak(
        Ducking {
            source_squashed: true,
            ..Ducking::default()
        },
        16,
    );
    assert!(
        squashed > plain,
        "the source's own compression must be in the key: {squashed} against {plain}"
    );
}

#[test]
fn a_removed_source_falls_back_to_the_compressor_itself() {
    // A key that names a device nobody owns is no key: the compressor listens to its own sound, exactly as it would at `SELF`.
    let mut rack = rack_of(2);
    let state = Arc::clone(&rack.devices()[0].state);
    rack.set_transport(Transport::Playing);
    state.volume.set(1.0);
    let slot = &state.slots[0];
    slot.set_kind(EffectKind::Compressor);
    slot.set_on(true);
    slot.set_routing(Routing::Insert);
    slot.set_knob(0, 0.6);
    slot.set_knob(1, 0.9);
    // The insert's mix at 1, so the strip's own meter is the compressor's output.
    // The same cut as the ducking fixture: the strip's own signal is quiet at the insert, so only a key can compress it.
    state.eq_on.store(true, Ordering::Relaxed);
    state.eq_low.set(0.0);
    state.eq_mid.set(0.0);
    state.eq_high.set(0.0);
    state.sends[0].set(1.0);
    slot.set_sidechain(2);
    rack.remove(1).expect("the second device goes");
    // The removal repairs the byte — that is `Rack::remove`'s own rule, and `removing_the_keying_track_unkeys_the_compressor` pins it. This
    // test is about the *other* half: a byte nobody repaired, naming a number no device owns. The mixer may not trust the file, so it must
    // resolve the source itself and listen to its own sound.
    slot.set_sidechain(9);
    rack.publish();
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    // The peak over a window, not one block's: a bar's notes are not equally loud, so a single block compared across two windows
    // measures the pattern, not the compressor.
    let mut gone = 0.0f32;
    for _ in 0..16 {
        mixer.render(&mut l, &mut r);
        gone = gone.max(state.peak.get());
    }
    let slot = &state.slots[0];
    slot.set_sidechain(0);
    let mut own = 0.0f32;
    for _ in 0..16 {
        mixer.render(&mut l, &mut r);
        own = own.max(state.peak.get());
    }
    assert!(
        (gone - own).abs() < gone * 0.05,
        "a source nobody owns is the compressor's own sound: {gone} against {own}"
    );
}

#[test]
fn a_rack_slot_can_be_keyed_by_a_track() {
    // The rack's two slots have no channel, but they can still listen to one: a compressor there, fed by a quiet global send, ducks
    // when the track it is keyed to plays.
    // The comparison is the **key**, not the pattern: the source plays in both runs, so the only difference is what the rack's
    // compressor listens to — its own quiet global send at `SELF`, or the loud track.
    let render = |key: usize| -> f32 {
        let rack = rack_of(2);
        let state = Arc::clone(&rack.devices()[0].state);
        rack.set_transport(Transport::Playing);
        state.volume.set(0.2);
        state.global_sends[0].set(0.2);
        // The key is taken **before** the source's pan, so panning it hard right removes its dry from the left channel while it keeps
        // ducking the rack's return, which comes back on both sides: the left is then the strip plus the return, and nothing else.
        Arc::clone(&rack.devices()[1].state).pan.set(1.0);
        let global = rack.global_arc();
        global.slots[0].set_kind(EffectKind::Compressor);
        global.slots[0].set_on(true);
        global.slots[0].set_knob(0, 0.5);
        global.slots[0].set_knob(1, 1.0);
        global.slots[0].set_sidechain(key);
        let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
        let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
        let mut peak = 0.0f32;
        for _ in 0..16 {
            mixer.render(&mut l, &mut r);
            peak = peak.max(l.iter().fold(0.0f32, |m, s| m.max(s.abs())));
        }
        peak
    };
    let keyed = render(2);
    let own = render(0);
    assert!(
        keyed < own,
        "the rack's compressor must duck its return against the track it is keyed to: {keyed} against {own}"
    );
}

#[test]
fn a_compressor_works_sent_and_inserted() {
    // The same compressor, bypassed as the reference: in the channel it replaces the dry and in a send it adds to it, and both are
    // quieter than a strip with no compression at all.
    let render = |routing: Routing, on: bool| -> f32 {
        let rack = rack_of(1);
        let state = Arc::clone(&rack.devices()[0].state);
        rack.set_transport(Transport::Playing);
        state.volume.set(1.0);
        let slot = &state.slots[0];
        slot.set_kind(EffectKind::Compressor);
        slot.set_on(on);
        slot.set_routing(routing);
        slot.set_knob(0, 0.5);
        slot.set_knob(1, 1.0);
        slot.set_knob(2, 0.2);
        slot.set_switch(0, true);
        state.sends[0].set(1.0);
        let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
        let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
        let mut peak = 0.0f32;
        for _ in 0..16 {
            mixer.render(&mut l, &mut r);
            peak = peak.max(l.iter().fold(0.0f32, |m, s| m.max(s.abs())));
        }
        peak
    };
    let bypassed = render(Routing::Send, false);
    let inserted = render(Routing::Insert, true);
    let sent = render(Routing::Send, true);
    assert!(
        inserted < bypassed,
        "inserted: {inserted} against {bypassed}"
    );
    assert!(sent > 0.0, "a sent compressor still returns: {sent}");
}

#[test]
fn removing_the_keying_track_unkeys_the_compressor() {
    // A removal repairs the byte through the same rule the file uses, so the live session and the next save agree and the `SC` light —
    // which reads the byte — goes out with the track.
    let mut rack = rack_of(2);
    rack.devices()[0].state.slots[0].set_sidechain(2);
    assert_eq!(rack.devices()[0].state.slots[0].sidechain(), 2);
    rack.remove(1).expect("the keying track goes");
    assert_eq!(
        rack.devices()[0].state.slots[0].sidechain(),
        0,
        "a key that named the removed device is `SELF`"
    );
}

#[test]
fn a_pre_fader_key_keeps_ducking_with_the_source_fader_down() {
    // The bug this round exists for: a kick pulled down under the mix must still duck a bass keyed to it *before* its fader. The two
    // cases are compared to each other rather than to an absolute level, because a compressor keyed to `SELF` compresses its own
    // (EQ-cut) signal and would make a misleading baseline.
    let post_zero = ducked_peak(
        Ducking {
            fader: 0.0,
            ..Ducking::default()
        },
        16,
    );
    let pre_zero = ducked_peak(
        Ducking {
            fader: 0.0,
            key_pre: true,
            ..Ducking::default()
        },
        16,
    );
    assert!(
        pre_zero < post_zero * 0.9,
        "a pre-fader key ducks with the fader down, and a post-fader one cannot: {pre_zero} against {post_zero}"
    );
}

#[test]
fn the_key_carries_a_muted_source_at_both_taps() {
    // Both key taps are taken before the mute: `PRE` (before the fader) and `POST` (after it) carry a muted source.
    let muted_post = ducked_peak(
        Ducking {
            muted: true,
            ..Ducking::default()
        },
        16,
    );
    let muted_pre = ducked_peak(
        Ducking {
            muted: true,
            key_pre: true,
            ..Ducking::default()
        },
        16,
    );
    let silent = ducked_peak(
        Ducking {
            playing: false,
            ..Ducking::default()
        },
        16,
    );
    assert!(
        muted_pre < silent * 0.9,
        "a muted source still keys pre-fader: {muted_pre} against {silent}"
    );
    assert!(
        muted_post < silent * 0.9,
        "a muted source still keys post-fader: {muted_post} against {silent}"
    );
    assert!(
        (muted_pre - muted_post).abs() < muted_post * 0.1,
        "the mute changes neither tap: {muted_pre} against {muted_post}"
    );
}

#[test]
fn two_duckers_key_one_track_at_their_own_taps() {
    // Two listeners on one source, one keyed pre-fader and one post, in the same render pass: both read the same device's row and take
    // different taps of it, which is why the bus carries two. The source's fader is at zero, so only the pre-fader listener can duck.
    let (pre_peak, post_peak) = two_listener_peaks();
    assert!(
        pre_peak < post_peak * 0.9,
        "the pre-fader listener ducks and the post-fader one does not: {pre_peak} against {post_peak}"
    );
}

/// Three strips: device 1 is the source with its fader down, device 0 listens pre-fader and device 2 post-fader. One pass, two peaks.
fn two_listener_peaks() -> (f32, f32) {
    let rack = rack_of(3);
    rack.set_transport(Transport::Playing);
    let source = Arc::clone(&rack.devices()[1].state);
    source.volume.set(0.0);
    let pre_state = Arc::clone(&rack.devices()[0].state);
    let post_state = Arc::clone(&rack.devices()[2].state);
    for (state, pre) in [(&pre_state, true), (&post_state, false)] {
        state.volume.set(1.0);
        let slot = &state.slots[0];
        slot.set_kind(EffectKind::Compressor);
        slot.set_on(true);
        slot.set_routing(Routing::Insert);
        slot.set_knob(0, 0.9);
        slot.set_knob(1, 1.0);
        slot.set_sidechain(rack.devices()[1].number);
        slot.set_key_pre(pre);
        state.sends[0].set(1.0);
    }
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..8 {
        mixer.render(&mut l, &mut r);
    }
    let (mut pre_peak, mut post_peak) = (0.0f32, 0.0f32);
    for _ in 0..16 {
        mixer.render(&mut l, &mut r);
        pre_peak = pre_peak.max(pre_state.peak.get());
        post_peak = post_peak.max(post_state.peak.get());
    }
    (pre_peak, post_peak)
}

/// The sampler, on the bus: a device nobody has pressed a note on yet is audible the block after its patch arrives, with the
/// patch compiled by the app's own path and never by the test, so it says nothing about the path a `+` click takes — which
/// is where a silent third machine would come from.
///
/// The order is the app's, which is the whole point: the mixer builds its slot the frame the device is added, **before** the
/// frame that knows the sample rate compiles a patch. So the machine opens on a patch with no zones and is silent until the
/// published one reaches it — which is `service_sampler`'s swap, and what this test would catch going missing.
#[test]
fn a_sampler_device_is_audible_the_block_it_is_added() {
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack.add(DeviceKind::Sampler).expect("a sampler fits");
    let state = Arc::clone(&rack.devices()[index].state);
    assert!(
        state.patch().is_none(),
        "a device added from the picker arrives silent: a state cannot decode a WAV"
    );
    // The keyboard, not the sequencer: the note set is the door, and the sampler reads all of it.
    state.notes.press(60);
    state.midi_velocity.store(100, Ordering::Relaxed);

    // The mixer, built while there is no patch — the order the app does it in.
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; 4_096];
    monaural(&mut mixer, &mut out);
    assert!(
        peak_of(&out) < 0.001,
        "nothing is published yet, so there is nothing to hear: {}",
        peak_of(&out)
    );

    // The frame `main` runs: a sampler that has never had a patch is given the first factory one.
    assert!(
        acid_app::sampler_patches::fill_if_silent(
            &state,
            RATE,
            std::path::Path::new(""),
            &mut Vec::new()
        ),
        "the first frame that knows the rate gives a sampler its patch"
    );
    assert!(
        state.patch().is_some(),
        "and the patch is published where the audio thread reads it"
    );

    monaural(&mut mixer, &mut out);
    assert!(
        peak_of(&out) > 0.001,
        "a sampler must be audible on the block its patch arrives: {}",
        peak_of(&out)
    );
}

/// A patch the player brought in is audible the block it is picked — the same order `main` uses, with the folder a
/// document's name resolves through. This is the failure mode Task 6 owns: a pick that publishes a name whose folder the
/// loader cannot find is a patch that never sounds.
#[test]
fn a_user_patch_is_audible_the_block_it_is_picked() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = root.path().join("piano.wav");
    let seconds = 0.6;
    let n = (RATE * seconds) as usize;
    let samples: Vec<f32> = (0..n)
        .map(|i| 0.5 * (core::f32::consts::TAU * 220.0 * i as f32 / RATE).sin())
        .collect();
    std::fs::write(&source, acid_app::wav::encode(&samples, RATE)).expect("a wav the test wrote");
    let imported = acid_app::patch_library::import_sample(
        &source,
        &patches,
        RATE,
        acid_core::sampler::Tone::LAUNCH,
    )
    .expect("an import");

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack.add(DeviceKind::Sampler).expect("a sampler fits");
    let state = Arc::clone(&rack.devices()[index].state);
    state.notes.press(60);
    state.midi_velocity.store(100, Ordering::Relaxed);

    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; 4_096];
    monaural(&mut mixer, &mut out);
    assert!(peak_of(&out) < 0.001, "a fresh sampler is silent");

    // The pick: the card asks for the name, and the frame that knows the rate resolves it through the folder.
    state.set_want_patch(Some(imported.name.clone()));
    let mut problems = Vec::new();
    assert!(
        acid_app::sampler_patches::fill_if_silent(&state, RATE, &patches, &mut problems),
        "a user patch is a name the loader has to resolve"
    );
    assert!(
        problems.is_empty(),
        "a whole patch has nothing to report: {problems:?}"
    );
    assert_eq!(
        state.patch().map(|patch| patch.name.clone()),
        Some(imported.name.clone()),
        "the machine plays the patch the card picked"
    );

    monaural(&mut mixer, &mut out);
    assert!(
        peak_of(&out) > 0.001,
        "a user patch must be audible the block it is picked: {}",
        peak_of(&out)
    );
}

/// A trim reaches the machine through the seam `main` calls: `patch_library::set_region` writes the document and answers
/// the compiled patch, then that patch is published on the device's `SharedState` — the same order the import's
/// `land_import` pins, so the machine plays the new region on the gesture that asked for it.
#[test]
fn a_trimmed_zone_reaches_the_machine() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = root.path().join("piano.wav");
    let samples: Vec<f32> = (0..(RATE * 0.6) as usize)
        .map(|i| 0.5 * (core::f32::consts::TAU * 220.0 * i as f32 / RATE).sin())
        .collect();
    std::fs::write(&source, acid_app::wav::encode(&samples, RATE)).expect("a wav the test wrote");
    let imported = acid_app::patch_library::import_sample(
        &source,
        &patches,
        RATE,
        acid_core::sampler::Tone::LAUNCH,
    )
    .expect("an import");

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack.add(DeviceKind::Sampler).expect("a sampler fits");
    let state = Arc::clone(&rack.devices()[index].state);
    acid_app::sampler_patches::land_import(&state, &imported);
    assert!(state.patch().is_some(), "the imported patch is playing");

    let region = acid_core::sampler::Region {
        start: 0.05 * RATE,
        end: 0.4 * RATE,
        sustain: None,
    };
    let answered = acid_app::patch_library::set_region(&patches, &imported.name, 0, region, RATE)
        .expect("the trim writes");
    state.set_patch(Arc::clone(&answered));

    let published = state.patch().expect("the trimmed patch is published");
    assert_eq!(
        published.zones[0].region, region,
        "the machine plays the new region on the trim's own frame"
    );
    assert!(
        Arc::ptr_eq(&published, &answered),
        "the answered patch is what was published, not a second compile"
    );
}

/// The import notice's words are unchanged — `LOOPED` and `ONE SHOT` — and read from the zone's region, not a bool that
/// could disagree with it.
#[test]
fn the_notice_still_says_looped_or_one_shot() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let held = root.path().join("held.wav");
    let tone: Vec<f32> = (0..(RATE * 0.6) as usize)
        .map(|i| 0.5 * (core::f32::consts::TAU * 220.0 * i as f32 / RATE).sin())
        .collect();
    std::fs::write(&held, acid_app::wav::encode(&tone, RATE)).expect("a wav the test wrote");
    let imported = acid_app::patch_library::import_sample(
        &held,
        &patches,
        RATE,
        acid_core::sampler::Tone::LAUNCH,
    )
    .expect("a held tone imports");
    let words = acid_app::patch_library::import_notice(&imported, false);
    assert!(
        words.contains("LOOPED"),
        "a held tone's notice says LOOPED: {words}"
    );
    let added = acid_app::patch_library::import_notice(&imported, true);
    assert!(
        added.starts_with("ADDED TO"),
        "into an existing patch: {added}"
    );

    let pluck: Vec<f32> = (0..(RATE * 0.4) as usize)
        .map(|i| {
            let t = i as f32 / RATE;
            0.5 * (-8.0 * t).exp() * (core::f32::consts::TAU * 220.0 * t).sin()
        })
        .collect();
    let pluck_path = root.path().join("pluck.wav");
    std::fs::write(&pluck_path, acid_app::wav::encode(&pluck, RATE)).expect("a wav the test wrote");
    let plucked = acid_app::patch_library::import_sample(
        &pluck_path,
        &patches,
        RATE,
        acid_core::sampler::Tone::LAUNCH,
    )
    .expect("a pluck imports");
    let words = acid_app::patch_library::import_notice(&plucked, false);
    assert!(
        words.contains("ONE SHOT"),
        "a decaying pluck's notice says ONE SHOT: {words}"
    );
}

/// The rate-change path `main` runs for kits, for a sampler: the file is decoded again at the device's new rate, so the
/// sample is twice as long in samples and the same pitch in time.
#[test]
fn a_rate_change_recompiles_the_patch() {
    let at_48 = acid_app::sampler_patches::first_patch(48_000.0);
    let at_96 = acid_app::sampler_patches::first_patch(96_000.0);
    let (low, high) = (&at_48.zones[0].sample, &at_96.zones[0].sample);
    let ratio = high.len() as f32 / low.len() as f32;
    assert!(
        (ratio - 2.0).abs() < 0.02,
        "a double-rate decode is twice as many samples, not {ratio} times"
    );
    assert_eq!(
        at_48.zones[0].root_hz, at_96.zones[0].root_hz,
        "the root is the recording's, and a rate is not a pitch"
    );
    // A resampled file crosses zero the same number of times per second, so the pitch is the recording's at both rates.
    let (crossings_48, crossings_96) = (upward_crossings(low), upward_crossings(high));
    let drift = (crossings_96 as f32 - crossings_48 as f32).abs() / crossings_48 as f32;
    assert!(
        drift < 0.02,
        "the pitch must not move with the rate: {crossings_48} crossings at 48 kHz, {crossings_96} at 96"
    );
}

/// How many times a buffer rises through zero: a cheap pitch, enough to tell one note from another.
fn upward_crossings(block: &[f32]) -> usize {
    block
        .windows(2)
        .filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0)
        .count()
}

/// `PAN` is the one LFO destination the machine cannot apply — it is the mixer's stage — so the proof is the two channels
/// rather than one machine's output: a sine routed at the pan swings the image both ways inside half a second.
#[test]
fn a_pan_routed_lfo_moves_the_sampler_across_the_bus() {
    use acid_core::lfo::{Dest, Setting, Shape};

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack.add(DeviceKind::Sampler).expect("a sampler fits");
    let state = Arc::clone(&rack.devices()[index].state);
    assert!(
        acid_app::sampler_patches::fill_if_silent(
            &state,
            RATE,
            std::path::Path::new(""),
            &mut Vec::new()
        ),
        "the sampler needs its patch to have something to sweep"
    );
    // Panned by nobody by hand: the image is the LFO's alone, so what moves it is the wiring under test.
    state.pan.set(0.0);
    // A note low enough that its recording outlasts the window — at C3 the 110 Hz file plays at about 1.2x — and a long
    // decay, so the voice is still sounding while the LFO swings.
    state.decay.set(1.0);
    state.notes.press(48);
    state.set_lfo(
        0,
        Setting {
            // The fast end of the `RATE` knob: a full swing inside the fraction of a second this window is, because the
            // recording is 0.6 s long and a struck voice has run out by then.
            rate: 1.0,
            shape: Shape::Sine,
            dest: Dest::Pan,
            depth: 1.0,
            retrigger: 0,
            on: true,
        },
    );

    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut left, mut right) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    let (mut leftmost, mut rightmost) = (0.0f32, 0.0f32);
    for _ in 0..40 {
        mixer.render(&mut left, &mut right);
        let (l, r) = (peak_of(&left), peak_of(&right));
        if l + r < 0.001 {
            continue;
        }
        // −1 is hard left, +1 hard right: where the block sits in the image.
        let position = (r - l) / (r + l);
        leftmost = leftmost.min(position);
        rightmost = rightmost.max(position);
    }
    assert!(
        leftmost < -0.2 && rightmost > 0.2,
        "a pan LFO must swing the image both ways: {leftmost} to {rightmost}"
    );
}

#[test]
fn a_renamed_patch_follows_every_device_that_named_it() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = root.path().join("piano.wav");
    let samples: Vec<f32> = (0..(RATE * 0.6) as usize)
        .map(|i| 0.5 * (core::f32::consts::TAU * 220.0 * i as f32 / RATE).sin())
        .collect();
    std::fs::write(&source, acid_app::wav::encode(&samples, RATE)).expect("a wav the test wrote");
    let imported = acid_app::patch_library::import_sample(
        &source,
        &patches,
        RATE,
        acid_core::sampler::Tone::LAUNCH,
    )
    .expect("an import");

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let first = rack.add(DeviceKind::Sampler).expect("a sampler fits");
    let second = rack
        .add(DeviceKind::Sampler)
        .expect("a second sampler fits");
    let unrelated = rack.add(DeviceKind::Sampler).expect("a third sampler fits");
    let (a, b, c) = (
        Arc::clone(&rack.devices()[first].state),
        Arc::clone(&rack.devices()[second].state),
        Arc::clone(&rack.devices()[unrelated].state),
    );
    acid_app::sampler_patches::land_import(&a, &imported);
    acid_app::sampler_patches::land_import(&b, &imported);
    c.set_want_patch(Some("OTHER".to_string()));
    c.set_patch(Arc::new(acid_core::sampler::Patch {
        name: "OTHER".to_string(),
        zones: Vec::new(),
        launch: acid_core::sampler::Tone::LAUNCH,
    }));

    let renamed =
        acid_app::patch_library::rename_patch(&patches, &imported.name, "Electric Piano", RATE)
            .expect("the rename lands");
    let touched = acid_app::sampler_patches::land_rename(
        &rack,
        DeviceKind::Sampler,
        &imported.name,
        &renamed,
    );
    assert_eq!(touched, 2, "both devices naming the old patch follow it");
    for (device, state) in [("first", &a), ("second", &b)] {
        assert_eq!(
            state.want_patch(),
            Some("ELECTRIC PIANO".to_string()),
            "{device} keeps naming the renamed patch"
        );
        let published = state.patch().expect("a patch is published");
        assert_eq!(published.name, "ELECTRIC PIANO");
        assert!(
            Arc::ptr_eq(&published, &renamed.patch),
            "{device} plays the answered patch, not a second compile"
        );
    }
    assert_eq!(c.want_patch(), Some("OTHER".to_string()));
    assert_eq!(
        c.patch().map(|patch| patch.name.clone()),
        Some("OTHER".to_string())
    );
}

#[test]
fn a_zone_edit_reaches_the_selected_machine() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = root.path().join("piano.wav");
    let samples: Vec<f32> = (0..(RATE * 0.6) as usize)
        .map(|i| 0.5 * (core::f32::consts::TAU * 220.0 * i as f32 / RATE).sin())
        .collect();
    std::fs::write(&source, acid_app::wav::encode(&samples, RATE)).expect("a wav the test wrote");
    let imported = acid_app::patch_library::import_sample(
        &source,
        &patches,
        RATE,
        acid_core::sampler::Tone::LAUNCH,
    )
    .expect("an import");

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack.add(DeviceKind::Sampler).expect("a sampler fits");
    let state = Arc::clone(&rack.devices()[index].state);
    acid_app::sampler_patches::land_import(&state, &imported);

    let answered = acid_app::patch_library::set_zone_root(&patches, &imported.name, 0, 330.0, RATE)
        .expect("a root edit writes");
    state.set_patch(Arc::clone(&answered));
    let published = state.patch().expect("the edited patch is published");
    assert!(
        (published.zones[0].root_hz - 330.0).abs() < 0.01,
        "the machine plays the edited root: {}",
        published.zones[0].root_hz
    );
    assert!(
        Arc::ptr_eq(&published, &answered),
        "the answered patch is what was published, not a second compile"
    );
    // The request catalogue carries the edit's shape for the panel's own mapping.
    let _ = acid_app::device::Request::SetZoneRange {
        zone: 0,
        edge: acid_app::patch_library::RangeEdge::High,
        key: Some(60),
    };
    let _ = acid_app::device::Request::SetZoneRoot {
        zone: 0,
        root_hz: 330.0,
    };
    let _ = acid_app::device::Request::SetZoneLevel {
        zone: 0,
        level: 0.5,
    };
    let _ = acid_app::device::Request::RemoveZone { zone: 0 };
    let _ = acid_app::device::Request::RenamePatch {
        old: "PIANO".to_string(),
        typed: "ELECTRIC PIANO".to_string(),
    };
}

/// A rename on one kind's folder leaves the other kind's same-named copy and its devices untouched.
#[test]
fn renaming_a_sampler_patch_leaves_a_polysampler_copy_untouched() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let sampler_dir =
        acid_app::patch_library::kind_dir(&patches, DeviceKind::Sampler).expect("a sampler folder");
    let poly_dir = acid_app::patch_library::kind_dir(&patches, DeviceKind::PolySampler)
        .expect("a polysampler folder");
    let source = root.path().join("piano.wav");
    let samples: Vec<f32> = (0..(RATE * 0.6) as usize)
        .map(|i| 0.5 * (core::f32::consts::TAU * 220.0 * i as f32 / RATE).sin())
        .collect();
    std::fs::write(&source, acid_app::wav::encode(&samples, RATE)).expect("a wav the test wrote");
    let imported = acid_app::patch_library::import_sample(
        &source,
        &sampler_dir,
        RATE,
        acid_core::sampler::Tone::LAUNCH,
    )
    .expect("a sampler import");
    assert_eq!(imported.name, "PIANO");
    acid_app::patch_library::ensure_patch(&patches, &poly_dir, &imported.name)
        .expect("the polysampler copy lands");

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let sampler = rack.add(DeviceKind::Sampler).expect("a sampler fits");
    let poly = rack
        .add(DeviceKind::PolySampler)
        .expect("a polysampler fits");
    let (s, p) = (
        Arc::clone(&rack.devices()[sampler].state),
        Arc::clone(&rack.devices()[poly].state),
    );
    acid_app::sampler_patches::land_import(&s, &imported);
    let poly_load = acid_app::patch_library::load_patch(&poly_dir, &imported.name, RATE)
        .expect("the polysampler copy loads");
    p.set_want_patch(Some(imported.name.clone()));
    p.set_patch(Arc::new(poly_load.patch));

    let renamed =
        acid_app::patch_library::rename_patch(&sampler_dir, &imported.name, "Electric Piano", RATE)
            .expect("the sampler rename lands");
    let touched = acid_app::sampler_patches::land_rename(
        &rack,
        DeviceKind::Sampler,
        &imported.name,
        &renamed,
    );
    assert_eq!(touched, 1, "only the sampler device follows the rename");
    assert_eq!(s.want_patch(), Some("ELECTRIC PIANO".to_string()));
    assert_eq!(s.patch().expect("a patch").name, "ELECTRIC PIANO");
    assert_eq!(p.want_patch(), Some("PIANO".to_string()));
    assert_eq!(p.patch().expect("a patch").name, "PIANO");
    assert!(
        poly_dir.join("PIANO").join("patch.json").is_file(),
        "the polysampler's copy is untouched"
    );
}

/// A draft edit reaches the machine without writing: the answered compiled patch is published on the device's
/// `SharedState` (same `Arc`), the voice sounds it, and `patch.json` on disk is byte-identical.
#[test]
fn a_draft_edit_reaches_the_machine_without_writing() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = root.path().join("piano.wav");
    let samples: Vec<f32> = (0..(RATE * 0.6) as usize)
        .map(|i| 0.5 * (core::f32::consts::TAU * 220.0 * i as f32 / RATE).sin())
        .collect();
    std::fs::write(&source, acid_app::wav::encode(&samples, RATE)).expect("a wav the test wrote");
    let imported = acid_app::patch_library::import_sample(
        &source,
        &patches,
        RATE,
        acid_core::sampler::Tone::LAUNCH,
    )
    .expect("an import");
    let folder = patches.join(&imported.name);
    let before = std::fs::read(folder.join("patch.json")).expect("the document");

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let index = rack.add(DeviceKind::Sampler).expect("a sampler fits");
    let state = Arc::clone(&rack.devices()[index].state);
    acid_app::sampler_patches::land_import(&state, &imported);

    let (mut draft, original) =
        acid_app::patch_library::open_draft(&patches, &imported.name, RATE).expect("a draft opens");
    assert!((original.zones[0].root_hz - imported.patch.zones[0].root_hz).abs() < 0.01);

    let answered = acid_app::patch_library::draft_set_zone_root(&mut draft, 0, 330.0, RATE)
        .expect("a draft root move");
    state.set_patch(Arc::clone(&answered));
    let published = state.patch().expect("a patch is published");
    assert!(
        (published.zones[0].root_hz - 330.0).abs() < 0.01,
        "the machine plays the edited root: {}",
        published.zones[0].root_hz
    );
    assert!(
        Arc::ptr_eq(&published, &answered),
        "the answered draft patch is what was published, not a second compile"
    );
    assert_eq!(
        std::fs::read(folder.join("patch.json")).expect("the document"),
        before,
        "a draft edit writes no document"
    );

    // The existing keyboard/MIDI note path sounds the published draft with no audio-path change.
    state.notes.press(60);
    state.midi_velocity.store(100, Ordering::Relaxed);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; 4_096];
    monaural(&mut mixer, &mut out);
    assert!(
        peak_of(&out) > 0.001,
        "the published draft is what the voice sounds: {}",
        peak_of(&out)
    );

    let _ = acid_app::device::Request::SavePatch;
    let _ = acid_app::device::Request::CancelPatch;
}

/// A draft rename waits for save, then the saved patch lands with its folder and `land_rename` follows every device
/// that named the old patch.
#[test]
fn a_saved_draft_rename_follows_every_device_that_named_the_patch() {
    let root = tempfile::tempdir().expect("a scratch directory");
    let patches = root.path().join("patches");
    let source = root.path().join("piano.wav");
    let samples: Vec<f32> = (0..(RATE * 0.6) as usize)
        .map(|i| 0.5 * (core::f32::consts::TAU * 220.0 * i as f32 / RATE).sin())
        .collect();
    std::fs::write(&source, acid_app::wav::encode(&samples, RATE)).expect("a wav the test wrote");
    let imported = acid_app::patch_library::import_sample(
        &source,
        &patches,
        RATE,
        acid_core::sampler::Tone::LAUNCH,
    )
    .expect("an import");

    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let first = rack.add(DeviceKind::Sampler).expect("a sampler fits");
    let second = rack
        .add(DeviceKind::Sampler)
        .expect("a second sampler fits");
    let (a, b) = (
        Arc::clone(&rack.devices()[first].state),
        Arc::clone(&rack.devices()[second].state),
    );
    acid_app::sampler_patches::land_import(&a, &imported);
    acid_app::sampler_patches::land_import(&b, &imported);

    let (mut draft, _) =
        acid_app::patch_library::open_draft(&patches, &imported.name, RATE).expect("a draft opens");
    let provisional = acid_app::patch_library::draft_rename(&mut draft, &patches, "Electric Piano")
        .expect("the draft rename folds");
    assert_eq!(provisional, "ELECTRIC PIANO");
    assert!(
        patches.join(&imported.name).join("patch.json").is_file(),
        "the folder still has its old name before save"
    );
    assert!(
        !patches.join("ELECTRIC PIANO").exists(),
        "the folder has not moved before save"
    );

    let saved =
        acid_app::patch_library::save_draft(&mut draft, &patches, RATE).expect("the draft saves");
    assert_eq!(saved.old, imported.name);
    assert_eq!(saved.name, "ELECTRIC PIANO");
    let renamed = acid_app::patch_library::RenamedPatch {
        name: saved.name.clone(),
        patch: Arc::clone(&saved.patch),
    };
    let touched =
        acid_app::sampler_patches::land_rename(&rack, DeviceKind::Sampler, &saved.old, &renamed);
    assert_eq!(
        touched, 2,
        "both devices naming the old patch follow the saved rename"
    );
    for (label, state) in [("first", &a), ("second", &b)] {
        assert_eq!(
            state.want_patch(),
            Some("ELECTRIC PIANO".to_string()),
            "{label} keeps naming the renamed patch"
        );
        let published = state.patch().expect("a patch is published");
        assert_eq!(published.name, "ELECTRIC PIANO");
        assert!(
            Arc::ptr_eq(&published, &saved.patch),
            "{label} plays the saved patch, not a second compile"
        );
    }
    assert!(
        !patches.join(&imported.name).exists(),
        "the old folder is gone"
    );
    let folder = patches.join("ELECTRIC PIANO");
    let document: acid_app::patch_library::SavedPatch =
        serde_json::from_slice(&std::fs::read(folder.join("patch.json")).expect("the document"))
            .expect("json");
    assert_eq!(document.name, "ELECTRIC PIANO");
    let loaded = acid_app::patch_library::load_patch(&patches, "ELECTRIC PIANO", RATE)
        .expect("the moved patch loads");
    assert_eq!(loaded.patch.name, "ELECTRIC PIANO");
    assert!(!loaded.patch.zones[0].sample.is_empty());
}

#[test]
fn a_midi_track_slot_is_transparent_to_audio_and_leaves_the_audio_slot_working() {
    fn render_with(slot0: Option<EffectKind>, slot1: Option<EffectKind>, send1: f32) -> Vec<f32> {
        let rack = rack_of(1);
        let state = Arc::clone(&rack.device().state);
        state.volume.set(1.0);
        state.tempo_bpm.set(120.0);
        state.set_pattern(Arc::new(Pattern::from_steps([Step::note(Pitch::A, 1); 16])));
        if let Some(kind) = slot0 {
            state.slots[0].set_kind(kind);
            state.slots[0].set_on(true);
            state.slots[0].set_knob(0, 0.8);
            state.sends[0].set(1.0);
        }
        if let Some(kind) = slot1 {
            state.slots[1].set_kind(kind);
            state.slots[1].set_on(true);
            state.sends[1].set(send1);
        }
        let global = rack.global_arc();
        global.slots[0].set_on(true);
        global.slots[0].set_knob(0, 0.9);
        state.global_sends[0].set(1.0);
        rack.set_transport(Transport::Playing);
        const BLOCK: usize = 512;
        let mut mixer = Mixer::new(RATE, BLOCK, rack.bus(), false);
        let mut left = vec![0.0f32; BLOCK];
        let mut out = Vec::new();
        for _ in 0..8 {
            monaural(&mut mixer, &mut left);
            out.extend_from_slice(&left);
        }
        out
    }

    let dry = render_with(None, None, 0.0);
    let midi_low = render_with(Some(EffectKind::Drive), Some(EffectKind::MidiDelay), 0.0);
    let midi_high = render_with(Some(EffectKind::Drive), Some(EffectKind::MidiDelay), 1.0);
    let midi_no_audio = render_with(None, Some(EffectKind::MidiDelay), 1.0);

    let audio_diff = midi_low
        .iter()
        .zip(&midi_no_audio)
        .fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
    assert!(
        audio_diff > 1e-4,
        "the audio slot must still process beside a MIDI slot: {audio_diff}"
    );
    let plain_diff = dry
        .iter()
        .zip(&midi_low)
        .fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
    assert!(plain_diff > 1e-4, "the MIDI slot does act on notes");
    assert_eq!(
        midi_low, midi_high,
        "the MIDI slot's TRK send has no audio path"
    );
}

#[test]
fn muting_a_track_keeps_its_midi_effects_running_for_the_unmute() {
    let build = || {
        let rack = rack_of(1);
        let state = Arc::clone(&rack.device().state);
        state.volume.set(1.0);
        state.tempo_bpm.set(120.0);
        let mut steps = [Step::rest(); PATTERN_SLOTS];
        steps[0] = Step::note(Pitch::A, 1);
        state.set_pattern(Arc::new(Pattern::from_steps(steps)));
        state.slots[0].set_kind(EffectKind::MidiDelay);
        state.slots[0].set_on(true);
        state.slots[0].set_knob(
            0,
            acid_core::delay::position_of(
                acid_core::delay::Division::Sixteenth,
                &acid_core::delay::Division::ALL,
            ),
        );
        state.slots[0].set_knob(1, 0.8);
        state.slots[0].set_knob(2, 0.5);
        rack.set_transport(Transport::Playing);
        rack
    };
    let audible = build();
    let muted_rack = build();
    muted_rack.devices()[0].state.set_mute(true);
    const BLOCK: usize = 512;
    let mut audible_mixer = Mixer::new(RATE, BLOCK, audible.bus(), false);
    let mut muted_mixer = Mixer::new(RATE, BLOCK, muted_rack.bus(), false);
    let mut a = vec![0.0f32; BLOCK];
    let mut m = vec![0.0f32; BLOCK];
    let mut audible_out = Vec::new();
    let mut muted_out = Vec::new();
    for _ in 0..6 {
        monaural(&mut audible_mixer, &mut a);
        audible_out.extend_from_slice(&a);
        monaural(&mut muted_mixer, &mut m);
        muted_out.extend_from_slice(&m);
    }
    muted_rack.devices()[0].state.set_mute(false);
    for _ in 0..8 {
        monaural(&mut audible_mixer, &mut a);
        audible_out.extend_from_slice(&a);
        monaural(&mut muted_mixer, &mut m);
        muted_out.extend_from_slice(&m);
    }
    assert_eq!(
        audible.devices()[0].state.position.load(Ordering::Relaxed),
        muted_rack.devices()[0]
            .state
            .position
            .load(Ordering::Relaxed),
        "the muted track kept its clock running"
    );
    let heard = peak_of(&muted_out[6_300..7_100]);
    let twin = peak_of(&audible_out[6_300..7_100]);
    assert!(
        heard > 0.002 && twin > 0.002,
        "the delay echo rejoined after unmute: muted {heard}, audible {twin}"
    );
    assert!(
        (heard - twin).abs() < twin * 0.5 + 1e-4,
        "unmuting rejoins the running delay: muted {heard}, audible {twin}"
    );
}

/// A rack of one acid strip playing a continuous line at 120 BPM, with slot 0 a `PUMP` inserted or sent, rendered for
/// `blocks` blocks of 512 samples. The strip's fader is low enough that the master ceiling never engages, so a ratio of two
/// renders is the pump's own gain.
fn render_pump(
    settings: [f32; 3],
    on: bool,
    routing: Routing,
    sidechain: usize,
    blocks: usize,
) -> Vec<f32> {
    let rack = rack_of(1);
    let state = Arc::clone(&rack.device().state);
    state.volume.set(0.25);
    state.tempo_bpm.set(120.0);
    state.set_pattern(Arc::new(Pattern::from_steps([Step::note(Pitch::A, 1); 16])));
    let slot = &state.slots[0];
    slot.set_kind(EffectKind::Pump);
    slot.set_on(on);
    slot.set_routing(routing);
    for (index, value) in settings.iter().enumerate() {
        slot.set_knob(index, *value);
    }
    slot.set_sidechain(sidechain);
    state.sends[0].set(1.0);
    rack.set_transport(Transport::Playing);
    const BLOCK: usize = 512;
    let mut mixer = Mixer::new(RATE, BLOCK, rack.bus(), false);
    let mut left = vec![0.0f32; BLOCK];
    let mut right = vec![0.0f32; BLOCK];
    let mut out = Vec::with_capacity(BLOCK * blocks);
    for _ in 0..blocks {
        mixer.render(&mut left, &mut right);
        out.extend_from_slice(&left);
    }
    out
}

/// The wet/dry ratio at the sample closest to `target_phase` (wrapping the beat) in the second beat of a render, where the
/// machine's own signal is already sounding and its level is above the noise floor.
fn ratio_near(dry: &[f32], wet: &[f32], target_phase: f64) -> f32 {
    let step = 120.0 / 60.0 / RATE as f64;
    let mut best: Option<(f64, f32)> = None;
    for i in 24_000..dry.len().min(wet.len()) {
        let phase = (i as f64 * step) % 1.0;
        let distance = (phase - target_phase)
            .abs()
            .min(1.0 - (phase - target_phase).abs());
        if dry[i].abs() < 1e-4 {
            continue;
        }
        if best.is_none_or(|(found, _)| distance < found) {
            best = Some((distance, wet[i] / dry[i]));
        }
    }
    best.expect("a sounding sample near the target phase").1
}

#[test]
fn a_pump_ducks_the_downbeat_and_recovers_across_the_beat() {
    let settings = [1.0, 0.0, 0.5];
    let dry = render_pump(settings, false, Routing::Insert, 0, 100);
    let wet = render_pump(settings, true, Routing::Insert, 0, 100);
    let trough = ratio_near(&dry, &wet, 0.02);
    let half = ratio_near(&dry, &wet, 0.5);
    let late = ratio_near(&dry, &wet, 0.98);
    assert!(
        trough < 0.1,
        "the downbeat is the trough at the default offset: {trough}"
    );
    assert!(
        half > 0.7 && half < 0.85,
        "the half-beat is partway back up: {half}"
    );
    assert!(late > 0.95, "the next beat is the peak: {late}");
}

#[test]
fn pump_offset_moves_the_duck_around_the_beat() {
    let dry = render_pump([1.0, 0.0, 0.5], false, Routing::Insert, 0, 100);
    let at_zero = render_pump([1.0, 0.0, 0.5], true, Routing::Insert, 0, 100);
    assert!(
        ratio_near(&dry, &at_zero, 0.02) < 0.1,
        "offset 0 ducks just after the downbeat"
    );
    assert!(
        ratio_near(&dry, &at_zero, 0.98) > 0.95,
        "and is recovered before the next beat"
    );

    let dry = render_pump([1.0, 1.0, 0.5], false, Routing::Insert, 0, 100);
    let at_one = render_pump([1.0, 1.0, 0.5], true, Routing::Insert, 0, 100);
    assert!(
        ratio_near(&dry, &at_one, 0.02) < 0.1,
        "offset 1 wraps to the downbeat"
    );
    assert!(
        ratio_near(&dry, &at_one, 0.98) > 0.95,
        "and recovers before the next beat"
    );

    let dry = render_pump([1.0, 0.25, 0.5], false, Routing::Insert, 0, 100);
    let at_quarter = render_pump([1.0, 0.25, 0.5], true, Routing::Insert, 0, 100);
    assert!(
        ratio_near(&dry, &at_quarter, 0.27) < 0.1,
        "a quarter offset ducks just after the quarter beat"
    );
    assert!(
        ratio_near(&dry, &at_quarter, 0.24) > 0.95,
        "and is recovered just before it"
    );
}

#[test]
fn a_tempo_lane_reaches_slot_effects_rack_effects_and_the_pump_through_the_mixer() {
    // A lane-driven Song render at manual 120 must match the same rack rendered manually at the lane's 240 BPM: the
    // renderer, both strip effects, the rack effects and the pump clock all read the one effective block BPM.
    let render = |manual_bpm: f32, with_lane: bool| -> Vec<f32> {
        let pattern = Pattern::from_steps_in(Grid::Sixteenth, [Step::note(Pitch::A, 1); 16]);
        let mut rack = rack_of(1);
        let state = Arc::clone(&rack.device().state);
        state.volume.set(0.25);
        state.tempo_bpm.set(manual_bpm);
        state.set_pattern(Arc::new(pattern));
        state.slots[0].set_kind(EffectKind::Pump);
        state.slots[0].set_on(true);
        state.slots[0].set_routing(Routing::Insert);
        state.slots[0].set_knob(0, 1.0);
        state.slots[0].set_knob(1, 0.0);
        state.slots[0].set_knob(2, 0.5);
        state.sends[0].set(1.0);
        state.slots[1].set_kind(EffectKind::Delay);
        state.slots[1].set_on(true);
        state.slots[1].set_knob(1, 0.2);
        state.sends[1].set(1.0);
        state.global_sends[1].set(1.0);
        let global = rack.global_arc();
        global.slots[1].set_on(true);
        global.slots[1].set_knob(1, 0.2);
        let mut arrangement = Arrangement::default();
        for bar in 0..4 {
            assert!(arrangement.place_bank(1, bar, PatternBank::id_of(0)));
        }
        if with_lane {
            let mut lane = AutomationLane::new(AutomationTarget::Tempo);
            automation::set_point(
                &mut lane.points,
                0,
                automation::tempo_to_lane(240.0),
                Curve::Hold,
            );
            arrangement.rack_automation.push(lane);
        }
        *rack.arrangement_mut() = arrangement;
        let mut sync = SongSync::new();
        sync.mark_dirty();
        sync.sync(&rack);
        let runtime = rack.song_runtime_arc();
        runtime.set_source(PlaybackSource::Song);
        runtime.publish_playhead(0);
        rack.set_transport(Transport::Playing);
        let mut mixer = Mixer::new(RATE, 512, rack.bus(), false);
        let mut left = vec![0.0f32; 512];
        let mut right = vec![0.0f32; 512];
        let mut out = Vec::with_capacity(20_000);
        while out.len() < 20_000 {
            mixer.render(&mut left, &mut right);
            out.extend_from_slice(&left);
        }
        out.truncate(20_000);
        out
    };
    let lane = render(120.0, true);
    let manual_fast = render(240.0, false);
    let manual_slow = render(120.0, false);
    let energy: f32 = lane.iter().map(|sample| sample * sample).sum();
    assert!(energy > 1e-4, "the compared render is not silent: {energy}");
    let max_diff = |other: &[f32]| -> f32 {
        lane.iter()
            .zip(other)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max)
    };
    assert!(
        max_diff(&manual_slow) > 1e-2,
        "the lane's 240 BPM changes the mix against manual 120: {}",
        max_diff(&manual_slow)
    );
    assert!(
        max_diff(&manual_fast) < 1e-3,
        "the lane-driven mix matches a manual 240 BPM render: {}",
        max_diff(&manual_fast)
    );
}

#[test]
fn pump_makeup_scales_the_output() {
    for (makeup, expected) in [
        (0.0f32, 10.0f32.powf(-12.0 / 20.0)),
        (0.5, 1.0),
        (1.0, 10.0f32.powf(12.0 / 20.0)),
    ] {
        let settings = [0.0, 0.0, makeup];
        let dry = render_pump(settings, false, Routing::Insert, 0, 100);
        let wet = render_pump(settings, true, Routing::Insert, 0, 100);
        let ratio = ratio_near(&dry, &wet, 0.25);
        assert!(
            (ratio - expected).abs() < expected * 0.02,
            "makeup {makeup}: {ratio} against {expected}"
        );
    }
}

#[test]
fn pump_bypasses_when_off_and_works_sent_and_inserted() {
    let settings = [1.0, 0.0, 0.5];
    // Slot on=false is a bypass in the mixer: the strip passes untouched, exactly as with any other kind switched off.
    let render = |kind: EffectKind, on: bool, routing: Routing| -> Vec<f32> {
        let rack = rack_of(1);
        let state = Arc::clone(&rack.device().state);
        state.volume.set(0.25);
        state.tempo_bpm.set(120.0);
        state.set_pattern(Arc::new(Pattern::from_steps([Step::note(Pitch::A, 1); 16])));
        let slot = &state.slots[0];
        slot.set_kind(kind);
        slot.set_on(on);
        slot.set_routing(routing);
        for (index, value) in settings.iter().enumerate() {
            slot.set_knob(index, *value);
        }
        state.sends[0].set(1.0);
        rack.set_transport(Transport::Playing);
        const BLOCK: usize = 512;
        let mut mixer = Mixer::new(RATE, BLOCK, rack.bus(), false);
        let mut left = vec![0.0f32; BLOCK];
        let mut right = vec![0.0f32; BLOCK];
        let mut out = Vec::with_capacity(BLOCK * 100);
        for _ in 0..100 {
            mixer.render(&mut left, &mut right);
            out.extend_from_slice(&left);
        }
        out
    };
    let bypassed = render(EffectKind::Pump, false, Routing::Insert);
    let reference = render(EffectKind::Reverb, false, Routing::Insert);
    assert_eq!(
        bypassed, reference,
        "a pump switched off is the bypass every other kind is"
    );
    let on = render(EffectKind::Pump, true, Routing::Insert);
    let diff = bypassed
        .iter()
        .zip(&on)
        .fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
    assert!(diff > 1e-3, "a pump switched on acts on the strip: {diff}");

    // A track pump is a channel duck whatever routing byte the slot carries, so the SEND path ducks the strip itself too.
    let sent_dry = render_pump(settings, false, Routing::Send, 0, 100);
    let sent_wet = render_pump(settings, true, Routing::Send, 0, 100);
    let trough = ratio_near(&sent_dry, &sent_wet, 0.02);
    let late = ratio_near(&sent_dry, &sent_wet, 0.98);
    assert!(
        trough < 0.1,
        "a pump in a SEND slot ducks the strip at the downbeat: {trough}"
    );
    assert!(late > 0.95, "and recovers before the next beat: {late}");
}

#[test]
fn pump_ignores_sidechain_bytes() {
    let settings = [1.0, 0.0, 0.5];
    let build = |sidechain: usize| -> Vec<f32> {
        let rack = rack_of(2);
        let state = Arc::clone(&rack.devices()[0].state);
        state.volume.set(0.25);
        state.tempo_bpm.set(120.0);
        state.set_pattern(Arc::new(Pattern::from_steps([Step::note(Pitch::A, 1); 16])));
        let slot = &state.slots[0];
        slot.set_kind(EffectKind::Pump);
        slot.set_on(true);
        slot.set_routing(Routing::Insert);
        for (index, value) in settings.iter().enumerate() {
            slot.set_knob(index, *value);
        }
        slot.set_sidechain(sidechain);
        state.sends[0].set(1.0);
        rack.set_transport(Transport::Playing);
        const BLOCK: usize = 512;
        let mut mixer = Mixer::new(RATE, BLOCK, rack.bus(), false);
        let mut left = vec![0.0f32; BLOCK];
        let mut right = vec![0.0f32; BLOCK];
        let mut out = Vec::with_capacity(BLOCK * 16);
        for _ in 0..16 {
            mixer.render(&mut left, &mut right);
            out.extend_from_slice(&left);
        }
        out
    };
    let self_keyed = build(0);
    let keyed_to_other = build(2);
    let keyed_to_nowhere = build(9);
    assert_eq!(self_keyed, keyed_to_other);
    assert_eq!(self_keyed, keyed_to_nowhere);
}

#[test]
fn pump_restarts_at_the_downbeat_on_a_transport_start() {
    let settings = [1.0, 0.0, 0.5];
    let build = |on: bool| {
        let rack = rack_of(1);
        let state = Arc::clone(&rack.device().state);
        state.volume.set(0.25);
        state.tempo_bpm.set(120.0);
        state.set_pattern(Arc::new(Pattern::from_steps([Step::note(Pitch::A, 1); 16])));
        let slot = &state.slots[0];
        slot.set_kind(EffectKind::Pump);
        slot.set_on(on);
        slot.set_routing(Routing::Insert);
        for (index, value) in settings.iter().enumerate() {
            slot.set_knob(index, *value);
        }
        state.sends[0].set(1.0);
        rack.set_transport(Transport::Playing);
        rack
    };
    let dry_rack = build(false);
    let wet_rack = build(true);
    const BLOCK: usize = 512;
    let mut dry_mixer = Mixer::new(RATE, BLOCK, dry_rack.bus(), false);
    let mut wet_mixer = Mixer::new(RATE, BLOCK, wet_rack.bus(), false);
    let mut dry = vec![0.0f32; BLOCK];
    let mut wet = vec![0.0f32; BLOCK];
    let mut right = vec![0.0f32; BLOCK];
    // Play far enough to move the pump off the downbeat: one and a half beats.
    for _ in 0..71 {
        dry_mixer.render(&mut dry, &mut right);
        wet_mixer.render(&mut wet, &mut right);
    }
    // Stop: the phase holds, and the transport's next start is a fresh downbeat.
    dry_rack.set_transport(Transport::Stopped);
    wet_rack.set_transport(Transport::Stopped);
    for _ in 0..4 {
        dry_mixer.render(&mut dry, &mut right);
        wet_mixer.render(&mut wet, &mut right);
    }
    dry_rack.set_transport(Transport::Playing);
    wet_rack.set_transport(Transport::Playing);
    let mut dry_out = Vec::new();
    let mut wet_out = Vec::new();
    for _ in 0..2 {
        dry_mixer.render(&mut dry, &mut right);
        wet_mixer.render(&mut wet, &mut right);
        dry_out.extend_from_slice(&dry);
        wet_out.extend_from_slice(&wet);
    }
    // The restarted transport begins on the downbeat, where the default duck is just after its short attack.
    let step = 120.0 / 60.0 / RATE as f64;
    let target = 0.02_f64;
    let distance = |i: usize| {
        let phase = (i as f64 * step) % 1.0;
        (phase - target).abs().min(1.0 - (phase - target).abs())
    };
    let ratio = dry_out
        .iter()
        .zip(&wet_out)
        .enumerate()
        .filter(|(_, (d, _))| d.abs() > 1e-4)
        .min_by(|(ia, _), (ib, _)| distance(*ia).total_cmp(&distance(*ib)))
        .map(|(_, (d, w))| w / d)
        .expect("the restarted line sounds");
    assert!(
        ratio < 0.2,
        "the restart begins at the downbeat trough: {ratio}"
    );
}

/// A rack with a `PUMP` in the shared rack slot 0, fed by a strip's global send, rendered with the slot on or off. The
/// ratio of a sample in the second beat is the pump's return against the strip's dry.
fn render_rack_pump(on: bool) -> Vec<f32> {
    let rack = rack_of(1);
    let state = Arc::clone(&rack.device().state);
    state.volume.set(0.25);
    state.tempo_bpm.set(120.0);
    state.set_pattern(Arc::new(Pattern::from_steps([Step::note(Pitch::A, 1); 16])));
    state.global_sends[0].set(1.0);
    let global = rack.global_arc();
    global.slots[0].set_kind(EffectKind::Pump);
    global.slots[0].set_on(on);
    for (index, value) in [1.0f32, 0.0, 0.5].into_iter().enumerate() {
        global.slots[0].set_knob(index, value);
    }
    rack.set_transport(Transport::Playing);
    const BLOCK: usize = 512;
    let mut mixer = Mixer::new(RATE, BLOCK, rack.bus(), false);
    let mut left = vec![0.0f32; BLOCK];
    let mut right = vec![0.0f32; BLOCK];
    let mut out = Vec::with_capacity(BLOCK * 100);
    for _ in 0..100 {
        mixer.render(&mut left, &mut right);
        out.extend_from_slice(&left);
    }
    out
}

#[test]
fn a_pump_in_a_send_slot_ducks_the_strip_itself() {
    // A track slot still carrying the default `SEND` routing and `TRK` at 1: a parallel return beside the dry cannot duck
    // the strip, so a track pump must play inserted whatever the routing byte says.
    let settings = [1.0, 0.0, 0.5];
    let dry = render_pump(settings, false, Routing::Send, 0, 100);
    let wet = render_pump(settings, true, Routing::Send, 0, 100);
    let trough = ratio_near(&dry, &wet, 0.02);
    let late = ratio_near(&dry, &wet, 0.98);
    assert!(
        trough < 0.1,
        "a pump in a SEND slot must duck the strip itself: {trough}"
    );
    assert!(late > 0.95, "and recover before the next beat: {late}");
}

#[test]
fn a_rack_pump_follows_the_same_beat_clock() {
    let dry = render_rack_pump(false);
    let wet = render_rack_pump(true);
    let trough = ratio_near(&dry, &wet, 0.02);
    let late = ratio_near(&dry, &wet, 0.98);
    assert!(
        (1.0..1.15).contains(&trough),
        "the rack pump ducks its return at the downbeat: {trough}"
    );
    assert!(late > 1.9, "and recovers before the next beat: {late}");
}

#[test]
fn a_published_preview_loops_into_the_output_until_cleared() {
    // A stopped rack: whatever reaches the output has to be the preview.
    let rack = rack_of(1);
    let global = rack.global_arc();
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let mut left = vec![0.0; 256];
    let mut right = vec![0.0; 256];

    mixer.render(&mut left, &mut right);
    assert!(
        peak_of(&left) < 1e-6 && peak_of(&right) < 1e-6,
        "the stopped rack is silent"
    );

    // One impulse at the head of a 64-sample loop: the block is four times longer, so its repeats prove the playhead
    // wraps and both sides carry the mono sample.
    let mut samples = vec![0.0f32; 64];
    samples[0] = 0.5;
    let preview: Arc<[f32]> = Arc::from(samples);
    global.set_preview(Some(preview));
    mixer.render(&mut left, &mut right);
    for side in [&left, &right] {
        for at in [0, 64, 128, 192] {
            assert!(
                (side[at] - 0.5).abs() < 1e-6,
                "preview sample at {at}: {}",
                side[at]
            );
        }
        for (at, value) in side.iter().enumerate() {
            if at % 64 != 0 {
                assert!(value.abs() < 1e-6, "silence at {at}: {value}");
            }
        }
    }

    // The next block picks the loop up where the last one left it.
    mixer.render(&mut left, &mut right);
    assert!(
        (left[0] - 0.5).abs() < 1e-6,
        "the loop carries across blocks"
    );

    // Clearing the preview silences the bus again.
    global.set_preview(None);
    mixer.render(&mut left, &mut right);
    assert!(
        peak_of(&left) < 1e-6 && peak_of(&right) < 1e-6,
        "clearing the preview silences the bus"
    );
}

#[test]
fn changing_a_devices_kind_rebuilds_its_machine_for_the_new_kind() {
    let mut rack = rack_of(1);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(48_000.0, MAX_BLOCK, rack.bus(), false);
    let mut out = vec![0.0; 4_096];
    for _ in 0..4 {
        monaural(&mut mixer, &mut out);
    }
    let built = mixer.rebuilds();
    assert_eq!(mixer.slots(), 1);

    // Acid -> Junior: a code-patched machine with the starter phrase converted to notes.
    rack.change_kind(0, DeviceKind::Junior).expect("one device");
    let mut heard = vec![0.0; 8_192];
    monaural(&mut mixer, &mut heard);
    assert_eq!(mixer.slots(), 1);
    assert_eq!(
        mixer.rebuilds(),
        built + 1,
        "the new kind's machine replaces the old engine"
    );
    assert!(
        heard.iter().any(|sample| sample.abs() > 0.005),
        "the new machine renders after the change"
    );
}
