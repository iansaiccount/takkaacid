//! What a rack file does to a session, decided where a test can call it.
//!
//! `main` is a binary no test can construct, so a recall's decisions — which machines, which selection, what the panel
//! forgets, which kits and ports are owed — live in `rack_recall` and this file is where they are pinned. What `main` keeps
//! is the decoding and the MIDI, and it performs them from `Recalled`.

use acid_app::device::{DeviceKind, Rack, Scheme};
use acid_app::effects::Routing;
use acid_app::midi::route::{Channel, Ports, Role};
use acid_app::persist::{
    self, Knobs, RackDocument, SAVE_VERSION, SavedDevice, SavedInputs, SavedLfo, SavedSampler,
};
use acid_app::rack_recall;
use acid_app::ui::PanelState;
use acid_core::bank::PatternBank;

/// One machine as the file stores it, with every field set to something a default would not produce.
fn a_saved_device(
    number: usize,
    name: &str,
    kind: &str,
    kit: Option<&str>,
    port: &str,
) -> SavedDevice {
    SavedDevice {
        number,
        name: name.to_string(),
        kind: kind.to_string(),
        scheme: if number == 2 {
            "VINYL NOIR".to_string()
        } else {
            "BLACK".to_string()
        },
        inputs: SavedInputs {
            ports: Ports::Named(vec![port.to_string()]),
            channel: Channel::One(1),
            role: Role::PlayAndControl,
        },
        bank: if number == 1 {
            PatternBank::factory()
        } else {
            PatternBank::new_empty()
        },
        knobs: Knobs {
            cutoff: 0.1 * number as f32,
            ..Knobs::default()
        },
        swing: 0.0,
        kit: kit.map(str::to_string),
        // A mix a default would not produce, so a recall that dropped it is caught rather than hidden by the defaults.
        mix: persist::Mix {
            pan: -0.5 * number as f32,
            slots: [
                acid_app::persist::SavedSlot {
                    kind: acid_app::effects::EffectKind::Phaser.index() as u8,
                    routing: Routing::Send.index() as u8,
                    sidechain: 0,
                    key_pre: false,
                    on: true,
                    knobs: [0.1 * number as f32, 0.4, 0.6, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                    switches: [true, false],
                    mode: 0,
                    sample: None,
                },
                acid_app::persist::SavedSlot {
                    kind: acid_app::effects::EffectKind::Crush.index() as u8,
                    routing: Routing::Send.index() as u8,
                    sidechain: 0,
                    key_pre: false,
                    on: number == 1,
                    knobs: [0.9, 0.2, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                    switches: [false, true],
                    mode: 0,
                    sample: None,
                },
            ],
            sends: [0.1 * number as f32, 0.25],
            global_sends: [0.05 * number as f32, 0.3],
            sends_pre: number == 2,
            eq_on: true,
            eq_low: 0.6,
            eq_mid: 0.4,
            eq_high: 0.8,
        },
        // A sampler's half, set to something a default would not produce: a named patch, a `ZONE` and an LFO routed.
        sampler: SavedSampler {
            patch: (kind == "SAMPLER").then(|| "SAMPLER INIT".to_string()),
            // `SAMPLER INIT` is one zone over the whole keyboard, so zero is the only zone a document can hold: the clamp
            // of a larger one is `tests/persist.rs`'s `a_zone_index_past_the_patch_is_clamped`.
            zone: 0,
            stretch: kind == "SAMPLER" || kind == "POLYSAMPLER",
            stretch_live: kind == "SAMPLER" || kind == "POLYSAMPLER",
            lfos: [
                SavedLfo {
                    rate: 0.3 * number as f32,
                    shape: 2,
                    dest: 3,
                    depth: 0.8,
                    retrigger: 12,
                    on: true,
                },
                SavedLfo::default(),
            ],
        },
        muted: false,
        fm: Default::default(),
        junior: Default::default(),
        texzy: Default::default(),
        ceazy: Default::default(),
        corgy: Default::default(),
        replayer: Default::default(),
        chopper: Default::default(),
        repeat_random: Default::default(),
        random: Default::default(),
        clip_automation: Vec::new(),
        amp_env: None,
    }
}

#[test]
fn a_recall_replaces_the_machines_and_answers_what_is_left_to_do() {
    // One acid line at 140 with a bank file open and a card showing a machine that is about to be gone.
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    rack.set_tempo_bpm(140.0);
    // The machine that is about to be replaced is muted, running backwards and transposed, so "a restart forgets it" is
    // proved by the recall rather than restated by the defaults of machines that were never touched.
    rack.devices()[0].state.set_mute(true);
    rack.devices()[0].state.set_reversed(true);
    rack.devices()[0].state.set_transpose(-7);
    rack.click_solo(0, false);
    let mut panel = PanelState::default();
    panel.songs.bank_file = Some("Live".to_string());
    panel.open_device_card(0);
    panel.dirty = false;

    let document = RackDocument {
        version: SAVE_VERSION,
        devices: vec![
            a_saved_device(1, "KIT", "DRUMS", Some("909"), "Port A"),
            a_saved_device(2, "BASS", "ACID", None, "Port B"),
            // A sampler, so a recall's carrying of its own half — the patch by name and the LFO routed into it — is read
            // back here rather than assumed from the fact that a document was poured at all.
            a_saved_device(3, "CHOIR", "SAMPLER", None, "Port A"),
        ],
        global: persist::GlobalMix {
            master: 0.4,
            eq_on: true,
            eq_low: 0.3,
            eq_mid: 0.7,
            eq_high: 0.5,
            ..acid_app::persist::GlobalMix::default()
        },
        performance: Default::default(),
    };

    let recalled = rack_recall::recall(&mut rack, &mut panel, &document, &["Port A".to_string()]);

    let names: Vec<&str> = rack.devices().iter().map(|one| one.name.as_str()).collect();
    assert_eq!(
        names,
        ["KIT", "BASS", "CHOIR"],
        "the document's machines, in order"
    );
    assert_eq!(rack.devices()[0].kind(), DeviceKind::Drums);
    assert_eq!(rack.devices()[1].scheme, Scheme::VinylNoir);
    assert_eq!(
        rack.devices()[0].bank,
        document.devices[0].bank,
        "a machine's own bank came with it"
    );
    assert_eq!(rack.selected(), 0, "the panel shows the file's first");
    assert_eq!(rack.tempo_bpm(), 140.0, "a rack file brings no clock");

    // What a restart forgets, a recall forgets: nothing is muted, nothing runs backwards and nothing is transposed.
    for device in rack.devices() {
        assert!(!device.state.is_muted(), "a recall leaves every machine on");
        assert!(
            !device.state.is_reversed(),
            "and every one of them running forwards"
        );
        assert_eq!(device.state.transpose(), 0, "and in tune");
    }
    assert!(rack.soloed().is_empty(), "a recall forgets solo too");
    for device in rack.devices() {
        assert!(!device.state.solo_active(), "and every solo gate is clear");
    }

    // A sampler's own half comes with the machine: the patch *by name*, because a factory patch is code a file never carries,
    // and the LFO the file routed. A recall that dropped either would leave the machine on the first patch, unmodulated.
    let choir = rack.devices()[2].state.clone();
    assert_eq!(choir.kind, DeviceKind::Sampler);
    assert_eq!(
        choir.want_patch().as_deref(),
        Some("SAMPLER INIT"),
        "the patch the file named is the one the machine is waiting for"
    );
    assert_eq!(
        choir.lfo(0),
        (&document.devices[2].sampler.lfos[0]).into(),
        "and the first LFO is the one the file routed"
    );
    assert_eq!(
        choir.lfo(1),
        acid_core::lfo::Setting::default(),
        "the second is flat, as the file left it"
    );

    assert!(panel.dirty, "the session changed under the player");
    assert_eq!(
        panel.songs.bank_file, None,
        "the bank file belonged to machines that are gone"
    );
    assert!(
        panel.device_card.open.is_none(),
        "the card pointed at a machine that is no longer there"
    );

    assert_eq!(
        recalled.kits,
        vec![(0, "909".to_string())],
        "the machine whose kit must be decoded"
    );
    assert_eq!(
        recalled.unopened_ports,
        vec!["Port B".to_string()],
        "the port this machine has not got, named once"
    );
}

/// A drum machine's `SWAP` mapping is runtime performance state, never saved: a song or rack load builds every machine
/// anew, so a mapping shuffled in the old session is identity again.
#[test]
fn a_rack_or_song_load_puts_the_drum_swap_mapping_back_to_identity() {
    use acid_core::drums::Drum;

    let document = RackDocument {
        version: SAVE_VERSION,
        devices: vec![a_saved_device(1, "KIT", "DRUMS", None, "Port A")],
        global: Default::default(),
        performance: Default::default(),
    };
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    let mut panel = PanelState::default();

    rack_recall::recall(&mut rack, &mut panel, &document, &[]);
    let mut rotated = Drum::ALL;
    rotated.rotate_left(5);
    rack.devices()[0].state.set_drum_mapping(rotated);
    assert_eq!(rack.devices()[0].state.drum_mapping(), rotated);

    rack.replace_from_saved(&document.into_saved());
    assert_eq!(
        rack.devices()[0].state.drum_mapping(),
        Drum::ALL,
        "a song load puts the drum mapping back to identity"
    );

    rack.devices()[0].state.set_drum_mapping(rotated);
    rack_recall::recall(&mut rack, &mut panel, &document, &[]);
    assert_eq!(
        rack.devices()[0].state.drum_mapping(),
        Drum::ALL,
        "a rack recall puts the drum mapping back to identity"
    );
}

/// Rack recall's pinned rule is "what a restart forgets, a recall forgets: nothing is muted". A rack document writes the
/// mute field false, and a document whose devices say muted still recalls them audible.
#[test]
fn a_rack_recall_leaves_every_machine_unmuted_even_when_the_document_was_muted() {
    let mut rack = Rack::from_saved(&persist::SavedState::default());
    rack.devices()[0].state.set_mute(true);
    let written = RackDocument::of(&rack);
    assert!(
        written.devices.iter().all(|device| !device.muted),
        "a rack document writes every machine unmuted"
    );
    let saved = written.into_saved();
    assert!(
        !saved.devices[0].muted,
        "and clears the field on the way to a load"
    );

    // A rack file whose device says muted: the recall still starts it audible.
    let mut document = RackDocument::of(&rack);
    for device in &mut document.devices {
        device.muted = true;
    }
    let mut panel = PanelState::default();
    rack_recall::recall(&mut rack, &mut panel, &document, &[]);
    assert!(
        rack.devices().iter().all(|device| !device.state.is_muted()),
        "a recall leaves every machine on"
    );
}
