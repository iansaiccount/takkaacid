# MIDI activity lamp AUTO LOCK gating and running picture Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's `## Progress` at the
> end of every task.

**Goal:** Make mapped-controller MIDI activity lamp marking follow the same lock gate as note inputs: with the
`AUTO LOCK` chain empty every device a mapping targets lights; with an `AUTO LOCK` chain set only the chain's
devices light. With the lamp change done and the player's approval recorded, retake the one stale guide picture
(`img/running.png`, whose first cell lamp was lit by the retired transport meaning) and update its image README row.

**Architecture:** One change in `midi::performance::mark_target_devices`: when the automation lock chain is
non-empty, an explicit `Device(n)` binding marks only when `n` is in the chain, and `Focused` already resolves
through `for_each_device` to the chain; an empty chain keeps today's target-scope marking. Mapping application is
unchanged (`explicit DEV n` bindings still drive their device as documented; only the activity lamp follows the
lock gate). `img/running.png` is retaken from a fresh data directory with the transport running and no external MIDI
activity, so the strip lamps are dark; `docs/guide/src/img/README.md` row and session note record the new state and
command, and `docs/guide/src/09-playing.md` caption/paragraph stay accurate.

**Tech Stack:** Rust workspace (`acid-app`), egui live tests, mdBook guide, Xvfb/xdotool/ImageMagick.

**Spec:** follow-up to
[`docs/superpowers/specs/2027-01-01-automation-recording-and-lanes-design.md`](../../docs/superpowers/specs/2027-01-01-automation-recording-and-lanes-design.md)
and `plans/phase 78/03-midi-activity-lamp.md`.

## Global Constraints

- **Lamp gate:** in `mark_target_devices(state, bus, target)`, read `state.automation_locks()`. If the chain is
  empty, keep current behavior (`target.device_scope(effect_focus)` resolved through `for_each_device`). If
  non-empty, `DeviceScope::Device(number)` marks only when the chain contains `number`; `DeviceScope::Focused`
  marks only the devices `for_each_device` returns (the chain); rack/global targets still mark nobody. No change to
  mapping application/routing: an explicit `DEV n` binding still moves its own device even when another chain is set.
- **Tests:** add tests in `midi/performance.rs`/`midi/route.rs` proving explicit `Device(n)` mapped CC marks only
  when `n` is in the chain (both in-chain marks, out-of-chain marks none), `Focused` marks all locked devices with a
  chain (already covered, keep), empty chain marks all explicitly mapped devices; note-keyboard-lock behavior
  unchanged. Keep all existing performance/route/message/strip tests green.
- **Picture retake:** the player approved retaking the pictures on 2027-01-02 ("Please retake the pictures if you
  are done"). Retake only `img/running.png` — fresh `Xvfb` at `2000x1400` verified with `DISPLAY=:N xdotool
  getdisplaygeometry` and window `1960x1340` via `getwindowgeometry`, `WINIT_X11_SCALE_FACTOR=2`,
  `LIBGL_ALWAYS_SOFTWARE=1`, `WAYLAND_DISPLAY=`, fresh empty `TAKKA_ACID_DATA_DIR`, pointer parked at 1990,1390,
  click/space driven per the existing README recipe (start transport with `space` after window focus, wait one
  second, grab uncropped with `import -window`). No external MIDI input in the session, so the strip lamps are dark
  while the transport runs. Kill the exact app and Xvfb PIDs afterwards; `pgrep -x takka-acid` must show no
  process this session started (leave the player's pre-existing release instance alone); `pgrep -a Xvfb` must show
  no server this session opened.
- **README/guide:** update the `img/running.png` table row state description (transport running, strip lamp dark
  because no external MIDI has arrived — the lamp is the MIDI activity lamp) and add/extend the session note with
  date/display/commands; no other picture retaken. Update page 04/20/40 lamp sentences for the `AUTO LOCK` chain
  gating (mapped controller activity lights only the automation-locked tracks when the chain is set, like KEY LOCK
  gates notes); pin the fact in `docs/guide/check.sh` and keep all existing pins/gone guards green.
- **Gates:** run `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`, and `./docs/guide/check.sh` after the code/guide changes; script/README-only picture task
  still runs check.sh. One cargo writer at a time.
- **Branch:** extend `phase-78-automation-recording-and-lanes` (PR #127); commit there and push to update PR #127.

## Files and Interfaces

- Modify `rust/crates/acid-app/src/midi/performance.rs` — `mark_target_devices` lock-chain gate; tests for
  in-chain/out-of-chain explicit device mappings, empty chain, focused chain; no change to apply paths.
- Modify `docs/guide/src/04-the-face.md`, `docs/guide/src/20-reference.md`, `docs/guide/src/40-glossary.md`,
  `docs/guide/src/check.sh` — lamp AUTO LOCK gate wording/pins.
- Replace `docs/guide/src/img/running.png`; modify `docs/guide/src/img/README.md` row + session note;
  check `docs/guide/src/09-playing.md` caption (should remain accurate).
- Modify `plans/phase 78/00-phase-78.md` to point at this follow-up.

## The tests that make it safe

| Test | Pins |
| --- | --- |
| `performance` lock-gate test | With automation locks `[device 2]`: explicit `Device(2)` mapped CC marks device 2 only; explicit `Device(1)` mapped CC marks nobody; without locks both explicitly mapped devices mark; focused mapping with locks marks all locked devices; rack/global mapping still marks nobody |
| `route`/notes tests | Keyboard-lock chain note marking unchanged by the performance gate |
| Guide `./docs/guide/check.sh` | Pages 04/20/40 state the AUTO LOCK gate for controller activity; pins green; existing pins/gone guards retained |
| Picture checks | `running.png` is `1960x1340`, transport running, strip lamp dark; `img/README.md` row + session note updated; only `running.png` retaken |

## Task list

1. **AUTO LOCK gate for mapped controller activity.** Gate `mark_target_devices` on the automation lock chain as
   above; add/keep tests; run the three cargo gates and commit. **Green commit.**
2. **Retake `running.png` and update the guide.** Retake the picture per the recipe, update the README row/session
   note, update page 04/20/40 lamp wording for the AUTO LOCK gate and `check.sh` pins; run `./docs/guide/check.sh`
   and the three cargo gates if any Rust moved; commit. **Green commit.**
3. **Branch review and PR update.** Fresh read-only reviewer over the new commits, apply findings if any, update
   `## Progress`, run gates, push branch (PR #127 updates; never push directly to `main`).

## Non-goals

- No change to mapping application/routing or explicit `DEV n` binding semantics (only the activity lamp is gated).
- No other picture retake; no new learn targets/shortcuts/save/audio changes; no `ALL` automation overview.
- No retake without player approval (approval recorded here for `running.png` only).

## Progress

- [x] Task 1 — AUTO LOCK gate for mapped controller activity. `midi/performance.rs` `mark_target_devices` now reads `automation_locks.load()`: with a non-empty chain an explicit `Device(n)` marks only when `n` is in the chain, `Focused` still resolves through `for_each_device` to the chain, and rack/global targets still mark nobody; mapping application/routing unchanged. Test added: `an_explicit_device_cc_marks_only_while_it_is_in_the_automation_chain` (empty chain marks both explicit devices; chain `[2]` leaves explicit device 1 dark while its volume still moves; in-chain device 2 marks; rack/global Tempo marks nobody). Existing focused-chain and route keyboard-lock tests stayed green. Gates: `cargo nextest run --workspace` (3639 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all green. No deviations.
- [x] Task 2 — retake `running.png` and update the guide. `running.png` retaken 2027-01-02 on fresh `Xvfb :923 -screen 0 2000x1400x24` (`getdisplaygeometry` said `2000 1400`; `getwindowgeometry` said `1960x1340`) with `WINIT_X11_SCALE_FACTOR=2 LIBGL_ALWAYS_SOFTWARE=1 WAYLAND_DISPLAY=`, fresh empty `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-78-running`, focused window + `xdotool key space` + one second + pointer parked at 1990,1390 + uncropped `import -window`; `identify` says `1960x1340`; `PLAY` lit and the first strip cell's round MIDI activity lamp dark (no external MIDI arrived). Debug app (PID 2580030) and `Xvfb :923` (PID 2579962) killed by exact PID; `pgrep -x takka-acid` printed only the pre-existing release instance and `pgrep -a Xvfb` printed nothing. `docs/guide/src/img/README.md` `img/running.png` row and a new phase-78 session bullet updated. Page 04, 20, 40 lamp sentences gained the `AUTO LOCK` gate wording (controller/button-note activity lights every targeted device with an empty chain and only the automation-locked devices with a chain set, like `KEY LOCK` gates notes; explicit `DEV n` mappings still drive their own device); `check.sh` gained three flat positive pins for the gate wording and all existing pins/gone guards stayed green (`./docs/guide/check.sh` → `guide: ok`). Deviation: also added the same gate sentence to `docs/guide/src/18-a-rack-of-devices.md`, which carries the canonical lamp bullet the other pages point at, keeping its existing pin intact. No Rust moved, so only the guide gate ran. No other picture retaken.
- [x] Task 3 — branch review and PR update. Fresh read-only reviewer verdict: Approve, no blocking findings (one Low: `check.sh` plan-04 pins only grepped the flattened book, so either page could drop the shared sentence; applied — added a page-specific grep of the shared `AUTO LOCK` lamp-gate sentence on `src/04-the-face.md` and `src/20-reference.md`, `./docs/guide/check.sh` green). Two informational notes: the `if let DeviceScope::Device` in `mark_target_devices` is exhaustive at `for_each_device`, and the page-18 edit is the canonical bullet already recorded. Final parent verification on `a7ec2256`: `cargo nextest run --workspace` (3639 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo fmt --check` clean, `./docs/guide/check.sh` `guide: ok`, `identify` says `running.png` is 1960x1340. Branch pushed to `origin/phase-78-automation-recording-and-lanes`; PR #127 updated (open, no merge). No app/Xvfb left running from this round.
