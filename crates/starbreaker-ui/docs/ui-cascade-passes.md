# UI style-cascade pass inventory (plan P4.1)

Every place a style entry is applied to the resolved scene today, in
execution order, with source container, palette sources, scope, and the
reference evidence that pinned it. This is the input inventory for the
Phase-4 selector-engine unification (plan completed; history in `crates/starbreaker-ui/docs/ui-process-improvements.md`);
code: `bb_resolve/engine_01.rs` (`apply_canvas_style_cascade`
and its caller `resolve_canvas_graph_inner`) + `bb_brand_apply/mod.rs` +
`pipeline/style_projection.rs`.

## Status: unified on `bb_style_engine` (plan P4.2–P4.4, 2026-06-13)

Every pass below now applies through the SINGLE selector engine
`bb_style_engine::apply` (a `StyleSheet` per container, tagged with its
`Tier`); the legacy per-entry-point wrappers and the identifier-prefix
sniff are deleted. This document remains the authoritative map of WHICH
sheets run and in what order — that order is unchanged, and the migration
was verified byte-identical on all frozen targets. The P4.4 re-audit kept
all four named survivors (see the plan): three are IR-compile-stage rules
the cascade engine does not own, and `RootGhost` is a name-pluck retained
pending a ghost-button reference.

## Execution order, per canvas resolve level

`resolve_canvas_graph_inner` runs bottom-up: children fully resolve (each
running this same sequence) before the parent's passes. At one level:

| # | Pass | Probe identifier | Source container | Palette (fills / chrome) | Scope |
|---|---|---|---|---|---|
| 1 | Widget-standard module sheets (during expansion) | `sk_<brand>_buttonsecondarystyles` etc. | `sk_<brand>_*styles` records | module sheet's own palette refs | expanded standard subtrees only |
| 2 | Deferred child late-state passes | the child's ORIGIN identifier (e.g. `s_drak_hud`) | child-canvas entries gated on then-PENDING state tags, collected at merge | the palettes of the child's own passes 6 and 7 | that child's subtree |
| 3 | Widget-standard embedded | `widget-standard-embedded` | the expanded standards' own `embeddedStyles` | empty raw | whole scene (entries self-condition) |
| 4 | Style-link | linked record name | the canvas `style` record link — applied ONLY when no brand container resolves | the linked style record | whole scene |
| 5 | Shared styles | the shared record's name (`mfd_g_content`, `mfd_g_header`, `h_hud_g_controlhints_b`, …) | `defaultStyles.sharedStyles` URL | fills: brand container (or palette source / canvas); chrome: fetched brand `Style` record (`PaletteSources`) | whole scene |
| 6 | Embedded styles | `embeddedStyles` | the canvas's `embeddedStyles` | the canvas / inherited palette source | whole scene |
| 7 | Brand container | `s_drak_hud`, `s_bioc`, `s_drak_env`, `orig`, … | selected `brandStyles[]` (manufacturer / owner style match), or `defaultStyles.entries` when no brand matches | fills: brand container; chrome: brand `Style` record | whole scene; the TEXT-FORMAT route is FULL here (conditional + bare); an unconditional bare `Type(Text)` also routes at passes 4/5/6 (see below). Runs AFTER embedded (WOR-2239): the brand restyles the canvas's own generic look (the RSI 2025 annunciator outlines, Apollo fleet capture) |
| 8 | Inline-only finishing pass | `inline` (was `?` pre-P4.3) | empty entry list | shared fills | guarantees node `inlineStyles` apply on canvases with no other containers |
| 9 | Scrollbar module sheet | `sk_<brand>_scrollbarstyles` | `apply_scrollbar_modular_styles` | module chrome palette | expanded scrollbar standards only |
| 10 | `exportNode=false` subtree deactivation | — (not styling) | authored node flag | — | editor-only subtrees (plan P5.1) |

Node `inlineStyles` are applied LAST inside **every** entry pass above (the
per-pass loop ends with the node's own inline entries), so an inline value
wins within each pass; pass order decides across passes.

Post-resolve, in the pipeline (`project_canvas_style_entries`,
`pipeline/style_projection.rs`): the ROOT (binding frame) canvas's
`defaultStyles.entries` are applied to the resolved scene, followed by a
re-application of the root brand container. **Flag for P4.4 re-audit**:
this is the one place defaultStyles entries run at all (see below), scoped
to the root canvas only.

### Widget-standard passes (WP-I1 fix pass 2)

Around the table above, per resolve level (`bb_resolve/standard_styles.rs`, `engine_01.rs`):

- **Standard runtime styles** (after state-tag resolution, before pass 2 — the lowest tier), for the
  hosts expanded at THIS level only (a child's instances keep the look its styles gave them): the
  template's selected container — its `brandStyles[]` container for the canvas style link / manufacturer,
  else its `defaultStyles` — supplies its kit sheet (`sharedStyles`; the brand container's own link, else
  the template's `_default` sheet, e.g. `modularkit_default_buttonlargestyles`) and then its entries, each
  scoped to that host's subtree. The icon standard's `IconElement` centres glyphs; the large button's
  default kit centres its label.
- **Styled component parameters, first pass** (after the pending tags, before pass 2): when the canvas's
  own containers set a `ParamInputN` slot, the canvas cascade runs on a probe copy of the scene; the
  slots it records (`_StyledParams_`, per modifier family) feed the template parameters of exactly that
  family (a declared parameter without a synthetic gets one; a host-bound slot keeps its binding), and the
  state tags they drive (`show-icon` / `hide-icon`) are rebuilt before any selector runs.
- **Child styles on nested instances** (after pass 2): a standard instance a child canvas does not
  expand itself (a button's nested icon instance, expanded at the parent level) takes the child canvas's
  runtime brand and embedded entries (pending-gated entries excluded), re-applied to that instance's
  subtree (the door shelf's "Override Icon Shelf Button Size" scales the glyph 2x). Only children merged
  through `WidgetCanvas.canvas` carry them.
- **Modular-kit sheets are scoped to their standard** (pass 1 / the pipeline re-application): the
  `_buttonlargestyles`, `_buttonprimarystyles` and `_buttonsecondarystyles` sheets apply to the
  subtrees of large, primary and secondary button hosts respectively; other sheets stay scene-wide.
- **A component's own look ranks under the canvases around it** (`bb_brand_apply::FieldRank`): the game styles a
  node with its own canvas first (embedded entries, then the shared sheet and the entries of the brand container,
  or of `defaultStyles` when no brand matches) and then with each canvas outwards, so the outer value stands
  (StarCitizen.exe 4.10.201.48085 sub_1422f1fb0; sub_1422939c0 numbers the lists in that order for the default,
  optimised path). A component template is such an inner canvas and its kit sheet the container's shared sheet.
  Passes 5–7 therefore record the fields they set on a node (modifier type and field: an enumerated field,
  `WidthBehavior` or `HeightBehavior`, is an object that names itself by its type), and a `StandardModule` sheet applied after them (pass 9,
  the pipeline's re-application, a parent level) leaves those alone. The canvas `style` record (pass 4) records
  nothing: the game applies it before every other list. The light panel's icons take `LightControl_Component`'s
  `SizeY 0.55` over the kit's `RootIcon SizeY 1`.
- **An `Ancestor` condition with `breakConditions`** tests one ancestor: the first that meets every break condition
  (StarCitizen.exe 4.10.201.48085 sub_1422f9160). A match on the way to it does not count, nor one beyond it; with no
  such ancestor the condition fails, and with no `conditions` its presence is enough. The text of a light panel's row
  thus asks the row's root for `selected`, not the filled box around the text. Without breaks any ancestor will do.
- **Styled component parameters, second pass** (after the kit sheets, before
  `finalize_widget_standard_fields`): slots set by entries the probe could not see (state-gated ones) are
  routed and their state tags rebuilt. Hosts expanded by a child canvas are not reached from a parent
  level (their host annotations are finalized at the child).

### Pending-state filtering

Entries gated on a PENDING state tag (producing chain unresolvable at this
level — a parent-injected param) are filtered out of passes 4–7 and re-run
later as pass 2 of the PARENT level, against the then-resolved tags. That holds
for the containers the child's own passes 6 and 7 used, `defaultStyles` where no
brand matches included (the light panel's selected row).
A late entry keeps its place among its canvas's entries (embedded, then brand or
default) and takes its colours from the same palettes: the record of styled fields
(`_HostStyledFields_`) names the place of the entry that set each, and a late entry
leaves alone what one behind it set (`LightControl_Component` gives the selected
row's icon `Background` and then, whatever its state, every icon `Bright`). The
entries that ran in time do not run again: the parent's parameters also set tags
that were not pending, and the MFD header's `BG_Warning` would then show its frame.
A canvas starts with the places of the canvases inside it set to 0: its own entries
all stand over theirs. A role that a field already has at the same alpha is left as
resolved; at another alpha it is a new colour.
Evidence: the offline chiclet's glow (mis-styled when evaluated with the
tag assumed absent).

### defaultStyles are editor-time (NOT a cascade stage)

`defaultStyles.entries` do not run during the cascade. Evidence (comment at
`apply_canvas_style_cascade`): the annunciator `CornerRadius` (radius 30)
lives only there and the in-game chiclets are square; the power
`System Icon Color` exists in defaultStyles + misc/orig brand containers
but NOT drak's, and the in-game drak system icons render the SVGs' own
white. A previous cascade-BASE application of defaultStyles rounded the
chiclets and tinted the white icons — both away from the reference.
(`defaultStyles.sharedStyles` — the URL next to the entries — IS consumed,
as pass 5.)

### The text-format route

Full at `Tier::Brand`; bare-only (`TextFormatRoute::BareTextOnly`) at
`Tier::StyleLink` (pass 4), `Tier::Shared` (pass 5), and `Tier::Embedded`
(pass 6); Off at StandardModule/Inline (widened in B2 — was Brand-only since
P4.3, itself a replacement for an `s_*` identifier-prefix sniff). A
Parent-wrapped entry whose conditions select a TEXTFIELD styles the field's
TEXT FORMAT (FontSize/FillColor), not the widget. A CONDITIONAL
(Parent-wrapped) selector routes ONLY at Brand; an UNCONDITIONAL bare
`Type(Text)` also routes at the StyleLink/Shared/Embedded tiers — a
canvas-wide text size must reach the field wherever it is authored. The applied FontSize sets the `__EntryFontSize` marker, which is
the ONLY thing that outranks the named-style table in font resolution — a
literal widget match does not (T3 counterexample; commit `07c821a83`). An
inline `FontSize` sets `__InlineFontSize` and outranks the brand-table
standard. Probe: `BB_TEXT_FORMAT_PROBE=1` (TFPROBE = route applications;
TFPROBE-NORMAL = normal-route FontSize carriers).

## Probe-order acceptance (BB_A3_STYLE_PROBE=1, 2026-06-12)

(Recorded before WOR-2239 swapped passes 6 and 7: the brand-styled canvases
now print `embeddedStyles → s_drak_hud → ? → …`. The frozen Clipper screens
did not change with the swap: `ui_check.sh --full` stayed green.)

Observed per-level identifier sequence — power render
(`Screen_Left_Lower_RTT`, LOD0): small canvases print
`embeddedStyles → ?`; the brand-styled canvases print
`s_drak_hud → embeddedStyles → ? → sk_drak_hud_buttonsecondarystyles` —
matching passes 6→7→8 then 1/9 of the NEXT enclosing level. Medical render
(LOD1) additionally interleaves `widget-standard-embedded` before a level's
`embeddedStyles` (pass 3 before 7 ✓) and prints the shared records
(`mfd_g_*`, `h_hud_g_controlhints_b`), other-brand containers (`s_bioc`,
`orig`, `s_drak_env`, `s_aegs_env`) and both `sk_bioc_*` module sheets.
Distinct identifiers observed across both renders: `?`, `embeddedStyles`,
`h_hud_g_controlhints_b`, `mfd_g_content`, `mfd_g_emissions`,
`mfd_g_generalweaponinfo`, `mfd_g_header`, `mfd_g_targetstatus`,
`mfd_g_weaponinfoflyout`, `orig`, `s_aegs_env`, `s_bioc`, `s_drak_env`,
`s_drak_hud`, `sk_aegs_env_buttonsecondarystyles`,
`sk_bioc_buttonsecondarystyles`, `sk_bioc_linearprogressmeterstyles`,
`sk_drak_hud_buttonsecondarystyles`, `sk_drak_hud_scrollbarstyles`,
`widget-standard-embedded` — every one maps to a pass row above.
