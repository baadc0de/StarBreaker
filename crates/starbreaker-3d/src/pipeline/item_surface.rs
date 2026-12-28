//! The surface of a cargo item's colliders, `scene.json` `root_entity.surface`: which material the item is for the
//! engine's contact effects (`type`, a surface type; `fx_group`, its group in the material-effect tables).
//!
//! A collider names a submaterial of the item's material (`crate::ivo::physics`), a submaterial its surface type
//! (`SurfaceType`), and `SurfaceTypes.xml` the type's effect group. The submaterial is often a `NoDraw` proxy, which
//! no written material carries, so the exporter resolves the surface. [`item_surface`] is the rule:
//!
//! - ordinary colliders count: part >= 1, neither a damage mesh nor a distance field;
//! - each collider has one vote. A primitive votes for the surface its header names. A trimesh votes for the surface
//!   of most of its triangles (those without one, id 255, left out), or for its header's when no triangle has one.
//!   A collider that names no surface at all has no vote;
//! - the surface with the most votes is the item's. A tie goes to the one named by the lowest submaterial index;
//! - a material without submaterials is the surface of every index (`crate::material_slots`);
//! - an index past the submaterials, and a surface type that is empty or not in the table, is the engine's default
//!   surface type ([`DEFAULT_SURFACE_TYPE`]);
//! - without a vote or a material the surface is unknown (`None`), never guessed.
//!
//! [`parse_surface_types`] reads the table; [`add_root_item_surface`] applies both to an export's root item.

use std::collections::HashMap;

use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};
use starbreaker_p4k::MappedP4k;

use crate::error::Error;
use crate::ivo::physics::{PhysicsEntry, PhysicsGeometry, read_physics};
use crate::mtl::{MtlFile, parse_mtl};
use crate::physics_class::NO_SURFACE;

/// P4k path of the engine's surface-type table.
const SURFACE_TYPES_PATH: &str = r"Data\Libs\MaterialEffects\SurfaceTypes.xml";
/// The table's row for a material without a (known) surface type, by the engine's fixed name.
const DEFAULT_SURFACE_TYPE: &str = "mat_default";

/// A surface type and its material-effect group, as `SurfaceTypes.xml` writes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ItemSurface {
    pub surface_type: String,
    pub fx_group: String,
}

/// `SurfaceTypes.xml`: its surface types by lower-case name, with the default one.
pub(crate) struct SurfaceTypes {
    rows: HashMap<String, ItemSurface>,
    default: ItemSurface,
}

impl SurfaceTypes {
    pub(crate) fn default_type(&self) -> &str {
        &self.default.surface_type
    }

    /// The row of `name` in any case; the default row for an empty or unknown one.
    fn get(&self, name: &str) -> &ItemSurface {
        self.rows.get(&name.to_ascii_lowercase()).unwrap_or(&self.default)
    }
}

pub(crate) fn read_surface_types(p4k: &MappedP4k) -> Result<SurfaceTypes, Error> {
    let bytes = p4k.read_file(SURFACE_TYPES_PATH).map_err(|e| Error::P4kRead(format!("{SURFACE_TYPES_PATH}: {e}")))?;
    parse_surface_types(&bytes)
}

/// Parse `SurfaceTypes.xml` (CryXmlB or text): every `<SurfaceType>` with a `name` and an `fxGroup`. A table without
/// the default row is an error, because the rule cannot be applied with it.
pub(crate) fn parse_surface_types(bytes: &[u8]) -> Result<SurfaceTypes, Error> {
    let malformed = |e: String| Error::Other(format!("{SURFACE_TYPES_PATH}: {e}"));
    let converted;
    let bytes = if starbreaker_cryxml::is_cryxmlb(bytes) {
        converted = starbreaker_cryxml::from_bytes(bytes).map_err(|e| malformed(e.to_string()))?.to_string();
        converted.as_bytes()
    } else {
        bytes
    };
    let mut reader = Reader::from_reader(bytes);
    let mut rows = HashMap::new();
    loop {
        match reader.read_event().map_err(|e| malformed(e.to_string()))? {
            Event::Start(e) | Event::Empty(e) if e.name().as_ref() == "SurfaceType" => {
                let (mut surface_type, mut fx_group) = (String::new(), String::new());
                for attribute in e.attributes() {
                    let attribute = attribute.map_err(|e| malformed(e.to_string()))?;
                    let target = match attribute.key.as_ref() {
                        "name" => &mut surface_type,
                        "fxGroup" => &mut fx_group,
                        _ => continue,
                    };
                    *target = attribute
                        .normalized_value(XmlVersion::Implicit1_0)
                        .map_err(|e| malformed(e.to_string()))?
                        .into_owned();
                }
                if !surface_type.is_empty() && !fx_group.is_empty() {
                    rows.insert(surface_type.to_ascii_lowercase(), ItemSurface { surface_type, fx_group });
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let default = rows
        .get(DEFAULT_SURFACE_TYPE)
        .cloned()
        .ok_or_else(|| malformed(format!("no surface type {DEFAULT_SURFACE_TYPE}")))?;
    Ok(SurfaceTypes { rows, default })
}

/// A vote: a surface and the submaterial index that names it.
type Vote<'a> = (&'a ItemSurface, u32);

/// The surface most of `votes` name, with the lowest index that names it; that index decides a tie.
fn most_common<'a>(votes: impl Iterator<Item = Vote<'a>>) -> Option<Vote<'a>> {
    let mut counted: HashMap<&str, (usize, Vote<'a>)> = HashMap::new();
    for (surface, index) in votes {
        let (count, vote) = counted.entry(surface.surface_type.as_str()).or_insert((0, (surface, index)));
        *count += 1;
        vote.1 = vote.1.min(index);
    }
    counted.into_values().max_by_key(|(count, (_, index))| (*count, std::cmp::Reverse(*index))).map(|(_, vote)| vote)
}

/// The surface of an item with the physics `entries` and the material `materials`, its `NoDraw` submaterials
/// included (the rule: module docs).
pub(crate) fn item_surface(entries: &[PhysicsEntry], materials: &MtlFile, types: &SurfaceTypes) -> Option<ItemSurface> {
    if materials.materials.is_empty() {
        return None;
    }
    let vote = |index: u32| {
        let index = if materials.material_set.sub_materials { index } else { 0 };
        let authored = materials.materials.get(index as usize).map_or("", |m| m.surface_type.as_str());
        (types.get(authored), index)
    };
    let votes = entries.iter().filter(|e| e.part >= 1).filter_map(|e| match &e.geometry {
        PhysicsGeometry::DamageMesh { .. } | PhysicsGeometry::Sdf { .. } => None,
        PhysicsGeometry::Trimesh { material_ids, .. } => {
            most_common(material_ids.iter().filter(|&&id| id != NO_SURFACE).map(|&id| vote(id.into())))
                .or_else(|| e.surface.map(vote))
        }
        PhysicsGeometry::Box { .. }
        | PhysicsGeometry::Sphere { .. }
        | PhysicsGeometry::Cylinder { .. }
        | PhysicsGeometry::Capsule { .. } => e.surface.map(vote),
    });
    most_common(votes).map(|(surface, _)| surface.clone())
}

/// The physics of a geometry file. None for a character definition (`.cdf`, CryXmlB): it has no colliders of its own,
/// and those of its parts name the parts' materials.
fn geometry_physics(file: &[u8]) -> Result<Vec<PhysicsEntry>, Error> {
    if starbreaker_cryxml::is_cryxmlb(file) {
        return Ok(Vec::new());
    }
    Ok(read_physics(file)?.unwrap_or_default())
}

/// The surface of the item whose geometry the game data names `geometry_path`, with the material file `material_path`
/// (an archive path).
fn read_item_surface(p4k: &MappedP4k, geometry_path: &str, material_path: &str) -> Result<Option<ItemSurface>, Error> {
    let read = |path: &str| p4k.read_file(path).map_err(|e| Error::P4kRead(format!("{path}: {e}")));
    let Some(file) = crate::socpak::read_geometry_file(p4k, &super::datacore_path_to_p4k(geometry_path)) else {
        return Ok(None);
    };
    let entries = geometry_physics(&file)?;
    let materials = parse_mtl(&read(material_path)?)?;
    let types = read_surface_types(p4k)?;
    Ok(item_surface(&entries, &materials, &types))
}

/// Whether the root item is one that is stowed as cargo: it authors standard cargo units. (Every item authors an
/// occupancy, a vehicle too.)
fn has_cargo_units(root_item: &serde_json::Map<String, serde_json::Value>) -> bool {
    root_item.get("standard_cargo_units").and_then(serde_json::Value::as_f64).is_some_and(|units| units > 0.0)
}

/// Add `surface` to the `root_entity` fields of a cargo item; the key is absent for any other root and where the surface
/// is unknown. What cannot be read is logged and leaves it unknown: the rest of the export does not depend on it.
///
/// `geometry_path` is the item's authored geometry (a `.cdf`, not its first part) and `materials` the material the
/// export resolved. Its file is read again: `crate::material_slots` may have appended the engine's default material to
/// `materials` for a mesh slot, and a collider index must not find it there.
pub(super) fn add_root_item_surface(
    root_item: &mut serde_json::Map<String, serde_json::Value>,
    p4k: &MappedP4k,
    geometry_path: &str,
    materials: Option<&MtlFile>,
) {
    if !has_cargo_units(root_item) {
        return;
    }
    let Some(material_path) = materials.and_then(|m| m.source_path.as_deref()) else { return };
    match read_item_surface(p4k, geometry_path, material_path) {
        Ok(Some(surface)) => {
            root_item.insert(
                "surface".into(),
                serde_json::json!({"type": surface.surface_type, "fx_group": surface.fx_group}),
            );
        }
        Ok(None) => {}
        Err(e) => log::warn!("{geometry_path}: the item's surface is unknown: {e}"),
    }
}

#[cfg(test)]
#[path = "item_surface_tests.rs"]
mod tests;
