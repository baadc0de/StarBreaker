//! A decomposed package of meshes that no socpak or entity places (the plants and rocks of a biome): they go through
//! the interior export as the brushes of one container.
use starbreaker_common::Progress;
use starbreaker_datacore::database::Database;
use starbreaker_p4k::MappedP4k;

use super::{
    DecomposedExport, ExportOptions, build_interiors_from_payloads_checked,
    check_socpak_decomposed_options, ensure_supported_export_options, scene_input,
    write_decomposed_export_blend,
};
use crate::Error;
use crate::socpak::light_component::LightResolver;
use crate::types::{InteriorMesh, InteriorPayload, SocEntityRef};

/// A mesh file at a position (metres, Z up).
pub struct PlacedMesh {
    pub mesh: String,
    /// `None`: the mesh's own.
    pub material: Option<String>,
    pub position: [f32; 3],
}

/// Write a package of loose meshes. The level-zero GLB material mode keeps only slots used by each mesh.
pub fn placed_meshes_to_decomposed(
    db: &Database,
    p4k: &MappedP4k,
    meshes: &[PlacedMesh],
    export_name: &str,
    opts: &ExportOptions,
    used_materials_only: bool,
) -> Result<DecomposedExport, Error> {
    placed_meshes_to_decomposed_with_progress(
        db,
        p4k,
        meshes,
        export_name,
        opts,
        used_materials_only,
        None,
    )
}

/// Write a loose-mesh package with cooperative cancellation during assembly and export.
pub fn placed_meshes_to_decomposed_with_progress(
    db: &Database,
    p4k: &MappedP4k,
    meshes: &[PlacedMesh],
    export_name: &str,
    opts: &ExportOptions,
    used_materials_only: bool,
    progress: Option<&Progress>,
) -> Result<DecomposedExport, Error> {
    check_socpak_decomposed_options(opts)?;
    ensure_supported_export_options(opts)?;
    if used_materials_only && (opts.format != super::ExportFormat::Glb || opts.lod_level != 0) {
        return Err(Error::Other(
            "used-material export requires GLB at LOD 0".into(),
        ));
    }
    let container = InteriorPayload {
        name: export_name.to_owned(),
        instance_path: Vec::new(),
        parent_entity_name: None,
        parent_node_name: None,
        meshes: meshes.iter().map(brush).collect(),
        lights: Vec::new(),
        environment_probes: Vec::new(),
        fog_volumes: Vec::new(),
        room_volumes: Vec::new(),
        audio: Default::default(),
        projectors: Vec::new(),
        projector_refusals: Vec::new(),
        container_transform: glam::Mat4::IDENTITY.to_cols_array_2d(),
        tint_palette_names: Vec::new(),
    };
    let assembly = progress.map(|p| p.sub(0.0, 0.3));
    let mut interiors = build_interiors_from_payloads_checked(
        db,
        p4k,
        &[container],
        opts.include_lights,
        opts.lod_level,
        &mut LightResolver::new(db),
        None,
        assembly.as_ref(),
    )?;
    interiors.used_materials_only = used_materials_only;
    let input = scene_input(export_name, interiors, Vec::new(), Vec::new());
    let export = progress.map(|p| p.sub(0.3, 1.0));
    write_decomposed_export_blend(db, p4k, input, opts, export.as_ref(), None, None, None)
}

fn brush(placed: &PlacedMesh) -> InteriorMesh {
    InteriorMesh {
        cgf_path: placed.mesh.clone(),
        material_path: placed.material.clone(),
        transform: glam::Mat4::from_translation(placed.position.into()).to_cols_array_2d(),
        entity_class_guid: None,
        entity_class_name: None,
        tint_palette_name: None,
        ui_canvas_guid: None,
        ui_location_loc_key: None,
        entity: SocEntityRef::default(),
        brush_key: None,
    }
}
