//! Write sparse per-paint sidecar and palette overrides for attached parts.
//! [`PartLookWriter::write`] compares each look with the consumer's default.

use super::*;
use crate::pipeline::part_look::PartLooks;

pub(super) struct PartLookWriter<'a> {
    pub files: &'a mut OutputFiles,
    pub p4k: &'a MappedP4k,
    pub png_cache: &'a mut PngCache,
    pub texture_cache: &'a mut HashMap<(String, TextureFlavor, TextureContainer), String>,
    pub ddna_status_cache:
        &'a mut HashMap<String, (Option<TextureExportRef>, TextureDerivationStatus)>,
    pub roughness_cache: &'a mut RoughnessCache,
    pub palette_records: &'a mut BTreeMap<String, PaletteRecord>,
    pub palettes_manifest_path: &'a str,
    pub existing_asset_paths: Option<&'a HashSet<String>>,
    pub mtl_cache: &'a mut MtlCache,
    pub shader_graphs: Option<&'a mut crate::shader_graph::ShaderGraphs>,
    pub paint_drawn: &'a crate::paint_drawn::PaintDrawnIds,
    pub opts: &'a ExportOptions,
}

impl PartLookWriter<'_> {
    pub(super) fn write(
        &mut self,
        child: &crate::types::EntityPayload,
        part: &PartLooks,
        material_sidecar: Option<&str>,
        root_sidecar: Option<&str>,
        paints: &[serde_json::Value],
    ) -> Vec<serde_json::Value> {
        part.paints.iter().filter_map(|paint| {
            let root = &paints[paint.tag_index];
            let tag = root["subgeometry_tag"].as_str().expect("paint has a tag");
            let root_palette = root["palette_id"].as_str().and_then(|id| self.palette_records.get(id));
            let palette = if part.follows_root { root_palette.map(|r| &r.palette) } else { child.palette.as_ref() };
            let general_sidecar = if part.follows_root && material_sidecar.is_some() && material_sidecar == root_sidecar {
                root["exterior_material_sidecar"].as_str().or(material_sidecar)
            } else { material_sidecar };
            let alternate_sidecar = if let Some(materials) = paint.materials.as_deref() {
                let path = paint.look.material.as_deref().expect("alternate material has its source path");
                let sidecar = if self.opts.ui_only_files {
                    projected_material_sidecar_path(self.p4k, materials, path, &child.geometry_path,
                        &child.entity_name, self.opts.texture_mip, self.mtl_cache)
                } else {
                    let (_, indices) = sidecar_material_view(Some(materials), self.opts.include_nodraw, self.paint_drawn.for_materials(Some(materials)));
                    write_material_sidecar(self.files, self.p4k, self.png_cache, self.texture_cache,
                        self.ddna_status_cache, self.roughness_cache, self.palettes_manifest_path, &child.entity_name,
                        &child.geometry_path, path, materials, &indices, self.opts.texture_mip, self.existing_asset_paths,
                        self.mtl_cache, self.opts.texture_container, self.shader_graphs.as_deref_mut(), self.opts.reuse_existing_sidecars)
                };
                Some(normalize_material_source_for_manifest(self.p4k, &sidecar))
            } else { None };
            let sidecar = alternate_sidecar.as_deref().or(material_sidecar);
            if same_palette(paint.look.palette.as_ref(), palette) && sidecar == general_sidecar {
                return None;
            }
            let Some(sidecar) = sidecar else {
                log::warn!("paint {tag:?} for {} has no material sidecar", child.entity_name);
                return None;
            };
            let palette_id = paint.look.palette.as_ref().map(|palette| register_palette(self.palette_records, palette));
            Some(serde_json::json!({"subgeometry_tag": tag, "palette_id": palette_id, "material_sidecar": sidecar}))
        }).collect()
    }
}

fn same_palette(a: Option<&TintPalette>, b: Option<&TintPalette>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            a.primary == b.primary
                && a.secondary == b.secondary
                && a.tertiary == b.tertiary
                && a.glass == b.glass
                && a.finish == b.finish
                && a.decal_texture == b.decal_texture
                && (a.decal_color_r, a.decal_color_g, a.decal_color_b)
                    == (b.decal_color_r, b.decal_color_g, b.decal_color_b)
        }
        _ => false,
    }
}
