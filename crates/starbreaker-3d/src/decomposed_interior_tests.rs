//! Exercise interior placement mesh and sidecar selection through the package writer.
use super::*;
use crate::pipeline::InteriorContainerData;
use crate::types::{InteriorPlacement, SubMesh};

use super::texture_container_tests::fixture;

fn interior_export(
    format: ExportFormat,
    second: (&[&str], Option<usize>, bool),
    paths: Option<&HashSet<String>>,
) -> DecomposedExport {
    let fixture = fixture::archive();
    let bytes = starbreaker_datacore::dcb_builder::DcbBuilder::new().build();
    let db = Database::from_bytes(&bytes).unwrap();
    let mut mesh = tests::sample_mesh(
        (0..3)
            .map(|id| SubMesh {
                zone: None,
                material_name: None,
                material_id: id,
                source_material_id: Some(id),
                first_index: id * 3,
                num_indices: 3,
                first_vertex: id * 3,
                num_vertices: 3,
                node_parent_index: 0,
            })
            .collect(),
    );
    mesh.positions = (0..3)
        .flat_map(|i| {
            let x = i as f32 * 2.0;
            [[x, 0.0, 0.0], [x + 1.0, 0.0, 0.0], [x, 1.0, 0.0]]
        })
        .collect();
    let entries = ["first", "second"].map(|name| InteriorCgfEntry {
        animation_controller: None,
        cgf_path: "Data/Test/shared.cgf".into(),
        material_path: Some(format!("Data/Test/{name}.mtl")),
        name: name.into(),
    });
    let transform = glam::Mat4::IDENTITY.to_cols_array_2d();
    let placements = (0..entries.len())
        .map(|mesh_index| InteriorPlacement {
            mesh_index,
            transform,
            palette: None,
            ui_bindings: vec![],
            identity: Default::default(),
        })
        .collect();
    let input = DecomposedInput {
        entity_name: "synthetic".into(),
        geometry_path: String::new(),
        material_path: String::new(),
        root_mesh: Mesh::empty(),
        root_materials: None,
        root_nmc: None,
        root_palette: None,
        assembly_kind: None,
        weapon_assembly: None,
        weapon_assembly_diagnostics: None,
        available_palettes: vec![],
        root_bones: vec![],
        animation_sources: vec![],
        root_animation_controller: None,
        children: vec![],
        paint_variants: vec![],
        child_looks: Vec::new(),
        animations: vec![],
        physics_grid: None,
        inventory_containers: vec![],
        root_item: Default::default(),
        landing: None,
        interiors: LoadedInteriors {
            used_materials_only: false,
            unique_cgfs: Vec::from(entries),
            promoted: vec![],
            containers: vec![InteriorContainerData {
                name: "container".into(),
                parent_entity_name: None,
                parent_node_name: None,
                container_transform: transform,
                placements,
                lights: vec![],
                environment_probes: vec![],
                fog_volumes: vec![],
                room_volumes: vec![],
                audio: Default::default(),
                projectors: vec![],
                projector_refusals: vec![],
                palette: None,
                proximity_sensors: vec![],
                inventory_containers: vec![],
                entities: vec![],
                lifts: vec![],
                loading_platforms: vec![],
            }],
        },
    };
    let opts = ExportOptions {
        format,
        shader_graphs: false,
        material_mode: MaterialMode::Colors,
        ..Default::default()
    };
    write_decomposed_export(
        &db,
        &fixture.p4k,
        input,
        &opts,
        None,
        paths,
        None,
        PngCache::new(),
        RoughnessCache::new(),
        HashMap::new(),
        &mut |entry| {
            let (names, hidden, multi) = if entry.name == "first" {
                (&["a", "b", "c"][..], None, true)
            } else {
                second
            };
            let mut materials = MtlFile {
                materials: names
                    .iter()
                    .enumerate()
                    .map(|(slot, name)| {
                        let mut material = tests::sample_submaterial();
                        material.name = (*name).into();
                        material.is_nodraw = hidden == Some(slot);
                        material.layers.clear();
                        material.texture_slots.clear();
                        material
                    })
                    .collect(),
                source_path: entry.material_path.clone(),
                paint_override: None,
                material_set: crate::mtl::MaterialSetAuthoredData {
                    sub_materials: multi,
                    ..Default::default()
                },
            };
            let mut mesh = mesh.clone();
            crate::material_slots::resolve_material_slots(&mut mesh, &mut materials, || {
                panic!("valid test slots")
            })
            .unwrap();
            Some((mesh, Some(materials), None))
        },
    )
    .unwrap()
}

fn placement_assets(export: &DecomposedExport) -> Vec<(String, String)> {
    let scene = export
        .files
        .iter()
        .find(|f| f.relative_path.ends_with("/scene.json"))
        .unwrap();
    let scene: serde_json::Value = serde_json::from_slice(&scene.bytes).unwrap();
    scene["interiors"][0]["placements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["mesh_asset"].as_str().unwrap().into(),
                p["material_sidecar"].as_str().unwrap().into(),
            )
        })
        .collect()
}

fn glb_slots(export: &DecomposedExport, mesh: &str) -> Vec<u64> {
    let bytes = &export
        .files
        .iter()
        .find(|f| f.relative_path == mesh)
        .unwrap()
        .bytes;
    let length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let json: serde_json::Value = serde_json::from_slice(&bytes[20..20 + length]).unwrap();
    json["meshes"].as_array().unwrap().iter().flat_map(|m| m["primitives"].as_array().unwrap()).map(|p| {
        let material = p["material"].as_u64().unwrap() as usize;
        json["materials"][material]["extras"]["semantic"]["material_set_identity"]["submaterial_index"].as_u64().unwrap()
    }).collect()
}

#[test]
fn interior_glb_hidden_slot_uses_its_own_mesh() {
    let export = interior_export(ExportFormat::Glb, (&["a", "b", "c"], Some(0), true), None);
    let placements = placement_assets(&export);
    assert_ne!(placements[0].0, placements[1].0);
    assert_eq!(glb_slots(&export, &placements[0].0), [0, 1, 2]);
    assert_eq!(glb_slots(&export, &placements[1].0), [0, 1]);
}

#[test]
fn interior_glb_single_material_uses_its_own_mesh() {
    let export = interior_export(ExportFormat::Glb, (&["single"], None, false), None);
    let placements = placement_assets(&export);
    assert_ne!(placements[0].0, placements[1].0);
    assert!(
        glb_slots(&export, &placements[1].0)
            .iter()
            .all(|slot| *slot == 0)
    );
}

#[test]
fn interior_glb_equal_slots_share_unless_a_name_resolves_to_another_slot() {
    for (names, shared) in [
        (["a", "b", "c"], true),
        (["a", "renamed", "c"], true),
        (["b", "a", "c"], false),
    ] {
        let export = interior_export(ExportFormat::Glb, (&names, None, true), None);
        let placements = placement_assets(&export);
        assert_ne!(placements[0].1, placements[1].1);
        assert_eq!(placements[0].0 == placements[1].0, shared, "{names:?}");
    }
}

#[test]
fn interior_blend_placeholder_paths_follow_slot_names_visibility_and_ordinals() {
    for (second, shared) in [
        ((&["a", "b", "c"][..], None, true), true),
        ((&["a", "renamed", "c"][..], None, true), false),
        ((&["a", "b", "c"][..], Some(0), true), false),
        ((&["single"][..], None, false), false),
    ] {
        let export = interior_export(ExportFormat::Blend, second, None);
        let placements = placement_assets(&export);
        assert_eq!(placements[0].0 == placements[1].0, shared, "{second:?}");
        let repeat = interior_export(ExportFormat::Blend, second, None);
        assert_eq!(placements, placement_assets(&repeat));
    }
}

#[test]
fn interior_existing_base_mesh_is_unproven_for_conflicting_layouts() {
    let shape = (&["single"][..], None, false);
    let baseline = interior_export(ExportFormat::Glb, (&["a", "b", "c"], None, true), None);
    let paths = baseline
        .files
        .iter()
        .map(|file| file.relative_path.to_ascii_lowercase())
        .collect();
    let export = interior_export(ExportFormat::Glb, shape, Some(&paths));
    let placements = placement_assets(&export);
    assert_ne!(placements[0].0, placements[1].0);
    assert_eq!(glb_slots(&export, &placements[0].0), [0, 1, 2]);
}
