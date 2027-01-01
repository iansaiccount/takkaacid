//! The hand-off for MIDI notes the panel has not placed yet.
//!
//! One slot plus a counter was enough to place one note, but not two: a second note in the same frame overwrote the
//! first before the panel ever saw it, and both steps took the later note's pitch and velocity. This is a small
//! single-producer/single-consumer ring instead — the MIDI thread only ever writes, the panel only ever reads, and
//! every note waits its turn.

use std::sync::atomic::{AtomicU32, Ordering};

/// How many notes can wait. Two would cover a frame; a phrase's worth costs 128 bytes and never drops anything a hand
/// can play inside one frame.
pub const NOTE_CAPACITY: usize = 32;

/// One waiting note: its raw number, the note it plays (after any song-key snap), the velocity it was struck with, and
/// whether it starts or stops the note.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct WaitingNote {
    pub note: u8,
    pub played: u8,
    pub velocity: u8,
    pub on: bool,
}

/// A ring of waiting notes. Lock-free and allocation-free, so the MIDI thread may push from anywhere.
///
/// The indices are free-running counters masked into the ring: `NOTE_CAPACITY` divides 2^32, so the mask stays right
/// across a wrap and a wrap costs nothing to handle.
pub struct NoteQueue {
    slots: [AtomicU32; NOTE_CAPACITY],
    /// Where the MIDI thread writes. Only it stores this.
    head: AtomicU32,
    /// Where the panel reads. Only it stores this.
    tail: AtomicU32,
}

impl NoteQueue {
    pub fn new() -> Self {
        Self {
            // Not a `const` array of atomics: clippy is right that a named constant with interior mutability invites
            // the reader to believe it is immutable. A fresh array per queue is four bytes a slot.
            slots: std::array::from_fn(|_| AtomicU32::new(0)),
            head: AtomicU32::new(0),
            tail: AtomicU32::new(0),
        }
    }

    /// Publish a note-on for the panel, played at its own pitch. `false` means the queue was full and the note was
    /// dropped: a full queue must never stall the MIDI thread, and a dropped note is better than a held-up one.
    pub fn push(&self, note: u8, velocity: u8) -> bool {
        self.enqueue(note, note, velocity, true)
    }

    /// Publish a note-on for the panel whose raw `note` plays as `played` (the song-key snap decided when the note
    /// arrived, not when the panel drains it). Same full-queue rule as [`NoteQueue::push`].
    pub fn push_mapped(&self, note: u8, played: u8, velocity: u8) -> bool {
        self.enqueue(note, played, velocity, true)
    }

    /// Publish a note-off for the panel, with the same full-queue rule as [`NoteQueue::push`]. A release names the raw
    /// note and plays that same raw note.
    pub fn push_release(&self, note: u8) -> bool {
        self.enqueue(note, note, 0, false)
    }

    fn enqueue(&self, note: u8, played: u8, velocity: u8, on: bool) -> bool {
        let head = self.head.load(Ordering::Relaxed);
        let tail = self.tail.load(Ordering::Acquire);
        if head.wrapping_sub(tail) as usize >= NOTE_CAPACITY {
            return false;
        }
        self.slot(head)
            .store(pack(note, played, velocity, on), Ordering::Relaxed);
        self.head.store(head.wrapping_add(1), Ordering::Release);
        true
    }

    /// Take the oldest waiting note, or `None` once the panel has caught up.
    pub fn pop(&self) -> Option<WaitingNote> {
        let tail = self.tail.load(Ordering::Relaxed);
        let head = self.head.load(Ordering::Acquire);
        if tail == head {
            return None;
        }
        let packed = self.slot(tail).load(Ordering::Relaxed);
        self.tail.store(tail.wrapping_add(1), Ordering::Release);
        Some(unpack(packed))
    }

    /// How many notes are waiting.
    pub fn len(&self) -> usize {
        let head = self.head.load(Ordering::Acquire);
        let tail = self.tail.load(Ordering::Acquire);
        head.wrapping_sub(tail) as usize
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Drop every waiting note, for panic. The writer side is the UI/MIDI path; the reader is the panel.
    pub fn clear(&self) {
        let head = self.head.load(Ordering::Acquire);
        self.tail.store(head, Ordering::Release);
    }

    fn slot(&self, index: u32) -> &AtomicU32 {
        &self.slots[(index as usize) % NOTE_CAPACITY]
    }
}

impl std::fmt::Debug for NoteQueue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "NoteQueue({} waiting)", self.len())
    }
}

impl Default for NoteQueue {
    fn default() -> Self {
        Self::new()
    }
}

/// One recorded note event: what happened, how hard, and the tick it happened at.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct RecordEvent {
    pub note: u8,
    pub velocity: u8,
    pub on: bool,
    pub tick: u32,
}

/// How many record events can wait between the MIDI thread and the panel.
pub const RECORD_QUEUE_CAPACITY: usize = 64;

/// A bounded queue of recorded note events, one per device. Producers share a mutex; the audio path never touches it.
pub struct RecordQueue {
    slots: [std::sync::atomic::AtomicU64; RECORD_QUEUE_CAPACITY],
    head: AtomicU32,
    tail: AtomicU32,
    /// Both the MIDI thread and the UI thread push here; this lock serialises the ring arithmetic (never taken on the audio path).
    lock: std::sync::Mutex<()>,
}

impl RecordQueue {
    pub fn new() -> Self {
        Self {
            slots: std::array::from_fn(|_| std::sync::atomic::AtomicU64::new(0)),
            head: AtomicU32::new(0),
            tail: AtomicU32::new(0),
            lock: std::sync::Mutex::new(()),
        }
    }

    pub fn push(&self, event: RecordEvent) -> bool {
        let Ok(_guard) = self.lock.lock() else {
            return false;
        };
        let head = self.head.load(Ordering::Relaxed);
        let tail = self.tail.load(Ordering::Acquire);
        if head.wrapping_sub(tail) as usize >= RECORD_QUEUE_CAPACITY {
            return false;
        }
        let packed = u64::from(event.tick)
            | (u64::from(event.note) << 32)
            | (u64::from(event.velocity) << 40)
            | (u64::from(event.on) << 48);
        self.slots[(head as usize) % RECORD_QUEUE_CAPACITY].store(packed, Ordering::Relaxed);
        self.head.store(head.wrapping_add(1), Ordering::Release);
        true
    }

    pub fn pop(&self) -> Option<RecordEvent> {
        let Ok(_guard) = self.lock.lock() else {
            return None;
        };
        let tail = self.tail.load(Ordering::Relaxed);
        let head = self.head.load(Ordering::Acquire);
        if tail == head {
            return None;
        }
        let packed = self.slots[(tail as usize) % RECORD_QUEUE_CAPACITY].load(Ordering::Relaxed);
        self.tail.store(tail.wrapping_add(1), Ordering::Release);
        Some(RecordEvent {
            tick: packed as u32,
            note: ((packed >> 32) & 0xff) as u8,
            velocity: ((packed >> 40) & 0xff) as u8,
            on: (packed >> 48) & 1 != 0,
        })
    }

    pub fn clear(&self) {
        let Ok(_guard) = self.lock.lock() else {
            return;
        };
        let head = self.head.load(Ordering::Acquire);
        self.tail.store(head, Ordering::Release);
    }

    pub fn len(&self) -> usize {
        let head = self.head.load(Ordering::Acquire);
        let tail = self.tail.load(Ordering::Acquire);
        head.wrapping_sub(tail) as usize
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Default for RecordQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for RecordQueue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RecordQueue({} waiting)", self.len())
    }
}

/// One word per event: the raw note in the low byte, velocity in the next, and the on/off bit above them, with the
/// played note in the spare bits at the top.
fn pack(note: u8, played: u8, velocity: u8, on: bool) -> u32 {
    (u32::from(played) << 17) | (u32::from(on) << 16) | (u32::from(velocity) << 8) | u32::from(note)
}

fn unpack(packed: u32) -> WaitingNote {
    WaitingNote {
        note: (packed & 0xff) as u8,
        velocity: ((packed >> 8) & 0xff) as u8,
        on: packed & (1 << 16) != 0,
        played: ((packed >> 17) & 0xff) as u8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_come_out_in_the_order_they_went_in_with_their_own_velocity() {
        let queue = NoteQueue::new();
        assert_eq!(queue.pop(), None, "an empty queue has nothing to give");

        assert!(queue.push(36, 110));
        assert!(queue.push(40, 20));
        assert_eq!(queue.len(), 2);

        assert_eq!(
            queue.pop(),
            Some(WaitingNote {
                note: 36,
                played: 36,
                velocity: 110,
                on: true
            })
        );
        assert_eq!(
            queue.pop(),
            Some(WaitingNote {
                note: 40,
                played: 40,
                velocity: 20,
                on: true
            })
        );
        assert_eq!(queue.pop(), None);
        assert!(queue.is_empty());
    }

    #[test]
    fn a_release_waits_in_order_with_its_kind() {
        let queue = NoteQueue::new();
        assert!(queue.push(36, 110));
        assert!(queue.push_release(36));
        assert_eq!(
            queue.pop(),
            Some(WaitingNote {
                note: 36,
                played: 36,
                velocity: 110,
                on: true
            })
        );
        assert_eq!(
            queue.pop(),
            Some(WaitingNote {
                note: 36,
                played: 36,
                velocity: 0,
                on: false
            })
        );
        assert_eq!(queue.pop(), None);
    }

    #[test]
    fn a_mapped_push_keeps_the_raw_and_played_notes_apart() {
        let queue = NoteQueue::new();
        assert!(queue.push_mapped(61, 60, 100));
        assert_eq!(
            queue.pop(),
            Some(WaitingNote {
                note: 61,
                played: 60,
                velocity: 100,
                on: true
            })
        );
    }

    #[test]
    fn a_full_queue_drops_the_newest_note_instead_of_wrapping_onto_the_oldest() {
        let queue = NoteQueue::new();
        for index in 0..NOTE_CAPACITY {
            assert!(queue.push(index as u8, 100), "{index} should fit");
        }
        assert!(!queue.push(99, 100), "the queue is full");
        assert!(!queue.push_release(99), "a release is dropped too");
        assert_eq!(queue.len(), NOTE_CAPACITY);

        // The notes that made it are untouched and still in order.
        for index in 0..NOTE_CAPACITY {
            assert_eq!(queue.pop().map(|w| w.note), Some(index as u8));
        }
        assert_eq!(queue.pop(), None);
    }

    #[test]
    fn the_ring_survives_more_traffic_than_it_has_slots() {
        // The indices are free-running counters, so most of the traffic is on the second lap and beyond; a masked
        // index that only happens to be right for the first lap would fail here.
        let queue = NoteQueue::new();
        for round in 0..10_000u32 {
            let note = (round % 128) as u8;
            assert!(queue.push(note, (round % 127) as u8 + 1));
            let waited = queue.pop().expect("what was just pushed");
            assert_eq!(waited.note, note, "round {round}");
            assert!(waited.on, "round {round}");
        }
        assert!(queue.is_empty());
    }

    #[test]
    fn every_byte_survives_the_pack() {
        for note in [0u8, 1, 60, 127, 255] {
            for played in [0u8, 1, 60, 127, 255] {
                for velocity in [0u8, 1, 64, 100, 127, 255] {
                    for on in [true, false] {
                        assert_eq!(
                            unpack(pack(note, played, velocity, on)),
                            WaitingNote {
                                note,
                                played,
                                velocity,
                                on
                            }
                        );
                    }
                }
            }
        }
    }
}
