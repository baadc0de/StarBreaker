//! Brand modifier application for BuildingBlocks scenes.
//!
//! Applies brand-style modifiers (SvgPath, ImagePath, FillColor, BorderColor, etc.)
//! to nodes in a `BbScene` by matching `conditionsList` tags against node
//! `style_tag_uuids`.
//!
//! # Condition-matching algorithm
//! An entry matches a node when there exists at least one `conditionsList[i]` such
//! that **every** `conditions[j]` item passes. Each condition item is one of:
//! - `BuildingBlocks_StyleSelectorConditionTag` — `tag._RecordId_` must be in
//!   `node.style_tag_uuids`.
//! - `BuildingBlocks_StyleSelectorConditionAllOfTag` / `…AnyOfTag` — every / any
//!   of `tags[]._RecordId_` must be present.
//! - `BuildingBlocks_StyleSelectorConditionNotTag` — `tag._RecordId_` must be
//!   **absent** (drives at-rest hide rules like the footer's `BG_Neutral`).
//! - `BuildingBlocks_StyleSelectorConditionType` — `type` string must match the
//!   node widget type (e.g. `"Image"` → `WidgetImage`).
//! An entry with EMPTY or ABSENT `conditionsList` matches **every** node
//! (unconditional defaults).

use crate::bb_brand_style::BrandStyle;
use crate::bb_loc::LocFetcher;
use crate::bb_scene::{BbNode, BbNodeId, BbNodeType, BbScene};

/// Raw object of the component parameter slots a style set on a node, keyed
/// `"<Family>:ParamInputN"` (`Boolean`, `Number`, `Integer`, `String`, `Localization`): the
/// widget-standard expansion routes them into the template's parameters.
pub(crate) const STYLED_PARAMS_KEY: &str = "_StyledParams_";

/// Raw key recording a visibility a field binding resolved (`finalize_widget_standard_fields`): a style's `IsActive`
/// modifier does not override it, as the engine sets bound fields over the stylesheet (WP-I1 fix pass).
pub(crate) const BOUND_IS_ACTIVE_KEY: &str = "_BoundIsActive_";

/// Raw object of the fields that the styles of a canvas around a node's own set on it (`"<modifier type>:<field>"` ->
/// the place of the entry, [`ENTRY_PLACE_KEY`], else 0): a kit sheet, which is part of the component's own canvas, leaves
/// them alone, and so does an entry that stands before the one which set the field ([`outranked`]).
pub(crate) const HOST_STYLED_FIELDS_KEY: &str = "_HostStyledFields_";

/// An entry's place in the order in which its canvas applies its lists, given to it by the resolver: an entry that waits
/// for a state is applied after the ones that stand behind it.
pub(crate) const ENTRY_PLACE_KEY: &str = "_Place_";

/// Where a sheet stands to a widget standard's kit sheets. The game styles a node with its own canvas (a component
/// template with its kit sheet is one) and then with each canvas around it, so an outer canvas's value stands
/// (StarCitizen.exe 4.10.201.48085 sub_1422f1fb0). The kit is applied again after the outer canvases here, for the
/// states known only then; the record of their fields keeps the order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FieldRank {
    /// A list of a canvas that holds the component (shared sheet, embedded, brand or default entries).
    Host,
    /// A widget standard's own look: its kit sheet, its embedded and runtime entries.
    Component,
    /// Neither: the canvas's `style` record, which the game applies before every other list.
    Base,
}

mod colors;
mod conditions;
mod modifiers;
mod modifiers_number;
mod tag_refs;
#[cfg(test)]
mod tests_colors;
#[cfg(test)]
mod tests_conditions;
#[cfg(test)]
mod tests_inline_styles;
#[cfg(test)]
mod tests_conditions_ancestor;
#[cfg(test)]
mod tests_modifiers;
#[cfg(test)]
mod tests_modifiers_number;
#[cfg(test)]
mod tests_scene_styles;
#[cfg(test)]
mod tests_support;

use self::colors::{parse_color_value, ColorStyleRole};
pub(crate) use self::conditions::*;
pub(crate) use self::tag_refs::*;
// Public selector matchers so out-of-crate style-drill tools (the MCP
// ui_variant_styles authored-vs-applied drill) can decide which authored
// style entries apply to a node without re-implementing the cascade's
// Parent/Ancestor/text-format selector semantics.
pub use self::conditions::{entry_matches_scene, entry_matches_text_format};
use self::colors::PaletteSources;
use self::modifiers::{apply_inline_color_overlay, apply_modifier};

/// Which entries (if any) take the TEXT-FORMAT route — the route that lets a
/// selector matching a `Text` node style a WidgetTextField's implicit
/// text-format child (FontSize/FillColor/…) rather than the widget. The route
/// is tier-scoped (see `crates/starbreaker-ui/docs/ui-cascade-passes.md`):
///
/// - [`Full`](TextFormatRoute::Full) — the BRAND tier: every `Parent`-wrapped
///   or bare `Type(Text)` entry routes (velocity-num/master-mode readouts).
/// - [`BareTextOnly`](TextFormatRoute::BareTextOnly) — the EMBEDDED, STYLELINK,
///   and SHARED tiers: ONLY an unconditional bare `Type(Text)` declaration
///   routes (e.g. the DRAK LR-indicator's `embeddedStyles` "Font Size" ->
///   FontSize 100). A CONDITIONAL entry (the target screen's `Bright Elements`
///   `Parent[Tag]` override, the medical bed's `Textfield_BrightColor_Override`)
///   is a state/selection override absent at rest, so it stays brand-tier-only.
/// - [`Off`](TextFormatRoute::Off) — the StandardModule and Inline tiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextFormatRoute {
    Off,
    Full,
    BareTextOnly,
}

/// Apply brand-style modifiers to a scene.
///
/// For each node in `scene.nodes`, tests whether any `brand.entries[]` match the
/// node's `style_tag_uuids`, then applies all non-canvas-reference modifiers from
/// matching entries to the node.
///
/// Canvas-reference modifiers (those whose `field._Type_` ends with
/// `CanvasReferenceRecord`) are skipped — these are already handled by the
/// resolve pass in `bb_resolve.rs`.
///
/// When `loc_fetcher` is `Some`, string modifier values that start with `@` are
/// resolved through the localization fetcher before being written to the node.
pub fn apply_brand_modifiers(
    scene: &mut BbScene,
    brand: &BrandStyle<'_>,
    loc_fetcher: Option<&dyn LocFetcher>,
) {
    let palettes = PaletteSources::uniform(brand.raw);
    // Brand-tier gates, explicit (production styling routes through
    // `bb_style_engine`; this wrapper serves the condition/modifier tests).
    apply_style_entries_gated(
        scene,
        brand.entries,
        &palettes,
        Some(&brand.identifier),
        loc_fetcher,
        None,
        None,
        TextFormatRoute::Full,
        true,
        false,
        FieldRank::Host,
    );
}



/// Apply arbitrary canvas style entries (for example `defaultStyles.entries`) to a scene.
pub fn apply_scene_style_entries(
    scene: &mut BbScene,
    entries: &[serde_json::Value],
    palette_source: &serde_json::Value,
    loc_fetcher: Option<&dyn LocFetcher>,
) {
    let palettes = PaletteSources::uniform(palette_source);
    apply_style_entries_gated(scene, entries, &palettes, None, loc_fetcher, None, None, TextFormatRoute::Off, false, false, FieldRank::Base);
}


/// The selector-engine entry point (`bb_style_engine`, plan P4.2): same
/// kernel as every legacy wrapper, but the text-format route and the
/// `__BrandIdentifier` stamp are gated EXPLICITLY by the sheet's tier instead
/// of being inferred from the identifier prefix. `text_format_route` carries
/// the tier-scoped route mode; `stamp_brand` is the brand-tier marker stamp;
/// `rank` places the sheet against the kit sheets.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_style_entries_for_engine(
    scene: &mut BbScene,
    entries: &[serde_json::Value],
    fills_palette: &serde_json::Value,
    chrome_palette: &serde_json::Value,
    style_identifier: Option<&str>,
    loc_fetcher: Option<&dyn LocFetcher>,
    scope_marker: Option<&str>,
    allowed_nodes: Option<&std::collections::HashSet<BbNodeId>>,
    text_format_route: TextFormatRoute,
    stamp_brand: bool,
    shared_tier: bool,
    rank: FieldRank,
) {
    let palettes = PaletteSources {
        fills: fills_palette,
        chrome: chrome_palette,
    };
    apply_style_entries_gated(
        scene,
        entries,
        &palettes,
        style_identifier,
        loc_fetcher,
        scope_marker,
        allowed_nodes,
        text_format_route,
        stamp_brand,
        shared_tier,
        rank,
    )
}



#[allow(clippy::too_many_arguments)]
fn apply_style_entries_gated(
    scene: &mut BbScene,
    entries: &[serde_json::Value],
    palettes: &PaletteSources<'_>,
    style_identifier: Option<&str>,
    loc_fetcher: Option<&dyn LocFetcher>,
    scope_marker: Option<&str>,
    allowed_nodes: Option<&std::collections::HashSet<BbNodeId>>,
    text_format_route: TextFormatRoute,
    stamp_brand: bool,
    shared_tier: bool,
    rank: FieldRank,
) {
    let style_probe = std::env::var("BB_A3_STYLE_PROBE").as_deref() == Ok("1");
    let record_provenance = std::env::var("SB_UI_STYLE_PROVENANCE").as_deref() == Ok("1");
    let node_ids: Vec<_> = scene.nodes.keys().copied().collect();
    for node_id in node_ids {
        if let Some(allowed) = allowed_nodes
            && !allowed.contains(&node_id)
        {
            continue;
        }
        let (matching_entries, text_format_entries, inline_entries): (
            Vec<&serde_json::Value>,
            Vec<&serde_json::Value>,
            Vec<serde_json::Value>,
        ) = {
            let Some(node) = scene.nodes.get(&node_id) else {
                continue;
            };
            if let Some(marker) = scope_marker
                && node.raw.get(marker).is_none()
            {
                continue;
            }
            let matches: Vec<&serde_json::Value> = entries
                .iter()
                .filter(|entry| entry_matches_scene(entry, node_id, node, scene))
                .collect();
            // Entries that select the textfield's implicit text-format child
            // through a `Parent(...)` wrapper or a bare `Type(Text)` (see
            // `entry_matches_text_format`) — they apply only their text-format
            // modifiers. The route is tier-scoped (`TextFormatRoute`):
            // - `Full` (BRAND tier, `s_*` containers): every routing entry.
            //   Brand-tier evidence — the M_Eng_MFDContent drak `FontSizeSmall`
            //   table + `Bright Orange Objects`, the power card's
            //   `Battery Powered/Depleted Text` sizes, the medical mainmenu
            //   banner's `New Style` (Bright + FontSize 40), and the
            //   velocity-num/master-mode readouts, all verified in-game.
            // - `BareTextOnly` (EMBEDDED tier): ONLY an unconditional bare
            //   `Type(Text)` declaration — a canvas-wide "all text is size N"
            //   rule (the DRAK LR-indicator's `embeddedStyles` "Font Size" ->
            //   FontSize 100, verified vs `lrind_master`). CONDITIONAL embedded
            //   entries stay excluded: they are name-invoked state/override
            //   sheets the at-rest references do NOT show (the target screen's
            //   `Bright Elements` `Parent[Tag]` Bright override, the medical
            //   bed's `Textfield_BrightColor_Override`). Exception: an entry
            //   gated on a tag a state-tag BINDING produced on this field is the
            //   canvas's runtime state styling and routes (the RSI indicator
            //   rows' `Active Text`/`Inactive Text` over a `TagFromBoolean`
            //   `SecondaryStateTag`; `entry_references_binding_state_tag`).
            // - `Off` (shared/inline/…): shared generic sheets don't restyle
            //   the text format (mfd_g_emissions' `Header Text` FillColor=Accent1
            //   — the in-game emitted values keep the brand H1 deep orange).
            let route_entry = |entry: &&serde_json::Value| -> bool {
                if entry_matches_scene(entry, node_id, node, scene)
                    || !entry_matches_text_format(entry, node_id, node, scene)
                {
                    return false;
                }
                match text_format_route {
                    TextFormatRoute::Off => false,
                    TextFormatRoute::Full => true,
                    TextFormatRoute::BareTextOnly => {
                        entry_is_unconditional_bare_text_selector(entry)
                            || entry_references_binding_state_tag(entry, node)
                    }
                }
            };
            let text_format_matches: Vec<&serde_json::Value> =
                if text_format_route == TextFormatRoute::Off {
                    Vec::new()
                } else {
                    entries.iter().filter(route_entry).collect()
                };
            if style_probe {
                // Show what each matched entry SETS, not just its name (the
                // cascade-colour debugging shortcut, ledger item 41): e.g.
                // `New Style[BackgroundColor=Base]`, `Vertical Separator 1[IsActive=false]`.
                let matched_names: Vec<String> = matches
                    .iter()
                    .map(|e| {
                        let name = e.get("name").and_then(|v| v.as_str()).unwrap_or("?");
                        let mods = probe_modifier_summary(e);
                        if mods.is_empty() {
                            name.to_string()
                        } else {
                            format!("{name}[{mods}]")
                        }
                    })
                    .collect();
                let text_format_names: Vec<&str> = text_format_matches
                    .iter()
                    .filter_map(|e| e.get("name").and_then(|v| v.as_str()))
                    .collect();
                // eprintln (not log::info) so the probe prints without RUST_LOG,
                // matching BB_TEXT_FORMAT_PROBE (plan P0.4, ledger item 25).
                eprintln!(
                    "A3-style-probe[{}]: id=ptr:{} name={:?} tags={:?} matches={:?} text_format={:?}",
                    style_identifier.unwrap_or("?"),
                    node_id,
                    node.name,
                    node.style_tag_uuids,
                    matched_names,
                    text_format_names
                );
            }
            let inline: Vec<serde_json::Value> = node
                .raw
                .get("inlineStyles")
                .and_then(|v| v.as_array())
                .map(|entries| {
                    entries
                        .iter()
                        .filter(|entry| entry_matches_scene(entry, node_id, node, scene))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            (matches, text_format_matches, inline)
        };

        let Some(node) = scene.nodes.get_mut(&node_id) else {
            continue;
        };
        if stamp_brand && let Some(identifier) = style_identifier {
            node.raw.as_object_mut().and_then(|obj| {
                obj.insert(
                    "__BrandIdentifier".to_string(),
                    serde_json::Value::String(identifier.to_string()),
                )
            });
        }
        apply_inline_color_overlay(node, palettes.fills);
        resolve_node_background_color(node, palettes.fills);
        for entry in &matching_entries {
            if std::env::var("BB_TEXT_FORMAT_PROBE").as_deref() == Ok("1")
                && entry.get("modifiers").and_then(|v| v.as_array()).is_some_and(|mods| {
                    mods.iter().any(|m| {
                        serde_json::to_string(m).unwrap_or_default().contains("\"FontSize\"")
                    })
                })
            {
                eprintln!(
                    "TFPROBE-NORMAL pass={} node={} name={:?} entry={:?} mods={} conds={}",
                    style_identifier.unwrap_or("?"),
                    node_id,
                    node.name,
                    entry.get("name").and_then(|v| v.as_str()).unwrap_or("?"),
                    serde_json::to_string(entry.get("modifiers").unwrap_or(&serde_json::Value::Null))
                        .unwrap_or_default()
                        .chars()
                        .take(220)
                        .collect::<String>(),
                    serde_json::to_string(entry.get("conditionsList").unwrap_or(&serde_json::Value::Null))
                        .unwrap_or_default()
                        .chars()
                        .take(260)
                        .collect::<String>()
                );
            }
            apply_entry_modifiers(
                entry,
                node,
                palettes,
                loc_fetcher,
                shared_tier,
                rank,
                record_provenance.then_some(style_identifier.unwrap_or("?")),
            );
            record_applied_style_entry(node, entry);
        }
        for entry in &text_format_entries {
            if std::env::var("BB_TEXT_FORMAT_PROBE").as_deref() == Ok("1") {
                eprintln!(
                    "TFPROBE pass={} node={} name={:?} tags={:?} entry={:?}",
                    style_identifier.unwrap_or("?"),
                    node_id,
                    node.name,
                    node.style_tag_uuids,
                    entry.get("name").and_then(|v| v.as_str()).unwrap_or("?")
                );
            }
            apply_entry_text_format_modifiers(entry, node, palettes, loc_fetcher, rank);
            record_applied_style_entry(node, entry);
        }
        // The node's own authored `inlineStyles` are the FINAL cascade stage
        // (highest specificity, above brand/default entries; the power
        // screen's `text_BatteryTitle` / `text_OutputTitle` author an inline
        // `FontSize 30` that overrides their brand-standard size). Applied at
        // the end of every entry pass so a later pass cannot bury them. An
        // inline `FontSize` is additionally marked so font resolution prefers
        // it over the brand-table standard.
        for entry in &inline_entries {
            let sets_font_size = entry
                .get("modifiers")
                .and_then(|v| v.as_array())
                .is_some_and(|mods| {
                    mods.iter()
                        .any(|m| m.get("field").and_then(|f| f.as_str()) == Some("FontSize"))
                });
            // Inline styles are the node's own highest-priority authoring; the
            // shared-tier background suppression never applies to them.
            apply_entry_modifiers(
                entry,
                node,
                palettes,
                loc_fetcher,
                false,
                FieldRank::Base,
                record_provenance.then_some(style_identifier.unwrap_or("?")),
            );
            if sets_font_size
                && let Some(obj) = node.raw.as_object_mut()
            {
                obj.insert("__InlineFontSize".to_string(), serde_json::Value::Bool(true));
            }
        }
    }
}

fn record_applied_style_entry(node: &mut BbNode, entry: &serde_json::Value) {
    let Some(obj) = node.raw.as_object_mut() else {
        return;
    };
    let slot = obj
        .entry("__AppliedStyleEntries".to_string())
        .or_insert_with(|| serde_json::Value::Array(Vec::new()));
    if let serde_json::Value::Array(items) = slot {
        items.push(entry.clone());
    }
}

/// Compact summary of an entry's colour / visibility / size modifiers for
/// `BB_A3_STYLE_PROBE` (ledger item 41) — so the probe shows what a matched
/// entry SETS, not just its name. Colour modifiers print `Field=Token`; the
/// IsActive / Size* / Anchor* booleans+numbers print `Field=value`.
fn probe_modifier_summary(entry: &serde_json::Value) -> String {
    let Some(mods) = entry.get("modifiers").and_then(|v| v.as_array()) else {
        return String::new();
    };
    let mut parts = Vec::new();
    for modifier in mods {
        let Some(field) = modifier.get("field").and_then(|v| v.as_str()) else {
            continue; // enumerated-type fields are objects, not strings — skip
        };
        if modifier.get("_Type_").and_then(|v| v.as_str())
            == Some("BuildingBlocks_FieldModifierColor")
        {
            let token = modifier
                .get("color")
                .and_then(|colour| colour.get("color"))
                .and_then(|v| v.as_str())
                .unwrap_or("?");
            parts.push(format!("{field}={token}"));
        } else if matches!(field, "IsActive" | "SizeX" | "SizeY" | "AnchorX" | "AnchorY") {
            if let Some(value) = modifier.get("value") {
                parts.push(format!("{field}={value}"));
            }
        }
    }
    parts.join(",")
}

fn resolve_node_background_color(node: &mut BbNode, palette_source: &serde_json::Value) {
    if node
        .background
        .as_ref()
        .and_then(|bg| bg.fill_colour)
        .is_some()
    {
        return;
    }

    let background_color_value = node.raw.get("BackgroundColor");
    let authored_background_color_value = node
        .raw
        .get("background")
        .and_then(|bg| bg.get("color"))
        .filter(|value| !value.is_null());

    let Some(color_value) = background_color_value.or(authored_background_color_value) else {
        return;
    };
    let Some(color) = parse_color_value(color_value, palette_source, ColorStyleRole::Surface) else {
        return;
    };

    if node.background.is_none() {
        node.background = Some(Default::default());
    }
    if let Some(bg) = node.background.as_mut() {
        bg.fill_colour = Some(color);
    }
}

/// Apply only the TEXT-FORMAT modifiers of an entry matched via
/// [`entry_matches_text_format`] (the entry selects the textfield's implicit
/// text-format child, so widget-geometry/background modifiers do not apply).
fn apply_entry_text_format_modifiers(
    entry: &serde_json::Value,
    node: &mut BbNode,
    palettes: &PaletteSources<'_>,
    loc_fetcher: Option<&dyn LocFetcher>,
    rank: FieldRank,
) {
    let Some(modifiers) = entry.get("modifiers").and_then(|v| v.as_array()) else {
        return;
    };
    let mut sets_font_size = false;
    for modifier in modifiers {
        if is_text_format_modifier(modifier) && !outranked(node, modifier, entry, rank) {
            apply_modifier(modifier, node, palettes, loc_fetcher);
            if rank == FieldRank::Host {
                record_host_styled_field(node, modifier, entry);
            }
            if serde_json::to_string(modifier)
                .unwrap_or_default()
                .contains("\"FontSize\"")
            {
                sets_font_size = true;
            }
        }
    }
    // A TEXT-FORMAT-routed FontSize targets the field's text format directly
    // and outranks the named-style table (the power emissions texts render
    // the M_Eng drak `FontSizeSmall` 40 over the drak Heading1 standard's
    // 60). A LITERAL widget match does NOT set this marker: the medical
    // mainmenu `TierLevel` "T3" takes the same entry's `FillColor=Bright`
    // through its flag-tagged parent, but renders the Title4 table size
    // (~90), not the entry's 40 — widget-level FontSize raw stays below the
    // table (STYLE before RAW).
    if sets_font_size
        && let Some(obj) = node.raw.as_object_mut()
    {
        obj.insert("__EntryFontSize".to_string(), serde_json::Value::Bool(true));
    }
}

/// Apply all modifiers from a matching entry to a node.
///
/// `shared_tier` marks the generic shared sheets (`mfd_g_*`): they are NOT the
/// styling authority for a custom shape's intrinsic fill, so their
/// `BackgroundColor` modifier is skipped when the shape already carries an
/// authored background colour (see `shared_background_override_suppressed`).
/// `rank`: a component's own sheet leaves the fields its host canvases styled alone ([`outranked`]).
///
/// `provenance_pass` (Some only under `SB_UI_STYLE_PROVENANCE=1`) records, for
/// each modifier ACTUALLY applied, `node.raw["__StyleProvenance"][field] =
/// "pass/entry"` — surfaced as `UiIrNode.style_provenance` (ledger item A).
/// Recording after `apply_modifier` and inside the non-suppressed branch means
/// a shared override that LOST is never falsely credited.
fn apply_entry_modifiers(
    entry: &serde_json::Value,
    node: &mut BbNode,
    palettes: &PaletteSources<'_>,
    loc_fetcher: Option<&dyn LocFetcher>,
    shared_tier: bool,
    rank: FieldRank,
    provenance_pass: Option<&str>,
) {
    let modifiers = match entry.get("modifiers").and_then(|v| v.as_array()) {
        Some(m) => m,
        None => return,
    };
    let entry_name = entry.get("name").and_then(|v| v.as_str()).unwrap_or("?");

    for modifier in modifiers {
        if shared_tier && shared_background_override_suppressed(modifier, node) {
            continue;
        }
        if outranked(node, modifier, entry, rank) {
            continue;
        }
        apply_modifier(modifier, node, palettes, loc_fetcher);
        if rank == FieldRank::Host {
            record_host_styled_field(node, modifier, entry);
        }
        if let Some(pass) = provenance_pass
            && let Some(field) = provenance_field(modifier)
        {
            stamp_style_provenance(node, field, &format!("{pass}/{entry_name}"));
        }
    }
}

/// What a modifier sets, as [`apply_modifier`] reads it: the type and the field. An enumerated field (`WidthBehavior`,
/// `HeightBehavior`) is an object that names it by its own type; a component's `ParamInputN` slots are counted per type.
fn styled_field_key(modifier: &serde_json::Value) -> Option<String> {
    let (kind, field, _) = modifiers::modifier_parts(modifier)?;
    Some(format!("{}:{field}", kind.trim_start_matches("BuildingBlocks_FieldModifier")))
}

fn entry_place(entry: &serde_json::Value) -> Option<u64> {
    entry.get(ENTRY_PLACE_KEY)?.as_u64()
}

/// Whether the node has this field from a style that stands over `entry`: for a component's own sheet, any of a canvas
/// around it; for an entry of a canvas, one behind it in the same canvas.
fn outranked(node: &BbNode, modifier: &serde_json::Value, entry: &serde_json::Value, rank: FieldRank) -> bool {
    let Some(fields) = node.raw.get(HOST_STYLED_FIELDS_KEY) else { return false };
    let Some(set_by) = styled_field_key(modifier).and_then(|key| fields.get(&key)?.as_u64()) else { return false };
    match rank {
        FieldRank::Host => entry_place(entry).is_some_and(|place| place < set_by),
        FieldRank::Component => true,
        FieldRank::Base => false,
    }
}

/// Before a canvas applies its own styles: what the canvases inside it set stands before every entry of its own.
pub(crate) fn settle_styled_fields(scene: &mut BbScene) {
    for node in scene.nodes.values_mut() {
        let fields = node.raw.get_mut(HOST_STYLED_FIELDS_KEY).and_then(|fields| fields.as_object_mut());
        fields.into_iter().flat_map(|fields| fields.values_mut()).for_each(|place| *place = 0.into());
    }
}

fn record_host_styled_field(node: &mut BbNode, modifier: &serde_json::Value, entry: &serde_json::Value) {
    let (Some(key), Some(raw)) = (styled_field_key(modifier), node.raw.as_object_mut()) else { return };
    let fields = raw.entry(HOST_STYLED_FIELDS_KEY).or_insert_with(|| serde_json::json!({}));
    if let Some(fields) = fields.as_object_mut() {
        fields.insert(key, entry_place(entry).unwrap_or(0).into());
    }
}

/// The field name a modifier sets, if it is a colour / visibility / geometry
/// modifier worth tracking for `style_provenance`; None otherwise.
fn provenance_field(modifier: &serde_json::Value) -> Option<&str> {
    let field = modifier.get("field").and_then(|value| value.as_str())?;
    let is_colour = modifier.get("_Type_").and_then(|value| value.as_str())
        == Some("BuildingBlocks_FieldModifierColor");
    (is_colour || matches!(field, "IsActive" | "SizeX" | "SizeY" | "AnchorX" | "AnchorY"))
        .then_some(field)
}

/// Stamp `node.raw["__StyleProvenance"][field] = source` (last writer wins,
/// mirroring the value resolution).
fn stamp_style_provenance(node: &mut BbNode, field: &str, source: &str) {
    let Some(obj) = node.raw.as_object_mut() else {
        return;
    };
    let provenance = obj
        .entry("__StyleProvenance".to_string())
        .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
    if let serde_json::Value::Object(map) = provenance {
        map.insert(field.to_string(), serde_json::Value::String(source.to_string()));
    }
}

/// True when a shared-tier `BackgroundColor` modifier targets a
/// `WidgetCustomShape` that authors its own enabled background colour. The
/// emissions header separators author `Accent1`/`Accent2`; the shared
/// `mfd_g_emissions` "New Style" entry otherwise recolours them to `Base`,
/// but the in-game bars keep their authored accent (the brand tier, which IS
/// the styling authority, is unaffected and can still restyle them).
fn shared_background_override_suppressed(modifier: &serde_json::Value, node: &BbNode) -> bool {
    if !matches!(node.ty, crate::bb_scene::BbNodeType::WidgetCustomShape) {
        return false;
    }
    let is_background_color = modifier.get("_Type_").and_then(|v| v.as_str())
        == Some("BuildingBlocks_FieldModifierColor")
        && modifier.get("field").and_then(|v| v.as_str()) == Some("BackgroundColor");
    if !is_background_color {
        return false;
    }
    let Some(background) = node.raw.get("background") else {
        return false;
    };
    let has_authored_colour = background.get("color").is_some_and(|c| !c.is_null());
    let enabled = background.get("enable").and_then(|e| e.as_bool()) != Some(false);
    has_authored_colour && enabled
}

