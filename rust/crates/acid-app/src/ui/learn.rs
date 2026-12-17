//! MIDI learn: press LEARN, click a control you want to control, then move a control on the MIDI box.
//!
//! The panel owns the flow; the MIDI thread only records the first eligible input while the performance state is
//! listening. Nothing here touches the audio path: a learned input writes the same atomics the mouse writes.
use crate::midi::performance::{LearnedInput, PerformanceState, PerformanceTarget};

use super::PanelState;

/// Where the learn flow is.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub enum Step {
    #[default]
    Idle,
    /// LEARN was pressed: the next control click says which control to teach.
    Choosing,
    /// A control was picked: the next eligible MIDI input is bound to it.
    Listening(PerformanceTarget),
}

/// The LEARN key's face — it says what it is waiting for.
pub fn label(step: Step) -> &'static str {
    match step {
        Step::Idle => "LEARN",
        Step::Choosing => "PICK",
        Step::Listening(_) => "MOVE",
    }
}

/// The one-line hint for the top strip, or `None` when nothing is being learned.
pub fn hint(step: Step) -> Option<&'static str> {
    match step {
        Step::Idle => None,
        Step::Choosing => Some("LEARN: click a control"),
        Step::Listening(_) => Some("LEARN: move a MIDI control"),
    }
}
/// Whether a learn session is active: either waiting for a pick or listening for a controller.
pub fn active(step: Step) -> bool {
    match step {
        Step::Idle => false,
        Step::Choosing | Step::Listening(_) => true,
    }
}

/// Whether a teachable control wears the pick colour this frame.
pub fn highlight(step: Step, control: PerformanceTarget) -> bool {
    match step {
        Step::Idle => false,
        Step::Choosing => true,
        Step::Listening(target) => target == control,
    }
}

/// Stop listening. The performance state must be told too, or the MIDI thread keeps swallowing inputs.
pub fn cancel(performance: &PerformanceState) {
    performance.cancel_learn();
}

/// Pick a control to teach: start listening for the kind of input it accepts.
pub fn choose(target: PerformanceTarget, performance: &PerformanceState) -> Step {
    performance.learn_start(target);
    Step::Listening(target)
}

/// Start a single-shot card listen: the mapping card stays open while the next eligible input replaces its target's input.
/// `layer` is the row's controller layer when re-learning on the card, so the port-match ruling is made against that layer.
pub fn start_listen(
    layer: Option<usize>,
    target: PerformanceTarget,
    performance: &PerformanceState,
) {
    performance.learn_start_on(layer, target);
}

/// Pick a target for the active learn flow. A mapping-card `CHANGE TARGET` carries the row's existing input and retargets
/// it at once, reopening the card; any other pick starts the normal face listen.
pub fn pick(state: &mut PanelState, performance: &PerformanceState, target: PerformanceTarget) {
    if let Some(input) = state.mapping_card.change.take() {
        let layer = state.mapping_card.change_layer.take();
        performance.retarget_on(layer, input, target);
        state.mapping_card.open = true;
        state.mapping_card.listen = None;
        state.mapping_card.listen_layer = None;
        state.learn = Step::Idle;
        cancel(performance);
        state.dirty = true;
        if let Some(index) = performance.locate_target(target) {
            state.mapping_card.top = index;
            state.mapping_card.scroll = 0.0;
        }
        state.notify(format!(
            "changed target to {}",
            target.label().to_ascii_lowercase()
        ));
    } else {
        state.learn = choose(target, performance);
    }
}

/// The captured input with whether the arriving port matched the map's old `port_match`.
pub fn heard_capture(performance: &PerformanceState) -> Option<LearnedInput> {
    performance.heard_capture()
}

/// Bind `target` to a captured input, applying the port-match ruling: a non-matching-port learn clears the old
/// `port_match` and template so the new binding works.
pub fn bind_capture(
    performance: &PerformanceState,
    target: PerformanceTarget,
    learned: LearnedInput,
) {
    bind_capture_on(performance, None, target, learned);
}

/// Bind a captured input, preferring an explicit layer (the mapping card's row) over the layer that matched the port.
pub fn bind_capture_on(
    performance: &PerformanceState,
    layer: Option<usize>,
    target: PerformanceTarget,
    learned: LearnedInput,
) {
    performance.bind_capture_on(
        layer.or(learned.layer),
        learned.input,
        target,
        learned.port_matched,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knobs::Knob;
    use crate::midi::performance::{Binding, DeviceScope, MidiInput, PerformanceMap};

    #[test]
    fn the_key_says_what_it_is_waiting_for() {
        assert_eq!(label(Step::Idle), "LEARN");
        assert_eq!(label(Step::Choosing), "PICK");
        let cutoff = PerformanceTarget::Knob {
            device: DeviceScope::Focused,
            knob: Knob::Cutoff,
        };
        assert_eq!(label(Step::Listening(cutoff)), "MOVE");
        assert_eq!(hint(Step::Idle), None);
        assert!(hint(Step::Choosing).unwrap().contains("control"));
        assert!(
            hint(Step::Listening(PerformanceTarget::Volume {
                device: DeviceScope::Focused
            }))
            .unwrap()
            .contains("MIDI")
        );
    }

    #[test]
    fn a_listening_target_keeps_its_border() {
        let cutoff = PerformanceTarget::Knob {
            device: DeviceScope::Focused,
            knob: Knob::Cutoff,
        };
        let resonance = PerformanceTarget::Knob {
            device: DeviceScope::Focused,
            knob: Knob::Resonance,
        };
        assert!(highlight(Step::Choosing, cutoff));
        assert!(highlight(Step::Listening(cutoff), cutoff));
        assert!(!highlight(Step::Listening(cutoff), resonance));
        assert!(!highlight(Step::Idle, cutoff));
    }

    #[test]
    fn the_whole_knob_row_can_be_taught_from_the_catalogue() {
        for knob in Knob::ALL {
            assert!(matches!(
                knob.learn_target(DeviceScope::Focused),
                PerformanceTarget::Knob {
                    device: DeviceScope::Focused,
                    knob: target
                } if target == knob
            ));
        }
        assert_eq!(
            Knob::Waveform.learn_target(DeviceScope::Focused),
            PerformanceTarget::Knob {
                device: DeviceScope::Focused,
                knob: Knob::Waveform
            }
        );
    }

    #[test]
    fn choosing_starts_listening_and_cancelling_stops_it() {
        let performance = PerformanceState::new();
        let cutoff = PerformanceTarget::Knob {
            device: DeviceScope::Focused,
            knob: Knob::Cutoff,
        };
        let step = choose(cutoff, &performance);
        assert_eq!(step, Step::Listening(cutoff));
        assert!(performance.learning());
        assert_eq!(performance.heard(), None, "nothing has arrived yet");

        cancel(&performance);
        assert!(!performance.learning());
        assert_eq!(performance.heard(), None);
    }

    #[test]
    fn binding_replaces_the_same_target_or_input_and_marks_custom() {
        let performance = PerformanceState::new();
        performance.install(PerformanceMap {
            template: Some("X".to_string()),
            port_match: None,
            note_focus: false,
            bindings: vec![Binding {
                input: MidiInput::Cc {
                    channel: None,
                    cc: 74,
                },
                target: PerformanceTarget::Tempo,
            }],
        });
        performance.bind(
            MidiInput::Note {
                channel: Some(0),
                note: 36,
            },
            PerformanceTarget::Tempo,
        );
        let map = performance.map();
        assert_eq!(map.template, None);
        assert_eq!(
            map.input_for_target(PerformanceTarget::Tempo),
            Some(MidiInput::Note {
                channel: Some(0),
                note: 36
            })
        );
        assert!(
            map.target_for_input(MidiInput::Cc {
                channel: None,
                cc: 74
            })
            .is_none()
        );
    }
}
