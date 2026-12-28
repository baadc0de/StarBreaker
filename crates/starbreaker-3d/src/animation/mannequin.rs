//! Mannequin ADB (Animation Database) fragment reading and JSON serialization.
//! Which option of a fragment plays in which scope is `scopes`'s.
//! Each fragment carries its ControllerDef `scopes` and their `ScopeDefs`
//! (`scope_defs`: context, layer, tags), read by `read_controller_scopes`.

use std::collections::{BTreeSet, HashMap};

use super::matching::{clip_name_lookup_keys, parse_f32_attr, split_tag_list};
use super::scopes::{ControllerScopes, assign_option_scopes};
use super::AnimationControllerSource;
use crate::error::Error;

pub fn annotate_animation_fragments_json(
    p4k: &starbreaker_p4k::MappedP4k,
    clips: &mut [serde_json::Value],
    source: &AnimationControllerSource,
) -> Result<(), Error> {
    annotate_fragments_and_collect_sounds(p4k, clips, source).map(|_| ())
}

/// Attach animated options to clips, and return audio options with no authored animation.
pub(crate) fn annotate_fragments_and_collect_sounds(
    p4k: &starbreaker_p4k::MappedP4k,
    clips: &mut [serde_json::Value],
    source: &AnimationControllerSource,
) -> Result<Vec<serde_json::Value>, Error> {
    let mut fragments_by_clip: HashMap<String, Vec<serde_json::Value>> = HashMap::new();
    let mut sound_only = Vec::new();
    for fragment in read_mannequin_fragments(p4k, source)? {
        let animations = fragment["animations"].as_array().expect("fragment parser writes animations");
        if animations.is_empty() && audio_procedurals(&fragment).next().is_some() {
            sound_only.push(fragment);
            continue;
        }
        for key in animations.iter().filter_map(|animation| animation["name"].as_str()).flat_map(clip_name_lookup_keys) {
            fragments_by_clip.entry(key).or_default().push(fragment.clone());
        }
    }

    for clip in clips.iter_mut() {
        if clip.get("owner_entity").is_some() { continue; } // already annotated in the child controller namespace
        let Some(name) = clip.get("name").and_then(|value| value.as_str()) else {
            continue;
        };
        let keys = clip_name_lookup_keys(name);
        let mut fragments: Vec<serde_json::Value> = Vec::new();
        for key in keys {
            if let Some(values) = fragments_by_clip.get(&key) {
                for fragment in values {
                    if !fragments.iter().any(|existing| existing == fragment) {
                        fragments.push(fragment.clone());
                    }
                }
            }
        }
        merge_fragments(clip, fragments);
    }

    Ok(sound_only)
}

pub(crate) fn audio_procedurals(fragment: &serde_json::Value) -> impl Iterator<Item = &serde_json::Value> {
    fragment["procedurals"].as_array().into_iter().flatten()
        .filter(|p| matches!(p["type"].as_str(), Some("Audio" | "PlaySound")))
}

/// Keep all authored options, once each, when several sources contribute to a clip.
pub(super) fn merge_fragments(clip: &mut serde_json::Value, fragments: Vec<serde_json::Value>) {
    if fragments.is_empty() { return; }
    if let Some(existing) = clip["fragments"].as_array_mut() {
        for fragment in fragments {
            if !existing.contains(&fragment) { existing.push(fragment); }
        }
    } else {
        clip["fragments"] = serde_json::Value::Array(fragments);
    }
}

pub(super) fn requested_animation_names(
    p4k: &starbreaker_p4k::MappedP4k,
    source: &AnimationControllerSource,
) -> Result<BTreeSet<String>, Error> {
    let fragments = read_mannequin_fragments(p4k, source)?;
    Ok(fragments.iter().filter_map(|fragment| fragment["animations"].as_array()).flatten()
        .filter_map(|animation| animation["name"].as_str().map(str::to_owned))
        .collect())
}

/// Every authored option, with the controller scopes that choose it.
fn read_mannequin_fragments(
    p4k: &starbreaker_p4k::MappedP4k,
    source: &AnimationControllerSource,
) -> Result<Vec<serde_json::Value>, Error> {
    let path = mannequin_adb_p4k_path(&source.animation_database);
    let data = p4k
        .entry_case_insensitive(&path)
        .and_then(|entry| p4k.read(entry).ok())
        .ok_or_else(|| Error::Other(format!("Cannot load Mannequin ADB: {path}")))?;
    let xml = starbreaker_cryxml::from_bytes(&data)
        .map_err(|error| Error::Other(format!("Mannequin ADB CryXml parse: {error:?}")))?;
    let mut fragments = Vec::new();
    collect_mannequin_fragments(&xml, xml.root(), None, false, &mut fragments);
    assign_option_scopes(&mut fragments, &read_controller_scopes(p4k, &source.animation_controller), source);
    Ok(fragments)
}

fn read_controller_scopes(p4k: &starbreaker_p4k::MappedP4k, animation_controller: &str) -> ControllerScopes {
    p4k.entry_case_insensitive(&mannequin_adb_p4k_path(animation_controller))
        .and_then(|entry| p4k.read(entry).ok())
        .and_then(|data| Some(ControllerScopes::read(&starbreaker_cryxml::from_bytes(&data).ok()?)))
        .unwrap_or_default()
}

fn collect_mannequin_fragments(
    xml: &starbreaker_cryxml::CryXml,
    node: &starbreaker_cryxml::CryXmlNode,
    current_fragment_group: Option<String>,
    in_fragment_list: bool,
    out: &mut Vec<serde_json::Value>,
) {
    let tag = xml.node_tag(node);
    let now_in_fragment_list = in_fragment_list || tag == "FragmentList";
    let group = if now_in_fragment_list && tag != "FragmentList" && tag != "Fragment" {
        Some(tag.to_string())
    } else {
        current_fragment_group
    };

    if tag == "Fragment" {
        out.push(mannequin_fragment_json(xml, node, group.as_deref()));
    }

    for child in xml.node_children(node) {
        collect_mannequin_fragments(xml, child, group.clone(), now_in_fragment_list, out);
    }
}

fn mannequin_fragment_json(
    xml: &starbreaker_cryxml::CryXml,
    node: &starbreaker_cryxml::CryXmlNode,
    group: Option<&str>,
) -> serde_json::Value {
    let group = group.unwrap_or("");
    let attrs = xml.node_attributes(node).collect::<HashMap<_, _>>();
    let animations = collect_fragment_animations(xml, node);
    let procedurals = collect_fragment_procedurals(xml, node);

    let mut fragment = serde_json::json!({
        "fragment": group,
        "guid": attrs.get("GUID").copied().unwrap_or_default(),
        "tags": split_tag_list(attrs.get("Tags").copied().unwrap_or_default()),
        "frag_tags": split_tag_list(attrs.get("FragTags").copied().unwrap_or_default()),
        "blend_out_duration": parse_f32_attr(attrs.get("BlendOutDuration").copied()),
        "animations": animations,
    });
    if !procedurals.is_empty() {
        fragment["procedurals"] = serde_json::Value::Array(procedurals);
    }
    if let Some(weight) = parse_f32_attr(attrs.get("OptionWeight").copied()) {
        fragment["option_weight"] = serde_json::json!(weight);
    }
    fragment
}

fn collect_fragment_animations(
    xml: &starbreaker_cryxml::CryXml,
    node: &starbreaker_cryxml::CryXmlNode,
) -> Vec<serde_json::Value> {
    let mut values = Vec::new();
    for child in xml.node_children(node) {
        if xml.node_tag(child) == "AnimLayer" {
            let mut blend = serde_json::json!({});
            for layer_child in xml.node_children(child) {
                let child_tag = xml.node_tag(layer_child);
                let attrs = xml.node_attributes(layer_child).collect::<HashMap<_, _>>();
                if child_tag == "Blend" {
                    blend = serde_json::json!({
                        "exit_time": parse_f32_attr(attrs.get("ExitTime").copied()),
                        "start_time": parse_f32_attr(attrs.get("StartTime").copied()),
                        "duration": parse_f32_attr(attrs.get("Duration").copied()),
                    });
                } else if child_tag == "Animation" {
                    let Some(name) = attrs.get("name").filter(|name| !name.trim().is_empty()) else { continue };
                    let mut animation = serde_json::json!({
                        "name": name,
                        "blend": blend,
                    });
                    if let Some(flags) = attrs.get("flags") {
                        animation["flags"] = serde_json::json!(flags);
                    }
                    if let Some(speed) = parse_f32_attr(attrs.get("speed").copied()) {
                        animation["speed"] = serde_json::json!(speed);
                    }
                    values.push(animation);
                }
            }
        }
        values.extend(collect_fragment_animations(xml, child));
    }
    values
}

/// The option's procedural clips, each with the `time` it starts at (seconds from the start of the fragment): a clip
/// follows the one before it in its layer after the `ExitTime` of the blend between them, and that one is over then
/// (`end`; an entry without a `type` is there for this alone).
fn collect_fragment_procedurals(
    xml: &starbreaker_cryxml::CryXml,
    node: &starbreaker_cryxml::CryXmlNode,
) -> Vec<serde_json::Value> {
    let mut values: Vec<serde_json::Value> = Vec::new();
    let mut time = 0.0;
    let mut before: Option<usize> = None;
    for child in xml.node_children(node) {
        if xml.node_tag(child) == "Blend" {
            let exit = xml.node_attributes(child).find(|(name, _)| *name == "ExitTime").map(|(_, value)| value);
            time += parse_f32_attr(exit).unwrap_or(0.0);
        } else if xml.node_tag(child) == "Procedural" {
            let attrs = xml.node_attributes(child).collect::<HashMap<_, _>>();
            let mut params = serde_json::json!({});
            for proc_child in xml.node_children(child) {
                if xml.node_tag(proc_child) != "ProceduralParams" {
                    continue;
                }
                for param in xml.node_children(proc_child) {
                    let param_attrs = xml.node_attributes(param).collect::<HashMap<_, _>>();
                    if let Some(value) = param_attrs.get("value") {
                        params[xml.node_tag(param)] = serde_json::json!(value);
                    }
                }
            }
            if let Some(before) = before.replace(values.len()) {
                values[before]["end"] = serde_json::json!(time);
            }
            values.push(serde_json::json!({
                "type": attrs.get("type").copied().unwrap_or_default(),
                "time": time,
                "params": params,
            }));
        }
        values.extend(collect_fragment_procedurals(xml, child));
    }
    values
}

fn mannequin_adb_p4k_path(path: &str) -> String {
    let normalized = path.trim_start_matches("Data/").trim_start_matches("Data\\");
    let with_prefix = if normalized.to_ascii_lowercase().starts_with("animations/")
        || normalized.to_ascii_lowercase().starts_with("animations\\")
    {
        normalized.to_string()
    } else {
        format!("Animations/Mannequin/ADB/{normalized}")
    };
    format!("Data/{}", with_prefix).replace('/', "\\")
}

/// Structured dump of a Mannequin ADB plus its companion ControllerDef
/// XML for diagnostic / debug tooling. Returns a JSON value with one
/// entry per Mannequin option with animation or sound, containing `fragment` (group name),
/// `guid`, `tags`, `frag_tags`, `blend_out_duration`, `option_weight`,
/// `animations`, `scopes` (those of the ControllerDef that choose this
/// option), and any `procedurals`. Used by the StarBreaker MCP `mannequin_dump` tool.
///
/// Phase 37 conclusion: ADB fragment metadata is captured at
/// fragment scope only — there is no per-bone blend-mode flag.
/// CAF/DBA `Controller` chunks expose `rot_format_flags` and
/// `pos_format_flags` per bone (now visible via `dba_dump`), but
/// these encode keyframe compression format, not additive/override
/// blend mode. Both are surfaced via MCP so empirical inspection can
/// be done from agent sessions; the canonical fallback when neither
/// distinguishes a bone is the geometric convex-hull test (Phase 38).
pub fn dump_mannequin_adb_to_json(
    p4k: &starbreaker_p4k::MappedP4k,
    source: &AnimationControllerSource,
    filter: Option<&str>,
) -> Result<serde_json::Value, Error> {
    let adb_path = mannequin_adb_p4k_path(&source.animation_database);
    let fragments = read_mannequin_fragments(p4k, source)?;

    let filter_lc = filter.map(|f| f.to_ascii_lowercase());
    let filtered: Vec<serde_json::Value> = fragments
        .into_iter()
        .filter(|f| f["animations"].as_array().is_some_and(|animations| !animations.is_empty()) || audio_procedurals(f).next().is_some())
        .filter(|f| {
            let Some(needle) = filter_lc.as_ref() else {
                return true;
            };
            // Match against fragment group name, GUID, or any animation name.
            if let Some(group) = f.get("fragment").and_then(|v| v.as_str()) {
                if group.to_ascii_lowercase().contains(needle) {
                    return true;
                }
            }
            if let Some(guid) = f.get("guid").and_then(|v| v.as_str()) {
                if guid.to_ascii_lowercase().contains(needle) {
                    return true;
                }
            }
            if let Some(anims) = f.get("animations").and_then(|v| v.as_array()) {
                for a in anims {
                    if let Some(n) = a.get("name").and_then(|v| v.as_str()) {
                        if n.to_ascii_lowercase().contains(needle) {
                            return true;
                        }
                    }
                }
            }
            false
        })
        .collect();

    Ok(serde_json::json!({
        "animation_database": source.animation_database,
        "animation_controller": source.animation_controller,
        "adb_path": adb_path,
        "fragment_count": filtered.len(),
        "fragments": filtered,
    }))
}


#[cfg(test)]
#[path = "mannequin_tests.rs"]
mod tests;
