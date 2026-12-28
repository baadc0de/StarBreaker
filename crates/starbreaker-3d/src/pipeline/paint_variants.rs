//! Hull paint variants: the looks a paint item selects by its `@Tag`.
//!
//! A paint item's `AttachDef.Tags` carry one `@Tag` that names a tagged node
//! of the hull's `SGeometryResourceParams`; that node holds the paint's
//! material and/or tint palette.
//!
//! - [`tagged_paint_nodes`] / [`find_tagged_paint_node`]: the tagged nodes of
//!   one `SGeometryResourceParams` component Value.
//! - [`node_material_path`] / [`PaintMaterials`]: material choice and reuse.
//! - [`resolve_paint_override`]: the palette and material of the paint the
//!   default loadout equips.
//! - [`enumerate_paint_variants_for_entity`]: every paint variant of a hull
//!   its paint port accepts ([`retain_accepted_paints`], port data from
//!   `paint_port.rs`), written to `paints.json` / `palettes.json`.

use std::collections::{HashMap, HashSet};

use starbreaker_datacore::database::Database;
use starbreaker_datacore::material_variants::MaterialNode;
use starbreaker_datacore::query::value::Value;
use starbreaker_datacore::types::Record;
use starbreaker_p4k::MappedP4k;

use crate::mtl;

use super::datacore_path_to_p4k;
use super::palette::{extract_subgeometry_palette, get_value_array, get_value_field, get_value_string};

/// One tagged node: the `@Tag` that selects it, its position in its list, its
/// material path (DataCore form) and the node carrying its `Palette`.
#[derive(Debug, Clone)]
pub(crate) struct PaintNode<'v, 'a> {
    pub tag: &'a str,
    pub index: usize,
    pub material_path: Option<String>,
    pub palette_holder: Option<&'v Value<'a>>,
    pub geometry_path: Option<String>,
    from_sub_geometry: bool,
}

/// Use the explicit material, or the mesh metadata's material for a
/// palette-only Geometry node. A materialVariants node keeps the root material.
fn node_material_path(node: &PaintNode<'_, '_>, own: impl FnOnce() -> Option<String>) -> Option<String> {
    if let Some(path) = node.material_path.as_deref() {
        return Some(datacore_path_to_p4k(path).replace('\\', "/"));
    }
    if node.from_sub_geometry && node.palette_holder
        .and_then(|holder| get_value_field(holder, "Palette"))
        .and_then(|palette| get_value_field(palette, "RootRecord"))
        .is_some_and(|root| !matches!(root, Value::Null))
    {
        return own();
    }
    None
}

fn geometry_path_of<'a>(data: &Value<'a>) -> Option<&'a str> {
    get_value_string(get_value_field(data, "Geometry")?, "path").filter(|p| !p.is_empty())
}

fn component_geometry_path<'a>(component: &Value<'a>) -> Option<&'a str> {
    get_value_field(get_value_field(component, "Geometry")?, "Geometry").and_then(geometry_path_of)
}

fn own_geometry_path(component: &Value, node: &Value) -> Option<String> {
    let path = geometry_path_of(node)?;
    let base = component_geometry_path(component).unwrap_or("");
    (!datacore_path_to_p4k(path).eq_ignore_ascii_case(&datacore_path_to_p4k(base))).then(|| path.to_owned())
}

/// One parse per paint material, shared by the root override and the variant list.
#[derive(Default)]
pub(crate) struct PaintMaterials {
    geometries: HashMap<String, Option<String>>,
    materials: crate::decomposed::MtlCache,
    slots: HashMap<(String, u32), Option<u32>>,
}

impl PaintMaterials {
    pub(super) fn geometry_slots(&mut self, p4k: &MappedP4k, geometry: &str, lod: u32) -> Option<u32> {
        *self.slots.entry((geometry.to_ascii_lowercase(), lod)).or_insert_with(|| {
            super::mesh_material_fit::geometry_slots(p4k, geometry, lod)
        })
    }

    pub(super) fn own_material(&mut self, p4k: &MappedP4k, geometry: &str) -> Option<String> {
        let geometry = datacore_path_to_p4k(geometry);
        self.geometries.entry(geometry.to_ascii_lowercase()).or_insert_with(|| {
            let bytes = crate::socpak::read_geometry_file(p4k, &geometry)?;
            let name = mtl::extract_mtl_name(&bytes)?;
            let material = super::palette::resolve_mtl_p4k_path(&name, &geometry);
            p4k.entry_case_insensitive(&material).map(|_| material.replace('\\', "/"))
        }).clone()
    }

    fn load(&mut self, p4k: &MappedP4k, path: &str) -> Option<mtl::MtlFile> {
        self.shared_load(p4k, path).map(|mtl| (*mtl).clone())
    }

    pub(super) fn shared_load(&mut self, p4k: &MappedP4k, path: &str) -> Option<std::sync::Arc<mtl::MtlFile>> {
        crate::decomposed::load_mtl_cached(p4k, &mut self.materials, path)
    }
}

/// The tagged paint nodes of one `SGeometryResourceParams` component, in
/// data order: `Geometry.SubGeometry[]` entries (each a whole geometry node
/// with its own material and palette), then `Material.materialVariants[]`
/// entries (a material, resolved through any nested variants the way
/// [`MaterialNode::resolve`] does, plus an optional palette). `index` is the
/// position within its own list. Untagged entries (the default look) are skipped.
pub(crate) fn tagged_paint_nodes<'v, 'a>(component: &'v Value<'a>) -> Vec<PaintNode<'v, 'a>> {
    let mut nodes = sub_geometry_paint_nodes(component);
    let variants = get_value_field(component, "Material").and_then(|m| get_value_array(m, "materialVariants"));
    for (index, variant) in variants.into_iter().flatten().enumerate() {
        let tag = get_value_string(variant, "Tags").unwrap_or("").trim();
        if tag.is_empty() {
            continue;
        }
        let material_path = MaterialNode::from_value(variant)
            .resolve(&[tag.to_owned()])
            .filter(|p| !p.is_empty())
            .map(str::to_owned);
        nodes.push(PaintNode { tag, index, material_path, palette_holder: Some(variant), geometry_path: None, from_sub_geometry: false });
    }
    nodes
}

fn sub_geometry_paint_nodes<'v, 'a>(component: &'v Value<'a>) -> Vec<PaintNode<'v, 'a>> {
    let mut nodes = Vec::new();
    let subs = get_value_field(component, "Geometry").and_then(|g| get_value_array(g, "SubGeometry"));
    for (index, sub) in subs.into_iter().flatten().enumerate() {
        let tag = get_value_string(sub, "Tags").unwrap_or("").trim();
        if tag.is_empty() {
            continue;
        }
        let geometry = get_value_field(sub, "Geometry");
        let material_path = geometry
            .and_then(|g| get_value_field(g, "Material"))
            .and_then(|m| get_value_string(m, "path"))
            .filter(|p| !p.is_empty())
            .map(str::to_owned);
        let geometry_path = geometry.and_then(|data| own_geometry_path(component, data));
        nodes.push(PaintNode { tag, index, material_path, palette_holder: geometry, geometry_path, from_sub_geometry: true });
    }
    nodes
}

/// The node `tag` selects (any case), if the component has one.
pub(crate) fn find_tagged_paint_node<'v, 'a>(component: &'v Value<'a>, tag: &str) -> Option<PaintNode<'v, 'a>> {
    tagged_paint_nodes(component).into_iter().find(|n| n.tag.eq_ignore_ascii_case(tag))
}

fn geometry_components<'a>(db: &'a Database, record: &Record) -> Vec<Value<'a>> {
    // The whole component Value: querying SubGeometry directly can truncate the array.
    db.compile_path::<Value>(record.struct_id(), "Components[SGeometryResourceParams]")
        .ok()
        .and_then(|c| db.query::<Value>(&c, record).ok())
        .unwrap_or_default()
}

/// Resolve paint-based palette and material overrides from an equipped paint item.
///
/// Finds the paint item in the loadout (hardpoint_paint), extracts the `@Tag` from its
/// AttachDef.Tags, matches it against the entity's tagged paint nodes, and returns the
/// overridden palette and material. Falls through to the originals if no paint is found.
pub(crate) fn resolve_paint_override(
    db: &Database,
    p4k: &MappedP4k,
    entity_record: &Record,
    root_node: &starbreaker_datacore::loadout::LoadoutNode,
    default_palette: Option<mtl::TintPalette>,
    default_mtl: Option<mtl::MtlFile>,
    materials: &mut PaintMaterials,
) -> (Option<mtl::TintPalette>, Option<mtl::MtlFile>) {
    let paint_node = root_node
        .children
        .iter()
        .find(|c| c.item_port_name.to_lowercase().contains("paint"));
    let Some(paint_node) = paint_node else {
        return (default_palette, default_mtl);
    };

    let tags = db
        .compile_path::<String>(
            paint_node.record.struct_id(),
            "Components[SAttachableComponentParams].AttachDef.Tags",
        )
        .ok()
        .and_then(|c| db.query_single::<String>(&c, &paint_node.record).ok().flatten())
        .unwrap_or_default();

    // The paint item's @Tag selects the material or geometry variant.
    let Some(paint_tag) = super::paint_port::paint_selector(&tags) else {
        log::info!("  paint '{}' has no @Tag in '{tags}', using default palette", paint_node.entity_name);
        return (default_palette, default_mtl);
    };
    log::info!("  paint '{}' selects tag '{paint_tag}'", paint_node.entity_name);

    let components = geometry_components(db, entity_record);
    let Some((component, node)) = components.iter()
        .find_map(|component| Some((component, find_tagged_paint_node(component, paint_tag)?))) else {
        log::warn!("  paint tag '{paint_tag}' not found in the hull's tagged paint nodes");
        return (default_palette, default_mtl);
    };
    log::info!("  matched paint node [{}] tag='{}'", node.index, node.tag);

    let palette = node
        .palette_holder
        .and_then(|holder| extract_subgeometry_palette(holder, Some(paint_node.entity_name.clone())));
    if let Some(p) = &palette {
        log::info!(
            "  paint palette: primary=[{:.2},{:.2},{:.2}] secondary=[{:.2},{:.2},{:.2}]",
            p.primary[0], p.primary[1], p.primary[2], p.secondary[0], p.secondary[1], p.secondary[2],
        );
    }

    let material_path = node_material_path(&node, || {
        let geometry = node.geometry_path.as_deref().or_else(|| component_geometry_path(component))?;
        materials.own_material(p4k, geometry)
    });
    let override_info = mtl::PaintOverrideInfo {
        paint_item_name: paint_node.entity_name.clone(),
        subgeometry_tag: node.tag.to_string(),
        subgeometry_index: node.index,
        material_path: material_path.clone(),
    };
    let mut mtl = match material_path.as_deref() {
        Some(mtl_path) => {
            log::info!("  paint material override: {mtl_path}");
            materials.load(p4k, mtl_path).or_else(|| default_mtl.clone())
        }
        None => default_mtl.clone(),
    };
    if let Some(materials) = mtl.as_mut() {
        materials.paint_override = Some(override_info);
    }
    let palette = super::material_palette::paint_palette(
        palette,
        || super::material_palette::material_default(db, mtl.as_ref()),
        || super::material_palette::resolve_default(db, super::material_palette::NO_PALETTE_RECORD),
    ).map(|(palette, _)| palette);
    (palette, mtl)
}

/// The `paints.json` ids of a tag: the sanitized tag (the display-name key)
/// and the canonical id without a `paint_` prefix.
/// For example, `Paint_Hull_Blue` gives `paint_hull_blue` and `hull_blue`.
fn paint_variant_ids(tag: &str) -> (String, String) {
    let sanitized: String = tag
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' { ch.to_ascii_lowercase() } else { '_' })
        .collect();
    let canonical = sanitized.strip_prefix("paint_").unwrap_or(&sanitized).to_string();
    (sanitized, canonical)
}

/// The paint variants of the tagged nodes of `components`, without their
/// materials loaded. Duplicate tags (some entities repeat entries) keep the first.
pub(crate) fn paint_variants_from_components(
    components: &[Value],
    display_names: &HashMap<String, String>,
    mut own_material: impl FnMut(&str) -> Option<String>,
) -> Vec<mtl::PaintVariant> {
    let mut variants: Vec<mtl::PaintVariant> = Vec::new();
    for (component, node) in components.iter().flat_map(|c| tagged_paint_nodes(c).into_iter().map(move |node| (c, node))) {
        if variants.iter().any(|v| v.subgeometry_tag.eq_ignore_ascii_case(node.tag)) {
            continue;
        }
        let (sanitized, canonical) = paint_variant_ids(node.tag);
        let display_name = display_names.get(sanitized.as_str()).cloned();
        let palette = node
            .palette_holder
            .and_then(|holder| extract_subgeometry_palette(holder, Some(canonical.clone())))
            .map(|mut palette| {
                if palette.display_name.is_none() {
                    palette.display_name = display_name.clone();
                }
                palette
            });
        variants.push(mtl::PaintVariant {
            subgeometry_tag: node.tag.to_string(),
            palette_id: Some(format!("palette/{canonical}")),
            palette,
            display_name,
            // P4K-relative, stored with forward slashes for the output JSON.
            material_path: node_material_path(&node, || {
                let geometry = node.geometry_path.as_deref().or_else(|| component_geometry_path(component))?;
                own_material(geometry)
            }),
            materials: None,
        });
    }
    variants
}

/// Keep the variants whose tag an accepted paint item selects (`accepted`
/// holds lower-case `@Tag` selectors); `None` keeps every variant.
pub(crate) fn retain_accepted_paints(variants: &mut Vec<mtl::PaintVariant>, accepted: Option<&HashSet<String>>) {
    if let Some(accepted) = accepted {
        variants.retain(|v| accepted.contains(&v.subgeometry_tag.to_ascii_lowercase()));
    }
}

/// Enumerate the paint variants of a hull from its tagged paint nodes, keep
/// those its paint port accepts, and load each one's material file.
pub fn enumerate_paint_variants_for_entity(
    db: &Database,
    p4k: &MappedP4k,
    entity_record: &Record,
    root_node: &starbreaker_datacore::loadout::LoadoutNode,
    display_names: &HashMap<String, String>,
) -> Vec<mtl::PaintVariant> {
    enumerate_with_materials(db, p4k, entity_record, root_node, display_names, &mut PaintMaterials::default())
}

pub(crate) fn enumerate_with_materials(
    db: &Database,
    p4k: &MappedP4k,
    entity_record: &Record,
    root_node: &starbreaker_datacore::loadout::LoadoutNode,
    display_names: &HashMap<String, String>,
    materials: &mut PaintMaterials,
) -> Vec<mtl::PaintVariant> {
    let components = geometry_components(db, entity_record);
    let mut variants = paint_variants_from_components(&components, display_names, |path| materials.own_material(p4k, path));
    let accepted = super::paint_port::accepted_paint_tags(db, p4k, entity_record, root_node);
    let before = variants.len();
    retain_accepted_paints(&mut variants, accepted.as_ref());
    if variants.len() != before {
        log::info!("  paint port accepts {} of {before} tagged paint nodes", variants.len());
    }
    for variant in &mut variants {
        variant.materials = variant.material_path.as_deref().and_then(|p| materials.load(p4k, p));
        log::info!(
            "  paint variant: tag={:?}, material={:?}, palette_id={:?}, display={:?}",
            variant.subgeometry_tag, variant.material_path, variant.palette_id, variant.display_name,
        );
    }
    variants
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(type_name: &'static str, fields: Vec<(&'static str, Value<'static>)>) -> Value<'static> {
        Value::Object { type_name, fields, record_id: None }
    }

    fn material(path: &'static str) -> Value<'static> {
        object("GlobalResourceMaterial", vec![("path", Value::String(path))])
    }

    /// A tint palette reference; `None` is an unset `RootRecord`. Colours are
    /// arbitrary synthetic values.
    fn palette(name: Option<&'static str>) -> Value<'static> {
        let root = match name {
            Some(name) => object(
                "TintPaletteTree",
                vec![(
                    "root",
                    object(
                        "TintPalette",
                        vec![
                            ("name", Value::String(name)),
                            ("entryA", object("TintEntry", vec![("tintColor", object("SRGB8", vec![("r", Value::UInt8(1)), ("g", Value::UInt8(2)), ("b", Value::UInt8(3))]))])),
                        ],
                    ),
                )],
            ),
            None => Value::Null,
        };
        object("TintPaletteRef", vec![("RootRecord", root)])
    }

    fn material_variant(tags: &'static str, path: &'static str, pal: Option<&'static str>) -> Value<'static> {
        object(
            "SMaterialNodeParams",
            vec![("Material", material(path)), ("Palette", palette(pal)), ("Tags", Value::String(tags)), ("materialVariants", Value::Array(vec![]))],
        )
    }

    fn sub_geometry(tags: &'static str, path: &'static str, pal: Option<&'static str>) -> Value<'static> {
        object(
            "SGeometryNodeParams",
            vec![
                ("Tags", Value::String(tags)),
                ("Geometry", object("SGeometryDataParams", vec![("Material", material(path)), ("Palette", palette(pal))])),
            ],
        )
    }

    /// One `SGeometryResourceParams` component Value.
    fn component(subs: Vec<Value<'static>>, variants: Vec<Value<'static>>) -> Value<'static> {
        object(
            "SGeometryResourceParams",
            vec![
                ("Geometry", object("SGeometryNodeParams", vec![("Tags", Value::String("")), ("SubGeometry", Value::Array(subs))])),
                (
                    "Material",
                    object(
                        "SMaterialNodeParams",
                        vec![("Material", material("")), ("Palette", palette(None)), ("Tags", Value::String("")), ("materialVariants", Value::Array(variants))],
                    ),
                ),
            ],
        )
    }

    fn tags(variants: &[mtl::PaintVariant]) -> Vec<&str> {
        variants.iter().map(|v| v.subgeometry_tag.as_str()).collect()
    }

    #[test]
    fn only_a_palette_only_geometry_node_uses_its_geometry_material() {
        let c = component(
            vec![sub_geometry("Plain", "", Some("plain")), sub_geometry("Own", "example/own.mtl", Some("own"))],
            vec![material_variant("Variant", "", Some("variant"))],
        );
        let find = |tag| find_tagged_paint_node(&c, tag).unwrap();
        let geometry_material = || Some("Data/example/base.mtl".into());
        assert_eq!(node_material_path(&find("Plain"), geometry_material).as_deref(), Some("Data/example/base.mtl"));
        assert_eq!(node_material_path(&find("Own"), || panic!("explicit material wins")).as_deref(), Some("Data/example/own.mtl"));
        assert_eq!(node_material_path(&find("Variant"), || panic!("variant keeps its material")), None);
    }

    #[test]
    fn sub_geometry_entries_are_paint_variants() {
        let c = component(
            vec![sub_geometry("", "", None), sub_geometry("HullPaint_Red", "hull/red.mtl", Some("synthetic_red")), sub_geometry("HullPaint_Red", "hull/dup.mtl", None)],
            vec![],
        );
        let variants = paint_variants_from_components(&[c], &HashMap::new(), |_| None);
        assert_eq!(tags(&variants), ["HullPaint_Red"], "untagged and repeated entries are skipped");
        assert_eq!(variants[0].material_path.as_deref(), Some("Data/hull/red.mtl"));
        assert!(variants[0].palette.is_some());
    }

    /// Hulls whose `SubGeometry` is empty keep their paints in
    /// `Material.materialVariants[]`: tag → material, with an optional palette.
    #[test]
    fn material_variants_are_paint_variants() {
        let c = component(
            vec![],
            vec![material_variant("HullPaint_Blue", "hull/blue.mtl", None), material_variant("HullPaint_Gold", "hull/gold.mtl", Some("synthetic_gold"))],
        );
        let variants = paint_variants_from_components(&[c], &HashMap::new(), |_| None);
        assert_eq!(tags(&variants), ["HullPaint_Blue", "HullPaint_Gold"]);
        assert_eq!(variants[0].material_path.as_deref(), Some("Data/hull/blue.mtl"));
        assert!(variants[0].palette.is_none(), "an unset RootRecord is no palette");
        assert!(variants[1].palette.is_some(), "the variant's own palette");
        assert_eq!(variants[1].palette_id.as_deref(), Some("palette/hullpaint_gold"));
    }

    /// The equipped paint's `@Tag` may name a materialVariants entry only.
    #[test]
    fn a_tag_found_only_in_material_variants_resolves() {
        let c = component(vec![], vec![material_variant("HullPaint_Blue", "hull/blue.mtl", Some("synthetic_blue"))]);
        let node = find_tagged_paint_node(&c, "hullpaint_blue").expect("materialVariants entry");
        assert_eq!(node.material_path.as_deref(), Some("hull/blue.mtl"));
        assert!(node.palette_holder.and_then(|h| extract_subgeometry_palette(h, None)).is_some());
    }

    /// A materialVariants entry without its own material keeps the hull's
    /// (palette-only paint).
    #[test]
    fn a_palette_only_material_variant_has_no_material() {
        let c = component(vec![], vec![material_variant("HullPaint_Plain", "", Some("synthetic_plain"))]);
        let variants = paint_variants_from_components(&[c], &HashMap::new(), |_| None);
        assert_eq!(variants[0].material_path, None);
        assert!(variants[0].palette.is_some());
    }

    /// Hulls sharing one geometry carry every sibling's tags; each lists only
    /// the paints its port accepts, and tags no accepted paint selects (a
    /// port-requirement tag) are not variants. No paint port: nothing filtered.
    #[test]
    fn the_paint_port_keeps_only_the_paints_it_accepts() {
        let c = component(
            vec![],
            vec![
                material_variant("HullA_Red", "a_red.mtl", None),
                material_variant("HullB_Red", "b_red.mtl", None),
                material_variant("Family_Blue", "blue.mtl", None),
                material_variant("HullA_Paint", "a.mtl", None),
            ],
        );
        let all = paint_variants_from_components(&[c], &HashMap::new(), |_| None);
        let accepted: std::collections::HashSet<String> = ["hulla_red", "family_blue"].iter().map(|t| t.to_string()).collect();

        let mut kept = all.clone();
        retain_accepted_paints(&mut kept, Some(&accepted));
        assert_eq!(tags(&kept), ["HullA_Red", "Family_Blue"]);

        let mut unfiltered = all.clone();
        retain_accepted_paints(&mut unfiltered, None);
        assert_eq!(unfiltered.len(), 4);
    }

}
