# Phase 25 follow-up — FM loudness and patch-card paging

## What was wrong

- The FM factory bank was very quiet: `FmMachine`'s fixed-point scale gave a full carrier only about 0.12 Q24 peak and
  the factory bank's recipe compiler mapped operator sustain levels into the low DX7 attenuation range (median 0.0014
  RMS at launch versus 0.062 RMS for the sampler's factory bank). Some voices were nearly inaudible.
- The patch cards listed every row in one scroll window; a 32-voice FM bank and imported 32-voice `.syx` banks (or a
  sampler with many own patches) were cumbersome to browse, with no page keys.

## Design

- Keep the bit-exact DX7 core and golden fixtures; add a documented output make-up in `FmMachine` (`FM_SCALE`) that
  stages FM voices at the sampler's level plane, and compile the self-authored factory recipes with audible operator
  levels/sustains (top of the DX7 range) rather than near-silent attenuation values.
- Add `PREV`/`NEXT` keys and a `PAGE n / m` readout to both patch cards, sharing `page_count`, `page_of`, `page_start`,
  `turn_page` and `CardRows::{prev,next}` in `ui::sampler_panel`. Opening a card resets to page 1; the wheel still
  scrolls a row at a time. No new card or audio path.

## Tests

- `tests/fm_levels.rs`: every factory voice is finite, bounded and above an audible RMS floor at launch; `FM INIT` and
  the bank median are pinned above 0.05 / 0.04 RMS.
- `tests/patch_paging_live.rs`: FM and sampler cards open on page 1, `NEXT` reaches the last voice/patch and the page
  readout, and `PREV` returns to the first; driven through `draw_panel` with `tests/common/mod.rs`. Existing
  `sampler_live`/`tips`/`panel_layout` tests stay green.

## Tasks

- [x] Fix FM gain staging and factory recipe levels; add `fm_levels` loudness test.
- [x] Add shared paging geometry/helpers and `PREV`/`NEXT`/`PAGE` UI to FM and sampler patch cards; add
  `patch_paging_live` tests; add `CardPrev`/`CardNext` tips.
- [x] Update guide pages 20/26/28 and `check.sh` pins; run all gates.

## Progress

- **Complete.** The first pass over-corrected (12× make-up plus clamping every operator to 88..99) and made the bank
  loud, aggressive and clip at the voice clamp. Revised staging: `FM_SCALE` is `5 / (16_777_216 * 16)` (documented
  make-up over the reference bus scale); factory compilation only lifts **carriers** (algorithm flags out-bus 0) to
  `88..99` with an audible sustained envelope, leaving modulators at their recipe levels so the FM index stays musical.
  The bank median is ~0.025 RMS with the loudest voice ~0.13 and no single-note or chord clamp contact (peaks under
  0.9); `FM INIT` is audible without being aggressive. Paging added to both cards with tests; `img/sampler-card.png`
  retaken with the page keys; all gates green (branch `phase-25-fm-machine`, not pushed).
- **Regression guard:** `tests/fm_levels.rs` pins every factory voice finite, audible (>0.001 RMS), headroom under
  0.9, bank median >0.02, `FM INIT` >0.02 and a three-note `FM INIT` chord under 0.9; it caught the earlier over-boost.
- **Bank note:** no safe 128-voice factory bank exists in the tree or in the Apache-2.0 reference; the FM-1's 128
  tones are recycled Yamaha/community patch data and excluded for provenance. The 32-voice self-authored bank plus
  paged imported 32-voice `.syx` banks is what ships; growing the original bank is a separate authoring task.

## Non-goals

- No new FM patch editor, no import/export of custom internal banks, no change to the DX7 core/tables or golden fixtures,
  no audio-path allocation, and no retuning of the sampler bank's existing levels.
