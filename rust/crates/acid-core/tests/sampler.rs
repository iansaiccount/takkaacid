//! The sampler: ten voices over a patch's zones, the 303's tone on each, and two LFOs it can route.
//!
//! A patch here is a plain two-zone map built in the test: a 440 Hz file rooted at C3 over C3–B3, an 880 Hz file rooted at
//! C4 over C4–B4. So a note's measured pitch says two things at once — which zone it reached, and what ratio that zone's
//! root gave it.

use std::sync::Arc;

use acid_core::analysis::{brightness, dominant_hz, rms};
use acid_core::delay::Division;
use acid_core::lfo::{Dest, Setting, Shape};
use acid_core::midi_fx::{self, ChordSpread, ChordType};
use acid_core::pattern::{Pattern, Step};
use acid_core::pitch::{Pitch, midi_to_hz};
use acid_core::sampler::{
    Loop, Patch, Region, RootKeyWarning, Sampler, SamplerMachine, Tone, VOICES, Zone,
    ZoneRootWarning, lay_out, lay_out_with_overrides, pitch_slots, root_key,
};
use acid_core::voice::DEFAULT_CUTOFF_KNOB;

mod common;
use common::pattern_with_steps as pattern_with;
use common::*;

/// C3 and C4: the roots of the two zones, and the notes the two files were recorded at.
const C3: u8 = 48;
const C4: u8 = 60;

fn two_zones(sample: impl Fn(f32) -> Arc<[f32]>) -> Patch {
    Patch {
        name: "TEST TWO ZONES".to_string(),
        zones: vec![
            Zone {
                sample: sample(440.0),
                root_hz: midi_to_hz(f32::from(C3)),
                key_low: C3,
                key_high: 59,
                level: 1.0,
                region: Region::whole((SR * 2.0) as usize),
            },
            Zone {
                sample: sample(880.0),
                root_hz: midi_to_hz(f32::from(C4)),
                key_low: C4,
                key_high: 71,
                level: 1.0,
                region: Region::whole((SR * 2.0) as usize),
            },
        ],
        launch: open_tone(),
    }
}

fn sampler() -> Sampler {
    Sampler::new(SR, Arc::new(two_zones(|hz| sine(hz, 2.0))))
}
// A sixteenth at 150 BPM and SR 48 000.
const STEP: usize = 4_800;

fn at_150() -> Sampler {
    let mut sampler = sampler();
    sampler.set_bpm(150.0);
    sampler
}

fn render_step(sampler: &mut Sampler) -> Vec<f32> {
    let mut buf = vec![0.0f32; STEP];
    sampler.render(&mut buf);
    buf
}

fn pan_lfo(retrigger: u8) -> Setting {
    Setting {
        rate: 0.5,
        shape: Shape::Saw,
        dest: Dest::Pan,
        depth: 1.0,
        retrigger,
        on: true,
    }
}

fn render_steps(sampler: &mut Sampler, steps: usize) -> f32 {
    for _ in 0..steps {
        let _ = render_step(sampler);
    }
    sampler.pan()
}

fn play(midi: u8) -> f32 {
    let mut sampler = sampler();
    sampler.note_on(midi, 1.0);
    let mut buf = vec![0.0f32; 12_000];
    sampler.render(&mut buf);
    dominant_hz(&buf[6_000..], SR)
}

#[test]
fn a_note_plays_the_zone_its_key_falls_in() {
    // At the root a zone plays its file at the speed it was recorded, so the pitch *is* the file's.
    let at_root_c3 = play(C3);
    assert!(
        (at_root_c3 - 440.0).abs() < 8.0,
        "C3 at the low zone's root should be the file's 440 Hz, got {at_root_c3}"
    );
    let at_root_c4 = play(C4);
    assert!(
        (at_root_c4 - 880.0).abs() < 16.0,
        "C4 is the high zone's root, so its own file at 880 Hz, got {at_root_c4}"
    );

    // A semitone above each root is a semitone above each file: the *zones* choose the sample, and the root tunes it.
    let c_sharp_3 = play(C3 + 1);
    assert!(
        (c_sharp_3 - 440.0 * 2f32.powf(1.0 / 12.0)).abs() < 10.0,
        "C#3 should be the low file a semitone up, got {c_sharp_3}"
    );
    let c_sharp_4 = play(C4 + 1);
    assert!(
        (c_sharp_4 - 880.0 * 2f32.powf(1.0 / 12.0)).abs() < 20.0,
        "C#4 should be the *high* file a semitone up, got {c_sharp_4}"
    );
}

#[test]
fn a_key_no_zone_reaches_plays_the_zone_the_knob_names() {
    // Two zones that are *not* an octave apart, so the pitch says which file played: 440 Hz rooted at C3, 660 Hz rooted at C4.
    let patch = || {
        Arc::new(Patch {
            name: "TWO ZONES".to_string(),
            zones: vec![
                Zone {
                    sample: sine(440.0, 2.0),
                    root_hz: midi_to_hz(f32::from(C3)),
                    key_low: C3,
                    key_high: 59,
                    level: 1.0,
                    region: Region::whole((SR * 2.0) as usize),
                },
                Zone {
                    sample: sine(660.0, 2.0),
                    root_hz: midi_to_hz(f32::from(C4)),
                    key_low: C4,
                    key_high: 71,
                    level: 1.0,
                    region: Region::whole((SR * 2.0) as usize),
                },
            ],
            launch: open_tone(),
        })
    };
    let below_both = 20; // under both ranges, so only `ZONE` can answer it

    let mut low = Sampler::new(SR, patch());
    low.note_on(below_both, 1.0);
    let mut buf = vec![0.0f32; 12_000];
    low.render(&mut buf);
    let low_hz = dominant_hz(&buf[6_000..], SR);
    // Zone 0's file, an octave and a half below its root: 440 * 2^((20-48)/12).
    assert!(
        (low_hz - 440.0 * 2f32.powf((f32::from(below_both) - f32::from(C3)) / 12.0)).abs() < 8.0,
        "ZONE at 0 should play the low file, got {low_hz}"
    );

    let mut high = Sampler::new(SR, patch());
    high.set_params(open_tone(), [flat(), flat()], 1);
    high.note_on(below_both, 1.0);
    let mut buf = vec![0.0f32; 12_000];
    high.render(&mut buf);
    let high_hz = dominant_hz(&buf[6_000..], SR);
    assert!(
        (high_hz - 660.0 * 2f32.powf((f32::from(below_both) - f32::from(C4)) / 12.0)).abs() < 8.0,
        "ZONE at 1 should play the high file, got {high_hz}"
    );

    // A patch with no zones at all — the machine before one is published — is the one key that is silent.
    let mut none = Sampler::new(
        SR,
        Arc::new(Patch {
            name: "NONE".to_string(),
            zones: Vec::new(),
            launch: open_tone(),
        }),
    );
    none.note_on(C3, 1.0);
    let mut buf = vec![0.0f32; 4_800];
    none.render(&mut buf);
    assert!(rms(&buf) < 1e-6, "a patch with no zones should be silent");
    assert_eq!(none.sounding(), 0);
}

#[test]
fn a_looped_zone_holds_a_note_past_the_end_of_its_file() {
    // A tenth of a second of file, looped, held for half a second: the note is still there at the end, and it is still in
    // tune — a loop that drifted would show up as a pitch that moved.
    let tenth = Arc::new(Patch {
        name: "LOOPED".to_string(),
        zones: vec![Zone {
            sample: sine(440.0, 0.1),
            root_hz: midi_to_hz(f32::from(C3)),
            key_low: C3,
            key_high: 59,
            level: 1.0,
            region: Region {
                start: 0.0,
                end: (SR * 0.1) as usize as f32,
                sustain: Some(Loop {
                    start: 0.0,
                    end: (SR * 0.1) as usize as f32,
                }),
            },
        }],
        launch: open_tone(),
    });
    let mut sampler = Sampler::new(SR, tenth);
    sampler.note_on(C3, 1.0);
    let mut buf = vec![0.0f32; 24_000];
    sampler.render(&mut buf);
    let late = rms(&buf[20_000..]);
    assert!(late > 0.01, "a looped note died at the end of its file");
    let hz = dominant_hz(&buf[12_000..], SR);
    assert!(
        (hz - 440.0).abs() < 8.0,
        "the loop should stay in tune, measured {hz}"
    );
}

#[test]
fn ten_voices_steal_the_quietest() {
    let mut sampler = sampler();
    for midi in C3..C3 + 10 {
        sampler.note_on(midi, 1.0);
    }
    assert_eq!(sampler.sounding(), VOICES, "ten notes, ten voices");
    sampler.render(&mut vec![0.0f32; 4_800]); // 100 ms: every voice in its sustain

    // The newest starts its release, so it is the quietest voice in the pool — and a dying voice is the one to take, not
    // the oldest sounding one.
    sampler.note_off(C3 + 9);
    sampler.render(&mut vec![0.0f32; 240]); // 5 ms of release
    sampler.note_on(C3 + 10, 1.0);

    assert_eq!(sampler.sounding(), VOICES, "the pool stayed full");
    assert!(
        sampler.is_held(C3),
        "the oldest sounding note was stolen where a dying one was available"
    );
    assert!(!sampler.is_held(C3 + 9), "the released voice was taken");
    assert!(sampler.is_held(C3 + 10), "the eleventh note sounds");
}

#[test]
fn a_full_pool_steals_the_oldest_when_the_levels_tie() {
    let mut sampler = sampler();
    // Eleven notes with no time passing: every envelope is at the same level, so only age can decide.
    for midi in C3..C3 + 11 {
        sampler.note_on(midi, 1.0);
    }
    assert_eq!(sampler.sounding(), VOICES);
    assert!(
        !sampler.is_held(C3),
        "with every level equal the oldest note is the one that goes"
    );
    assert!(
        sampler.is_held(C3 + 10),
        "and the note just played is not the one that goes"
    );
}

#[test]
fn a_release_does_not_eat_the_pool() {
    let mut sampler = sampler();
    for midi in C3..C3 + 10 {
        sampler.note_on(midi, 1.0);
    }
    sampler.note_off_all();
    // Two blocks: the release is 20 ms, and a released voice must go idle rather than stay in the pool for ever.
    sampler.render(&mut vec![0.0f32; 4_800]);
    sampler.render(&mut vec![0.0f32; 4_800]);
    assert_eq!(sampler.sounding(), 0, "every voice is idle again");

    // And the whole pool is available: eleven notes now sound as many as the pool holds.
    for midi in C3..C3 + 11 {
        sampler.note_on(midi, 1.0);
    }
    assert_eq!(sampler.sounding(), VOICES);
}

#[test]
fn a_slide_step_glides_the_ratio() {
    let mut sampler = at_150();
    let mut first = Step::note(Pitch::C, 3); // C3: the low file at its own speed, 440 Hz
    first.slide = true; // …and it slides into the step after it
    let second = Step {
        length: 5,
        ..Step::note(Pitch::C, 4) // C4: twice the file's speed, 880 Hz
    };
    sampler.set_pattern(pattern_with(&[(0, first), (1, second)]));
    sampler.start();
    render_step(&mut sampler); // step 0, 100 ms

    let mut buf = vec![0.0f32; STEP * 5];
    sampler.render(&mut buf);

    let windows: Vec<f32> = buf.chunks(6_000).map(|w| dominant_hz(w, SR)).collect();
    for pair in windows.windows(2) {
        assert!(
            pair[1] > pair[0],
            "a slide should raise the tape at every window: {windows:?}"
        );
    }
    let arrived = *windows.last().expect("four windows");
    assert!(
        (arrived - 880.0).abs() < 20.0,
        "the slide should arrive an octave up, got {arrived} from {windows:?}"
    );
}

#[test]
fn a_sequenced_step_takes_a_voice_and_the_last_one_releases() {
    let mut sampler = sampler();
    // A sixteen-step line of long notes at 300 BPM: a step is 50 ms, so consecutive steps overlap in the pool.
    let mut pattern = Pattern::empty();
    for (index, step) in pattern.steps.iter_mut().enumerate() {
        *step = Step::note(Pitch::C, if index % 2 == 0 { 3 } else { 4 });
    }
    sampler.set_pattern(Arc::new(pattern));
    sampler.set_bpm(300.0);
    sampler.start();

    let mut loud = 0usize;
    for _ in 0..16 {
        let mut buf = vec![0.0f32; 2_400]; // one step
        sampler.render(&mut buf);
        if rms(&buf[600..]) > 0.01 {
            loud += 1;
        }
        assert!(
            sampler.sounding() <= VOICES,
            "the pool grew past its ten voices"
        );
    }
    assert_eq!(loud, 16, "every step of a sixteen-step line should sound");
}

#[test]
fn an_lfo_on_the_pitch_bends_the_note() {
    // Full depth is an octave either way, so a 440 Hz note swings between 220 and 880 — measured in windows narrow
    // enough that each one is a fairly steady pitch.
    let tone = open_tone();
    let window = 1_200;
    let pitch = |depth: f32| {
        let mut sampler = sampler();
        sampler.set_params(
            tone,
            [
                Setting {
                    rate: 0.85,
                    shape: Shape::Sine,
                    dest: Dest::Pitch,
                    depth,
                    retrigger: 0,
                    on: true,
                },
                flat(),
            ],
            0,
        );
        sampler.note_on(C3, 1.0);
        let mut buf = vec![0.0f32; 24_000];
        sampler.render(&mut buf);
        let values: Vec<f32> = buf.chunks(window).map(|w| dominant_hz(w, SR)).collect();
        let low = values.iter().fold(f32::INFINITY, |m, v| m.min(*v));
        let high = values.iter().fold(0.0f32, |m, v| m.max(*v));
        (low, high)
    };

    let (low, high) = pitch(1.0);
    assert!(
        low < 300.0 && high > 650.0,
        "an LFO on the pitch should swing an octave either way, measured {low}..={high}"
    );
    let (still_low, still_high) = pitch(0.0);
    assert!(
        (still_low - 440.0).abs() < 10.0 && (still_high - 440.0).abs() < 10.0,
        "with no depth the note should not bend, measured {still_low}..={still_high}"
    );
}

#[test]
fn an_lfo_on_the_amp_swings_the_level() {
    let tone = open_tone();
    let window = 1_200; // 25 ms: a tenth of a cycle at this rate, so the tremolo is sampled, not averaged away

    let measure = |lfos: [Setting; 2]| {
        let mut sampler = sampler();
        sampler.set_params(tone, lfos, 0);
        sampler.note_on(C3, 1.0);
        let mut buf = vec![0.0f32; 24_000]; // 0.5 s
        sampler.render(&mut buf);
        swing(&buf, window, rms)
    };

    let moving = measure([
        Setting {
            rate: 0.85,
            shape: Shape::Sine,
            dest: Dest::Amp,
            depth: 1.0,
            retrigger: 0,
            on: true,
        },
        flat(),
    ]);
    let still = measure([flat(), flat()]);
    assert!(
        moving > 2.0,
        "an LFO on the amp should swing the level, measured {moving}"
    );
    assert!(
        still < 1.4,
        "with both LFOs flat the level should only be the note's own decay, measured {still}"
    );
}

#[test]
fn an_lfo_on_the_cutoff_swings_the_brightness() {
    let tone = Tone {
        cutoff: 0.5, // 800 Hz: low enough that ±4 octaves is the whole filter's travel
        ..open_tone()
    };
    let window = 1_200;

    let measure = |lfos: [Setting; 2]| {
        let mut sampler = Sampler::new(SR, Arc::new(two_zones(|hz| saw(hz, 2.0))));
        sampler.set_params(tone, lfos, 0);
        sampler.note_on(C3, 1.0);
        let mut buf = vec![0.0f32; 24_000];
        sampler.render(&mut buf);
        swing(&buf, window, brightness)
    };

    let moving = measure([
        Setting {
            rate: 0.85,
            shape: Shape::Sine,
            dest: Dest::Cutoff,
            depth: 1.0,
            retrigger: 0,
            on: true,
        },
        flat(),
    ]);
    let still = measure([flat(), flat()]);
    assert!(
        moving > 2.0,
        "an LFO on the cutoff should swing the brightness, measured {moving}"
    );
    assert!(
        still < 1.4,
        "with both LFOs flat the brightness should hold, measured {still}"
    );
}

#[test]
fn an_lfo_on_the_pan_is_the_mixers_and_changes_nothing_here() {
    // A machine in `acid-core` is mono like every other, and the rack applies pan where it applies volume. So routed to
    // `Pan`, an LFO at full depth must leave the machine's own output alone — the one destination with no work in the core.
    let tone = open_tone();
    let render = |dest: Dest, depth: f32| {
        let mut sampler = sampler();
        sampler.set_params(
            tone,
            [
                Setting {
                    rate: 0.85,
                    shape: Shape::Sine,
                    dest,
                    depth,
                    retrigger: 0,
                    on: true,
                },
                flat(),
            ],
            0,
        );
        sampler.note_on(C3, 1.0);
        let mut buf = vec![0.0f32; 9_600];
        sampler.render(&mut buf);
        buf
    };

    let panned = render(Dest::Pan, 1.0);
    let flat_out = render(Dest::Pan, 0.0);
    assert_eq!(
        panned.iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
        flat_out.iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
        "a pan LFO is the mixer's, so the machine's own samples do not move"
    );
}

#[test]
fn an_lfo_on_resonance_sweeps_the_filter_peak() {
    let tone = Tone {
        cutoff: 0.65,
        resonance: 0.35,
        env_mod: 0.0,
        ..open_tone()
    };
    let window = 1_200;
    let measure = |lfos: [Setting; 2]| {
        let mut sampler = Sampler::new(SR, Arc::new(two_zones(|hz| saw(hz, 2.0))));
        sampler.set_params(tone, lfos, 0);
        sampler.note_on(C3, 1.0);
        let mut buf = vec![0.0f32; 24_000];
        sampler.render(&mut buf);
        swing(&buf, window, brightness)
    };
    let moving = measure([
        Setting {
            rate: 0.85,
            shape: Shape::Sine,
            dest: Dest::Resonance,
            depth: 1.0,
            retrigger: 0,
            on: true,
        },
        flat(),
    ]);
    let still = measure([flat(), flat()]);
    assert!(
        moving > 1.3,
        "an LFO on resonance should swing the filter peak, measured {moving}"
    );
    assert!(
        still < 1.3,
        "with both LFOs flat the resonance should hold, measured {still}"
    );
}

#[test]
fn an_lfo_on_env_mod_sweeps_the_filter_envelope() {
    let tone = Tone {
        cutoff: 0.25,
        resonance: 0.0,
        env_mod: 0.5,
        ..open_tone()
    };
    let render = |lfos: [Setting; 2]| {
        let mut sampler = Sampler::new(SR, Arc::new(two_zones(|hz| saw(hz, 2.0))));
        sampler.set_params(tone, lfos, 0);
        sampler.note_on(C3, 1.0);
        let mut buf = vec![0.0f32; 24_000];
        sampler.render(&mut buf);
        buf
    };
    let moving = render([
        Setting {
            rate: 0.85,
            shape: Shape::Sine,
            dest: Dest::EnvMod,
            depth: 1.0,
            retrigger: 0,
            on: true,
        },
        flat(),
    ]);
    let still = render([flat(), flat()]);
    let swing_of = |buf: &[f32]| swing(buf, 1_200, brightness);
    assert!(
        swing_of(&moving) > 1.2,
        "an LFO on env-mod should swing the filter envelope, measured {}",
        swing_of(&moving)
    );
    assert!(
        swing_of(&still) < 1.3,
        "with both LFOs flat the envelope brightness should hold, measured {}",
        swing_of(&still)
    );

    // Zero depth on a new destination is exactly the flat machine.
    let zero_depth = render([
        Setting {
            rate: 0.85,
            shape: Shape::Sine,
            dest: Dest::EnvMod,
            depth: 0.0,
            retrigger: 0,
            on: true,
        },
        flat(),
    ]);
    assert_eq!(moving.len(), zero_depth.len(), "same render length");
    assert_eq!(
        still.iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
        zero_depth.iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
        "zero depth on EnvMod must be bit-exact with flat LFOs"
    );
}

#[test]
fn an_lfo_on_decay_swings_the_env_tail() {
    let tone = Tone {
        decay: 1.0,
        ..open_tone()
    };
    let window = 1_200;
    let measure = |lfos: [Setting; 2]| {
        let mut sampler = sampler();
        sampler.set_params(tone, lfos, 0);
        sampler.note_on(C3, 1.0);
        let mut buf = vec![0.0f32; 24_000];
        sampler.render(&mut buf);
        swing(&buf[12_000..], window, rms)
    };
    let moving = measure([
        Setting {
            rate: 0.85,
            shape: Shape::Sine,
            dest: Dest::Decay,
            depth: 1.0,
            retrigger: 0,
            on: true,
        },
        flat(),
    ]);
    let still = measure([flat(), flat()]);
    assert!(
        moving > 1.25,
        "an LFO on decay should swing the held note's tail, measured {moving}"
    );
    assert!(
        still < 1.2,
        "with both LFOs flat the tail should settle, measured {still}"
    );
}

#[test]
fn lfo_one_moves_lfo_two_rate() {
    let tone = open_tone();
    let lfo_two = Setting {
        rate: 0.5,
        shape: Shape::Saw,
        dest: Dest::Pan,
        depth: 1.0,
        retrigger: 0,
        on: true,
    };
    // Count LFO 2's upward pan crossings with LFO 1 either not routed or routed at full depth into LFO 2's rate.
    let cycles = |lfo1_dest: Dest, lfo1_depth: f32| {
        let mut machine = SamplerMachine::new(SR, Arc::new(two_zones(|hz| sine(hz, 2.0))));
        machine.set_params(
            tone,
            [
                Setting {
                    rate: 0.85,
                    shape: Shape::Sine,
                    dest: lfo1_dest,
                    depth: lfo1_depth,
                    retrigger: 0,
                    on: true,
                },
                lfo_two,
            ],
            0,
        );
        machine.note_on(C3, 1.0);
        let mut prev = machine.pan();
        let mut cycles = 0usize;
        let mut out = [0.0f32; 1];
        for _ in 0..24_000 {
            machine.render(&mut out);
            let pan = machine.pan();
            if prev < 0.0 && pan >= 0.0 {
                cycles += 1;
            }
            prev = pan;
        }
        cycles
    };
    let free = cycles(Dest::Lfo2Rate, 0.0);
    let moved = cycles(Dest::Lfo2Rate, 1.0);
    let elsewhere = cycles(Dest::Pitch, 1.0);
    assert!(
        moved > free,
        "LFO 1 on LFO 2 rate should speed LFO 2's pan saw: {free} -> {moved} crossings"
    );
    assert_eq!(
        elsewhere, free,
        "LFO 1 routed elsewhere leaves LFO 2 at its own rate"
    );

    // LFO 2 pointed at its own rate does nothing at all: neither its own rate nor the machine's output moves.
    let render = |lfo2: Setting| {
        let mut machine = SamplerMachine::new(SR, Arc::new(two_zones(|hz| sine(hz, 2.0))));
        machine.set_params(tone, [flat(), lfo2], 0);
        machine.note_on(C3, 1.0);
        let mut buf = vec![0.0f32; 4_800];
        machine.render(&mut buf);
        (buf, machine.pan())
    };
    let ignored = Setting {
        rate: 1.0,
        shape: Shape::Saw,
        dest: Dest::Lfo2Rate,
        depth: 1.0,
        retrigger: 0,
        on: true,
    };
    let (with_ignored, ignored_pan) = render(ignored);
    let (flat_out, flat_pan) = render(flat());
    assert_eq!(
        with_ignored.iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
        flat_out.iter().map(|s| s.to_bits()).collect::<Vec<_>>(),
        "LFO 2 set to Lfo2Rate must not modulate the machine"
    );
    assert_eq!(ignored_pan, flat_pan, "nor produce pan");
    assert_eq!(ignored_pan, 0.0, "and there is no pan at all");
}

#[test]
fn the_tone_knobs_are_the_machines_and_land_on_every_voice() {
    // Cutting the filter back has to be audible on every voice of a chord, not only the newest one.
    let mut sampler = Sampler::new(SR, Arc::new(two_zones(|hz| saw(hz, 2.0))));
    for midi in C3..C3 + 4 {
        sampler.note_on(midi, 1.0);
    }
    sampler.set_params(
        Tone {
            cutoff: DEFAULT_CUTOFF_KNOB,
            ..open_tone()
        },
        [flat(), flat()],
        0,
    );
    let mut dark = vec![0.0f32; 12_000];
    sampler.render(&mut dark);
    let dark = brightness(&dark[6_000..]);

    let mut open = Sampler::new(SR, Arc::new(two_zones(|hz| saw(hz, 2.0))));
    for midi in C3..C3 + 4 {
        open.note_on(midi, 1.0);
    }
    let mut bright = vec![0.0f32; 12_000];
    open.render(&mut bright);
    let bright = brightness(&bright[6_000..]);

    assert!(
        bright > dark * 1.5,
        "the CUTOFF knob should darken every held voice: open {bright}, dark {dark}"
    );
}

#[test]
fn a_slide_survives_the_settings_being_re_stated_every_block() {
    let mut sampler = at_150();
    let tone = open_tone();
    sampler.set_params(tone, [flat(), flat()], 0);

    let mut first = Step::note(Pitch::C, 3);
    first.slide = true;
    let second = Step {
        length: 5,
        ..Step::note(Pitch::C, 4)
    };
    sampler.set_pattern(pattern_with(&[(0, first), (1, second)]));
    sampler.start();
    render_step(&mut sampler);

    let mut buf = vec![0.0f32; STEP * 5];
    for block in buf.chunks_mut(64) {
        sampler.set_params(tone, [flat(), flat()], 0);
        sampler.render(block);
    }

    let windows: Vec<f32> = buf.chunks(6_000).map(|w| dominant_hz(w, SR)).collect();
    for pair in windows.windows(2) {
        assert!(
            pair[1] > pair[0],
            "a re-stated block should not cut the slide short: {windows:?}"
        );
    }
    let arrived = *windows.last().expect("four windows");
    assert!(
        (arrived - 880.0).abs() < 20.0,
        "the slide should still arrive an octave up, got {arrived} from {windows:?}"
    );
}

// The map a player's own patch is laid out by: the roots are the only input, and the ranges are arithmetic over them.

#[test]
fn every_root_set_covers_the_keyboard() {
    // One root, two, eight across the keyboard, and a low-and-high pair, each with its ranges sorted by key.
    let sets: [&[f32]; 5] = [
        &[220.0],
        &[220.0, 880.0],
        &[
            32.23, 65.41, 130.81, 261.63, 523.25, 1046.50, 2093.00, 4186.01,
        ],
        &[32.23, 4186.01],
        &[4186.01, 32.23],
    ];
    for roots in sets {
        let mut ranges = lay_out(roots);
        assert_eq!(ranges.len(), roots.len(), "one range per root: {roots:?}");
        ranges.sort_by_key(|range| range.0);
        assert_eq!(
            ranges[0].0, 0,
            "the lowest zone starts at the bottom: {roots:?}"
        );
        assert_eq!(
            ranges[ranges.len() - 1].1,
            127,
            "the highest ends at the top: {roots:?}"
        );
        for pair in ranges.windows(2) {
            assert_eq!(
                pair[1].0,
                pair[0].1 + 1,
                "no gap and no overlap: {roots:?} -> {ranges:?}"
            );
        }
        for (low, high) in &ranges {
            assert!(
                low <= high,
                "a range runs forwards: {roots:?} -> {ranges:?}"
            );
        }
    }
}

#[test]
fn every_root_falls_inside_its_own_zone() {
    // The clause `every_patch_covers_the_keyboard_without_a_gap` asserts for the factory sixteen, for a patch the player
    // brought in: a root outside its own range would make the zone's unity ratio unreachable.
    let roots = [32.23, 261.63, 1046.50];
    let ranges = lay_out(&roots);
    for (root, (low, high)) in roots.iter().zip(&ranges) {
        let note = (69.0 + 12.0 * (*root / 440.0).log2()).round() as u8;
        assert!(
            *low <= note && note <= *high,
            "{root} Hz is note {note}, outside its own zone {low}..={high}"
        );
    }
}

#[test]
fn every_zone_keeps_its_root_key_under_extreme_overrides() {
    let root_sets: [&[f32]; 5] = [
        &[midi_to_hz(0.0), midi_to_hz(127.0)],
        &[
            midi_to_hz(0.0),
            midi_to_hz(12.0),
            midi_to_hz(24.0),
            midi_to_hz(48.0),
            midi_to_hz(60.0),
            midi_to_hz(84.0),
            midi_to_hz(108.0),
            midi_to_hz(127.0),
        ],
        &[
            midi_to_hz(127.0),
            midi_to_hz(100.0),
            midi_to_hz(60.0),
            midi_to_hz(20.0),
            midi_to_hz(0.0),
        ],
        &[midi_to_hz(60.0), midi_to_hz(60.0), midi_to_hz(72.0)],
        &[
            midi_to_hz(1.0),
            midi_to_hz(2.0),
            midi_to_hz(3.0),
            midi_to_hz(4.0),
            midi_to_hz(5.0),
        ],
    ];
    for roots in root_sets {
        let slots = pitch_slots(roots);
        let slot_count = slots.iter().copied().max().map_or(0, |slot| slot + 1);
        let overrides: Vec<Vec<Option<u8>>> = vec![
            vec![None; roots.len()],
            vec![Some(0); roots.len()],
            vec![Some(127); roots.len()],
            (0..roots.len())
                .map(|index| Some(if index % 2 == 0 { 0 } else { 127 }))
                .collect(),
            (0..roots.len())
                .map(|index| Some(root_key(roots[index])))
                .collect(),
        ];
        for overrides in overrides {
            let ranges = lay_out_with_overrides(roots, &overrides);
            assert_eq!(ranges.len(), roots.len(), "one range per root: {roots:?}");
            for (index, (low, high)) in ranges.iter().enumerate() {
                let key = root_key(roots[index]);
                assert!(
                    *low <= key && key <= *high,
                    "root {key} of zone {index} must stay in {low}..={high}: roots {roots:?}, overrides {overrides:?}"
                );
                let slot = slots[index];
                if slot + 1 < slot_count {
                    let next_roots: Vec<f32> = roots
                        .iter()
                        .zip(&slots)
                        .filter(|(_, candidate)| **candidate == slot + 1)
                        .map(|(root, _)| *root)
                        .collect();
                    let next_key = root_key(next_roots[0]);
                    assert!(
                        *high >= key && *high < next_key,
                        "boundary {high} of slot {slot} must sit in {key}..{}",
                        next_key - 1
                    );
                } else {
                    assert_eq!(*high, 127, "the top slot always ends at 127");
                }
            }
            let mut sorted = ranges.clone();
            sorted.sort_by_key(|range| range.0);
            sorted.dedup();
            assert_eq!(sorted[0].0, 0, "the lowest slot starts at 0");
            assert_eq!(
                sorted[sorted.len() - 1].1,
                127,
                "the highest slot ends at 127"
            );
            for pair in sorted.windows(2) {
                assert_eq!(
                    pair[1].0,
                    pair[0].1 + 1,
                    "no gap or overlap: roots {roots:?}, overrides {overrides:?} -> {ranges:?}"
                );
            }
        }
    }
}

#[test]
fn the_boundary_is_the_midpoint_in_pitch() {
    // 32.23 Hz and 260.74 Hz: the midpoint in pitch is 91.7 Hz, the arithmetic mean 146.5 Hz — four semitones apart, so
    // this test says which one the map used.
    let ranges = lay_out(&[32.23, 260.74]);
    let lower = if ranges[0].0 == 0 {
        ranges[0]
    } else {
        ranges[1]
    };
    let boundary = midi_to_hz(f32::from(lower.1) + 0.5);
    let middle = (32.23_f32 * 260.74).sqrt();
    let cents = 1200.0 * (boundary / middle).log2();
    assert!(
        cents.abs() < 50.0,
        "the split should be the midpoint in pitch ({middle:.1} Hz), got {boundary:.1} Hz ({cents:.0} cents)"
    );
}

#[test]
fn two_zones_on_one_note_share_their_range() {
    // Two takes of the same note: the map has one boundary for them, so both zones answer the same keys and `zone_for`
    // gives them all to the first. The second is still reachable with the `ZONE` knob.
    let ranges = lay_out(&[440.0, 440.0]);
    assert_eq!(ranges[0], ranges[1], "a repeated root cannot split the map");
}

#[test]
fn a_whole_file_region_is_a_zone_with_no_trim() {
    let region = Region::whole(48_000);
    assert_eq!(region.start, 0.0);
    assert_eq!(region.end, 48_000.0);
    assert!(region.sustain.is_none());
    assert_eq!(region.span(), 48_000.0);

    let empty = Region::whole(0);
    assert_eq!(empty.start, 0.0);
    assert_eq!(empty.end, 0.0);
    assert!(empty.sustain.is_none());
}

fn assert_region_invariants(region: &Region, len: usize) {
    let max = len as f32;
    assert!(region.start.is_finite() && region.end.is_finite());
    assert!(region.start >= 0.0 && region.end <= max);
    if len == 0 {
        assert_eq!(region.start, 0.0);
        assert_eq!(region.end, 0.0);
        assert!(region.sustain.is_none());
        return;
    }
    assert!(
        region.start < region.end,
        "a region has a positive span: {region:?}"
    );
    if let Some(sustain) = region.sustain {
        assert!(sustain.start.is_finite() && sustain.end.is_finite());
        assert!(
            sustain.start >= 0.0 && sustain.start < sustain.end && sustain.end <= max,
            "the sustain loop {sustain:?} must sit inside the file of {len} samples"
        );
    }
}

#[test]
fn a_region_that_is_clamped_cannot_read_backwards() {
    let cases = [
        Region {
            start: 0.0,
            end: 9_999.0,
            sustain: None,
        },
        Region {
            start: -5.0,
            end: 50.0,
            sustain: None,
        },
        Region {
            start: 90.0,
            end: 10.0,
            sustain: None,
        },
        Region {
            start: 10.0,
            end: 90.0,
            sustain: Some(Loop {
                start: 60.0,
                end: 20.0,
            }),
        },
        Region {
            start: 10.0,
            end: 90.0,
            sustain: Some(Loop {
                start: 0.0,
                end: 180.0,
            }),
        },
        Region {
            start: f32::NAN,
            end: f32::NAN,
            sustain: Some(Loop {
                start: f32::NAN,
                end: 20.0,
            }),
        },
    ];
    for case in cases {
        let clamped = case.clamped(100);
        assert_region_invariants(&clamped, 100);
    }

    // A sustain pair that is crossed keeps its two points, the right way round; a pair wholly outside the file is dropped
    // rather than left with an empty span.
    let crossed = Region {
        start: 10.0,
        end: 90.0,
        sustain: Some(Loop {
            start: 60.0,
            end: 20.0,
        }),
    }
    .clamped(100);
    assert_eq!(
        crossed.sustain,
        Some(Loop {
            start: 20.0,
            end: 60.0
        })
    );

    let empty = Region {
        start: 0.0,
        end: 0.0,
        sustain: None,
    };
    assert_region_invariants(&empty.clamped(0), 0);
}

#[test]
fn a_sustain_loop_can_start_at_the_playback_end_and_run_to_the_file_end() {
    let region = Region {
        start: 100.0,
        end: 400.0,
        sustain: Some(Loop {
            start: 400.0,
            end: 1_000.0,
        }),
    }
    .clamped(1_000);
    assert_eq!(region.start, 100.0);
    assert_eq!(region.end, 400.0);
    assert_eq!(
        region.sustain,
        Some(Loop {
            start: 400.0,
            end: 1_000.0
        }),
        "the sustain loop is independent of the playback start and end"
    );

    let clamped = Region {
        start: 100.0,
        end: 400.0,
        sustain: Some(Loop {
            start: 900.0,
            end: 2_000.0,
        }),
    }
    .clamped(1_000);
    assert_eq!(
        clamped.sustain,
        Some(Loop {
            start: 900.0,
            end: 1_000.0
        }),
        "the loop clamps to the end of the file, not the playback end"
    );
    assert_region_invariants(&clamped, 1_000);
}

#[test]
fn a_zone_answers_whether_it_loops_from_its_region() {
    let zone = |region| Zone {
        sample: sine(440.0, 0.1),
        root_hz: 440.0,
        key_low: 0,
        key_high: 127,
        level: 1.0,
        region,
    };
    assert!(!zone(Region::whole(4_800)).looped());
    assert!(
        zone(Region {
            start: 0.0,
            end: 4_800.0,
            sustain: Some(Loop {
                start: 100.0,
                end: 4_000.0,
            }),
        })
        .looped()
    );
}

#[test]
fn every_existing_map_is_the_no_override_case() {
    let sets: [&[f32]; 7] = [
        &[220.0],
        &[220.0, 880.0],
        &[880.0, 220.0],
        &[
            32.23, 65.41, 130.81, 261.63, 523.25, 1046.50, 2093.00, 4186.01,
        ],
        &[32.23, 4186.01],
        &[4186.01, 32.23],
        &[440.0, 440.0],
    ];
    for roots in sets {
        let auto = lay_out(roots);
        let none: Vec<Option<u8>> = vec![None; roots.len()];
        assert_eq!(
            lay_out_with_overrides(roots, &none),
            auto,
            "an all-None map is today's lay_out for {roots:?}"
        );
        assert_eq!(pitch_slots(roots).len(), roots.len());
    }
    // Two takes of one note are one slot, in pitch order: 440 Hz is slot 1 above 220 Hz, and both 440s share it.
    assert_eq!(pitch_slots(&[440.0, 220.0, 440.0]), vec![1, 0, 1]);
    let shared = lay_out_with_overrides(&[440.0, 440.0], &[None, None]);
    assert_eq!(shared[0], shared[1], "a repeated root cannot split the map");
}

#[test]
fn an_override_moves_the_split_and_its_neighbour() {
    let moved = lay_out_with_overrides(&[220.0, 880.0], &[Some(60), None]);
    assert_eq!(moved[0], (0, 60));
    assert_eq!(moved[1], (61, 127));

    // Three roots, moving the lower split leaves the upper boundary auto.
    let roots = [55.0, 220.0, 880.0];
    let auto = lay_out(&roots);
    let three = lay_out_with_overrides(&roots, &[Some(40), None, None]);
    assert_eq!(three[0], (0, 40));
    assert_eq!(three[1].0, 41);
    assert_eq!(three[1].1, auto[1].1, "the upper boundary stays auto");
    assert_eq!(three[2].0, auto[2].0);
    assert_eq!(three[2].1, 127);
}

#[test]
fn an_override_is_clamped_to_keep_every_zones_root_key() {
    let roots = [55.0, 220.0, 880.0];
    assert_eq!(
        [root_key(55.0), root_key(220.0), root_key(880.0)],
        [33, 57, 81]
    );
    // Asking the first of three slots to end at the top clamps it to one below the next slot's root key.
    let top = lay_out_with_overrides(&roots, &[Some(127), None, None]);
    assert_eq!(top[0], (0, 56));
    assert_eq!(top[1], (57, 69));
    assert_eq!(top[2], (70, 127));

    // Asking the middle slot to end at the top clamps it to one below the top slot's root key.
    let middle = lay_out_with_overrides(&roots, &[None, Some(127), None]);
    assert_eq!(middle[0], (0, 45));
    assert_eq!(middle[1], (46, 80));
    assert_eq!(middle[2], (81, 127));

    // Asking the first slot to end at key 0 clamps it to its own root key.
    let bottom = lay_out_with_overrides(&roots, &[Some(0), None, None]);
    assert_eq!(bottom[0], (0, 33));
    assert_eq!(bottom[1], (34, 69));
    assert_eq!(bottom[2], (70, 127));
    for pair in bottom.windows(2) {
        assert_eq!(pair[1].0, pair[0].1 + 1, "no gap: {bottom:?}");
    }
    for (root, range) in roots.iter().zip(&bottom) {
        let key = root_key(*root);
        assert!(
            range.0 <= key && key <= range.1,
            "slot for {root} Hz must contain root key {key}: {range:?}"
        );
    }
}

#[test]
fn an_override_on_the_top_zone_is_ignored() {
    let ranges = lay_out_with_overrides(&[220.0, 880.0], &[None, Some(60)]);
    assert_eq!(ranges[1], (ranges[1].0, 127));
    assert_eq!(ranges[1].1, 127);
}

#[test]
fn a_duplicate_root_slot_takes_its_first_override() {
    // The duplicate-root slot is below a higher root, so it is editable: the first Some in document order wins and both
    // tied roots share the one range it moved to.
    let roots = [440.0, 440.0, 880.0];
    assert_eq!([root_key(440.0), root_key(880.0)], [69, 81]);
    let first_wins = lay_out_with_overrides(&roots, &[Some(60), Some(80), None]);
    assert_eq!(first_wins, vec![(0, 69), (0, 69), (70, 127)]);
    let later_wins = lay_out_with_overrides(&roots, &[None, Some(80), None]);
    assert_eq!(later_wins, vec![(0, 80), (0, 80), (81, 127)]);
    // A patch with only a duplicate slot has one highest slot, and the top of the keyboard is fixed at 127.
    let only = lay_out_with_overrides(&[440.0, 440.0], &[Some(60), Some(80)]);
    assert_eq!(only, vec![(0, 127), (0, 127)]);
}

fn zone_at(root_hz: f32, key_low: u8, key_high: u8) -> Zone {
    Zone {
        sample: sine(440.0, 0.05),
        root_hz,
        key_low,
        key_high,
        level: 1.0,
        region: Region::whole(2_400),
    }
}

fn patch_of(zones: Vec<Zone>) -> Patch {
    Patch {
        name: "ROOT WARNINGS".to_string(),
        zones,
        launch: open_tone(),
    }
}

#[test]
fn distinct_roots_in_range_carry_no_root_key_warnings() {
    let patch = two_zones(|hz| sine(hz, 0.05));
    assert_eq!(patch.root_key_warnings(), Vec::new());

    let roots = [55.0, 220.0, 880.0];
    let ranges = lay_out(&roots);
    let zones = roots
        .iter()
        .zip(ranges)
        .map(|(root, (low, high))| zone_at(*root, low, high))
        .collect();
    assert_eq!(patch_of(zones).root_key_warnings(), Vec::new());
}

#[test]
fn a_later_duplicate_root_warns_shared_with_the_first_zone() {
    let roots = [440.0, 440.0, 880.0];
    let ranges = lay_out(&roots);
    assert_eq!(ranges, vec![(0, 75), (0, 75), (76, 127)]);
    let patch = patch_of(
        roots
            .iter()
            .zip(ranges)
            .map(|(root, (low, high))| zone_at(*root, low, high))
            .collect(),
    );
    assert_eq!(
        patch.root_key_warnings(),
        vec![ZoneRootWarning {
            zone: 1,
            warning: RootKeyWarning::Shared {
                key: 69,
                first_zone: 0,
            },
        }]
    );
}

#[test]
fn a_zone_not_covering_its_root_key_warns_not_in_range() {
    for (low, high) in [(0, 59), (61, 127), (60, 59)] {
        let patch = patch_of(vec![zone_at(midi_to_hz(60.0), low, high)]);
        assert_eq!(
            patch.root_key_warnings(),
            vec![ZoneRootWarning {
                zone: 0,
                warning: RootKeyWarning::NotInRange { key: 60 },
            }],
            "range {low}..={high} does not cover key 60"
        );
    }
}

#[test]
fn a_root_outside_the_keyboard_warns_outside_keyboard() {
    let high = patch_of(vec![zone_at(midi_to_hz(140.0), 0, 50)]);
    assert_eq!(
        high.root_key_warnings(),
        vec![ZoneRootWarning {
            zone: 0,
            warning: RootKeyWarning::OutsideKeyboard { note: 140 },
        }]
    );
    let low = patch_of(vec![zone_at(midi_to_hz(-1.0), 0, 127)]);
    assert_eq!(
        low.root_key_warnings(),
        vec![ZoneRootWarning {
            zone: 0,
            warning: RootKeyWarning::OutsideKeyboard { note: -1 },
        }]
    );
}

#[test]
fn root_key_warnings_are_reported_in_document_order() {
    let patch = patch_of(vec![
        zone_at(midi_to_hz(60.0), 60, 70),
        zone_at(midi_to_hz(60.0), 60, 70),
        zone_at(midi_to_hz(70.0), 0, 59),
        zone_at(midi_to_hz(130.0), 0, 127),
    ]);
    assert_eq!(
        patch.root_key_warnings(),
        vec![
            ZoneRootWarning {
                zone: 1,
                warning: RootKeyWarning::Shared {
                    key: 60,
                    first_zone: 0,
                },
            },
            ZoneRootWarning {
                zone: 2,
                warning: RootKeyWarning::NotInRange { key: 70 },
            },
            ZoneRootWarning {
                zone: 3,
                warning: RootKeyWarning::OutsideKeyboard { note: 130 },
            },
        ]
    );
}

#[test]
fn length_one_is_exactly_todays_note() {
    let mut sampler = at_150();
    sampler.set_pattern(pattern_with(&[
        (0, Step::note(Pitch::C, 3)),
        (1, Step::note(Pitch::C, 4)),
    ]));
    sampler.start();

    let first = render_step(&mut sampler);
    assert!(rms(&first[2_000..]) > 0.01, "step 0 sounds");
    let second = render_step(&mut sampler);
    assert!(rms(&second[2_000..]) > 0.01, "step 1 sounds");
    assert!(
        (dominant_hz(&second[2_000..], SR) - 880.0).abs() < 20.0,
        "step 1 is its own note, not the first held over"
    );
    let third = render_step(&mut sampler);
    assert!(rms(&third[2_000..]) < 0.001, "step 2 is silent");
    assert_eq!(
        sampler.sounding(),
        0,
        "the one-cell note ended at its length"
    );
}

#[test]
fn a_longer_note_holds_through_rests_and_ends_at_its_length() {
    let mut sampler = at_150();
    let held = Step {
        length: 3,
        ..Step::note(Pitch::C, 3)
    };
    sampler.set_pattern(pattern_with(&[(0, held)]));
    sampler.start();

    let step0 = render_step(&mut sampler);
    assert!(rms(&step0[2_000..]) > 0.01, "step 0 sounds");
    let step1 = render_step(&mut sampler);
    let step2 = render_step(&mut sampler);
    assert!(rms(&step1[2_000..]) > 0.01, "holds through the first rest");
    assert!(rms(&step2[2_000..]) > 0.01, "holds through the second rest");
    let step3 = render_step(&mut sampler);
    assert!(rms(&step3[2_000..]) < 0.001, "releases at its length");
    assert_eq!(sampler.sounding(), 0);
}

#[test]
fn a_new_note_still_cuts_the_held_one() {
    let mut sampler = at_150();
    let held = Step {
        length: 4,
        ..Step::note(Pitch::C, 3)
    };
    sampler.set_pattern(pattern_with(&[(0, held), (1, Step::note(Pitch::C, 4))]));
    sampler.start();

    let step0 = render_step(&mut sampler);
    assert!(
        (dominant_hz(&step0[2_000..], SR) - 440.0).abs() < 15.0,
        "step 0 is C3"
    );
    let step1 = render_step(&mut sampler);
    assert!(rms(&step1[2_000..]) > 0.01);
    assert!(
        (dominant_hz(&step1[2_000..], SR) - 880.0).abs() < 20.0,
        "the new note cut the held one and took over the pitch"
    );
}

#[test]
fn a_length_one_slide_still_glides_and_takes_the_slide_steps_length() {
    let mut sampler = at_150();
    let first = Step {
        slide: true,
        ..Step::note(Pitch::C, 3)
    };
    let second = Step {
        length: 2,
        ..Step::note(Pitch::C, 4)
    };
    sampler.set_pattern(pattern_with(&[(0, first), (1, second)]));
    sampler.start();

    render_step(&mut sampler); // step 0, C3
    let step1 = render_step(&mut sampler); // step 1, glided to C4 with length 2
    assert!(rms(&step1[2_000..]) > 0.01, "the slide sounds");
    let step2 = render_step(&mut sampler); // step 2 is a rest, still inside the slide step's length
    assert!(
        rms(&step2[2_000..]) > 0.01,
        "the slide step's length holds through the next rest"
    );
    assert!(
        dominant_hz(&step2[2_000..], SR) > 800.0,
        "still the glided note's raised pitch"
    );
    let step3 = render_step(&mut sampler);
    assert!(rms(&step3[2_000..]) < 0.001, "released at its length");
    assert_eq!(sampler.sounding(), 0);
}

#[test]
fn a_rest_clears_slide_even_when_the_note_holds() {
    let mut sampler = at_150();
    let first = Step {
        slide: true,
        length: 3,
        ..Step::note(Pitch::C, 3)
    };
    sampler.set_pattern(pattern_with(&[(0, first), (3, Step::note(Pitch::C, 4))]));
    sampler.start();

    render_step(&mut sampler); // step 0, C3 with slide
    render_step(&mut sampler); // step 1, rest: clears slide while the note holds
    render_step(&mut sampler); // step 2, rest
    let step3 = render_step(&mut sampler);
    // A fresh strike arrives at C4 at once; a surviving slide would still be climbing from C3 sixty milliseconds later.
    let late = dominant_hz(&step3[2_400..4_800], SR);
    assert!(
        (late - 880.0).abs() < 30.0,
        "the rest cleared slide, so step 3 is struck fresh at its own pitch, got {late}"
    );
}

#[test]
fn length_clips_at_the_bar_end() {
    let mut sampler = at_150();
    let long = Step {
        length: 8,
        ..Step::note(Pitch::C, 3)
    };
    sampler.set_pattern(pattern_with(&[(15, long)]));
    sampler.start_at(15);

    let step15 = render_step(&mut sampler);
    assert!(rms(&step15[2_000..]) > 0.01, "step 15 sounds");
    let wrapped = render_step(&mut sampler);
    assert!(
        rms(&wrapped[2_000..]) < 0.001,
        "the clipped note released at the wrap"
    );
    assert_eq!(sampler.sounding(), 0);
}

#[test]
fn a_keyboard_note_and_a_sequence_note_of_the_same_pitch_do_not_release_each_other() {
    // Hold C3 from the keyboard while the pattern plays C3, then let go of the key: the sequence voice keeps sounding.
    let mut sampler = at_150();
    let held = Step {
        length: 2,
        ..Step::note(Pitch::C, 3)
    };
    sampler.set_pattern(pattern_with(&[(0, held)]));
    sampler.note_on(C3, 1.0);
    sampler.start();
    let step0 = render_step(&mut sampler);
    assert!(rms(&step0[2_000..]) > 0.01);
    assert_eq!(
        sampler.sounding(),
        2,
        "keyboard and sequence each get a voice"
    );

    sampler.note_off(C3);
    assert!(!sampler.is_held(C3), "the key is up");
    let step1 = render_step(&mut sampler);
    assert!(
        rms(&step1[2_000..]) > 0.01,
        "the sequence voice kept playing"
    );
    let step2 = render_step(&mut sampler);
    assert!(rms(&step2[2_000..]) < 0.001, "the sequence note ended");
    assert_eq!(sampler.sounding(), 0);

    // A held key survives the sequence note's release; a stop releases it too.
    let mut sampler = at_150();
    sampler.set_pattern(pattern_with(&[(0, Step::note(Pitch::C, 3))]));
    sampler.note_on(C3, 1.0);
    sampler.start();
    render_step(&mut sampler); // step 0: the sequence strikes C3 too
    let step1 = render_step(&mut sampler); // step 1 is a rest: the sequence note releases
    assert!(rms(&step1[2_000..]) > 0.01, "the held key keeps sounding");
    assert!(sampler.is_held(C3));
    assert_eq!(sampler.held().collect::<Vec<_>>(), vec![C3]);
    assert_eq!(sampler.sounding(), 1);
    sampler.stop();
    render_step(&mut sampler);
    render_step(&mut sampler);
    assert_eq!(sampler.sounding(), 0, "stop releases the held key");
}

#[test]
fn held_and_is_held_report_keyboard_notes_only() {
    let mut sampler = at_150();
    let held = Step {
        length: 4,
        ..Step::note(Pitch::C, 3)
    };
    sampler.set_pattern(pattern_with(&[(0, held)]));
    sampler.start();
    render_step(&mut sampler);
    assert!(sampler.sounding() >= 1, "the sequence note is sounding");
    assert!(!sampler.is_held(C3), "a sequence note is not a held key");
    assert_eq!(sampler.held().count(), 0);

    sampler.note_on(C4, 1.0);
    assert!(sampler.is_held(C4), "the keyboard note is");
    assert_eq!(sampler.held().collect::<Vec<_>>(), vec![C4]);
    sampler.note_off(C4);
    assert!(!sampler.is_held(C4));
    assert_eq!(sampler.held().count(), 0);
}

#[test]
fn retrigger_off_keeps_the_lfo_free_running() {
    let mut sampler = at_150();
    sampler.set_params(open_tone(), [pan_lfo(0), flat()], 0);
    sampler.start();
    let step1 = render_steps(&mut sampler, 1);
    let step5 = render_steps(&mut sampler, 4);
    assert!(
        (step5 - step1).abs() > 0.01,
        "OFF leaves the saw moving: {step1} -> {step5}"
    );
}

#[test]
fn a_four_step_retrigger_restarts_on_steps_one_five_and_nine() {
    let mut sampler = at_150();
    sampler.set_params(open_tone(), [pan_lfo(4), flat()], 0);
    sampler.start();
    let step1 = render_steps(&mut sampler, 1);
    let step4 = render_steps(&mut sampler, 3);
    assert!(
        (step4 - step1).abs() > 0.01,
        "the phase moves between resets: {step1} -> {step4}"
    );
    let step5 = render_steps(&mut sampler, 1);
    assert!(
        (step5 - step1).abs() < 1e-4,
        "step 5 resets to step 1's phase: {step1} -> {step5}"
    );
    let _ = render_steps(&mut sampler, 3);
    let step9 = render_steps(&mut sampler, 1);
    assert!(
        (step9 - step1).abs() < 1e-4,
        "step 9 resets again: {step1} -> {step9}"
    );
}

#[test]
fn a_retrigger_longer_than_the_pattern_keeps_counting_across_a_pattern_switch() {
    let mut sampler = at_150();
    sampler.set_pattern(pattern_with(&[(0, Step::note(Pitch::C, 3))]));
    sampler.set_params(open_tone(), [pan_lfo(20), flat()], 0);
    sampler.start();
    let step1 = render_steps(&mut sampler, 1);
    let _ = render_steps(&mut sampler, 15);
    sampler.set_pattern(Arc::new(Pattern::empty()));
    let step20 = render_steps(&mut sampler, 4);
    assert!(
        (step20 - step1).abs() > 0.01,
        "the count carries across the pattern switch: {step1} -> {step20}"
    );
    let step21 = render_steps(&mut sampler, 1);
    assert!(
        (step21 - step1).abs() < 1e-4,
        "step 21, the fifth step of the next pattern, resets: {step1} -> {step21}"
    );
}

#[test]
fn reverse_still_retriggers_on_clock_steps() {
    let mut sampler = at_150();
    sampler.set_reverse(true);
    sampler.set_params(open_tone(), [pan_lfo(4), flat()], 0);
    sampler.start();
    let step1 = render_steps(&mut sampler, 1);
    let _ = render_steps(&mut sampler, 3);
    let step5 = render_steps(&mut sampler, 1);
    assert!(
        (step5 - step1).abs() < 1e-4,
        "REVERSE counts clock steps, not sounding indices: {step1} -> {step5}"
    );
}

#[test]
fn changing_the_retrigger_mid_run_takes_effect_at_the_next_step() {
    let tone = open_tone();
    let mut sampler = at_150();
    sampler.set_params(tone, [pan_lfo(0), flat()], 0);
    sampler.start();
    let _ = render_steps(&mut sampler, 3);
    sampler.set_params(tone, [pan_lfo(4), flat()], 0);
    let step5 = render_steps(&mut sampler, 2);

    let mut fresh = at_150();
    fresh.set_params(tone, [pan_lfo(4), flat()], 0);
    fresh.start();
    let step1 = render_steps(&mut fresh, 1);
    assert!(
        (step5 - step1).abs() < 1e-4,
        "the new interval resets on the next delivered step: {step5} vs {step1}"
    );
}

#[test]
fn resuming_re_arms_the_retrigger() {
    let tone = open_tone();
    let lfos = [pan_lfo(4), flat()];
    let mut sampler = at_150();
    sampler.set_params(tone, lfos, 0);
    sampler.start();
    let _ = render_steps(&mut sampler, 3);
    let paused_at = sampler.pan();
    sampler.pause();
    sampler.resume();
    let resumed = render_steps(&mut sampler, 1);

    let mut fresh = at_150();
    fresh.set_params(tone, lfos, 0);
    fresh.start();
    let step1 = render_steps(&mut fresh, 1);
    assert!(
        (resumed - step1).abs() < 1e-4,
        "resume re-arms the LFO reset on its first step: {resumed} vs {step1}"
    );
    assert!(
        (resumed - paused_at).abs() > 0.01,
        "the resumed phase is not where the pause left it: {paused_at} -> {resumed}"
    );
}

#[test]
fn a_sampler_with_no_midi_effect_keeps_its_slide_and_length_behaviour() {
    let first = Step {
        slide: true,
        ..Step::note(Pitch::C, 3)
    };
    let second = Step {
        length: 2,
        ..Step::note(Pitch::C, 4)
    };
    let pattern = || pattern_with(&[(0, first), (1, second)]);
    let render_all = |sampler: &mut Sampler| -> Vec<f32> {
        let mut out = Vec::new();
        for _ in 0..4 {
            out.extend(render_step(sampler));
        }
        out
    };
    let mut plain = at_150();
    plain.set_pattern(pattern());
    plain.start();
    let plain_out = render_all(&mut plain);
    let mut off = at_150();
    off.set_midi_fx([None, None]);
    off.set_pattern(pattern());
    off.start();
    let off_out = render_all(&mut off);
    assert_eq!(plain_out, off_out, "no-effect path is bit-identical");

    let mut sampler = at_150();
    sampler.set_midi_fx([None, None]);
    sampler.set_pattern(pattern());
    sampler.start();
    render_step(&mut sampler);
    let step1 = render_step(&mut sampler);
    let step2 = render_step(&mut sampler);
    let step3 = render_step(&mut sampler);
    assert!(rms(&step1[2_000..]) > 0.01);
    assert!(
        dominant_hz(&step2[2_000..], SR) > 800.0,
        "the slide and its length behave as before"
    );
    assert!(rms(&step3[2_000..]) < 0.001);
}

#[test]
fn a_sampler_chord_plays_all_generated_voices_from_one_step() {
    let mut sampler = at_150();
    sampler.set_midi_fx([
        Some(midi_fx::Setting::chord(
            ChordType::Major,
            ChordSpread::Close,
            0.0,
            false,
        )),
        None,
    ]);
    sampler.set_pattern(pattern_with(&[(0, Step::note(Pitch::C, 3))]));
    sampler.start();
    let first = render_step(&mut sampler);
    assert_eq!(sampler.sounding(), 3, "one step became a three-note chord");
    assert!(rms(&first[1_000..]) > 0.01);

    let next = render_step(&mut sampler);
    assert!(
        rms(&next[2_000..]) < 0.001,
        "the chord released at the step boundary"
    );
    assert_eq!(sampler.sounding(), 0);
}

#[test]
fn a_sampler_midi_delay_echoes_pattern_notes_and_live_keys() {
    fn pattern_run(feedback: f32) -> Vec<f32> {
        let mut sampler = at_150();
        sampler.set_midi_fx([
            Some(midi_fx::Setting::midi_delay(
                Division::Sixteenth,
                feedback,
                0.5,
            )),
            None,
        ]);
        sampler.set_pattern(pattern_with(&[(0, Step::note(Pitch::C, 3))]));
        sampler.start();
        let mut out = Vec::new();
        for _ in 0..3 {
            out.extend(render_step(&mut sampler));
        }
        out
    }
    let wet = pattern_run(0.8);
    let dry = pattern_run(0.0);
    assert!(rms(&wet[1000..3000]) > 0.01, "dry step sounds");
    assert!(
        rms(&wet[6_300..7_100]) > 0.002,
        "echo arrives at the division: {}",
        rms(&wet[6_300..7_100])
    );
    assert!(
        rms(&dry[6_300..7_100]) < 0.0005,
        "zero feedback has no echo: {}",
        rms(&dry[6_300..7_100])
    );

    let mut live = at_150();
    live.set_midi_fx([
        Some(midi_fx::Setting::midi_delay(Division::Sixteenth, 0.8, 0.5)),
        None,
    ]);
    live.midi_note_on(C4, 127, false);
    let mut first = vec![0.0f32; STEP];
    live.render(&mut first);
    assert!(rms(&first[1_000..3_000]) > 0.01);
    live.midi_note_off(C4);
    let mut second = vec![0.0f32; STEP];
    live.render(&mut second);
    assert!(
        rms(&second[1_000..2_000]) > 0.002,
        "the live key echoes after release: {}",
        rms(&second[1_000..2_000])
    );
}

#[test]
fn stopping_a_sampler_flushes_scheduled_midi_effect_notes() {
    let mut sampler = at_150();
    sampler.set_midi_fx([
        Some(midi_fx::Setting::midi_delay(Division::Sixteenth, 0.8, 0.5)),
        None,
    ]);
    sampler.set_pattern(pattern_with(&[(0, Step::note(Pitch::C, 3))]));
    sampler.start();
    let _ = render_step(&mut sampler);
    sampler.stop();
    let mut after = vec![0.0f32; STEP * 3];
    sampler.render(&mut after);
    assert!(
        rms(&after[1_000..]) < 1e-4,
        "stop flushed pending echoes: {}",
        rms(&after[1_000..])
    );
}

fn render_span(sampler: &mut Sampler, samples: usize) -> Vec<f32> {
    let mut buf = vec![0.0f32; samples];
    sampler.render(&mut buf);
    buf
}

/// A half-second 600 Hz file rooted at middle C over the whole keyboard, tone wide open.
fn stretch_patch(region: Region) -> Patch {
    let sample = sine(600.0, 0.5);
    let len = sample.len();
    Patch {
        name: "STRETCH".to_string(),
        zones: vec![Zone {
            sample,
            root_hz: midi_to_hz(f32::from(C4)),
            key_low: 0,
            key_high: 127,
            level: 1.0,
            region: Region {
                start: region.start,
                end: if region.end > 0.0 {
                    region.end
                } else {
                    len as f32
                },
                sustain: region.sustain,
            },
        }],
        launch: open_tone(),
    }
}

fn stretch_sampler() -> Sampler {
    let mut sampler = Sampler::new(SR, Arc::new(stretch_patch(Region::whole(0))));
    sampler.set_bpm(130.0);
    sampler
}

#[test]
fn stretch_keeps_duration_while_a_higher_key_raises_pitch() {
    let mut root = stretch_sampler();
    root.set_stretch(true);
    root.note_on(C4, 1.0);
    let root_buf = render_span(&mut root, 36_000);
    let root_len = last_audible(&root_buf, 1e-3);
    let root_hz = dominant_hz(&root_buf[4_000..12_000], SR);
    assert!(
        (root_hz - 600.0).abs() < 20.0,
        "the root note should sound the file's 600 Hz, got {root_hz}"
    );
    assert!(
        (root_len as i64 - 24_000).abs() < 2_500,
        "the root note spans the half-second file, got {root_len}"
    );

    let mut high = stretch_sampler();
    high.set_stretch(true);
    high.note_on(C4 + 12, 1.0);
    let high_buf = render_span(&mut high, 36_000);
    let high_len = last_audible(&high_buf, 1e-3);
    let high_hz = dominant_hz(&high_buf[4_000..12_000], SR);
    assert!(
        (high_hz - 1_200.0).abs() < 40.0,
        "an octave up should double the pitch to 1200 Hz, got {high_hz}"
    );
    assert!(
        high_len.abs_diff(root_len) <= 1_000,
        "STRETCH keeps the same duration across keys: root {root_len}, high {high_len}"
    );

    let mut tape = stretch_sampler();
    tape.set_stretch(false);
    tape.note_on(C4 + 12, 1.0);
    let tape_buf = render_span(&mut tape, 36_000);
    let tape_len = last_audible(&tape_buf, 1e-3);
    let tape_hz = dominant_hz(&tape_buf[4_000..12_000], SR);
    assert!(
        (tape_hz - 1_200.0).abs() < 40.0,
        "tape playback an octave up is 1200 Hz, got {tape_hz}"
    );
    assert!(
        tape_len + 6_000 < high_len,
        "with STRETCH off the octave-up note is shorter: tape {tape_len}, stretch {high_len}"
    );
}

#[test]
fn stretch_scales_duration_with_tempo_at_fixed_pitch() {
    let duration_at = |bpm: f32| {
        let mut sampler = stretch_sampler();
        sampler.set_stretch(true);
        sampler.set_bpm(bpm);
        sampler.note_on(C4, 1.0);
        let buf = render_span(&mut sampler, 60_000);
        let hz = dominant_hz(&buf[4_000..12_000], SR);
        assert!(
            (hz - 600.0).abs() < 20.0,
            "bpm {bpm}: pitch must stay at 600 Hz, got {hz}"
        );
        last_audible(&buf, 1e-3)
    };
    let at_130 = duration_at(130.0);
    let at_260 = duration_at(260.0);
    let at_65 = duration_at(65.0);
    assert!(
        at_260.abs_diff(at_130 / 2) <= 1_500,
        "260 BPM halves the duration: 130 {at_130}, 260 {at_260}"
    );
    assert!(
        at_65.abs_diff(at_130 * 2) <= 2_000,
        "65 BPM doubles the duration: 130 {at_130}, 65 {at_65}"
    );
}

#[test]
fn stretch_off_matches_the_tape_path() {
    let mut wired = stretch_sampler();
    wired.set_stretch(false);
    wired.set_bpm(130.0);
    wired.note_on(C4 + 12, 1.0);
    let mut plain = stretch_sampler();
    plain.note_on(C4 + 12, 1.0);
    let a = render_span(&mut wired, 24_000);
    let b = render_span(&mut plain, 24_000);
    assert_eq!(a, b, "stretch off must match the unwired tape path exactly");
}

#[test]
fn stretch_mode_is_sampled_at_note_on() {
    let mut sampler = stretch_sampler();
    sampler.set_stretch(false);
    sampler.note_on(C4 - 12, 1.0); // tape: 300 Hz, lasts 1 s from the half-second file
    let _ = render_span(&mut sampler, 4_800); // 0.1 s
    sampler.set_stretch(true);
    sampler.set_bpm(260.0);
    sampler.note_on(C4 + 24, 1.0); // stretched: 2400 Hz, half a second / 2 = 0.25 s
    let rest = render_span(&mut sampler, 48_000); // 1.0 s

    // The earlier note was struck in tape mode and keeps it and its tempo: it is still at 300 Hz
    // well past where a stretched speed-2 note would have run out.
    let held = &rest[24_000..36_000];
    assert!(
        amplitude_at(held, 300.0) > 0.05,
        "the held tape note keeps playing at 300 Hz, got {}",
        amplitude_at(held, 300.0)
    );

    // The new note uses stretch and the new tempo: 2400 Hz while sounding, then gone after 0.25 s.
    let early = &rest[1_000..10_000];
    let after = &rest[16_000..24_000];
    let early_high = amplitude_at(early, 2_400.0);
    let after_high = amplitude_at(after, 2_400.0);
    assert!(
        early_high > 0.05,
        "the new note sounds at 2400 Hz, got {early_high}"
    );
    assert!(
        after_high < early_high * 0.2,
        "the stretched note ends at the new tempo: early {early_high}, after {after_high}"
    );
    assert!(
        amplitude_at(after, 300.0) > 0.05,
        "the held tape note still sounds under it"
    );
}

#[test]
fn a_stretch_loop_keeps_wrapping_at_the_same_pitch() {
    let region = Region {
        start: 0.0,
        end: 24_000.0,
        sustain: Some(Loop {
            start: 4_800.0,
            end: 14_400.0,
        }),
    };
    let mut sampler = Sampler::new(SR, Arc::new(stretch_patch(region)));
    sampler.set_bpm(130.0);
    sampler.set_stretch(true);
    sampler.note_on(C4, 1.0);
    let buf = render_span(&mut sampler, 60_000);
    for (index, window) in buf.as_chunks::<6_000>().0.iter().enumerate() {
        assert!(
            rms(window) > 0.02,
            "a stretch loop never goes silent: window {index}, rms {}",
            rms(window)
        );
        let hz = dominant_hz(window, SR);
        assert!(
            (hz - 600.0).abs() < 30.0,
            "a stretch loop holds its pitch: window {index}, got {hz}"
        );
    }
}

#[test]
fn a_stretched_note_follows_a_glide_without_changing_duration() {
    let render = |glide: bool| {
        let mut machine = SamplerMachine::new(SR, Arc::new(stretch_patch(Region::whole(0))));
        machine.set_bpm(130.0);
        machine.set_stretch(true);
        let id = machine.strike(C4, 1.0, false).expect("the zone plays");
        let mut buf = vec![0.0f32; 12_000];
        machine.render(&mut buf);
        if glide {
            assert!(machine.glide_note(id, C4 + 12), "glide finds the voice");
        }
        let mut tail = vec![0.0f32; 36_000];
        machine.render(&mut tail);
        buf.extend_from_slice(&tail);
        buf
    };
    let flat = render(false);
    let glided = render(true);
    let before = dominant_hz(&glided[4_000..10_000], SR);
    let after = dominant_hz(&glided[21_000..23_500], SR);
    assert!((before - 600.0).abs() < 20.0, "before glide {before} Hz");
    assert!(
        (after - 1_200.0).abs() < 50.0,
        "an octave glide raises the stretched voice to 1200 Hz, got {after}"
    );
    let flat_len = last_audible(&flat, 1e-3);
    let glided_len = last_audible(&glided, 1e-3);
    assert!(
        flat_len.abs_diff(glided_len) <= 500,
        "a glide does not change the stretched duration: flat {flat_len}, glided {glided_len}"
    );
}

#[test]
fn a_stretched_note_follows_an_lfo_on_pitch_without_changing_duration() {
    let lfo = |depth: f32| Setting {
        rate: 0.85,
        shape: Shape::Sine,
        dest: Dest::Pitch,
        depth,
        retrigger: 0,
        on: true,
    };
    let render = |depth: f32| {
        let mut machine = SamplerMachine::new(SR, Arc::new(stretch_patch(Region::whole(0))));
        machine.set_bpm(130.0);
        machine.set_stretch(true);
        machine.set_params(open_tone(), [lfo(depth), flat()], 0);
        machine.note_on(C4, 1.0);
        let mut buf = vec![0.0f32; 36_000];
        machine.render(&mut buf);
        buf
    };
    let flat = render(0.0);
    let swung = render(1.0);
    let flat_len = last_audible(&flat, 1e-3);
    let swung_len = last_audible(&swung, 1e-3);
    assert!(
        flat_len.abs_diff(swung_len) <= 500,
        "a pitch LFO does not change the stretched duration: flat {flat_len}, swung {swung_len}"
    );
    let values: Vec<f32> = swung[..24_000]
        .chunks(1_200)
        .map(|window| dominant_hz(window, SR))
        .collect();
    let low = values.iter().fold(f32::INFINITY, |m, v| m.min(*v));
    let high = values.iter().fold(0.0f32, |m, v| m.max(*v));
    assert!(
        low < 400.0 && high > 900.0,
        "STRETCH follows the pitch LFO across its swing, measured {low}..={high}"
    );
}

#[test]
fn a_stretched_note_follows_a_mid_note_tuning_change_without_changing_duration() {
    let render = |retune: bool| {
        let mut machine = SamplerMachine::new(SR, Arc::new(stretch_patch(Region::whole(0))));
        machine.set_bpm(130.0);
        machine.set_stretch(true);
        machine.set_params(open_tone(), [flat(), flat()], 0);
        machine.note_on(C4, 1.0);
        let mut buf = vec![0.0f32; 12_000];
        machine.render(&mut buf);
        if retune {
            let tone = Tone {
                tuning: 0.75,
                ..open_tone()
            };
            machine.set_params(tone, [flat(), flat()], 0);
        }
        let mut tail = vec![0.0f32; 36_000];
        machine.render(&mut tail);
        buf.extend_from_slice(&tail);
        buf
    };
    let flat = render(false);
    let retuned = render(true);
    let before = dominant_hz(&retuned[4_000..10_000], SR);
    let after = dominant_hz(&retuned[13_000..20_000], SR);
    assert!((before - 600.0).abs() < 20.0, "before retune {before} Hz");
    let expected = 600.0 * 2f32.powf(6.0 / 12.0);
    assert!(
        (after - expected).abs() < 40.0,
        "TUNING +6 semitones raises the stretched voice to {expected} Hz, got {after}"
    );
    let flat_len = last_audible(&flat, 1e-3);
    let retuned_len = last_audible(&retuned, 1e-3);
    assert!(
        flat_len.abs_diff(retuned_len) <= 500,
        "a live TUNING change does not change the stretched duration: flat {flat_len}, retuned {retuned_len}"
    );
}

fn sampler_machine(live: bool, patch: Patch) -> SamplerMachine {
    let mut machine = SamplerMachine::new(SR, Arc::new(patch));
    machine.set_params(open_tone(), [flat(), flat()], 0);
    machine.set_bpm(130.0);
    machine.set_stretch(true);
    machine.set_live(live);
    machine
}

fn render_machine(machine: &mut SamplerMachine, samples: usize) -> Vec<f32> {
    let mut buf = vec![0.0f32; samples];
    machine.render(&mut buf);
    buf
}

/// A 1 s pad-like chord (220, 277.18 and 329.63 Hz, four harmonics each) rooted at middle C,
/// tone wide open.
fn pad_patch() -> Patch {
    let partials = pad_partials();
    let sample: Arc<[f32]> = (0..SR as usize)
        .map(|i| {
            let t = i as f32 / SR;
            let mut value = 0.0f32;
            for &hz in &partials {
                value += (core::f32::consts::TAU * hz * t).sin();
            }
            value / partials.len() as f32
        })
        .collect::<Vec<_>>()
        .into();
    Patch {
        name: "PAD".to_string(),
        zones: vec![Zone {
            sample,
            root_hz: midi_to_hz(f32::from(C4)),
            key_low: 0,
            key_high: 127,
            level: 1.0,
            region: Region::whole(SR as usize),
        }],
        launch: open_tone(),
    }
}

/// The four harmonics of each note in the test chord.
fn pad_partials() -> Vec<f32> {
    [220.0f32, 277.18, 329.63]
        .iter()
        .flat_map(|fundamental| (1..=4).map(move |harmonic| fundamental * harmonic as f32))
        .collect()
}

/// RMS of what remains after removing the best-fit sine and cosine at each partial, relative to
/// the buffer's own RMS: the out-of-band artifact energy.
fn out_of_partial_energy(buf: &[f32], partials: &[f32]) -> f32 {
    let mut residual = buf.to_vec();
    for &hz in partials {
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (index, &sample) in residual.iter().enumerate() {
            let phase = std::f64::consts::TAU * f64::from(hz) * index as f64 / f64::from(SR);
            re += f64::from(sample) * phase.cos();
            im += f64::from(sample) * phase.sin();
        }
        let scale = 2.0 / residual.len() as f64;
        let cosine = re * scale;
        let sine = im * scale;
        for (index, sample) in residual.iter_mut().enumerate() {
            let phase = std::f64::consts::TAU * f64::from(hz) * index as f64 / f64::from(SR);
            *sample -= (cosine * phase.cos() + sine * phase.sin()) as f32;
        }
    }
    rms(&residual) / rms(buf).max(1e-6)
}

#[test]
fn hi_q_sampler_keeps_pitch_and_tempo() {
    let rendered = |live: bool| {
        let mut machine = sampler_machine(live, stretch_patch(Region::whole(0)));
        machine.note_on(C4 + 12, 1.0);
        render_machine(&mut machine, 36_000)
    };
    let live = rendered(true);
    let hi_q = rendered(false);
    assert!(hi_q.iter().all(|value| value.is_finite()));
    for (name, out) in [("LIVE", &live), ("HI-Q", &hi_q)] {
        let hz = dominant_hz(&out[4_000..12_000], SR);
        assert!(
            (hz - 1_200.0).abs() < 60.0,
            "{name} at an octave above the root plays 1200 Hz, got {hz}"
        );
        let len = last_audible(out, 1e-3);
        assert!(
            len.abs_diff(24_000) <= 2_500,
            "{name} keeps the half-second span under stretch, got {len}"
        );
    }
    let live_len = last_audible(&live, 1e-3);
    let hi_q_len = last_audible(&hi_q, 1e-3);
    assert!(
        live_len.abs_diff(hi_q_len) <= 1_500,
        "HI-Q and LIVE agree on duration: LIVE {live_len}, HI-Q {hi_q_len}"
    );
    assert!(hi_q != live, "HI-Q is the spectral engine");

    // The Sampler wrapper reaches the same quality switch.
    let mut wrapper = stretch_sampler();
    wrapper.set_stretch(true);
    wrapper.set_live(false);
    wrapper.note_on(C4 + 12, 1.0);
    let wrapper_out = render_span(&mut wrapper, 36_000);
    let wrapper_hz = dominant_hz(&wrapper_out[4_000..12_000], SR);
    assert!(
        (wrapper_hz - 1_200.0).abs() < 60.0,
        "Sampler::set_live(false) renders HI-Q at 1200 Hz, got {wrapper_hz}"
    );
    assert!(
        last_audible(&wrapper_out, 1e-3).abs_diff(24_000) <= 2_500,
        "Sampler::set_live(false) keeps the stretched duration"
    );

    // A harmonic-rich chord pad stretched to twice its span: HI-Q leaves less out-of-band artifact energy.
    let pad = pad_patch();
    let partials = pad_partials();
    let render_pad = |live: bool| {
        let mut machine = SamplerMachine::new(SR, Arc::new(pad.clone()));
        machine.set_params(open_tone(), [flat(), flat()], 0);
        machine.set_bpm(65.0);
        machine.set_stretch(true);
        machine.set_live(live);
        machine.note_on(C4, 1.0);
        let out = render_machine(&mut machine, 60_000);
        out_of_partial_energy(&out[8_000..23_360], &partials)
    };
    let live_artifact = render_pad(true);
    let hi_q_artifact = render_pad(false);
    assert!(live_artifact > 0.05 && hi_q_artifact > 0.0);
    assert!(
        hi_q_artifact < live_artifact * 0.5,
        "HI-Q has lower out-of-band artifact energy than LIVE on a chord pad: HI-Q {hi_q_artifact}, LIVE {live_artifact}"
    );
}

#[test]
fn sampler_quality_is_sampled_at_note_on() {
    let mut steady = sampler_machine(true, stretch_patch(Region::whole(0)));
    steady.note_on(C4 + 12, 1.0);
    let expected = render_machine(&mut steady, 36_000);

    let mut toggled = sampler_machine(true, stretch_patch(Region::whole(0)));
    toggled.note_on(C4 + 12, 1.0);
    let mut out = render_machine(&mut toggled, 6_000);
    toggled.set_live(false);
    out.extend(render_machine(&mut toggled, 30_000));
    assert_eq!(
        out, expected,
        "a sounding note keeps the quality it was struck with"
    );

    let mut hi_q = sampler_machine(false, stretch_patch(Region::whole(0)));
    hi_q.note_on(C4 + 12, 1.0);
    let hi_q_out = render_machine(&mut hi_q, 36_000);
    assert!(
        hi_q_out != expected,
        "a note struck after the toggle uses the new HI-Q quality"
    );
    let hz = dominant_hz(&hi_q_out[4_000..12_000], SR);
    assert!(
        (hz - 1_200.0).abs() < 60.0,
        "the new HI-Q note plays 1200 Hz, got {hz}"
    );
    let len = last_audible(&hi_q_out, 1e-3);
    assert!(
        len.abs_diff(24_000) <= 2_500,
        "the new HI-Q note keeps the stretched duration, got {len}"
    );
}

#[test]
fn hi_q_sampler_with_no_sample_is_silent_and_finite() {
    let empty: Arc<[f32]> = Arc::from(Vec::<f32>::new());
    let patch = Patch {
        name: "EMPTY".to_string(),
        zones: vec![Zone {
            sample: empty,
            root_hz: 440.0,
            key_low: 0,
            key_high: 127,
            level: 1.0,
            region: Region::whole(0),
        }],
        launch: open_tone(),
    };
    let mut machine = sampler_machine(false, patch);
    machine.note_on(C4, 1.0);
    let out = render_machine(&mut machine, 2_400);
    assert!(
        out.iter().all(|value| value.is_finite() && *value == 0.0),
        "a HI-Q sampler with no sample renders finite silence"
    );
}
