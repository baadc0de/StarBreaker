//! The game selects one material and palette pair for an attached vehicle part.
//! [`ShipLooks`] resolves default and alternate part looks within controller boundaries.

use std::sync::Arc;

use starbreaker_datacore::loadout::sub_geometry_tag_key;
use starbreaker_datacore::{Database, query::value::Value, types::Record};
use starbreaker_p4k::MappedP4k;

use super::paint_variants::PaintMaterials;
use super::palette::{
    extract_subgeometry_palette, get_value_array, get_value_field, get_value_string,
};
use crate::mtl::{MtlFile, TintPalette};
use crate::types::EntityPayload;

#[path = "part_look_hosts.rs"]
mod hosts;
use hosts::PortContainer;

#[derive(Clone, Debug, Default)]
pub(crate) struct Look {
    pub(crate) material: Option<String>,
    pub(crate) palette: Option<TintPalette>,
    pub(crate) from_host: bool,
}

#[derive(Clone, Default)]
struct Nodes {
    material: Option<Look>,
    geometry: Option<Look>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PartKind {
    Own,
    Follower,
}

impl PartKind {
    fn from_record_flags(
        root_override: bool,
        spawn_host: bool,
        ports: PortContainer,
        has_host: bool,
    ) -> Self {
        if ports == PortContainer::Item && (root_override || spawn_host) && has_host {
            Self::Follower
        } else {
            Self::Own
        }
    }
}

fn select(kind: PartKind, root: &Nodes, part: &Nodes) -> Look {
    let (node, from_host) = match kind {
        PartKind::Own => (part.material.as_ref().or(part.geometry.as_ref()), false),
        PartKind::Follower if root.material.is_some() => (root.material.as_ref(), true),
        PartKind::Follower if part.material.is_some() => (part.material.as_ref(), false),
        PartKind::Follower => (root.geometry.as_ref(), true),
    };
    let mut look = node.cloned().unwrap_or_default();
    look.from_host = from_host;
    look
}

/// A part's explicit paint looks, before comparison with the manifest defaults.
#[derive(Default)]
pub(crate) struct PartLooks {
    pub(crate) follows_root: bool,
    pub(crate) keep_material: bool,
    pub(crate) paints: Vec<PartPaintLook>,
}

pub(crate) struct PartPaintLook {
    pub(crate) tag_index: usize,
    pub(crate) look: Look,
    /// Alternate material file, when the paint uses a different sidecar from the default.
    pub(crate) materials: Option<Arc<MtlFile>>,
}

impl PartLooks {
    pub(crate) fn load_materials(
        &mut self,
        p4k: &MappedP4k,
        child: &EntityPayload,
        cache: &mut PaintMaterials,
        lod: u32,
    ) {
        if self.keep_material {
            return;
        }
        let current = child
            .materials
            .as_ref()
            .and_then(|mtl| mtl.source_path.as_deref())
            .unwrap_or(&child.material_path);
        self.paints.retain_mut(|paint| {
            let path = paint.look.material.clone().or_else(|| {
                if child.geometry_path.is_empty() {
                    None
                } else {
                    cache.own_material(p4k, &child.geometry_path)
                }
            });
            let Some(path) = path else { return true };
            if same_path(&path, current) {
                return true;
            }
            let material = cache.shared_load(p4k, &path).or_else(|| {
                (!path.to_ascii_lowercase().ends_with(".mtl"))
                    .then(|| cache.shared_load(p4k, &format!("{path}.mtl")))
                    .flatten()
            });
            let Some(materials) = material else {
                log::warn!(
                    "paint material {path:?} for {} could not be loaded",
                    child.entity_name
                );
                return false;
            };
            let materials = if paint.look.material.is_some()
                && let Some(required) = cache.geometry_slots(p4k, &child.geometry_path, lod)
            {
                super::mesh_material_fit::choose_material(materials, required, || {
                    let path = cache.own_material(p4k, &child.geometry_path)?;
                    cache.shared_load(p4k, &path)
                })
            } else {
                materials
            };
            let source = materials.source_path.as_deref().unwrap_or(&path);
            if !same_path(source, current) {
                paint.look.material = Some(source.to_owned());
                paint.materials = Some(materials);
            }
            true
        });
    }
}

pub(crate) struct PartPlan {
    pub(crate) default: Look,
    pub(crate) manifest: PartLooks,
    pub(super) cache_key: PartLookCacheKey,
}

/// Scope of a part's default look within one export.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(super) struct PartLookCacheKey {
    host: Option<usize>,
    tag: Option<String>,
    xml_part: bool,
}

pub(crate) struct ShipLooks {
    id: starbreaker_datacore::types::CigGuid,
    default: Nodes,
    paints: Vec<(String, Nodes)>,
    equipped_tag: Option<String>,
    has_controller: bool,
    root_palette: Option<TintPalette>,
}

impl ShipLooks {
    pub(crate) fn new(
        db: &Database,
        record: &Record,
        equipped_tag: Option<String>,
        paints: &[crate::mtl::PaintVariant],
        root_palette: Option<&TintPalette>,
    ) -> Option<Self> {
        let has_controller = PortContainer::query(db, record) == PortContainer::Controller;
        if !has_controller {
            let vehicle = db
                .compile_path::<String>(
                    record.struct_id(),
                    "Components[VehicleComponentParams].vehicleDefinition",
                )
                .ok()?;
            db.query_single::<String>(&vehicle, record)
                .ok()
                .flatten()
                .filter(|path| !path.is_empty())?;
        }
        let components = components(db, record);
        Some(Self {
            id: record.id,
            default: selected_nodes(db, &components, equipped_tag.as_deref()).nodes,
            paints: paints
                .iter()
                .map(|paint| {
                    (
                        paint.subgeometry_tag.clone(),
                        selected_nodes(db, &components, Some(&paint.subgeometry_tag)).nodes,
                    )
                })
                .collect(),
            equipped_tag,
            has_controller,
            root_palette: root_palette.cloned(),
        })
    }

    pub(crate) fn xml_plan(&self) -> PartPlan {
        PartPlan {
            default: Look {
                palette: self.root_palette.clone(),
                ..Look::default()
            },
            cache_key: PartLookCacheKey {
                xml_part: true,
                ..Default::default()
            },
            manifest: PartLooks {
                follows_root: true,
                keep_material: true,
                paints: Vec::new(),
            },
        }
    }
}

fn paint_for_part(
    tag_index: usize,
    kind: PartKind,
    root: &Nodes,
    part: &Selection<'_>,
) -> Option<PartPaintLook> {
    (kind != PartKind::Own || part.tagged).then(|| PartPaintLook {
        tag_index,
        look: select(kind, root, &part.nodes),
        materials: None,
    })
}

pub(crate) fn same_path(a: &str, b: &str) -> bool {
    super::datacore_path_to_p4k(a).eq_ignore_ascii_case(&super::datacore_path_to_p4k(b))
}

fn components<'a>(db: &'a Database, record: &Record) -> Vec<Value<'a>> {
    db.compile_path::<Value>(record.struct_id(), "Components[SGeometryResourceParams]")
        .ok()
        .and_then(|path| db.query::<Value>(&path, record).ok())
        .unwrap_or_default()
}

struct Selection<'a> {
    nodes: Nodes,
    tagged: bool,
    tagged_geometry: Option<&'a str>,
}

fn selected_nodes<'a>(db: &Database, components: &[Value<'a>], tag: Option<&str>) -> Selection<'a> {
    let mut selection = Selection {
        nodes: Nodes::default(),
        tagged: false,
        tagged_geometry: None,
    };
    for component in components {
        if let Some(material) = get_value_field(component, "Material") {
            let tagged = tag.and_then(|tag| tagged_node(material, "materialVariants", tag, false));
            selection.tagged |= tagged.is_some();
            selection.nodes.material = selection.nodes.material.or_else(|| match tagged.zip(tag) {
                Some((node, tag)) => read_nested_material(db, node, tag),
                None => read_look(db, material),
            });
        }
        if let Some(geometry) = get_value_field(component, "Geometry") {
            let tagged = tag.and_then(|tag| tagged_node(geometry, "SubGeometry", tag, true));
            selection.tagged |= tagged.is_some();
            let holder = get_value_field(tagged.unwrap_or(geometry), "Geometry");
            if tagged.is_some() {
                selection.tagged_geometry = holder
                    .and_then(|node| get_value_field(node, "Geometry"))
                    .and_then(|node| get_value_string(node, "path"))
                    .filter(|path| !path.is_empty());
            }
            selection.nodes.geometry = selection
                .nodes
                .geometry
                .or_else(|| holder.and_then(|node| read_look(db, node)));
        }
    }
    selection
}

fn tagged_node<'v, 'a>(
    node: &'v Value<'a>,
    list: &str,
    tag: &str,
    descend_after_match: bool,
) -> Option<&'v Value<'a>> {
    let tag_key = sub_geometry_tag_key(tag);
    get_value_array(node, list)?.iter().find_map(|variant| {
        let tags = get_value_string(variant, "Tags").unwrap_or("").trim();
        if tags.is_empty() {
            tagged_node(variant, list, tag, descend_after_match)
        } else if sub_geometry_tag_key(tags) == tag_key {
            if descend_after_match {
                tagged_node(variant, list, tag, true).or(Some(variant))
            } else {
                Some(variant)
            }
        } else {
            None
        }
    })
}

/// A tagged Material branch resolves its first matching child, including an
/// untagged child. If no child names a look, the branch's own pair applies.
fn read_nested_material(db: &Database, node: &Value, tag: &str) -> Option<Look> {
    get_value_array(node, "materialVariants")
        .and_then(|variants| {
            variants.iter().find(|variant| {
                get_value_string(variant, "Tags")
                    .unwrap_or("")
                    .split_whitespace()
                    .all(|required| {
                        tag.split_whitespace()
                            .any(|token| token.eq_ignore_ascii_case(required))
                    })
            })
        })
        .and_then(|variant| read_nested_material(db, variant, tag))
        .or_else(|| read_look(db, node))
}

fn read_look(db: &Database, node: &Value) -> Option<Look> {
    let material = get_value_field(node, "Material")
        .and_then(|material| get_value_string(material, "path"))
        .filter(|path| !path.is_empty())
        .map(str::to_owned);
    let palette = get_value_field(node, "Palette").filter(|palette| {
        get_value_field(palette, "RootRecord").is_some_and(|root| !matches!(root, Value::Null))
    });
    if material.is_none() && palette.is_none() {
        return None;
    }
    let palette = palette.and_then(|palette| {
        let name = super::interior_entities::tint_palette_ref_path(palette, |guid| {
            db.record_by_id(guid)
                .map(|record| db.resolve_string2(record.name_offset).to_owned())
        });
        extract_subgeometry_palette(node, name)
    });
    Some(Look {
        material,
        palette,
        from_host: false,
    })
}

#[cfg(test)]
#[path = "part_look_tests.rs"]
mod tests;
