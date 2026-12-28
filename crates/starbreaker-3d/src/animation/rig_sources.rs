//! Ordered rig sources and shared tolerant clip collection for export and catalogue.
//!
//! `ClipCollection::append` merges same-named clips of shared rigs into one clip. Each rig
//! contributes its own animation of that name, so the merged clip lists every contributing
//! animation in `sources` (rig, frame rate, length, start pose) and each channel names the
//! one it came from by index (`source`).
use serde_json::Value;
use sha2::{Digest, Sha256};
use starbreaker_p4k::MappedP4k;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub(crate) struct RigSource {
    pub owner_entity: String,
    pub skeleton_path: String,
    pub is_root: bool,
    /// The vehicle's hull or a leg of its landing gear; else a part of its loadout or its interior.
    pub of_vehicle: bool,
    pub namespace: Option<String>,
    pub controller: Option<super::AnimationControllerSource>,
    /// An independent loadout character, identified by its exact port path in the scene.
    pub receiver_port_path: Option<Vec<String>>,
    /// Only these clips follow a vehicle-wide state rather than their own port.
    pub shared_state_clips: HashSet<String>,
}

/// A compact ID leaves room for the action in the sidecar's ustar filename.
pub(crate) fn rig_namespace(owner: &str, path: &str, port_path: Option<&[String]>) -> String {
    let mut identity = format!("{}|{}", owner.to_ascii_lowercase(), path.replace('\\', "/").to_ascii_lowercase());
    if let Some(port_path) = port_path {
        identity.push('|');
        identity.push_str(&port_path.join("/").to_ascii_lowercase());
    }
    let digest = Sha256::digest(identity.as_bytes());
    format!("item_{}", digest[..16].iter().map(|b| format!("{b:02x}")).collect::<String>())
}

/// An owner's name for a label: its own, or the file's stem of a geometry path.
fn owner_label(owner: &str) -> &str {
    let Some((_, file)) = owner.rsplit_once(['/', '\\']) else { return owner };
    file.rsplit_once('.').map_or(file, |(stem, _)| stem)
}

/// Preserve exporter order and rootless-interior namespace rules.
pub(crate) fn rig_sources(
    root: Option<(String, String)>,
    children: impl IntoIterator<Item = (String, String)>,
) -> Vec<RigSource> {
    let namespace_children = root.is_none();
    let mut sources = Vec::new();
    if let Some((owner_entity, skeleton_path)) = root {
        sources.push(RigSource {
            owner_entity,
            skeleton_path,
            is_root: true,
            of_vehicle: true,
            namespace: None,
            controller: None,
            receiver_port_path: None,
            shared_state_clips: HashSet::new(),
        });
    }
    sources.extend(
        children
            .into_iter()
            .map(|(owner_entity, skeleton_path)| RigSource {
                controller: None,
                receiver_port_path: None,
                shared_state_clips: HashSet::new(),
                namespace: namespace_children.then(|| owner_entity.clone()),
                owner_entity,
                skeleton_path,
                is_root: false,
                of_vehicle: !namespace_children,
            }),
    );
    sources
}

/// What one rig source brings.
#[derive(Default)]
pub(crate) struct SourceClips {
    /// `None`: the rig declares no animation data, or none that can be read.
    pub clips: Option<Vec<Value>>,
    /// The tracks database the rig declares.
    pub database: Option<String>,
    /// Audio options of the rig's own controller without an animation.
    pub sound_only_fragments: Vec<Value>,
    /// The CAF paths of the clips that a tracks database of another rig holds.
    pub borrowed: Vec<String>,
}

/// Malformed/missing rig animation data must not hide other rigs' clips or this controller's sounds.
pub(crate) fn read_source_clips(
    p4k: &MappedP4k,
    source: &RigSource,
    endpoints: bool,
    root_controller: Option<&super::AnimationControllerSource>,
) -> SourceClips {
    let controller = source.controller.as_ref().or_else(|| if source.is_root { root_controller } else { None });
    let mut out = SourceClips::default();
    match super::extraction::extract_skeleton_json(
        p4k,
        &source.skeleton_path,
        source.is_root,
        endpoints,
        controller,
    ) {
        Ok(Some(rig)) => {
            if let Value::Array(clips) = rig.clips {
                out.clips = Some(clips);
                out.database = rig.database;
                out.borrowed = rig.borrowed;
            }
        }
        Ok(None) => {}
        Err(error) => log::warn!(
            "[anim] failed to extract animations for skeleton '{}': {error}",
            source.skeleton_path
        ),
    }
    if let Some(controller) = &source.controller {
        match super::mannequin::annotate_fragments_and_collect_sounds(p4k, out.clips.as_deref_mut().unwrap_or_default(), controller) {
            Ok(options) => out.sound_only_fragments = options,
            Err(error) => log::warn!("[anim] child controller {}: {error}", source.owner_entity),
        }
        for fragment in &mut out.sound_only_fragments {
            fragment["owner_entity"] = Value::String(source.owner_entity.clone());
        }
    }
    out
}

/// Which clips only repeat what a part plays: an entry of the hull's tracks database that no event
/// of the hull names (its name is its CAF path), that a part's event plays from there (`borrowed`),
/// and that the vehicle's own controller does not play by that entry. `clips` carry the fragments
/// of every controller.
pub(crate) fn repeats_a_part_clip(clips: &[Value], borrowed: &[String]) -> Vec<bool> {
    use super::matching::{caf_path_key, clip_name_lookup_keys};
    let text = |value: &Value| value.as_str().unwrap_or_default().to_ascii_lowercase();
    let borrowed: HashSet<String> = borrowed.iter().map(|path| caf_path_key(path)).collect();
    let names: HashSet<String> = if borrowed.is_empty() { HashSet::new() } else { clips.iter().map(|clip| text(&clip["name"])).collect() };
    clips.iter().map(|clip| {
        let name = clip["name"].as_str().unwrap_or_default();
        if !borrowed.contains(&caf_path_key(name)) {
            return false;
        }
        // A fragment names an animation by its event or by its file. An event that a clip here has plays that clip.
        let own = clip_name_lookup_keys(name);
        !clip["fragments"].as_array().into_iter().flatten()
            .flat_map(|fragment| fragment["animations"].as_array().into_iter().flatten())
            .map(|animation| text(&animation["name"]))
            .any(|animation| !names.contains(&animation) && clip_name_lookup_keys(&animation).iter().any(|key| own.contains(key)))
    }).collect()
}

/// The animation one rig contributes to a clip: its rig, own frame rate, own length and own
/// start pose. Two rigs sharing a skeleton and animation give equal records, and so one source.
fn source_record(source: &RigSource, clip: &Value) -> Value {
    let mut record = serde_json::json!({ "skeleton_path": source.skeleton_path });
    for key in ["fps", "frame_count", "start_rotation", "start_position", "audio_events"] {
        if let Some(value) = clip.get(key) {
            record[key] = value.clone();
        }
    }
    record
}

/// Name `index` (into the clip's `sources`) on every channel, and every variant of a channel.
fn stamp_channel_source(clip: &mut Value, index: usize) {
    let Some(bones) = clip.get_mut("bones").and_then(Value::as_object_mut) else {
        return;
    };
    for entry in bones.values_mut() {
        let channels = match entry {
            Value::Array(variants) => variants.iter_mut().collect(),
            channel => vec![channel],
        };
        for channel in channels {
            if let Some(channel) = channel.as_object_mut() {
                channel.insert("source".into(), serde_json::json!(index));
            }
        }
    }
}

/// `frames` of an animation running at `own_fps`, in frames of a clip running at `clip_fps`
/// (rounded up, so the clip never ends before the animation). `None` when a rate is unusable.
fn frames_at_clip_rate(frames: u64, own_fps: Option<u64>, clip_fps: Option<u64>) -> Option<u64> {
    match (own_fps, clip_fps) {
        (own, clip) if own == clip => Some(frames),
        (Some(own), Some(clip)) if own > 0 => Some((frames * clip).div_ceil(own)),
        _ => None,
    }
}

pub(crate) struct CollectedClip {
    pub value: Value,
    pub owner_entity: String,
    pub contributors: Vec<String>,
    /// A rig of the vehicle's own is among them.
    of_vehicle: bool,
}
impl CollectedClip {
    /// A clip without an owner is the vehicle's, for every part. One that only parts bring is for those parts, by name.
    fn name_receivers(&mut self, of_vehicle: bool) {
        self.of_vehicle |= of_vehicle;
        let Some(clip) = self.value.as_object_mut().filter(|clip| !clip.contains_key("owner_entity")) else { return };
        if self.of_vehicle || self.contributors.is_empty() {
            clip.remove("receiver_entities");
        } else {
            clip.insert("receiver_entities".into(), serde_json::json!(self.contributors));
        }
    }
}
#[derive(Default)]
pub(crate) struct ClipCollection {
    pub clips: Vec<CollectedClip>,
    indices: HashMap<String, usize>,
}

fn clip_routing<'a>(
    namespace: Option<&'a str>,
    receiver: Option<&'a [String]>,
    vehicle_action: bool,
) -> (Option<&'a str>, Option<&'a [String]>) {
    // An authored controller or attach host keeps its own scope.
    (namespace, receiver.filter(|_| namespace.is_some() || !vehicle_action))
}

impl ClipCollection {
    pub fn append(&mut self, source: &RigSource, mut clip: Value) {
        let original = clip["name"].as_str().unwrap_or("").to_owned();
        let (namespace, receiver) = clip_routing(
            source.namespace.as_deref(), source.receiver_port_path.as_deref(), source.shared_state_clips.contains(&original),
        );
        let port_namespace = receiver
            .map(|path| rig_namespace(&source.owner_entity, &source.skeleton_path, Some(path)));
        let name = match namespace.or(port_namespace.as_deref()) {
            Some(owner) if !original.is_empty() => {
                let key = crate::decomposed::interior_clip_key(owner, &original);
                // Resolve each controller-local animation ID in the same namespace as its clip.
                if let Some(fragments) = clip.get_mut("fragments").and_then(Value::as_array_mut) {
                    for fragment in fragments {
                        if let Some(animations) = fragment["animations"].as_array_mut() {
                            for animation in animations {
                                if let Some(name) = animation["name"].as_str() {
                                    animation["name"] = serde_json::json!(
                                        crate::decomposed::interior_clip_key(owner, name)
                                    );
                                }
                            }
                        }
                    }
                }
                clip["owner_entity"] = serde_json::json!(source.owner_entity);
                clip["name"] = serde_json::json!(key);
                let mut display_name = crate::decomposed::humanize_animation_label(owner_label(&source.owner_entity), &original);
                if let Some(path) = receiver {
                    display_name.push_str(&format!(" [{}]", path.join("/")));
                    clip["receiver_port_paths"] = serde_json::json!([path]);
                }
                clip["display_name"] = serde_json::json!(display_name);
                key
            }
            _ => original,
        };
        let contributes = clip["bones"]
            .as_object()
            .is_some_and(|bones| !bones.is_empty());
        let mut contributors = Vec::new();
        if contributes {
            contributors.push(source.owner_entity.clone());
        }
        let record = source_record(source, &clip);
        // Empty names are left alone and never merged, exactly as in scene export.
        if let Some(&index) = self.indices.get(&name).filter(|_| !name.is_empty()) {
            let Some(existing) = self.clips.get_mut(index) else {
                return;
            };
            if !clip["bones"].is_object() {
                return;
            }
            // Each rig plays its own animation of this name; the merged clip must run until
            // the longest of them has finished, measured in the clip's own frame rate.
            if let Some(frames) = clip["frame_count"].as_u64() {
                let (own_fps, clip_fps) = (clip["fps"].as_u64(), existing.value["fps"].as_u64());
                match frames_at_clip_rate(frames, own_fps, clip_fps) {
                    Some(frames) if Some(frames) > existing.value["frame_count"].as_u64() => {
                        existing.value["frame_count"] = serde_json::json!(frames);
                    }
                    Some(_) => {}
                    None => log::warn!(
                        "[anim] clip '{name}' of {}: frame rate {own_fps:?} cannot be related to \
                         the merged clip's {clip_fps:?}; its length does not extend the clip",
                        source.skeleton_path
                    ),
                }
            }
            if contributes {
                let Some(sources) = existing.value["sources"].as_array_mut() else {
                    return;
                };
                let known = sources.iter().position(|known| *known == record);
                let source_index = known.unwrap_or_else(|| {
                    sources.push(record);
                    sources.len() - 1
                });
                stamp_channel_source(&mut clip, source_index);
            }
            let Some(incoming_bones) = clip["bones"].as_object() else {
                return;
            };
            let Some(existing_bones) = existing.value["bones"].as_object_mut() else {
                return;
            };
            for (key, value) in incoming_bones {
                if let Some(old) = existing_bones.get_mut(key) {
                    crate::decomposed::merge_animation_channel_values(
                        old,
                        value.clone(),
                        &name,
                        key,
                    );
                } else {
                    existing_bones.insert(key.clone(), value.clone());
                }
            }
            for contributor in contributors {
                if !existing.contributors.contains(&contributor) {
                    existing.contributors.push(contributor);
                }
            }
            existing.name_receivers(source.of_vehicle && contributes);
            if let Some(path) = receiver {
                let receiver = serde_json::json!(path);
                if let Some(receivers) = existing.value.get_mut("receiver_port_paths").and_then(Value::as_array_mut) {
                    if !receivers.contains(&receiver) { receivers.push(receiver); }
                }
            }
            if let Some(fragments) = clip.get_mut("fragments").and_then(Value::as_array_mut) {
                super::mannequin::merge_fragments(&mut existing.value, std::mem::take(fragments));
            }
        } else {
            if !name.is_empty() {
                self.indices.insert(name, self.clips.len());
            }
            clip["sources"] = Value::Array(contributes.then_some(record).into_iter().collect());
            stamp_channel_source(&mut clip, 0);
            let mut clip = CollectedClip { value: clip, owner_entity: source.owner_entity.clone(), contributors, of_vehicle: false };
            clip.name_receivers(source.of_vehicle && contributes);
            self.clips.push(clip);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hull_entry_that_a_part_plays_goes_unless_the_vehicle_s_controller_plays_it() {
        let played = |animation: &str| serde_json::json!([{"animations":[{"name":animation}]}]);
        let clips = [
            serde_json::json!({"name":"animations/ship/hatch.caf"}),
            // The vehicle's controller names the file; no clip here has an event of that name.
            serde_json::json!({"name":"animations/ship/gear.caf", "fragments":played("Gear")}),
            // It names an event that the part has: that clip plays.
            serde_json::json!({"name":"animations/ship/wing.caf", "fragments":played("wing")}),
            serde_json::json!({"name":"Wing", "fragments":played("wing")}),
            serde_json::json!({"name":"animations/ship/spare.caf"}),
        ];
        let borrowed = ["hatch", "gear", "wing"].map(|name| format!("Animations/Ship/{name}.caf"));
        assert_eq!(repeats_a_part_clip(&clips, &borrowed), [true, false, true, false, false]);
        assert_eq!(repeats_a_part_clip(&clips, &[]), [false; 5]);
    }

    #[test]
    fn clip_routing_by_authored_receiver() {
        let mount = ["mount".into()];
        let port = Some(mount.as_slice());
        for (kind, namespace, receiver, vehicle_action, expected) in [
            ("hull or landing system", None, None, false, (None, None)),
            ("seat dashboard", None, None, false, (None, None)),
            ("item controller", Some("item"), None, false, (Some("item"), None)),
            ("vehicle ItemPort scope", None, None, false, (None, None)),
            ("child ItemPort scope", Some("host"), port, false, (Some("host"), port)),
            ("parent gear action", None, port, true, (None, None)),
            ("sibling power action", None, port, true, (None, None)),
            ("independent action on the same item", None, port, false, (None, port)),
        ] {
            assert_eq!(clip_routing(namespace, receiver, vehicle_action), expected, "{kind}");
        }
    }

    #[test]
    fn only_state_driven_clips_on_the_item_stay_shared() {
        let mut sources = rig_sources(Some(("ship".into(), "root.chr".into())),
            [("left".into(), "left.chr".into()), ("right".into(), "right.chr".into())]);
        let mut clips = ClipCollection::default();
        for source in &mut sources[1..] {
            source.receiver_port_path = Some(vec![source.owner_entity.clone()]);
            source.shared_state_clips.insert("deploy".into());
            for name in ["deploy", "open"] {
                clips.append(source, serde_json::json!({"name":name, "bones":{"0x1":{}}}));
            }
        }
        assert_eq!(clips.clips.len(), 3);
        assert_eq!(clips.clips[0].value["name"], "deploy");
        assert_eq!(clips.clips[0].contributors, ["left", "right"]);
        assert!(clips.clips[0].value.get("receiver_port_paths").is_none());
        assert!(clips.clips[1..].iter().all(|clip| clip.value["name"].as_str().unwrap().ends_with("__open")));
    }

    #[test]
    fn a_shared_clip_that_only_parts_bring_is_for_those_parts() {
        let vehicle = rig_sources(Some(("ship".into(), "hull.chr".into())), [("leg.cdf".into(), "leg.chr".into())]);
        let part = |owner: &str| RigSource { owner_entity: owner.into(), of_vehicle: false, ..vehicle[1].clone() };
        let mut collection = ClipCollection::default();
        for (source, name) in [(&part("pilot"), "deploy"), (&part("copilot"), "deploy"), (&part("pilot"), "extend"),
            (&vehicle[1], "extend"), (&vehicle[0], "idle"), (&part("pilot"), "idle")] {
            collection.append(source, serde_json::json!({"name":name, "bones":{"0x1":{}}}));
        }
        let receivers: Vec<_> = collection.clips.iter().map(|clip| clip.value["receiver_entities"].clone()).collect();
        assert_eq!(receivers, [serde_json::json!(["pilot", "copilot"]), Value::Null, Value::Null]);
    }

    #[test]
    fn child_fragment_animation_ids_follow_namespaced_clip() {
        let source =
            rig_sources(None, [("synthetic_door".into(), "synthetic.chr".into())]).remove(0);
        let mut collection = ClipCollection::default();
        collection.append(
            &source,
            serde_json::json!({"name":"open", "bones":{},
            "fragments":[{"fragment":"Door", "animations":[{"name":"open"}]}]}),
        );
        let clip = &collection.clips[0].value;
        assert_eq!(clip["fragments"][0]["animations"][0]["name"], clip["name"]);
    }
    #[test]
    fn rootless_names_and_empty_names_preserve_export_rules() {
        let sources = rig_sources(
            None,
            [
                ("door_a".into(), "a.chr".into()),
                ("door_b".into(), "b.chr".into()),
            ],
        );
        let mut collection = ClipCollection::default();
        for source in &sources {
            collection.append(source, serde_json::json!({"name":"open", "bones":{}}));
            collection.append(source, serde_json::json!({"name":"", "bones":{}}));
        }
        assert!(
            collection
                .clips
                .iter()
                .all(|c| c.value.get("fragments").is_none())
        );
        assert_eq!(
            collection
                .clips
                .iter()
                .map(|c| c.value["name"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["door_a__open", "", "door_b__open", ""]
        );
    }
    #[test]
    fn merged_doors_keep_all_contributors_without_changing_ids() {
        let sources = rig_sources(
            Some(("ship".into(), "root.chr".into())),
            [
                ("door_a".into(), "a.chr".into()),
                ("door_b".into(), "b.chr".into()),
            ],
        );
        let mut collection = ClipCollection::default();
        for source in &sources[1..] {
            collection.append(source, serde_json::json!({"name":"door_open",
                "bones":{"0x1":{"source_node_name":source.owner_entity}},
                "fragments":[{"fragment":source.owner_entity}]}));
        }
        assert_eq!(collection.clips.len(), 1);
        assert_eq!(collection.clips[0].value["name"], "door_open");
        assert_eq!(collection.clips[0].contributors, ["door_a", "door_b"]);
        assert_eq!(collection.clips[0].value["fragments"], serde_json::json!([
            {"fragment":"door_a"}, {"fragment":"door_b"}
        ]));
        assert_eq!(
            collection.clips[0].value["bones"]["0x1"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn independent_loadout_rigs_keep_their_own_clips_and_fragment_names() {
        let mut sources = rig_sources(
            Some(("ship".into(), "root.chr".into())),
            [("rack".into(), "rack.chr".into()), ("rack".into(), "rack.chr".into())],
        );
        let mut collection = ClipCollection::default();
        for (source, port) in sources[1..].iter_mut().zip(["left", "right"]) {
            source.receiver_port_path = Some(vec![port.into()]);
            collection.append(source, serde_json::json!({"name":"release", "bones":{"0x1":{}},
                "fragments":[{"fragment":port, "animations":[{"name":"release"}]}]}));
        }
        assert_eq!(collection.clips.len(), 2);
        assert_ne!(collection.clips[0].value["name"], collection.clips[1].value["name"]);
        for (clip, port) in collection.clips.iter().zip(["left", "right"]) {
            assert_eq!(clip.value["receiver_port_paths"], serde_json::json!([[port]]));
            assert_eq!(clip.value["sources"].as_array().unwrap().len(), 1);
            assert_eq!(clip.value["fragments"][0]["fragment"], port);
            assert_eq!(clip.value["fragments"][0]["animations"][0]["name"], clip.value["name"]);
            assert!(clip.value["display_name"].as_str().unwrap().contains(port));
        }
    }

    #[test]
    fn parts_of_one_item_port_host_share_a_clip_and_keep_both_receivers() {
        let mut sources = rig_sources(Some(("ship".into(), "root.chr".into())),
            [("barrel".into(), "barrel.chr".into()), ("vent".into(), "vent.chr".into()),
             ("barrel".into(), "barrel.chr".into())]);
        let mut collection = ClipCollection::default();
        for (source, (mount, part)) in sources[1..].iter_mut().zip([("left", "barrel"), ("left", "vent"), ("right", "barrel")]) {
            source.receiver_port_path = Some(vec![mount.into(), part.into()]);
            source.namespace = Some(rig_namespace("weapon", "weapon.chr", Some(&[mount.into()])));
            collection.append(source, serde_json::json!({"name":"recoil", "bones":{"0x1":{"source_node_name":part}}}));
        }
        assert_eq!(collection.clips.len(), 2);
        assert_eq!(collection.clips[0].value["receiver_port_paths"], serde_json::json!([["left", "barrel"], ["left", "vent"]]));
        assert_eq!(collection.clips[1].value["receiver_port_paths"], serde_json::json!([["right", "barrel"]]));
    }
    #[test]
    fn merged_clip_runs_as_long_as_its_longest_contributor() {
        let sources = rig_sources(
            Some(("ship".into(), "root.chr".into())),
            [
                ("port_a".into(), "a.chr".into()),
                ("port_b".into(), "b.chr".into()),
                ("port_c".into(), "c.chr".into()),
            ],
        );
        let mut collection = ClipCollection::default();
        for (source, (bone, frames)) in sources[1..].iter().zip([("0x1", 40), ("0x2", 70), ("0x3", 55)]) {
            collection.append(source, serde_json::json!({"name":"open", "frame_count":frames, "bones":{bone:{}}}));
        }
        assert_eq!(collection.clips.len(), 1);
        assert_eq!(collection.clips[0].value["frame_count"], 70);
    }

    fn timed(frames: u64, fps: u64, start: [f64; 4], bone: &str) -> Value {
        serde_json::json!({"name":"open", "fps":fps, "frame_count":frames, "start_rotation":start,
            "bones":{bone:{"rotation":[[1.0, 0.0, 0.0, 0.0]]}}})
    }
    #[test]
    fn merged_clip_records_each_contributing_animation() {
        let sources = rig_sources(
            Some(("ship".into(), "root.chr".into())),
            [("port_a".into(), "a.chr".into()), ("port_b".into(), "b.chr".into())],
        );
        let mut collection = ClipCollection::default();
        collection.append(&sources[1], timed(40, 30, [1.0, 0.0, 0.0, 0.0], "0x1"));
        collection.append(&sources[2], timed(70, 30, [0.5, 0.5, 0.5, 0.5], "0x2"));
        let clip = &collection.clips[0].value;
        assert_eq!(
            clip["sources"],
            serde_json::json!([
                {"skeleton_path":"a.chr", "fps":30, "frame_count":40, "start_rotation":[1.0, 0.0, 0.0, 0.0]},
                {"skeleton_path":"b.chr", "fps":30, "frame_count":70, "start_rotation":[0.5, 0.5, 0.5, 0.5]},
            ])
        );
        assert_eq!(clip["bones"]["0x1"]["source"], 0);
        assert_eq!(clip["bones"]["0x2"]["source"], 1);
        // Clip-level values stay what they were: the first contributor's, and the longest length.
        assert_eq!(clip["frame_count"], 70);
        assert_eq!(clip["start_rotation"], serde_json::json!([1.0, 0.0, 0.0, 0.0]));
    }
    #[test]
    fn one_animation_on_two_entities_is_one_source() {
        let sources = rig_sources(
            Some(("ship".into(), "root.chr".into())),
            [("door_left".into(), "door.chr".into()), ("door_right".into(), "door.chr".into())],
        );
        let mut collection = ClipCollection::default();
        for source in &sources[1..] {
            collection.append(source, timed(40, 30, [1.0, 0.0, 0.0, 0.0], "0x1"));
        }
        let clip = &collection.clips[0].value;
        assert_eq!(clip["sources"].as_array().unwrap().len(), 1);
        assert!(clip["bones"]["0x1"].is_object(), "identical channels stay one channel");
        assert_eq!(collection.clips[0].contributors, ["door_left", "door_right"]);
    }
    #[test]
    fn merged_length_is_the_longest_duration_at_the_clip_rate() {
        let sources = rig_sources(
            Some(("ship".into(), "root.chr".into())),
            [("port_a".into(), "a.chr".into()), ("port_b".into(), "b.chr".into())],
        );
        let mut collection = ClipCollection::default();
        // 2 s at 30 fps, then 2.5 s at 60 fps: 75 frames of the clip's 30 fps, not 150.
        collection.append(&sources[1], timed(60, 30, [1.0, 0.0, 0.0, 0.0], "0x1"));
        collection.append(&sources[2], timed(150, 60, [1.0, 0.0, 0.0, 0.0], "0x2"));
        let clip = &collection.clips[0].value;
        assert_eq!((&clip["fps"], &clip["frame_count"]), (&serde_json::json!(30), &serde_json::json!(75)));
        assert_eq!(clip["sources"][1]["fps"], 60);
        assert_eq!(clip["sources"][1]["frame_count"], 150);
    }
    #[test]
    fn every_channel_variant_of_a_single_rig_names_its_source() {
        let source = rig_sources(Some(("ship".into(), "root.chr".into())), []).remove(0);
        let mut collection = ClipCollection::default();
        collection.append(
            &source,
            serde_json::json!({"name":"open", "fps":30, "frame_count":10,
                "bones":{"0x1":[{"position":[[0.0, 0.0, 0.0]]}, {"position":[[1.0, 0.0, 0.0]]}]}}),
        );
        let clip = &collection.clips[0].value;
        assert_eq!(clip["sources"], serde_json::json!([{"skeleton_path":"root.chr", "fps":30, "frame_count":10}]));
        assert_eq!(clip["bones"]["0x1"][0]["source"], 0);
        assert_eq!(clip["bones"]["0x1"][1]["source"], 0);
    }
    #[test]
    fn a_rig_with_channel_variants_joins_a_merged_clip_flat() {
        let sources = rig_sources(
            Some(("ship".into(), "root.chr".into())),
            [("port_a".into(), "a.chr".into()), ("port_b".into(), "b.chr".into())],
        );
        let mut collection = ClipCollection::default();
        collection.append(&sources[1], timed(40, 30, [1.0, 0.0, 0.0, 0.0], "0x1"));
        collection.append(
            &sources[2],
            serde_json::json!({"name":"open", "fps":30, "frame_count":70,
                "bones":{"0x1":[{"position":[[0.0, 0.0, 0.0]]}, {"position":[[1.0, 0.0, 0.0]]}]}}),
        );
        let variants = collection.clips[0].value["bones"]["0x1"].as_array().unwrap();
        let named: Vec<_> = variants.iter().map(|variant| variant["source"].as_u64()).collect();
        assert_eq!(named, [Some(0), Some(1), Some(1)], "every variant is a channel that names its source");
    }
}
