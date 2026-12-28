//! Write sparse per-paint sidecar and palette overrides for attached parts.
//! [`PartLookWriter::write`] compares each look with the consumer's default.

use super::*;
use crate::pipeline::part_look::{PartLooks, same_path};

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
        variants: &[crate::mtl::PaintVariant],
    ) -> Vec<serde_json::Value> {
        part.paints.iter().filter_map(|paint| {
            let root = &paints[paint.tag_index];
            let tag = root["subgeometry_tag"].as_str().expect("paint has a tag");
            let paint_palette = root["palette_id"].as_str();
            let default_palette = child.palette.as_ref().map(palette_id);
            let general_palette = if part.follows_root {
                paint_palette
            } else {
                default_palette.as_deref()
            };
            let shares_paint = part.follows_root && paint.look.from_host;
            let authored_palette = paint.look.palette.as_ref().map(palette_id);
            let selected_palette = if shares_paint { paint_palette } else { authored_palette.as_deref() };
            let default_material = child.materials.as_ref();
            let general_material = if part.follows_root && material_sidecar.is_some() && material_sidecar == root_sidecar
                && root["exterior_material_sidecar"].is_string()
            {
                variants[paint.tag_index].materials.as_ref()
            } else {
                default_material
            };
            let selected_material = paint.materials.as_deref().or(default_material);
            let files_match = match (selected_material, general_material) {
                (Some(a), Some(b)) => std::ptr::eq(a, b) || a.source_path.as_deref()
                    .zip(b.source_path.as_deref()).is_some_and(|(a, b)| same_path(a, b)),
                (None, None) => true,
                _ => false,
            };
            if selected_palette == general_palette && files_match {
                return None;
            }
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
            let Some(sidecar) = sidecar else {
                log::warn!("paint {tag:?} for {} has no material sidecar", child.entity_name);
                return None;
            };
            if !shares_paint && let Some(palette) = paint.look.palette.as_ref() {
                register_palette(self.palette_records, palette);
            }
            Some(serde_json::json!({"subgeometry_tag": tag, "palette_id": selected_palette, "material_sidecar": sidecar}))
        }).collect()
    }
}
