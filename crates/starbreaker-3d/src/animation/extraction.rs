//! Shared full/sparse extraction of one rig's clips: its chrparams events paired with the
//! tracks database (.dba) entries or loose CAF files their paths name. `load_tracks_database`
//! (the rig's own database) and `StoredCafs` (loose files and every other database) are the two
//! sources every consumer of that pairing reads from.
use super::caf_index::CafIndex;
use super::matching::{ClipOrigin, StoredCaf, bind_database_wildcards, caf_anchored_remap, caf_path_key};
use super::serialise::{annotate_animation_json_source, database_to_animations_json};
use super::{AnimationClip, AnimationDatabase, pose::bone_name_hash};
use crate::error::Error;
use std::collections::HashMap;

pub fn extract_animations_for_skeleton_json(
    p4k: &starbreaker_p4k::MappedP4k,
    skeleton_path: &str,
    include_unmatched_dba_blocks: bool,
) -> Result<Option<serde_json::Value>, Error> {
    extract_skeleton_json(
        p4k,
        skeleton_path,
        include_unmatched_dba_blocks,
        false,
        None,
    )
    .map(|clips| clips.map(|clips| clips.clips))
}

/// The clips of one rig.
pub(crate) struct RigClips {
    /// A JSON array, one clip each.
    pub clips: serde_json::Value,
    /// The tracks database the rig declares.
    pub database: Option<String>,
    /// The CAF paths of the clips that a database the rig does not declare holds.
    pub borrowed: Vec<String>,
}

pub(crate) fn extract_skeleton_json(
    p4k: &starbreaker_p4k::MappedP4k,
    skeleton_path: &str,
    include_unmatched_dba_blocks: bool,
    endpoints: bool,
    controller: Option<&super::AnimationControllerSource>,
) -> Result<Option<RigClips>, Error> {
    let mut candidate_paths = Vec::new();
    if let Some(path) = swap_extension(skeleton_path, ".chrparams") {
        candidate_paths.push(path);
    }
    // SC assets often ship `*_SKIN.skin` + `*_CHR.chr/.chrparams` pairs.
    let skin_to_chr = skeleton_path
        .replace("_SKIN.skin", "_CHR.chrparams")
        .replace("_skin.skin", "_chr.chrparams")
        .replace("_skin.SKIN", "_chr.chrparams");
    if !candidate_paths
        .iter()
        .any(|path| path.eq_ignore_ascii_case(&skin_to_chr))
    {
        candidate_paths.push(skin_to_chr);
    }

    // Try candidate chrparams paths; skip if none found.
    let mut chrparams_data = None;
    let mut chrparams_path = String::new();
    for candidate in &candidate_paths {
        let candidate_p4k = crate::pipeline::datacore_path_to_p4k(candidate);
        if let Some(data) = p4k
            .entry_case_insensitive(&candidate_p4k)
            .and_then(|e| p4k.read(e).ok())
        {
            chrparams_path = candidate.clone();
            chrparams_data = Some(data.to_vec());
            break;
        }
    }
    let Some(chrparams_data) = chrparams_data else {
        return Ok(None); // Skeleton has no discoverable chrparams
    };

    // Parse chrparams to get tracks database path
    let mut chrparams = match crate::chrparams::ChrParams::from_bytes(&chrparams_data) {
        Ok(value) => value,
        Err(error) => {
            let text = error.to_string();
            // Some non-skeleton assets are probed via heuristic path swaps and
            // resolve to non-CryXml payloads. Treat those as "no animations" to
            // avoid noisy warnings during normal export.
            if text.contains("InvalidMagic") {
                return Ok(None);
            }
            return Err(Error::Other(format!("Failed to parse chrparams: {error}")));
        }
    };

    // Build the hash→node-name map once and use it for both DBA-backed clips
    // and direct per-CAF chrparams clips.
    //
    // Important: Star Citizen uses the same 32-bit CRC32 name-hash space for
    // CHR bones and rigid CGA/CGAM NMC nodes.  The older code only called
    // parse_skeleton(), which works for CHR CompiledBones but returns None for
    // many CGA object-animation rigs (doors, panels, ladders, etc.).  That made
    // their exported sidecar JSON hash-only, so the Blender add-on had real
    // key data but no source_node_name/binding hints.  parse_rig_node_names()
    // intentionally handles both cases: CHR CompiledBones first, then CGA/CGAM
    // NMC node names.
    let skeleton_p4k_path = crate::pipeline::datacore_path_to_p4k(skeleton_path);
    let skeleton_bone_name_by_hash: HashMap<u32, String> = p4k
        .entry_case_insensitive(&skeleton_p4k_path)
        .and_then(|e| p4k.read(e).ok())
        .and_then(|data| crate::skeleton::parse_rig_node_names(&data))
        .map(|names| {
            names
                .iter()
                .map(|name| (bone_name_hash(name), name.to_string()))
                .collect()
        })
        .unwrap_or_default();
    log::debug!(
        "[anim] rig '{}' has {} resolved CHR/NMC node hashes",
        skeleton_path,
        skeleton_bone_name_by_hash.len()
    );

    // A rig without a tracks database plays the loose CAFs its wildcard rules match (a weapon whose
    // chrparams declares only `#filepath` and `**/*.caf`).
    if chrparams.tracks_database.is_none() && !chrparams.wildcards.is_empty() {
        chrparams.expand_wildcards(|dir, recursive| archive_files_under(p4k, dir, recursive));
    }
    let dba_path = chrparams.tracks_database.clone();
    let db = load_tracks_database(p4k, &chrparams, endpoints)?;
    if !db.clips.is_empty() && !chrparams.wildcard_rules.is_empty() {
        if let Some(controller) = controller {
            if let Ok(requested) = super::mannequin::requested_animation_names(p4k, controller) {
                bind_database_wildcards(&mut chrparams, &db, &requested.into_iter().collect::<Vec<_>>());
            }
        }
    }
    let mut stored = StoredCafs::new(p4k, endpoints);
    let paired = caf_anchored_remap(&db, &chrparams, include_unmatched_dba_blocks, |caf_path| stored.read(caf_path));
    if paired.is_empty() && dba_path.is_none() {
        return Ok(None);
    }
    // A per-bone blend-mode classifier (additive vs override) was tried here and deferred: no
    // data-grounded discriminator is known. `BoneBlendMode`, `classify_bone_blend_modes` and
    // `annotate_animations_json_with_blend_modes` remain for a future one.
    // The CAF each clip plays: an event's resolved path, or a database-only entry's own name.
    let caf_paths: Vec<String> = paired
        .iter()
        .map(|p| match p.origin {
            ClipOrigin::DatabaseOnly => p.clip.name.clone(),
            _ => chrparams.animations.get(&p.clip.name).cloned().unwrap_or_default(),
        })
        .collect();
    let borrowed = paired.iter().zip(&caf_paths)
        .filter(|(paired, _)| matches!(paired.origin, ClipOrigin::OtherDatabaseEvent(_)))
        .map(|(_, caf_path)| caf_path.clone())
        .collect();
    let (clips, origins): (Vec<_>, Vec<_>) = paired
        .into_iter()
        .map(|paired| (paired.clip, paired.origin))
        .unzip();
    let mut value = database_to_animations_json(&AnimationDatabase { clips });
    annotate_animation_json_source(&mut value, skeleton_path, &skeleton_bone_name_by_hash);
    attach_audio_events(p4k, &chrparams, &mut value, &caf_paths);
    if endpoints {
        for (clip, origin) in value.as_array_mut().into_iter().flatten().zip(origins) {
            let (source, database) = match &origin {
                ClipOrigin::DatabaseEvent => ("Chrparams", dba_path.as_ref()),
                ClipOrigin::OtherDatabaseEvent(database) => ("Chrparams", Some(database)),
                ClipOrigin::LooseCafEvent => ("Caf", None),
                ClipOrigin::DatabaseOnly => ("DbaOnly", dba_path.as_ref()),
            };
            clip["catalogue_source"] = serde_json::json!(source);
            clip["chrparams_path"] = serde_json::json!(chrparams_path);
            if let Some(database) = database {
                clip["dba_path"] = serde_json::json!(database);
            }
        }
    }
    Ok(Some(RigClips { clips: value, database: dba_path, borrowed }))
}

/// Put each clip's audio events (`audio_events[]`, from the rig's `$AnimEventDatabase`, keyed by the clip's CAF) on
/// the clip; [`super::rig_sources`] copies them onto the clip's source record.
fn attach_audio_events(
    p4k: &starbreaker_p4k::MappedP4k,
    chrparams: &crate::chrparams::ChrParams,
    value: &mut serde_json::Value,
    caf_paths: &[String],
) {
    let Some(db_path) = chrparams.anim_event_database.as_deref() else { return };
    let Some(data) = p4k
        .entry_case_insensitive(&crate::pipeline::datacore_path_to_p4k(db_path))
        .and_then(|e| p4k.read(e).ok())
    else {
        log::debug!("[anim] animevents {db_path} not in the archive");
        return;
    };
    let events = match crate::animevents::parse_animevents(&data) {
        Ok(events) => events,
        Err(error) => {
            log::warn!("[anim] {db_path}: {error}");
            return;
        }
    };
    for (clip, caf) in value.as_array_mut().into_iter().flatten().zip(caf_paths) {
        let Some(list) = events.get(&crate::animevents::animation_key(caf)) else { continue };
        let audio = crate::animevents::audio_events(list);
        if !audio.is_empty() {
            clip["audio_events"] = serde_json::to_value(audio).unwrap_or_default();
        }
    }
}

/// The tracks database (.dba) a rig's chrparams declares: empty when it declares none, and when
/// the archive has none of that name (the rig's CAFs can still be stored elsewhere). A stored
/// database that cannot be read or decoded is an error.
pub(crate) fn load_tracks_database(
    p4k: &starbreaker_p4k::MappedP4k,
    chrparams: &crate::chrparams::ChrParams,
    endpoints: bool,
) -> Result<AnimationDatabase, Error> {
    let Some(dba_path) = chrparams.tracks_database.as_deref() else {
        return Ok(AnimationDatabase { clips: Vec::new() });
    };
    let Some(entry) = p4k.entry_case_insensitive(&crate::pipeline::datacore_path_to_p4k(dba_path)) else {
        log::warn!("[anim] tracks database {dba_path} is not in the archive");
        return Ok(AnimationDatabase { clips: Vec::new() });
    };
    let dba_data = p4k
        .read(entry)
        .map_err(|error| Error::Other(format!("Cannot load tracks database {dba_path}: {error}")))?;
    super::dba::parse_dba_mode(&dba_data, endpoints)
}

/// The CAFs of the archive outside a rig's own tracks database: the loose file at a path, else the
/// entry of the database that the archive's index names for it ([`CafIndex`]). A database is read
/// once for all events of the rig, and only the entries they name are decoded.
pub(crate) struct StoredCafs<'a> {
    p4k: &'a starbreaker_p4k::MappedP4k,
    endpoints: bool,
    databases: HashMap<String, Vec<u8>>,
}

impl<'a> StoredCafs<'a> {
    pub(crate) fn new(p4k: &'a starbreaker_p4k::MappedP4k, endpoints: bool) -> Self {
        Self { p4k, endpoints, databases: HashMap::new() }
    }

    pub(crate) fn read(&mut self, caf_path: &str) -> StoredCaf {
        let loose = loose_caf_clips(self.p4k, caf_path, self.endpoints);
        if !loose.is_empty() {
            return StoredCaf { clips: loose, database: None };
        }
        let index = CafIndex::of(self.p4k);
        let Some(database) = index.database_of(caf_path) else { return StoredCaf::default() };
        let data = self.databases.entry(database.to_owned()).or_insert_with(|| {
            self.p4k.read_file(&crate::pipeline::datacore_path_to_p4k(database)).unwrap_or_else(|error| {
                log::warn!("[anim] cannot read tracks database {database}: {error}");
                Vec::new()
            })
        });
        if data.is_empty() {
            return StoredCaf::default();
        }
        let key = caf_path_key(caf_path);
        match super::dba::parse_dba_where(data, self.endpoints, |name| caf_path_key(name) == key) {
            Ok(db) => StoredCaf {
                clips: super::matching::clip_for_caf_path(&db, caf_path).cloned().into_iter().collect(),
                database: Some(database.to_owned()),
            },
            Err(error) => {
                log::warn!("[anim] tracks database {database}: {error}");
                StoredCaf::default()
            }
        }
    }
}

/// The clips of the loose `.caf` stored at `caf_path`: none when no file is stored there (the
/// game has nothing to play either), an error when a stored file cannot be read or decoded.
pub(crate) fn read_loose_caf(
    p4k: &starbreaker_p4k::MappedP4k,
    caf_path: &str,
    endpoints: bool,
) -> Result<Vec<AnimationClip>, Error> {
    let Some(entry) = p4k.entry_case_insensitive(&crate::pipeline::datacore_path_to_p4k(caf_path))
    else {
        return Ok(Vec::new());
    };
    let caf_data = p4k
        .read(entry)
        .map_err(|error| Error::Other(format!("cannot read {caf_path}: {error}")))?;
    Ok(super::caf::parse_caf_mode(&caf_data, endpoints)?.clips)
}

/// [`read_loose_caf`] for the pairing: a stored but unusable CAF is reported and yields no clip,
/// so one damaged file costs its own event, not the rig.
fn loose_caf_clips(
    p4k: &starbreaker_p4k::MappedP4k,
    caf_path: &str,
    endpoints: bool,
) -> Vec<AnimationClip> {
    read_loose_caf(p4k, caf_path, endpoints).unwrap_or_else(|error| {
        log::warn!("[anim] loose CAF {caf_path} is stored but unusable: {error}");
        Vec::new()
    })
}

/// The archive files under the engine directory `dir` (its components matched case-insensitively), as
/// engine paths (`Animations/...`, `/`-separated); recursively when `recursive`.
fn archive_files_under(p4k: &starbreaker_p4k::MappedP4k, dir: &str, recursive: bool) -> Vec<String> {
    use starbreaker_p4k::DirEntry;
    let wanted = crate::pipeline::datacore_path_to_p4k(dir);
    let mut current = String::new();
    for component in wanted.split('\\').filter(|c| !c.is_empty()) {
        let found = p4k.list_dir(&current).into_iter().find_map(|e| match e {
            DirEntry::Directory(name) if name.eq_ignore_ascii_case(component) => Some(name),
            _ => None,
        });
        let Some(name) = found else { return Vec::new() };
        current = if current.is_empty() { name } else { format!("{current}\\{name}") };
    }
    let mut out = Vec::new();
    let mut pending = vec![current];
    while let Some(at) = pending.pop() {
        for entry in p4k.list_dir(&at) {
            match entry {
                DirEntry::File(file) => {
                    let engine = file.name.strip_prefix("Data\\").unwrap_or(&file.name);
                    out.push(engine.replace('\\', "/"));
                }
                DirEntry::Directory(name) if recursive => pending.push(format!("{at}\\{name}")),
                DirEntry::Directory(_) => {}
            }
        }
    }
    out.sort();
    out
}

/// Helper: swap file extension. E.g., "file.chr" → "file.chrparams"
fn swap_extension(path: &str, new_ext: &str) -> Option<String> {
    if let Some(dot_pos) = path.rfind('.') {
        let base = &path[..dot_pos];
        Some(format!("{}{}", base, new_ext))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rigs() -> starbreaker_p4k::MappedP4k {
        starbreaker_p4k::MappedP4k::open(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/clip_catalogue/rigs.zip"),
        )
        .unwrap()
    }

    #[test]
    fn loose_caf_stored_nowhere_is_no_clip_and_no_error() {
        let clips = read_loose_caf(&rigs(), "animations/synthetic/absent.caf", false).unwrap();
        assert!(clips.is_empty());
    }

    #[test]
    fn loose_caf_that_is_stored_but_not_a_caf_is_an_error() {
        assert!(read_loose_caf(&rigs(), "animations/synthetic/torn.caf", false).is_err());
    }

    #[test]
    fn unusable_loose_caf_costs_its_own_event_only() {
        // `loose.chrparams` names a good CAF, a stored non-CAF and a CAF stored nowhere.
        let value = extract_skeleton_json(&rigs(), "Objects/synthetic/loose.chr", true, false, None)
            .unwrap()
            .unwrap();
        let names: Vec<&str> = value
            .clips
            .as_array()
            .unwrap()
            .iter()
            .map(|clip| clip["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["latch_cycle"]);
    }
}
