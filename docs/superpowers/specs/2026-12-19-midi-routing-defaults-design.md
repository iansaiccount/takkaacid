# Design: MIDI input routing defaults and selected-device takeover

## Intent and why

A template or a learned mapping is meant to make a controller drive the machine in front of the player.
Today a machine added with `+` starts silent (`PORTS: Named([])`), and the Phase 33 routing gate makes
performance-map targets and learn capture obey the target machine's `PORTS`/`CHANNEL` filters. Meanwhile
`NOTE FOCUS` notes bypass those filters and go to the selected machine anyway. The result is the trap the
player hit: the E‑MU Xboard's keys play the selected machine, but its template knobs and learn capture do
nothing because the selected machine's port list is empty.

The player's model is simpler: every machine should listen to every open input by default; a template or
learned mapping should drive the selected machine out of the box; and a per-device `PORTS`/`CHANNEL`
choice is an explicit override, mainly to keep an unselected machine on a particular controller.

## Goals

- New machines, and existing saved machines whose `PORTS` is the old empty default, hear all open ports on
  every channel (`Ports::All`, `Channel::All`, `PlayAndControl`); they continue to hear everything unless
  `PORTS` or `CHANNEL` is changed explicitly.
- A performance mapping whose target resolves to the **selected** machine — a template `FOCUSED` binding,
  or an explicit `Device(n)` binding where `n` is the selected device — acts regardless of that machine's
  `PORTS`/`CHANNEL` filters. Learn capture aimed at the selected machine likewise captures regardless of
  those filters.
- An explicit mapping aimed at a device that is **not** selected still obeys that device's
  `PORTS`/`CHANNEL` filters; rack/global targets still have no machine filter.
- Ordinary note routing keeps its rules: `NOTE FOCUS` on focuses matching-port notes on the selected
  machine; off, notes follow each device's `PORTS`/`CHANNEL` filters, exactly as today.

## Non-goals

- No change to `NOTE FOCUS` or ordinary note routing when it is off.
- No change to rack/global target behaviour, `ROLE` semantics, the mapping card, or the save fields.
- No automatic matching of stale ALSA client numbers in saved port names; the migration only replaces the
  old empty-port default.

## Constraints

- `SAVE_VERSION` bumps to 37 because the saved meaning of an empty `PORTS` list changes for older files;
  existing fields and order stay unchanged. Version < 37 files turn `Ports::Named([])` into `Ports::All`
  on upgrade (session, song and rack paths); a version 37 file with an explicitly empty list stays silent.
- No `_` arm on catalogue enums, no audio-path work, no new dependencies.

## What is left to the builder

The exact migration helper shared by `SavedState::upgraded` and `load_rack`, and which existing Phase 33
gate tests are rewritten to assert the selected-device exemption vs the unselected-device filter.
