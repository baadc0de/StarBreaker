//! chrparams search-rule expansion and selective DBA/CAF decoding for player kits.
//! Only referenced clips are decoded; metadata indexing does not expand bone tracks.
use super::{
    clips,
    loadouts::read,
    rig,
    xml::{self, Result, error},
};
use crate::animation::{AnimationClip, caf_flags as loose_clip_flags, parse_caf, parse_dba, parse_dba_clip_infos};
use crate::chrparams::wildcard_match;
use serde_json::{Value, json};
use starbreaker_p4k::MappedP4k;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn stem(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    let file = normalized.rsplit('/').next().unwrap_or(&normalized);
    file.rsplit_once('.')
        .map(|(n, _)| n)
        .unwrap_or(file)
        .to_ascii_lowercase()
}
fn norm(path: &str) -> String {
    let s = path.replace('\\', "/").to_ascii_lowercase();
    if s.starts_with("data/") { s } else { format!("data/{s}") }
}
/// Archive paths a chrparams search reaches: loose clips keyed by alias (a `*`
/// alias keys by file stem; the first matching rule wins) and the
/// `$TracksDatabase` DBAs, in the order of [`DatabaseRule`]. Matching follows the engine (`chrparams::wildcard_match`).
pub(super) fn select<'n>(
    names: impl IntoIterator<Item = &'n str>,
    patterns: &[(String, String)],
    db_patterns: &[String],
) -> (BTreeMap<String, String>, Vec<String>) {
    let mut files = BTreeMap::new();
    let mut dbas = BTreeSet::new();
    for name in names {
        let n = norm(name);
        if let Some(rule) = database(db_patterns, &n) {
            dbas.insert((rule, name.to_owned()));
        }
        if let Some((alias, _)) = patterns.iter().find(|(_, p)| wildcard_match(p, &n)) {
            let key = if alias.contains('*') { stem(&n) } else { alias.to_ascii_lowercase() };
            files.entry(key).or_insert_with(|| name.to_owned());
        }
    }
    (files, dbas.into_iter().map(|(_, path)| path).collect())
}

/// How a `$TracksDatabase` rule finds a database. The order is that of the databases: a clip name that several have is
/// the first one's, so what only [`DatabaseRule::Folder`] finds never takes a clip from the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum DatabaseRule {
    /// The rule names the database, or a folder of it for its `*`.
    Path,
    /// The database lies directly in the folder before the rule's `*`: `body/*/*.dba` finds `body/use.dba` too.
    Folder,
}
pub(super) fn database(rules: &[String], path: &str) -> Option<DatabaseRule> {
    let in_folder = |rule: &String| {
        rule.split_once("/*/")
            .and_then(|(folder, _)| path.strip_prefix(folder)?.strip_prefix('/'))
            .is_some_and(|name| !name.contains('/'))
    };
    let mut found = rules.iter().filter(|rule| wildcard_match(rule, path)).peekable();
    found.peek()?;
    Some(if found.all(in_folder) { DatabaseRule::Folder } else { DatabaseRule::Path })
}

pub(super) struct Sources<'a> {
    pub p4k: &'a MappedP4k,
    pub files: BTreeMap<String, String>,
    /// The skeleton's own parameters.
    pub params: xml::Node,
    /// The rig's databases; of a clip name that several have, the first one's counts.
    dbas: Vec<String>,
    index: BTreeMap<String, (String, u32)>,
    decoded: BTreeMap<String, (AnimationClip, u32)>,
    indexed: bool,
}
impl<'a> Sources<'a> {
    pub fn new(p4k: &'a MappedP4k, skeleton: &str) -> Result<Self> {
        let path = format!(
            "{}.chrparams",
            skeleton.rsplit_once('.').ok_or_else(|| error("skeleton extension"))?.0
        );
        let doc = xml::parse(&read(p4k, &path)?)?;
        let (patterns, db_patterns) = search_rules(
            &doc,
            &mut |path| xml::parse(&read(p4k, path)?),
            &mut BTreeSet::from([path.to_ascii_lowercase()]),
        )?;
        let (files, dbas) = select(p4k.entries().iter().map(|e| e.name.as_str()), &patterns, &db_patterns);
        Ok(Self {
            p4k,
            files,
            params: doc,
            dbas,
            index: BTreeMap::new(),
            decoded: BTreeMap::new(),
            indexed: false,
        })
    }
    fn index(&mut self) -> Result<()> {
        if self.indexed {
            return Ok(());
        }
        use rayon::prelude::*;
        let rows = self
            .dbas
            .par_iter()
            .map(|p| -> Result<_> {
                let data = read(self.p4k, p)?;
                Ok((p.clone(), metadata(&data)?))
            })
            .collect::<Result<Vec<_>>>()?;
        for (path, rows) in rows {
            for (name, flags) in rows {
                self.index.entry(stem(&name)).or_insert((path.clone(), flags));
            }
        }
        self.indexed = true;
        Ok(())
    }
    pub fn clip(&mut self, name: &str) -> Result<&(AnimationClip, u32)> {
        let key = name.to_ascii_lowercase();
        if !self.decoded.contains_key(&key) {
            if let Some(path) = self.files.get(&key).filter(|p| is_clip(p)) {
                let bytes = read(self.p4k, path)?;
                let flags = caf_flags(&bytes)?;
                let mut clip = parse_caf(&bytes)
                    .map_err(|e| error(e.to_string()))?
                    .clips
                    .into_iter()
                    .next()
                    .ok_or_else(|| error("empty CAF"))?;
                clip.name = key.clone();
                self.decoded.insert(key.clone(), (clip, flags));
            } else {
                self.index()?;
                let (path, _) = self
                    .index
                    .get(&key)
                    .ok_or_else(|| error(format!("clip not in chrparams sources: {name}")))?
                    .clone();
                let bytes = read(self.p4k, &path)?;
                for mut clip in parse_dba(&bytes).map_err(|e| error(format!("DBA {path}: {e}")))?.clips {
                    let k = stem(&clip.name);
                    let (owner, flags) =
                        self.index.get(&k).ok_or_else(|| error(format!("DBA metadata missing {k}")))?;
                    // The clip of an earlier database counts.
                    if owner != &path {
                        continue;
                    }
                    let flags = *flags;
                    clip.name = k.clone();
                    self.decoded.entry(k).or_insert((clip, flags));
                }
            }
        }
        self.decoded
            .get(&key)
            .ok_or_else(|| error(format!("DBA did not decode {name}")))
    }
    pub fn export(
        &mut self,
        names: &BTreeSet<String>,
        skeleton: &str,
        bones: &[crate::skeleton::Bone],
    ) -> Result<(BTreeMap<String, Value>, BTreeSet<String>)> {
        let mut out = BTreeMap::new();
        let mut missing = BTreeSet::new();
        self.index()?;
        for name in names {
            // Registered DBA names may refer to another rig's asset directory.
            // Registration, not the gender in a path, determines availability.
            let loose = self.files.get(name).filter(|p| is_clip(p)).cloned();
            if loose.is_none() && !self.index.contains_key(name) {
                missing.insert(name.clone());
                continue;
            }
            let (clip, flags) = self.clip(name)?;
            let mut body = clips::sidecar(clip, *flags, skeleton, bones)?;
            if let Some(kind) = loose.filter(|p| is_aim(p)).and_then(|p| rig::directional_kind(&self.params, &p)) {
                body["directional"] = json!(kind);
            }
            out.insert(name.clone(), body);
        }
        Ok((out, missing))
    }
}
fn is_aim(path: &str) -> bool {
    path.to_ascii_lowercase().ends_with(".aim")
}
/// A clip in a file of its own: `.caf`, or `.aim` for a set of poses by direction.
fn is_clip(path: &str) -> bool {
    path.to_ascii_lowercase().ends_with(".caf") || is_aim(path)
}
fn caf_flags(bytes: &[u8]) -> Result<u32> {
    loose_clip_flags(bytes).map_err(|e| error(e.to_string()))
}
/// Each clip of a DBA with its `IvoAnimInfo` flags, from the metadata alone.
fn metadata(bytes: &[u8]) -> Result<Vec<(String, u32)>> {
    let infos = parse_dba_clip_infos(bytes).map_err(|e| error(e.to_string()))?;
    Ok(infos.into_iter().map(|c| (c.name, c.info.flags)).collect())
}
/// Expand authored includes and path chains without inventing cross-rig roots.
pub(super) fn search_rules(
    doc: &xml::Node,
    load: &mut impl FnMut(&str) -> Result<xml::Node>,
    seen: &mut BTreeSet<String>,
) -> Result<(Vec<(String, String)>, Vec<String>)> {
    let list = doc.child("AnimationList").ok_or_else(|| error("no AnimationList"))?;
    let mut prefix = String::new();
    let mut patterns = Vec::new();
    let mut db_patterns = Vec::new();
    for n in &list.children {
        match n.attr("name") {
            "$Include" => {
                let path = n.attr("path");
                if !seen.insert(norm(path)) {
                    return Err(error(format!("chrparams include cycle: {path}")));
                }
                let (files, dbs) = search_rules(&load(path)?, load, seen)?;
                patterns.extend(files);
                db_patterns.extend(dbs);
                seen.remove(&norm(path));
            }
            "#filepath" => prefix = n.attr("path").into(),
            "$TracksDatabase" => db_patterns.push(norm(n.attr("path"))),
            name if !name.starts_with('$') => {
                patterns.push((name.to_owned(), norm(&format!("{prefix}/{}", n.attr("path")))))
            }
            _ => {}
        }
    }
    Ok((patterns, db_patterns))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Game data (skips without a Data.p4k), both bodies: the databases directly in the body's folder add clips (sitting
    /// and lying down among them) and take none: every name that the rules' own paths find stays with its database.
    #[test]
    fn a_bodys_own_databases_add_clips_and_take_none() {
        let Some(p4k) = crate::test_p4k::p4k() else { return };
        for skeleton in [
            "Objects/Characters/Human/male_v7/export/bhm_skeleton_v7.chr",
            "Objects/Characters/Human/female_v2/export/bhf_skeleton_v2.chr",
        ] {
            let mut sources = Sources::new(p4k, skeleton).unwrap();
            sources.index().unwrap();
            let mut load = |path: &str| xml::parse(&read(p4k, path)?);
            let (_, rules) = search_rules(&sources.params, &mut load, &mut BTreeSet::new()).unwrap();
            let mut paths = Sources::new(p4k, skeleton).unwrap();
            paths.dbas.retain(|path| database(&rules, &norm(path)) == Some(DatabaseRule::Path));
            assert!(paths.dbas.len() < sources.dbas.len());
            paths.index().unwrap();
            assert!(paths.index.iter().all(|(name, found)| sources.index[name] == *found), "{skeleton}");

            let own = |name: &str| norm(&sources.index[name].0).rsplit_once('/').unwrap().1.to_owned();
            for name in ["use_sit050_ntrl_a_idle_01", "use_lie_00_ntrl_a_idle_01"] {
                assert!(!paths.index.contains_key(name));
                assert_eq!(own(name), "use.dba", "{skeleton} {name}");
            }
            assert!(sources.clip("use_sit050_ntrl_a_idle_01").is_ok_and(|(clip, _)| !clip.channels.is_empty()), "{skeleton}");
        }
    }
}
