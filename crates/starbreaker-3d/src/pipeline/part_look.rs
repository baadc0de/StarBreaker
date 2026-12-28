//! The game selects one material and palette pair for an attached vehicle part.
//! [`ShipLooks`] resolves the default and alternate paint looks of each part.

use std::collections::HashSet;
use std::sync::Arc;

use starbreaker_datacore::loadout::sub_geometry_tag_key;
use starbreaker_datacore::{Database, query::value::Value, types::Record};
use starbreaker_p4k::MappedP4k;

use super::paint_variants::PaintMaterials;
use super::palette::{
    extract_subgeometry_palette, get_value_array, get_value_field, get_value_string,
};
use crate::mtl::{MtlFile, TintPalette};
use crate::types::{EntityPayload, ResolvedNode};

#[derive(Clone, Debug, Default)]
pub(crate) struct Look {
    pub(crate) material: Option<String>,
    pub(crate) palette: Option<TintPalette>,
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
    Xml,
}

impl PartKind {
    fn from_record_flags(root_override: bool, spawn_host: bool, ports: bool, xml: bool) -> Self {
        if xml {
            Self::Xml
        } else if ports && (root_override || spawn_host) {
            Self::Follower
        } else {
            Self::Own
        }
    }
}

fn select(kind: PartKind, root: &Nodes, part: &Nodes) -> Look {
    let node = match kind {
        PartKind::Own => part.material.as_ref().or(part.geometry.as_ref()),
        PartKind::Follower => root
            .material
            .as_ref()
            .or(part.material.as_ref())
            .or(root.geometry.as_ref())
            .or(part.geometry.as_ref()),
        PartKind::Xml => root.material.as_ref().or(root.geometry.as_ref()),
    };
    let mut look = node.cloned().unwrap_or_default();
    if kind == PartKind::Xml {
        look.material = None;
    }
    look
}

fn part_tag(tag: Option<&str>, direct_port: bool) -> Option<&str> {
    tag.filter(|_| direct_port)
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
}

pub(crate) struct ShipLooks {
    id: starbreaker_datacore::types::CigGuid,
    default: Nodes,
    paints: Vec<(String, Nodes)>,
    equipped_tag: Option<String>,
}

impl ShipLooks {
    pub(crate) fn new(
        db: &Database,
        record: &Record,
        equipped_tag: Option<String>,
        paints: &[crate::mtl::PaintVariant],
    ) -> Option<Self> {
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
        })
    }

    pub(crate) fn xml_plan(&self) -> PartPlan {
        PartPlan {
            default: select(PartKind::Xml, &self.default, &Nodes::default()),
            manifest: PartLooks {
                follows_root: true,
                keep_material: true,
                paints: self
                    .paints
                    .iter()
                    .enumerate()
                    .map(|(tag_index, (_, root))| PartPaintLook {
                        tag_index,
                        look: select(PartKind::Xml, root, &Nodes::default()),
                        materials: None,
                    })
                    .collect(),
            },
        }
    }

    pub(crate) fn plan(
        &self,
        db: &Database,
        child: &ResolvedNode,
        direct_port: bool,
        warned: &mut HashSet<starbreaker_datacore::types::CigGuid>,
    ) -> PartPlan {
        if child.item_port_name.is_none() && child.record.id == self.id {
            return self.xml_plan();
        }
        let components = components(db, &child.record);
        let flagged = |name| {
            components.iter().any(|component| {
                matches!(get_value_field(component, name), Some(Value::Bool(true)))
            })
        };
        let ports = || {
            db.compile_path::<Value>(
                child.record.struct_id(),
                "Components[SItemPortContainerComponentParams]",
            )
            .ok()
            .and_then(|path| db.query_no_references(&path, &child.record).ok())
            .is_some_and(|values| {
                values
                    .iter()
                    .any(|value| matches!(value, Value::Object { .. }))
            })
        };
        let root_override = flagged("rootOverridePaint");
        let spawn_host = flagged("inheritMaterialFromSpawnHost");
        let kind = PartKind::from_record_flags(
            root_override,
            spawn_host,
            (root_override || spawn_host) && ports(),
            false,
        );
        let mut own = |tag| {
            let selection = selected_nodes(db, &components, part_tag(tag, direct_port));
            if let Some(geometry) = selection.tagged_geometry
                && child
                    .geometry_path
                    .as_deref()
                    .is_some_and(|base| !same_path(geometry, base))
                && warned.insert(child.record.id)
            {
                log::warn!(
                    "{} has a paint that names another geometry ({geometry}); keeping its base mesh",
                    child.entity_name
                );
            }
            selection
        };
        let default = select(
            kind,
            &self.default,
            &own(self.equipped_tag.as_deref()).nodes,
        );
        let paints = self
            .paints
            .iter()
            .enumerate()
            .filter_map(|(tag_index, (tag, root))| {
                paint_for_part(tag_index, kind, root, own(Some(tag)))
            })
            .collect();
        PartPlan {
            default,
            manifest: PartLooks {
                follows_root: kind == PartKind::Follower,
                keep_material: false,
                paints,
            },
        }
    }
}

fn paint_for_part(
    tag_index: usize,
    kind: PartKind,
    root: &Nodes,
    part: Selection<'_>,
) -> Option<PartPaintLook> {
    (kind != PartKind::Own || part.tagged).then(|| PartPaintLook {
        tag_index,
        look: select(kind, root, &part.nodes),
        materials: None,
    })
}

fn same_path(a: &str, b: &str) -> bool {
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
    Some(Look { material, palette })
}

#[cfg(test)]
#[path = "part_look_tests.rs"]
mod tests;
