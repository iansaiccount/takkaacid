//! A demo rendered to samples: the takes the ear check writes to WAVs and the level test measures.
//!
//! One render path, so what a player hears and what the suite asserts cannot drift apart. The example
//! (`examples/earcheck-demos.rs`) prints these numbers and writes the files; `tests/demo_levels.rs` asserts on them.
//!
//! **Three takes per demo**, because a demo is two machines:
//!
//! - [`render_line`] — the 303 on its own, one bar per pattern of the demo's bank, through the mixer. This is the take
//!   [`LEVEL_RMS`] was measured on, so it is the one the level test holds to a band.
//! - [`render_drums`] — the drum machine on its own, on the demo's eight grooves and the factory kit a new drum device opens on.
//! - [`render_together`] — the two machines through the mixer, which is what the demo sounds like when it is loaded.
//!
//! All three go through `Mixer`, the same sum a player hears, because the 303's master gain is the mixer's strip gain: a take
//! rendered straight from `Engine` would have no gain at all. One device at unity never reaches the ceiling, so the line take's
//! numbers are the ones the level was set from.
//!
//! A full-song demo has a fourth take: [`render_song`] plays its whole arranged rack from bar 0 through the mixer, one
//! [`Bar`] per bar of the arrangement, instead of the three eight-bar sketch takes above.

use std::path::Path;
use std::sync::Arc;

use acid_core::analysis;
use acid_core::engine::Engine;
use acid_core::oscillator::Waveform;
use acid_core::pattern::{Grid, Pattern};

use crate::audio::MAX_BLOCK;
use crate::audio::mixer::Mixer;
use crate::demo::Demo;
use crate::device::{DeviceKind, Rack, Transport};
use crate::kits;
use crate::persist;
use crate::song::PlaybackSource;

pub const SAMPLE_RATE: f32 = 48_000.0;
pub const BLOCK: usize = 256;

/// The level the seven sketches are mixed to, as a linear RMS over a whole take: `0.070` is −23.1 dBFS.
///
/// It comes from the sketches themselves — six of the seven sketches measured 0.0691–0.0704 when this was set — so it is the pack's own
/// level, not a loudness target the instrument aims at. A single voice is staged by `voice.rs` against a factory pattern,
/// which is denser than any demo's bar.
pub const LEVEL_RMS: f32 = 0.070;

/// How far a demo may sit from [`LEVEL_RMS`] either way, as a regression pin rather than a tolerance the mix needs: the seven
/// sketches measured within 0.20 dB of each other, so a sketch that leaves this band has been re-mixed, not nudged. The slack is there so a
/// patch change that costs a decibel does not fail the suite; the band is pinned by `tests/demo_levels.rs` at ±0.1 dB of its
/// own width, so widening it is a test failure and not a quiet edit.
pub const LEVEL_TOLERANCE_DB: f32 = 1.5;

/// How far a take is from [`LEVEL_RMS`], in dB. Signed, so a failure says which way it is off.
pub fn distance_db(rms: f32) -> f32 {
    if rms <= 0.0 {
        return f32::NEG_INFINITY;
    }
    20.0 * (rms / LEVEL_RMS).log10()
}

/// Whether a rendered take is at the level the demos are mixed to.
pub fn at_level(rms: f32) -> bool {
    distance_db(rms).abs() <= LEVEL_TOLERANCE_DB
}

/// The RMS below which a bar counts as silent. A drum machine with no decoded kit is sixteen voices of nothing, and so is a
/// take rendered at a rate nothing was decoded at: the example flags a bar under this and `tests/demo_levels.rs` fails on one.
pub const AUDIBLE_RMS: f32 = 0.002;

pub struct Rendered {
    pub samples: Vec<f32>,
    pub per_pattern: Vec<Bar>,
}

pub struct Bar {
    pub peak: f32,
    pub rms: f32,
}

impl Bar {
    fn of(samples: &[f32]) -> Self {
        Self {
            peak: analysis::peak(samples),
            rms: analysis::rms(samples),
        }
    }
}

impl Rendered {
    pub fn seconds(&self) -> f32 {
        self.samples.len() as f32 / SAMPLE_RATE
    }
}

/// The demo's bass line alone: every pattern of its bank, one bar each, through a one-device rack and the mixer.
///
/// The 303's master gain is the **mixer's** strip gain — the fader is the machine's own `VOLUME` — so a line rendered straight
/// from `Engine::render` would have no gain at all and the level this pack was mixed to would move. Through the mixer it is the
/// same samples as before to the last bit: one device at unity never reaches the ceiling, so the rack's limiter is a
/// multiplication by one, and the mixer seeds its gain where the engine's smoother used to snap.
pub fn render_line(demo: &Demo) -> Rendered {
    let rack = Rack::from_saved(&demo.state);
    rack.set_transport(Transport::Playing);
    render_rack(&rack, demo)
}

/// The demo's drum machine alone, on its eight grooves and the kit a new drum machine opens on.
pub fn render_drums(demo: &Demo) -> Rendered {
    let rack = rack_of(demo, true);
    render_rack(&rack, demo)
}

/// The demo as it is loaded: the line and its drums through the mixer, which is what a player hears.
pub fn render_together(demo: &Demo) -> Rendered {
    let rack = rack_of(demo, false);
    render_rack(&rack, demo)
}

/// A full-song demo's whole arranged rack, played from bar 0 for `arrangement.end_bar()` bars through the mixer, one
/// [`Bar`] per bar.
///
/// The machine sounds and the timeline are the document's own; only the patches, kits and samples a document names are
/// resolved here, from the binary's catalogues, the same way `main` resolves them once the sample rate is known.
pub fn render_song(demo: &Demo) -> Rendered {
    let rack = Rack::from_saved(&demo.state);
    resolve_demo_devices(&rack, &demo.state);
    rack.publish();
    let runtime = rack.song_runtime_arc();
    runtime.set_source(PlaybackSource::Song);
    runtime.publish_playhead(0);
    rack.compile_song();
    rack.set_transport(Transport::Playing);

    let mut mixer = Mixer::new(SAMPLE_RATE, MAX_BLOCK, rack.bus(), false);
    let mut right = vec![0.0; BLOCK];
    let mut samples = Vec::new();
    let mut per_bar = Vec::new();
    for _ in 0..rack.arrangement().end_bar() {
        let buffer = render_one_bar(demo.state.bpm, |out| {
            mixer.render(out, &mut right[..out.len()]);
        });
        per_bar.push(Bar::of(&buffer));
        samples.extend_from_slice(&buffer);
    }

    Rendered {
        samples,
        per_pattern: per_bar,
    }
}

/// Give every machine in the rack the factory sound the document names. A demo is self-contained code, so no imported
/// library is consulted: the built-in banks and the binary's own kits are the whole catalogue it has.
fn resolve_demo_devices(rack: &Rack, state: &persist::SavedState) {
    for device in rack.devices() {
        let shared = &device.state;
        kits::fill_if_silent(shared, SAMPLE_RATE);
        crate::corgy_samples::fill_bank(shared, SAMPLE_RATE);
        crate::fm_banks::fill_if_silent_with(shared, &[]);
        crate::junior_banks::fill_if_silent_with(shared, &[]);
        crate::texzy_banks::fill_if_silent_with(shared, &[]);
        crate::ceazy_banks::fill_if_silent_with(shared, &[]);
        crate::corgy_banks::fill_if_silent_with(shared, &[]);
        crate::sampler_patches::fill_if_silent(shared, SAMPLE_RATE, Path::new(""), &mut Vec::new());
    }
    // `kits::fill_if_silent` only fills a device still on the default kit. A document naming a factory kit — `909`,
    // `808`, `acoustic` — has its samples resolved here, as `main` does once the sample rate is known.
    for (index, name) in persist::wanted_kits(state) {
        let Some(device) = rack.devices().get(index) else {
            continue;
        };
        let kit = if kits::is_factory(&name) {
            kits::factory_kit(&name, SAMPLE_RATE)
        } else if name == acid_core::drums::DEFAULT_KIT_NAME {
            Some(acid_core::drums::default_kit())
        } else {
            None
        };
        if let Some(kit) = kit {
            device.state.adopt_kit(kit);
        }
    }
    // A CHOPPER naming a factory break (`dnb-174`, `indian-slope`) is decoded here, as `main` does once the rate is
    // known; an arranged render has no UI thread to resolve the wait later, so without this its chopper is silent.
    let notices = persist::fill_chopper_breaks(rack, SAMPLE_RATE, Path::new(""));
    assert!(
        notices.is_empty(),
        "demo chopper breaks resolve from the factory catalogue: {notices:?}"
    );
}

/// A rack carrying the demo's machines — the 303 always, the drum machine unless `drums_only` — played at the demo's tempo
/// and shuffle, with the demo's eight patterns on each.
fn rack_of(demo: &Demo, drums_only: bool) -> Rack {
    let mut rack = Rack::from_saved(&demo.state);
    rack.add(DeviceKind::Drums).expect("a second machine fits");
    if drums_only {
        // A rack cannot be emptied, so the 303 leaves once the drum machine has joined it.
        rack.remove(0).expect("the drum machine is the one left");
    }
    // The drum machine arrives on the factory kit a new device opens on; without it, it is sixteen voices of silence. The same
    // function `main` asks once a frame, so a demo take and a first-run device cannot disagree about what a drum machine holds.
    let drums = rack.devices().last().expect("a machine").state.clone();
    kits::fill_if_silent(&drums, SAMPLE_RATE);
    // A drum device has a shuffle of its own, and a demo written with one is not the demo straight.
    drums.swing.set(demo.state.devices[0].swing);
    rack.publish();
    rack.set_transport(Transport::Playing);
    rack
}

/// One bar per slot, summed by the mixer: the machines read the pattern each of them owns for that slot.
fn render_rack(rack: &Rack, demo: &Demo) -> Rendered {
    let mut mixer = Mixer::new(SAMPLE_RATE, MAX_BLOCK, rack.bus(), false);
    // The right side is discarded: a demo has every pan centred, where the two channels are the same samples, and the takes
    // are compared and measured as one channel's worth of sound.
    let mut right = vec![0.0; BLOCK];
    let mut samples = Vec::new();
    let mut per_pattern = Vec::new();

    for slot in 0..8 {
        let line: Pattern = *demo.state.devices[0].bank.get(slot);
        let groove: Pattern = demo.drums[slot];
        for device in rack.devices() {
            match device.kind() {
                // A sampler plays a line, as the 303 does; only the drum machine reads the demo's groove.
                DeviceKind::Acid | DeviceKind::Sampler => device.state.set_pattern(Arc::new(line)),
                // The poly sampler's roll reads notes, so the demo's steps are converted through the one conversion.
                DeviceKind::PolySampler
                | DeviceKind::Fm
                | DeviceKind::Junior
                | DeviceKind::Texzy
                | DeviceKind::Ceazy
                | DeviceKind::Corgy
                | DeviceKind::RePlayer
                | DeviceKind::Chopper => {
                    device.state.set_pattern(Arc::new(line.notes_from_steps()))
                }
                DeviceKind::Drums => device.state.set_pattern(Arc::new(groove)),
            }
        }
        let buffer = render_one_bar(demo.state.bpm, |out| {
            mixer.render(out, &mut right[..out.len()]);
        });
        per_pattern.push(Bar::of(&buffer));
        samples.extend_from_slice(&buffer);
    }

    Rendered {
        samples,
        per_pattern,
    }
}

/// One bar at this tempo, rendered in whole blocks so neither take splits one: the block arithmetic lives here and nowhere
/// else, which is what keeps the line take and the two rack takes the same length to the sample.
fn render_one_bar(bpm: f32, mut fill: impl FnMut(&mut [f32])) -> Vec<f32> {
    let bar = bar_samples(bpm);
    let mut buffer = vec![0.0; bar];
    let mut offset = 0;
    while offset < bar {
        let take = (bar - offset).min(BLOCK);
        fill(&mut buffer[offset..offset + take]);
        offset += take;
    }
    buffer
}

/// One bar of audio at this tempo, rounded to a whole buffer so the render loop never splits a block.
pub fn bar_samples(bpm: f32) -> usize {
    let sixteenths = 60.0 / bpm / 4.0;
    let samples = (sixteenths * Grid::Sixteenth.steps_per_bar() as f32 * SAMPLE_RATE) as usize;
    samples.next_multiple_of(BLOCK)
}

pub fn engine_for(demo: &Demo) -> Engine {
    let knobs = &demo.state.devices[0].knobs;
    let mut engine = Engine::new(SAMPLE_RATE);
    // One mapping for a stored wave index: the catalogue's own, which is what a panel, a recall and a load all read it through.
    engine.set_waveform(Waveform::from_index(usize::from(knobs.waveform)));
    engine.set_tuning(knobs.tuning);
    engine.set_cutoff(knobs.cutoff);
    engine.set_resonance(knobs.resonance);
    engine.set_env_mod(knobs.env_mod);
    engine.set_decay(knobs.decay);
    engine.set_accent(knobs.accent);
    engine.set_bpm(demo.state.bpm);
    engine.set_swing(demo.state.devices[0].swing);
    engine.start();
    engine
}

/// A file name that is safe on every platform, from a demo's display name.
pub fn file_name(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}
