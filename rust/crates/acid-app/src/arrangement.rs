//! The song arrangement: per-device lanes of one-bar pattern clips over bars.
//!
//! A clip is a one-bar [`Pattern`], either **linked** to a bank slot ([`ClipRef::Bank`]) or an **owned** copy
//! in the track's clip pool ([`ClipRef::Owned`]). Song time is measured in ticks, [`TICKS_PER_BAR`] per 4/4 bar,
//! because every [`Grid`] divides 96 exactly (16 → 6, 32 → 3, 12 → 8 ticks per cell).

use std::collections::BTreeMap;
use std::sync::Arc;

use acid_core::bank::PatternBank;
use acid_core::pattern::{Grid, Pattern, PatternId};
use serde::{Deserialize, Serialize};

use crate::device::Rack;

/// Ticks in one 4/4 bar: the common multiple of every [`Grid`]'s step count.
pub const TICKS_PER_BAR: u32 = 96;

/// Ticks in one cell of `grid`.
pub fn ticks_per_cell(grid: Grid) -> u32 {
    TICKS_PER_BAR / grid.steps_per_bar() as u32
}

/// The tick at which `step` of `grid` begins.
pub fn tick_of_step(step: usize, grid: Grid) -> u32 {
    (step as u32).saturating_mul(ticks_per_cell(grid)) % TICKS_PER_BAR
}

/// The grid cell nearest `tick` in `grid`, wrapping at the bar line.
pub fn cell_of_tick(tick: u32, grid: Grid) -> usize {
    let cells = grid.steps_per_bar() as u64;
    let bar = u64::from(TICKS_PER_BAR);
    let t = u64::from(tick % TICKS_PER_BAR);
    (((t * cells + bar / 2) / bar) % cells) as usize
}

/// A stable id for an owned clip inside one track's pool.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ClipId(pub u32);

/// What a placement plays: a linked bank slot or an owned clip.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum ClipRef {
    Bank(PatternId),
    Owned(ClipId),
}

impl Serialize for ClipRef {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        #[serde(tag = "kind", rename_all = "snake_case")]
        enum Wire {
            Bank { bank: u8, number: u8 },
            Owned { id: u32 },
        }
        match self {
            ClipRef::Bank(id) => Wire::Bank {
                bank: id.bank,
                number: id.number,
            }
            .serialize(serializer),
            ClipRef::Owned(id) => Wire::Owned { id: id.0 }.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for ClipRef {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(tag = "kind", rename_all = "snake_case")]
        enum Wire {
            Bank { bank: u8, number: u8 },
            Owned { id: u32 },
        }
        match Wire::deserialize(deserializer)? {
            Wire::Bank { bank, number } => Ok(ClipRef::Bank(PatternId { bank, number })),
            Wire::Owned { id } => Ok(ClipRef::Owned(ClipId(id))),
        }
    }
}

/// An arrangement-only pattern copy in a track's clip pool.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct OwnedClip {
    pub id: ClipId,
    pub pattern: Pattern,
    #[serde(default)]
    pub envelopes: Vec<crate::automation::ClipEnvelope>,
}

/// One placement on a track's lane: a one-bar clip repeated for `bars` bars from `start_bar`.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Placement {
    pub start_bar: u32,
    pub bars: u32,
    pub clip: ClipRef,
}

impl Placement {
    /// The exclusive end bar, saturating on nonsense input.
    pub fn end_bar(self) -> u32 {
        self.start_bar.saturating_add(self.bars)
    }
}

/// One device's lane: its placements and the owned clips they may reference.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct TrackArrangement {
    pub device: usize,
    #[serde(default)]
    pub placements: Vec<Placement>,
    #[serde(default)]
    pub clips: Vec<OwnedClip>,
    #[serde(default)]
    pub automation: Vec<crate::automation::AutomationLane>,
}

/// The song's arrangement.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Arrangement {
    #[serde(default)]
    pub tracks: Vec<TrackArrangement>,
    #[serde(default)]
    pub loop_in: u32,
    #[serde(default = "default_loop_out")]
    pub loop_out: u32,
    #[serde(default)]
    pub loop_on: bool,
    #[serde(default)]
    pub rack_automation: Vec<crate::automation::AutomationLane>,
}

fn default_loop_out() -> u32 {
    1
}

impl Default for Arrangement {
    fn default() -> Self {
        Self {
            tracks: Vec::new(),
            loop_in: 0,
            loop_out: 1,
            loop_on: false,
            rack_automation: Vec::new(),
        }
    }
}

impl Arrangement {
    /// The exclusive end of the last placement (0 for an empty song).
    pub fn end_bar(&self) -> u32 {
        self.tracks
            .iter()
            .flat_map(|t| t.placements.iter())
            .map(|p| p.end_bar())
            .max()
            .unwrap_or(0)
    }

    pub fn track(&self, device: usize) -> Option<&TrackArrangement> {
        self.tracks.iter().find(|t| t.device == device)
    }

    pub fn track_mut(&mut self, device: usize) -> Option<&mut TrackArrangement> {
        self.tracks.iter_mut().find(|t| t.device == device)
    }

    pub fn track_mut_or_insert(&mut self, device: usize) -> &mut TrackArrangement {
        if let Some(index) = self.tracks.iter().position(|t| t.device == device) {
            return &mut self.tracks[index];
        }
        self.tracks.push(TrackArrangement {
            device,
            placements: Vec::new(),
            clips: Vec::new(),
            automation: Vec::new(),
        });
        self.tracks.last_mut().expect("just pushed")
    }

    /// The placement covering `bar` on `device`, with its index in the track's placement list.
    pub fn placement_at(&self, device: usize, bar: u32) -> Option<(usize, &Placement)> {
        let track = self.track(device)?;
        track
            .placements
            .iter()
            .enumerate()
            .find(|(_, p)| p.start_bar <= bar && bar < p.end_bar())
    }

    /// Remove a device's lane; true when one existed.
    pub fn take_device(&mut self, device: usize) -> bool {
        let before = self.tracks.len();
        self.tracks.retain(|t| t.device != device);
        before != self.tracks.len()
    }

    /// Drop tracks for devices that no longer exist and repair everything else.
    pub fn sanitize(&mut self, live_numbers: &[usize]) {
        self.tracks.retain(|t| live_numbers.contains(&t.device));
        self.tidy();
        for track in &mut self.tracks {
            let device = track.device;
            crate::automation::sanitize_lanes(&mut track.automation, Some(device), live_numbers);
            for clip in &mut track.clips {
                crate::automation::sanitize_envelopes(&mut clip.envelopes, device, live_numbers);
            }
        }
        crate::automation::sanitize_lanes(&mut self.rack_automation, None, live_numbers);
        self.tidy();
    }

    /// Order and repair the document without pruning device lanes: dedupe tracks/clip ids, drop dead
    /// references, clamp `bars >= 1`, trim overlapping later placements to the earlier placement's end,
    /// drop unreferenced owned clips, drop empty lanes and repair the loop range.
    pub fn tidy(&mut self) {
        // Duplicate tracks (first wins) keep their order until the sort below.
        let mut seen_devices = Vec::new();
        self.tracks.retain(|t| {
            if seen_devices.contains(&t.device) {
                false
            } else {
                seen_devices.push(t.device);
                true
            }
        });
        self.tracks.sort_by_key(|t| t.device);

        for track in &mut self.tracks {
            // Duplicate owned clip ids: first wins.
            let mut seen_ids: Vec<ClipId> = Vec::new();
            track.clips.retain(|c| {
                if seen_ids.contains(&c.id) {
                    false
                } else {
                    seen_ids.push(c.id);
                    true
                }
            });
            // Drop placements naming an owned clip that is not in the pool; clamp bars.
            track.placements.retain_mut(|p| {
                if let ClipRef::Owned(id) = p.clip
                    && !seen_ids.contains(&id)
                {
                    return false;
                }
                p.bars = p.bars.max(1);
                true
            });
            // Sort and trim overlaps: earlier placement wins, a later placement keeps its tail if any.
            track.placements.sort_by_key(|p| p.start_bar);
            let mut trimmed: Vec<Placement> = Vec::with_capacity(track.placements.len());
            let mut cursor = 0u32;
            for p in track.placements.drain(..) {
                let end = p.end_bar();
                if end <= cursor {
                    continue;
                }
                let start = p.start_bar.max(cursor);
                let bars = end - start;
                trimmed.push(Placement {
                    start_bar: start,
                    bars,
                    clip: p.clip,
                });
                cursor = end;
            }
            track.placements = trimmed;
            // Unreferenced owned clips drop.
            let referenced: Vec<ClipId> = track
                .placements
                .iter()
                .filter_map(|p| match p.clip {
                    ClipRef::Owned(id) => Some(id),
                    ClipRef::Bank(_) => None,
                })
                .collect();
            track.clips.retain(|c| referenced.contains(&c.id));
        }
        self.tracks.retain(|t| {
            !t.placements.is_empty() || !t.clips.is_empty() || !t.automation.is_empty()
        });

        if self.loop_out <= self.loop_in {
            self.loop_out = self.loop_in.saturating_add(1);
            if self.loop_out <= self.loop_in {
                self.loop_in = 0;
                self.loop_out = 1;
            }
        }
    }

    /// Place the device's bank pattern `id` as a linked one-bar clip at `bar`. Refuses a covered bar.
    pub fn place_bank(&mut self, device: usize, bar: u32, id: PatternId) -> bool {
        if self.placement_at(device, bar).is_some() {
            return false;
        }
        self.track_mut_or_insert(device).placements.push(Placement {
            start_bar: bar,
            bars: 1,
            clip: ClipRef::Bank(id),
        });
        self.tidy();
        true
    }

    /// Remove the placement at `index` on `device`.
    pub fn remove_placement(&mut self, device: usize, index: usize) -> bool {
        let Some(track) = self.track_mut(device) else {
            return false;
        };
        if index >= track.placements.len() {
            return false;
        }
        track.placements.remove(index);
        self.tidy();
        true
    }

    /// Move a placement to `to_bar`. Refuses any overlap with another placement on the lane.
    pub fn move_placement(&mut self, device: usize, index: usize, to_bar: u32) -> bool {
        let Some(track) = self.track_mut(device) else {
            return false;
        };
        let Some(placement) = track.placements.get(index).copied() else {
            return false;
        };
        let end = to_bar.saturating_add(placement.bars);
        let overlaps = track
            .placements
            .iter()
            .enumerate()
            .any(|(i, other)| i != index && other.start_bar < end && to_bar < other.end_bar());
        if overlaps {
            return false;
        }
        track.placements[index].start_bar = to_bar;
        self.tidy();
        true
    }

    /// Resize a placement to `bars`, clamped at the next placement on the lane and never below one bar.
    pub fn resize_placement(&mut self, device: usize, index: usize, bars: u32) -> bool {
        let Some(track) = self.track_mut(device) else {
            return false;
        };
        let Some(placement) = track.placements.get(index).copied() else {
            return false;
        };
        let next_start = track
            .placements
            .iter()
            .enumerate()
            .filter(|(i, p)| *i != index && p.start_bar > placement.start_bar)
            .map(|(_, p)| p.start_bar)
            .min()
            .unwrap_or(u32::MAX);
        let max_bars = next_start.saturating_sub(placement.start_bar).max(1);
        track.placements[index].bars = bars.max(1).min(max_bars);
        self.tidy();
        true
    }

    /// Split the placement spanning interior `bar` into two placements sharing its `ClipRef`.
    pub fn split_placement(&mut self, device: usize, bar: u32) -> bool {
        let Some(track) = self.track_mut(device) else {
            return false;
        };
        let Some(index) = track
            .placements
            .iter()
            .position(|p| p.start_bar < bar && bar < p.end_bar())
        else {
            return false;
        };
        let placement = track.placements[index];
        let right_bars = placement.end_bar() - bar;
        let left_bars = bar - placement.start_bar;
        track.placements[index].bars = left_bars;
        track.placements.push(Placement {
            start_bar: bar,
            bars: right_bars,
            clip: placement.clip,
        });
        self.tidy();
        true
    }

    /// Copy the placement at `index` to the first free slot of its own length at or after its end.
    /// Returns the new `start_bar`, or `None` when the slot is occupied or out of bars.
    pub fn duplicate_placement(&mut self, device: usize, index: usize) -> Option<u32> {
        let track = self.track(device)?;
        let placement = *track.placements.get(index)?;
        let start = placement.end_bar();
        let end = start.checked_add(placement.bars)?;
        let occupied = track
            .placements
            .iter()
            .any(|q| q.start_bar < end && start < q.end_bar());
        if occupied {
            return None;
        }
        self.track_mut(device)?.placements.push(Placement {
            start_bar: start,
            bars: placement.bars,
            clip: placement.clip,
        });
        self.tidy();
        Some(start)
    }

    /// The clip source of the placement covering `bar`, if any.
    pub fn clip_ref_at(&self, device: usize, bar: u32) -> Option<ClipRef> {
        self.placement_at(device, bar).map(|(_, p)| p.clip)
    }

    /// Ensure `bar` is covered by its own one-bar placement, splitting a longer/repeated one around it.
    pub fn isolate_bar(&mut self, device: usize, bar: u32) -> bool {
        let Some(track) = self.track_mut(device) else {
            return false;
        };
        let Some(p) = track
            .placements
            .iter()
            .copied()
            .find(|p| p.start_bar <= bar && bar < p.end_bar())
        else {
            return false;
        };
        if p.start_bar == bar && p.bars == 1 {
            return true;
        }
        let end = p.end_bar();
        track
            .placements
            .retain(|q| !(q.start_bar <= bar && bar < q.end_bar()));
        if p.start_bar < bar {
            track.placements.push(Placement {
                start_bar: p.start_bar,
                bars: bar - p.start_bar,
                clip: p.clip,
            });
        }
        track.placements.push(Placement {
            start_bar: bar,
            bars: 1,
            clip: p.clip,
        });
        if end > bar.saturating_add(1) {
            track.placements.push(Placement {
                start_bar: bar + 1,
                bars: end - bar - 1,
                clip: p.clip,
            });
        }
        self.tidy();
        true
    }

    /// Remove the placement covering `bar`, leaving the rest of its repeat intact.
    pub fn clear_bar(&mut self, device: usize, bar: u32) -> bool {
        let Some(track) = self.track_mut(device) else {
            return false;
        };
        let Some(p) = track
            .placements
            .iter()
            .copied()
            .find(|p| p.start_bar <= bar && bar < p.end_bar())
        else {
            return false;
        };
        let end = p.end_bar();
        track
            .placements
            .retain(|q| !(q.start_bar <= bar && bar < q.end_bar()));
        if p.start_bar < bar {
            track.placements.push(Placement {
                start_bar: p.start_bar,
                bars: bar - p.start_bar,
                clip: p.clip,
            });
        }
        if end > bar.saturating_add(1) {
            track.placements.push(Placement {
                start_bar: bar + 1,
                bars: end - bar - 1,
                clip: p.clip,
            });
        }
        self.tidy();
        true
    }

    /// Clear every bar in `start..end` on the lane.
    pub fn clear_bars(&mut self, device: usize, start: u32, end: u32) -> bool {
        let mut any = false;
        for bar in start..end {
            any |= self.clear_bar(device, bar);
        }
        any
    }

    /// Give `bar` a one-bar owned clip seeded with `seed`, returning its id. A bar that is already a
    /// unique one-bar owned clip keeps its id (and its existing pattern).
    pub fn owned_bar(&mut self, device: usize, bar: u32, seed: Pattern) -> ClipId {
        self.owned_bar_with_envelopes(device, bar, seed, Vec::new())
    }

    /// As [`Self::owned_bar`], but a newly created owned clip copies `envelopes` from the clip it split.
    pub fn owned_bar_with_envelopes(
        &mut self,
        device: usize,
        bar: u32,
        seed: Pattern,
        envelopes: Vec<crate::automation::ClipEnvelope>,
    ) -> ClipId {
        self.isolate_bar(device, bar);
        let existing_unique = self.track(device).and_then(|track| {
            let (_, p) = track
                .placements
                .iter()
                .enumerate()
                .find(|(_, p)| p.start_bar <= bar && bar < p.end_bar())?;
            match p.clip {
                ClipRef::Owned(id) => {
                    let uses = track
                        .placements
                        .iter()
                        .filter(|q| q.clip == ClipRef::Owned(id))
                        .count();
                    (uses == 1).then_some(id)
                }
                ClipRef::Bank(_) => None,
            }
        });
        if let Some(id) = existing_unique {
            return id;
        }
        let track = self.track_mut_or_insert(device);
        let id = ClipId(
            track
                .clips
                .iter()
                .map(|c| c.id.0)
                .max()
                .unwrap_or(0)
                .saturating_add(1),
        );
        track.clips.push(OwnedClip {
            id,
            pattern: seed,
            envelopes,
        });
        if let Some(placement) = track
            .placements
            .iter_mut()
            .find(|p| p.start_bar == bar && p.bars == 1)
        {
            placement.clip = ClipRef::Owned(id);
        } else {
            track.placements.push(Placement {
                start_bar: bar,
                bars: 1,
                clip: ClipRef::Owned(id),
            });
        }
        self.tidy();
        id
    }

    /// Place a linked `Bank(id)` one-bar launch at `bar`, extending a contiguous same-id linked bar before
    /// it; other bars are untouched.
    pub fn record_launch(&mut self, device: usize, bar: u32, id: PatternId) -> bool {
        self.clear_bar(device, bar);
        let track = self.track_mut_or_insert(device);
        let contiguous = track
            .placements
            .iter_mut()
            .find(|p| p.end_bar() == bar && p.clip == ClipRef::Bank(id));
        if let Some(previous) = contiguous {
            previous.bars = previous.bars.saturating_add(1);
            self.tidy();
            return true;
        }
        track.placements.push(Placement {
            start_bar: bar,
            bars: 1,
            clip: ClipRef::Bank(id),
        });
        self.tidy();
        true
    }

    pub fn owned_pattern(&self, device: usize, id: ClipId) -> Option<&Pattern> {
        self.track(device)?
            .clips
            .iter()
            .find(|clip| clip.id == id)
            .map(|clip| &clip.pattern)
    }

    pub fn set_owned_pattern(&mut self, device: usize, id: ClipId, pattern: Pattern) -> bool {
        let Some(track) = self.track_mut(device) else {
            return false;
        };
        let Some(clip) = track.clips.iter_mut().find(|clip| clip.id == id) else {
            return false;
        };
        clip.pattern = pattern;
        true
    }
}

// 34.01 places `compile` and the compiled song below this line (Task 2).

/// The compile-time pattern fill for a song record pass: per device, the live pattern that fills every
/// timeline gap bar from `start_bar` up to the compile horizon. Never persisted; the audio thread only
/// ever reads the `CompiledSong` it produces.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordFill {
    pub start_bar: u32,
    pub patterns: BTreeMap<usize, Arc<Pattern>>,
}

/// The playback snapshot the audio thread reads.
#[derive(Clone, Debug, Default)]
pub struct CompiledSong {
    pub tracks: Vec<CompiledTrack>,
    pub rack_automation: Vec<crate::automation::AutomationLane>,
    pub loop_in: u32,
    pub loop_out: u32,
    pub loop_on: bool,
    pub end_bar: u32,
}

#[derive(Clone, Debug, Default)]
pub struct CompiledTrack {
    pub device: usize,
    pub placements: Vec<CompiledPlacement>,
    pub automation: Vec<crate::automation::AutomationLane>,
}

#[derive(Clone, Debug)]
pub struct CompiledPlacement {
    pub start_bar: u32,
    pub end_bar: u32,
    pub pattern: Arc<Pattern>,
    pub clip: ClipRef,
    pub envelopes: Arc<Vec<crate::automation::ClipEnvelope>>,
}

impl CompiledSong {
    pub fn track(&self, device: usize) -> Option<&CompiledTrack> {
        self.tracks.iter().find(|t| t.device == device)
    }

    pub fn placement_at(&self, device: usize, bar: u32) -> Option<&CompiledPlacement> {
        self.track(device)?
            .placements
            .iter()
            .find(|p| p.start_bar <= bar && bar < p.end_bar)
    }

    /// The bar after `bar`: wraps the loop when enabled, or `None` past `end_bar`.
    pub fn advance_bar(&self, bar: u32) -> Option<u32> {
        let next = bar.saturating_add(1);
        if self.loop_on && self.loop_out > self.loop_in {
            if next >= self.loop_out {
                return Some(self.loop_in);
            }
            return Some(next);
        }
        if next >= self.end_bar {
            None
        } else {
            Some(next)
        }
    }

    pub fn start_bar(&self) -> u32 {
        if self.loop_on { self.loop_in } else { 0 }
    }
}

/// Build the audio-thread playback snapshot from the arrangement and the live rack.
///
/// Bank clips read the live pattern for the bank's current slot (the bank's saved copy is stale while that
/// slot is edited) and the bank's stored copy for every other slot. Owned clips read their pool.
pub fn compile(arrangement: &Arrangement, rack: &Rack) -> CompiledSong {
    let mut tracks = Vec::new();
    for track in &arrangement.tracks {
        let Some(device) = rack.devices().iter().find(|d| d.number == track.device) else {
            continue;
        };
        let mut placements = Vec::new();
        for p in &track.placements {
            let pattern = match p.clip {
                ClipRef::Bank(id) => {
                    let index = PatternBank::index_of(id);
                    if device.bank.current() == index {
                        device.state.pattern()
                    } else {
                        Arc::new(*device.bank.get(index))
                    }
                }
                ClipRef::Owned(id) => match track.clips.iter().find(|c| c.id == id) {
                    Some(owned) => Arc::new(owned.pattern),
                    None => continue,
                },
            };
            let envelopes = match p.clip {
                ClipRef::Bank(id) => {
                    let slot = PatternBank::index_of(id);
                    Arc::new(device.clip_envelopes(slot).to_vec())
                }
                ClipRef::Owned(id) => Arc::new(
                    track
                        .clips
                        .iter()
                        .find(|c| c.id == id)
                        .map(|c| c.envelopes.clone())
                        .unwrap_or_default(),
                ),
            };
            placements.push(CompiledPlacement {
                start_bar: p.start_bar,
                end_bar: p.end_bar(),
                pattern,
                clip: p.clip,
                envelopes,
            });
        }
        placements.sort_by_key(|p| p.start_bar);
        let automation = track
            .automation
            .iter()
            .filter(|lane| lane.enabled && !lane.points.is_empty())
            .cloned()
            .collect();
        tracks.push(CompiledTrack {
            device: track.device,
            placements,
            automation,
        });
    }
    if let Some(fill) = rack.record_fill() {
        let horizon = if arrangement.loop_on {
            arrangement.loop_out
        } else {
            arrangement.end_bar().max(fill.start_bar).saturating_add(8)
        };
        for device in rack.devices() {
            let Some(pattern) = fill.patterns.get(&device.number) else {
                continue;
            };
            let track_index = match tracks.iter().position(|t| t.device == device.number) {
                Some(index) => index,
                None => {
                    tracks.push(CompiledTrack {
                        device: device.number,
                        placements: Vec::new(),
                        automation: Vec::new(),
                    });
                    tracks.len() - 1
                }
            };
            let current = device.bank.current();
            let clip = ClipRef::Bank(PatternBank::id_of(current));
            let envelopes = Arc::new(device.clip_envelopes(current).to_vec());
            let track = &mut tracks[track_index];
            let mut bar = fill.start_bar;
            while bar < horizon {
                if let Some(end) = track
                    .placements
                    .iter()
                    .filter(|p| p.start_bar <= bar && bar < p.end_bar)
                    .map(|p| p.end_bar)
                    .max()
                {
                    bar = end.max(bar.saturating_add(1));
                    continue;
                }
                let next_start = track
                    .placements
                    .iter()
                    .filter(|p| p.start_bar > bar)
                    .map(|p| p.start_bar)
                    .min()
                    .unwrap_or(horizon)
                    .min(horizon);
                track.placements.push(CompiledPlacement {
                    start_bar: bar,
                    end_bar: next_start,
                    pattern: Arc::clone(pattern),
                    clip,
                    envelopes: Arc::clone(&envelopes),
                });
                bar = next_start;
            }
            track.placements.sort_by_key(|p| p.start_bar);
        }
    }

    CompiledSong {
        tracks,
        rack_automation: arrangement
            .rack_automation
            .iter()
            .filter(|lane| lane.enabled && !lane.points.is_empty())
            .cloned()
            .collect(),
        loop_in: arrangement.loop_in,
        loop_out: arrangement.loop_out,
        loop_on: arrangement.loop_on,
        end_bar: arrangement.end_bar(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::Rack;
    use crate::persist::SavedState;
    use acid_core::pattern::{Grid, PatternId};

    fn id(bank: u8, number: u8) -> PatternId {
        PatternId { bank, number }
    }

    fn fill_for(start_bar: u32, devices: &[(usize, Pattern)]) -> RecordFill {
        RecordFill {
            start_bar,
            patterns: devices
                .iter()
                .map(|(number, pattern)| (*number, Arc::new(*pattern)))
                .collect(),
        }
    }

    #[test]
    fn the_fill_covers_gap_bars_and_leaves_existing_placements_alone() {
        let mut rack = Rack::from_saved(&SavedState::default());
        let live = Pattern::empty_in(Grid::ThirtySecond);
        let real = Pattern::empty_in(Grid::EighthTriplet);
        {
            let device = rack.device_mut();
            device.bank.replace(2, real);
            device.bank.select(0);
            device.state.set_pattern(Arc::new(live));
        }
        let mut a = Arrangement::default();
        assert!(a.place_bank(1, 0, id(0, 2)));
        assert!(a.resize_placement(1, 0, 2));
        let end_before = a.end_bar();
        rack.set_record_fill(Some(fill_for(0, &[(1, live)])));
        let compiled = compile(&a, &rack);

        let real_bar = compiled
            .placement_at(1, 0)
            .expect("real placement at bar 0");
        assert_eq!(real_bar.clip, ClipRef::Bank(id(0, 2)));
        assert_eq!(*real_bar.pattern, real);

        let filled = compiled
            .placement_at(1, 2)
            .expect("fill starts at the first gap bar");
        assert_eq!((filled.start_bar, filled.end_bar), (2, 10));
        assert_eq!(*filled.pattern, live);
        let current_id = PatternBank::id_of(rack.devices()[0].bank.current());
        assert_eq!(filled.clip, ClipRef::Bank(current_id));
        assert_eq!(
            filled.envelopes.as_slice(),
            rack.devices()[0].clip_envelopes(0)
        );
        assert_eq!(
            compiled.end_bar, end_before,
            "end_bar is unchanged by the fill"
        );
        assert!(compiled.placement_at(1, 10).is_none());
    }

    #[test]
    fn a_device_without_a_track_gets_a_filled_track_while_the_fill_is_set() {
        let mut rack = Rack::from_saved(&SavedState::default());
        let index = rack
            .add(crate::device::DeviceKind::Drums)
            .expect("second device");
        let second = rack.devices()[index].number;
        assert_eq!(second, 2);
        let live = Pattern::empty_in(Grid::Sixteenth);
        rack.set_record_fill(Some(fill_for(0, &[(second, live)])));
        let a = Arrangement::default();
        let compiled = compile(&a, &rack);
        let track = compiled.track(second).expect("filled track exists");
        assert_eq!(
            track.placements.len(),
            1,
            "one placement covers the gap run"
        );
        assert_eq!(
            (track.placements[0].start_bar, track.placements[0].end_bar),
            (0, 8)
        );
        for bar in 0..8 {
            assert!(compiled.placement_at(second, bar).is_some(), "bar {bar}");
        }
        assert!(compiled.placement_at(second, 8).is_none());
    }

    #[test]
    fn a_muted_device_gets_no_fill_placements() {
        let mut rack = Rack::from_saved(&SavedState::default());
        let live = Pattern::empty_in(Grid::Sixteenth);
        let mut a = Arrangement::default();
        assert!(a.place_bank(1, 0, id(0, 0)));
        rack.set_record_fill(Some(fill_for(0, &[(2, live)])));
        let compiled = compile(&a, &rack);
        let track = compiled.track(1).expect("track 1 keeps its real placement");
        assert_eq!(track.placements.len(), 1);
        assert!(compiled.placement_at(1, 0).is_some());
        assert!(compiled.placement_at(1, 1).is_none());
    }

    #[test]
    fn the_fill_horizon_is_the_loop_region_when_looping() {
        let mut rack = Rack::from_saved(&SavedState::default());
        let live = Pattern::empty_in(Grid::Sixteenth);
        let a = Arrangement {
            tracks: Vec::new(),
            loop_in: 2,
            loop_out: 4,
            loop_on: true,
            rack_automation: Vec::new(),
        };
        rack.set_record_fill(Some(fill_for(0, &[(1, live)])));
        let compiled = compile(&a, &rack);
        assert!(compiled.placement_at(1, 3).is_some());
        assert!(compiled.placement_at(1, 4).is_none());
    }

    #[test]
    fn clearing_the_fill_restores_the_unfilled_compile() {
        let mut rack = Rack::from_saved(&SavedState::default());
        let live = Pattern::empty_in(Grid::Sixteenth);
        let mut a = Arrangement::default();
        assert!(a.place_bank(1, 0, id(0, 0)));
        rack.set_record_fill(Some(fill_for(0, &[(1, live)])));
        assert!(compile(&a, &rack).placement_at(1, 1).is_some());
        rack.set_record_fill(None);
        assert!(compile(&a, &rack).placement_at(1, 1).is_none());
    }
}
