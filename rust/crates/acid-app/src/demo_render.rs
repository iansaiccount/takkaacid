//! A demo rendered to samples: the takes the ear check writes to WAVs and the level test measures.
//!
//! One render path, so what a player hears and what the suite asserts cannot drift apart. The example
//! (`examples/earcheck-demos.rs`) prints these numbers and writes the files; `tests/demo_levels.rs` asserts on them.
//!
//! Every demo is a full-rack arranged song, so there is one take: [`render_song`] plays its whole arranged rack from bar
//! 0 through the mixer, one [`Bar`] per bar of the arrangement. It goes through `Mixer`, the same sum a player hears,
//! because the machines' master gain is the mixer's strip gain.

use std::path::Path;

use acid_core::analysis;
use acid_core::pattern::Grid;

use crate::arrangement::TICKS_PER_BAR;
use crate::audio::MAX_BLOCK;
use crate::audio::mixer::Mixer;
use crate::automation::{AutomationLane, AutomationTarget};
use crate::demo::Demo;
use crate::device::{Rack, Transport};
use crate::kits;
use crate::persist;
use crate::song::PlaybackSource;

pub const SAMPLE_RATE: f32 = 48_000.0;
pub const BLOCK: usize = 256;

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
    let bars = rack.arrangement().end_bar();
    let tempo_lane = rack.arrangement().rack_automation.iter().find(|lane| {
        lane.target == AutomationTarget::Tempo && lane.enabled && !lane.points.is_empty()
    });
    match tempo_lane {
        None => {
            for _ in 0..bars {
                let buffer = render_one_bar(demo.state.bpm, |out| {
                    mixer.render(out, &mut right[..out.len()]);
                });
                per_bar.push(Bar::of(&buffer));
                samples.extend_from_slice(&buffer);
            }
        }
        Some(lane) => {
            for bar in 0..bars {
                let start_tick = u64::from(bar) * u64::from(TICKS_PER_BAR);
                let end_tick = start_tick + u64::from(TICKS_PER_BAR);
                let start = tempo_samples_at_tick(start_tick, lane, demo.state.bpm);
                let end = tempo_samples_at_tick(end_tick, lane, demo.state.bpm);
                let span = end.saturating_sub(start).max(BLOCK);
                let buffer = render_samples(span, |out| {
                    mixer.render(out, &mut right[..out.len()]);
                });
                per_bar.push(Bar::of(&buffer));
                samples.extend_from_slice(&buffer);
            }
        }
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

/// One bar at this tempo, rendered in whole blocks so a bar never splits one: the block arithmetic lives here and nowhere
/// else, which is what keeps every bar the same length to the sample.
fn render_one_bar(bpm: f32, fill: impl FnMut(&mut [f32])) -> Vec<f32> {
    render_samples(bar_samples(bpm), fill)
}

/// `total` samples rendered in whole blocks so a bar never splits one.
fn render_samples(total: usize, mut fill: impl FnMut(&mut [f32])) -> Vec<f32> {
    let mut buffer = vec![0.0; total];
    let mut offset = 0;
    while offset < total {
        let take = (total - offset).min(BLOCK);
        fill(&mut buffer[offset..offset + take]);
        offset += take;
    }
    buffer
}

/// The rounded sample position at `tick` under a Tempo lane, in whole blocks so the bar spans never accumulate drift.
fn tempo_samples_at_tick(tick: u64, lane: &AutomationLane, manual_bpm: f32) -> usize {
    let seconds = crate::automation::seconds_at_tick(tick, Some(lane), manual_bpm);
    let samples = (seconds * SAMPLE_RATE).round() as usize;
    samples.next_multiple_of(BLOCK)
}

/// One bar of audio at this tempo, rounded to a whole buffer so the render loop never splits a block.
pub fn bar_samples(bpm: f32) -> usize {
    let sixteenths = 60.0 / bpm / 4.0;
    let samples = (sixteenths * Grid::Sixteenth.steps_per_bar() as f32 * SAMPLE_RATE) as usize;
    samples.next_multiple_of(BLOCK)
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
