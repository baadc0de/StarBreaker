//! Match merged canvas hosts and component parameters to parent references.

use super::*;

pub(super) fn find_host_parent(parent_scene: &BbScene, match_to: &str) -> Option<BbNodeId> {
    if !match_to.is_empty() {
        // Explicit matchTo: find by name among root children.
        for root_id in &parent_scene.roots {
            let Some(root) = parent_scene.nodes.get(root_id) else {
                continue;
            };
            for child_id in &root.children {
                let Some(child) = parent_scene.nodes.get(child_id) else {
                    continue;
                };
                if child.name.eq_ignore_ascii_case(match_to) {
                    return Some(*child_id);
                }
            }
        }
    }

    // When match_to is empty (no explicit host specified), look for a scene
    // node that carries exactly two style tags — this is the pattern for
    // canvas content slots like `canvas_TargetStatus` which carries both a
    // content-type tag (e.g. TargetStatus) and a UI-generic flag tag
    // (e.g. UI_Generic_Flag_01).  These two-tag nodes are the primary content
    // slots that should receive merged child canvas content.
    //
    // The node is a direct child of the root (parent points to a root ID),
    // not a root itself.  If multiple two-tag candidates exist, prefer the
    // one whose name starts with `canvas_` (the primary content canvas slot).
    let root_ids: std::collections::HashSet<BbNodeId> =
        parent_scene.roots.iter().copied().collect();
    let mut two_tag_candidates: Vec<BbNodeId> = Vec::new();
    for (id, node) in &parent_scene.nodes {
        if node.style_tag_uuids.len() == 2 {
            // Direct child of root: parent is Some and points to a root ID.
            let is_root_child = node.parent
                .map(|p| root_ids.contains(&p))
                .unwrap_or(false);
            if is_root_child {
                two_tag_candidates.push(*id);
            }
        }
    }
    if two_tag_candidates.len() == 1 {
        return two_tag_candidates.into_iter().next();
    }
    // Multiple two-tag candidates: prefer the one whose name starts with
    // `canvas_` — these are the primary content canvas slots.
    if two_tag_candidates.len() > 1 {
        for &id in &two_tag_candidates {
            if let Some(node) = parent_scene.nodes.get(&id) {
                if node.name.starts_with("canvas_") {
                    return Some(id);
                }
            }
        }
    }

    parent_scene.roots.first().copied()
}

pub(super) fn param_inputs_for_match_to(
    scene: &BbScene,
    match_to: &str,
) -> Option<Vec<serde_json::Value>> {
    for root_id in &scene.roots {
        let Some(root) = scene.nodes.get(root_id) else {
            continue;
        };
        for child_id in &root.children {
            let Some(child) = scene.nodes.get(child_id) else {
                continue;
            };
            if !child.name.eq_ignore_ascii_case(match_to) {
                continue;
            }
            let inputs = child
                .raw
                .get("paramInputValues")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            if !inputs.is_empty() {
                return Some(inputs);
            }
        }
    }
    None
}

pub(super) fn host_node_for_match_to(scene: &BbScene, match_to: &str) -> Option<BbNodeId> {
    if match_to.is_empty() {
        return None;
    }

    for root_id in &scene.roots {
        let Some(root) = scene.nodes.get(root_id) else {
            continue;
        };
        for child_id in &root.children {
            let Some(child) = scene.nodes.get(child_id) else {
                continue;
            };
            if child.name.eq_ignore_ascii_case(match_to) {
                return Some(*child_id);
            }
        }
    }

    None
}

/// The binding namespace a host's ABSOLUTE `urlPostfix` (leading slash — the
/// emissions slot's `/Vehicle/SignatureSystem`) gives the canvas it hosts: it
/// addresses the engine data root, whether the canvas comes from the host's
/// own `canvas` field (Pass 2) or from a brand entry that fills the host
/// (Pass 1, the RSI 2025 `rsi_mc_s_emissions`). Relative postfixes are NOT
/// composed: the medical canvases author their bindings (partially)
/// pre-qualified and the platinum-frozen registry keys capture that resolution.
pub(super) fn absolute_postfix_namespace(scene: &BbScene, host: BbNodeId) -> Option<String> {
    scene
        .nodes
        .get(&host)
        .and_then(|n| n.raw.get("urlPostfix"))
        .and_then(|v| v.as_str())
        .filter(|s| s.starts_with('/') && !s.trim_matches('/').is_empty())
        .map(|s| s.trim_matches('/').to_owned())
}

/// Host WidgetCanvas for a Pass-1 canvas-reference entry without a `matchTo`
/// name: the entry's style conditions select the host (the power master's
/// `Set Canvas` entry matches type `Canvas` + a brand tag on
/// `canvas_Interchangeable`). Returns the first matching WidgetCanvas node.
pub(super) fn host_canvas_node_for_entry(scene: &BbScene, entry: &serde_json::Value) -> Option<BbNodeId> {
    let mut ids: Vec<BbNodeId> = scene
        .nodes
        .iter()
        .filter(|(_, node)| node.ty == BbNodeType::WidgetCanvas)
        .map(|(&id, _)| id)
        .collect();
    ids.sort_unstable();
    ids.into_iter().find(|&id| {
        scene
            .nodes
            .get(&id)
            .is_some_and(|node| crate::bb_brand_apply::entry_matches_scene(entry, id, node, scene))
    })
}

/// A WidgetCanvas slot is a sub-full TILING panel when it does NOT fill its
/// parent on at least one axis (`Percent < 1.0`). Such slots are laid out
/// alongside their siblings rather than overlaid: the LR-indicator master
/// (`HC_HUD_Ship_LRInd_Master`) tiles a left and a right `width = 0.5 Percent`
/// column, both visible at once, so every matching `Set Canvas` entry must fill
/// its own slot. A slot sized to fill or over-fill the canvas (`Percent >= 1.0`,
/// or a non-`Percent` behaviour such as `PercentOfY`) is instead a centred
/// OVERLAY mode — `MC_S_Self_Master`'s five mutually-exclusive view modes — which
/// stay mutually exclusive under the at-rest single pick (the counterexample
/// scoping this rule).
pub(super) fn host_is_subfull_tiling_slot(scene: &BbScene, id: BbNodeId) -> bool {
    let Some(node) = scene.nodes.get(&id) else {
        return false;
    };
    let subfull = |v: &crate::bb_scene::BbValue| {
        matches!(v, crate::bb_scene::BbValue::Percent(p) if *p < 1.0 - 1e-3)
    };
    subfull(&node.sizing.width) || subfull(&node.sizing.height)
}
