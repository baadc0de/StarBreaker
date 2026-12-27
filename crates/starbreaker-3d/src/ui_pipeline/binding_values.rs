//! Owner-supplied values and authored state dependencies for a rendered UI binding.

use super::{Database, DatacoreCanvasFetcher, UiBinding};
use starbreaker_ui::pipeline::CanvasFetcher;
use std::collections::HashMap;

/// The `state.*` binding paths (lower case) `binding`'s canvas reads: its own operations' `binding`s and those of every
/// canvas it embeds (`canvas` references, followed once each). Which of its owner's state types the canvas shows.
pub(crate) fn canvas_state_paths(binding: &UiBinding, db: &Database<'_>) -> std::collections::BTreeSet<String> {
    let fetcher = DatacoreCanvasFetcher::new(db);
    let mut paths = std::collections::BTreeSet::new();
    let Some(root) = binding
        .content_canvas_guid
        .as_deref()
        .filter(|g| !g.is_empty())
        .or_else(|| binding.canvas_guid.as_deref().filter(|g| !g.is_empty()))
        .and_then(|guid| fetcher.fetch_canvas_json(guid).ok())
    else {
        return paths;
    };
    let mut seen = std::collections::HashSet::new();
    let mut stack = vec![root];
    while let Some(canvas) = stack.pop() {
        let mut refs = Vec::new();
        collect_state_paths(&canvas, &mut paths, &mut refs);
        for reference in refs {
            if seen.insert(reference.to_ascii_lowercase())
                && let Ok(child) = fetcher.fetch_canvas_by_path(&reference)
            {
                stack.push(child);
            }
        }
    }
    paths
}

fn collect_state_paths(value: &serde_json::Value, paths: &mut std::collections::BTreeSet<String>, refs: &mut Vec<String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, v) in map {
                match (key.as_str(), v.as_str()) {
                    // Binding paths as the registry normalises them (lower case, a leading `/` only marks them absolute).
                    ("binding", Some(path)) if path.trim_start_matches('/').to_ascii_lowercase().starts_with("state.") => {
                        paths.insert(path.trim_start_matches('/').to_ascii_lowercase());
                    }
                    // Embedded canvases: a widget's `canvas`, and a style's canvas-reference record (`field.value`).
                    ("canvas" | "value", Some(reference))
                        if reference.ends_with(".json") && reference.contains("/ui/buildingblocks/") =>
                    {
                        refs.push(reference.to_string())
                    }
                    _ => collect_state_paths(v, paths, refs),
                }
            }
        }
        serde_json::Value::Array(items) => items.iter().for_each(|v| collect_state_paths(v, paths, refs)),
        _ => {}
    }
}

/// The engine values `binding`'s owner pushes into its canvas for one render (`UiBindingView::binding_values`): its
/// user variables by name (a localization key localized through `loc`, as the engine pushes the string; an unknown
/// key stays the key) and every state type's `state.<type>.<state>` booleans: each type in its default state, except
/// the types `states` name (`(type, state)` pairs), in those states. Empty: the default render (every type at rest).
pub(crate) fn ui_binding_values(
    binding: &UiBinding,
    states: &[(&str, &str)],
    loc: &HashMap<String, String>,
) -> Vec<(String, starbreaker_ui::canvas::Value)> {
    use crate::types::UiUserValue;
    use starbreaker_ui::canvas::Value;
    let mut values: Vec<(String, Value)> = binding
        .user_variables
        .iter()
        .map(|variable| {
            let value = match &variable.value {
                UiUserValue::Bool(v) => Value::Bool(*v),
                UiUserValue::Int(v) => Value::Int(*v),
                UiUserValue::Float(v) => Value::Float(*v),
                UiUserValue::String(v) => Value::Str(v.clone()),
                UiUserValue::Loc(key) => Value::Str(
                    loc.get(&key.trim_start_matches('@').to_ascii_lowercase())
                        .cloned()
                        .unwrap_or_else(|| key.clone()),
                ),
            };
            (variable.name.clone(), value)
        })
        .collect();
    // Every state type sits in its default state, except those `states` name: the engine pushes one boolean per
    // state, the current one true (a door pad at rest is DoorClosed, DoorUnlocked, PowerNormal, ...).
    for ty in &binding.state_types {
        let active = states
            .iter()
            .find(|(state_type, _)| *state_type == ty.name)
            .map(|(_, state)| *state)
            .unwrap_or(ty.default_state.as_str());
        for name in &ty.states {
            values.push((format!("state.{}.{}", ty.name, name), Value::Bool(name == active)));
        }
    }
    values
}
