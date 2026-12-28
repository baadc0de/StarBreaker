//! End-to-end synthetic decomposed exports of textures, assemblies and fragment sounds.
use super::*;

#[test]
fn final_decomposed_export_classifies_dds_as_reusable_textures() {
    let fixture = archive();
    let data = starbreaker_datacore::dcb_builder::DcbBuilder::new().build();
    let db = Database::from_bytes(&data).unwrap();
    let mut sub = super::super::tests::sample_submaterial();
    sub.shader = "Illum".into();
    sub.layers.clear();
    sub.texture_slots.clear();
    sub.diffuse_tex = Some("Data/Test/synthetic_ddna.tif".into());
    sub.normal_tex = sub.diffuse_tex.clone();
    let mut mesh = super::super::tests::sample_mesh(vec![crate::types::SubMesh { zone: None,
        material_name: Some(sub.name.clone()),
        material_id: 0,
        source_material_id: None,
        first_index: 0,
        num_indices: 3,
        first_vertex: 0,
        num_vertices: 3,
        node_parent_index: 0,
    }]);
    mesh.positions = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    let material = MtlFile {
        materials: vec![sub],
        source_path: None,
        paint_override: None,
        material_set: Default::default(),
    };
    let input = DecomposedInput {
        entity_name: "synthetic".into(),
        geometry_path: "Data/Test/synthetic.cgf".into(),
        material_path: "Data/Test/synthetic.mtl".into(),
        assembly_kind: None,
        weapon_assembly: None,
        weapon_assembly_diagnostics: None,
        root_mesh: mesh,
        root_materials: Some(material),
        root_nmc: None,
        root_palette: None,
        available_palettes: vec![],
        root_bones: vec![],
        animation_sources: vec![],
        root_animation_controller: None,
        children: vec![],
        interiors: LoadedInteriors::default(),
        paint_variants: vec![],
        child_looks: Vec::new(),
        animations: vec![],
        physics_grid: None,
        inventory_containers: Vec::new(),
        root_item: serde_json::Map::new(),
        landing: None,
    };
    let opts = ExportOptions {
        kind: crate::ExportKind::Decomposed,
        texture_container: TextureContainer::Dds,
        texture_mip: 0,
        material_mode: MaterialMode::Textures,
        ..Default::default()
    };
    let export = write_decomposed_export(
        &db,
        &fixture.p4k,
        input,
        &opts,
        None,
        None,
        None,
        PngCache::new(),
        RoughnessCache::new(),
        HashMap::new(),
        &mut |_| panic!("no interiors in synthetic fixture"),
    )
    .unwrap();
    let textures: Vec<_> = export
        .files
        .iter()
        .filter(|f| f.relative_path.ends_with(".dds"))
        .collect();
    assert!(!textures.is_empty(), "fixture must write DDS assets");
    for file in textures {
        assert_eq!(
            file.kind,
            ExportedFileKind::TextureAsset,
            "{}",
            file.relative_path
        );
        assert!(file.kind.is_reusable_asset());
    }
}

#[path = "decomposed_assembly_fixture.rs"]
mod assembly_fixture;

#[test]
fn weapon_assembly_entry_skips_bundled_texture_loading_for_root_and_attachment() {
    // A dedicated worker also runs nested Rayon prewarm jobs, isolating the
    // thread-local observation from other concurrently running unit tests.
    rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .unwrap()
        .install(|| {
            use crate::pipeline::{BUNDLED_TEXTURE_LOADS, assemble_glb_with_loadout};
            let mesh = assembly_fixture::mesh_bytes();
            assert_eq!(crate::parse_skin(&mesh).unwrap().positions.len(), 3);
            let material = crate::test_xml::encode(
                r#"<Material Name="synthetic" Shader="Illum">
            <Textures><Texture Map="Diffuse" File="Data/Test/synthetic_ddna.tif"/>
            <Texture Map="Bumpmap" File="Data/Test/synthetic_ddna.tif"/></Textures>
            </Material>"#,
            );
            let fixture = fixture::archive_with_extra(vec![
                ("Data\\Test\\synthetic.cgf", mesh.clone()),
                ("Data\\Test\\synthetic.cgfm", mesh),
                ("Data\\Test\\synthetic.mtl", material),
            ]);
            let bytes = assembly_fixture::database_bytes();
            let db = Database::from_bytes(&bytes).unwrap();
            let root = db.records()[0];
            let child = db.records()[1];
            let mut tree = starbreaker_datacore::loadout::LoadoutTree {
                root: assembly_fixture::node(root, "synthetic_fps_weapon"),
            };
            tree.root
                .children
                .push(assembly_fixture::node(child, "synthetic_attachment"));
            let opts = ExportOptions {
                kind: crate::ExportKind::Decomposed,
                texture_container: TextureContainer::Dds,
                texture_mip: 0,
                lod_level: 0,
                include_interior: false,
                include_lights: false,
                ..Default::default()
            };
            let run = |opts: &ExportOptions| {
                BUNDLED_TEXTURE_LOADS.set(0);
                let package = assemble_glb_with_loadout(&db, &fixture.p4k, &root, &tree, opts)
                    .unwrap()
                    .decomposed
                    .unwrap();
                let count = BUNDLED_TEXTURE_LOADS.get();
                (package, count)
            };
            let (dds, loads) = run(&opts);
            assert!(dds.files.iter().any(|f| f.relative_path.ends_with(".dds")));
            assert_eq!(loads, 0, "DDS assembly must not run the bundled PNG loader");
            let png_opts = ExportOptions {
                texture_container: TextureContainer::Png,
                ..opts
            };
            let (png, loads) = run(&png_opts);
            assert!(
                loads >= 2,
                "PNG still loads root and attachment textures: {loads}"
            );
            assert!(png.files.iter().any(|f| f.relative_path.ends_with(".png")));
            assert!(!png.files.iter().any(|f| f.relative_path.ends_with(".dds")));
            let scene = png
                .files
                .iter()
                .find(|f| f.relative_path.ends_with("scene.json"))
                .unwrap();
            assert!(
                std::str::from_utf8(&scene.bytes)
                    .unwrap()
                    .contains("synthetic_attachment")
            );
        });
}

#[test]
fn a_promoted_interior_child_is_loaded_without_its_textures() {
    // The writer never reads them (a door's DDS files come from the archive through its sidecar), and each placement
    // would carry its own copy to the end of the export. One thread, as above.
    rayon::ThreadPoolBuilder::new().num_threads(1).build().unwrap().install(|| {
        use crate::pipeline::{BUNDLED_TEXTURE_LOADS, InteriorContainerData, extract_animated_interior_children};
        let mesh = assembly_fixture::mesh_bytes();
        let material = crate::test_xml::encode(
            r#"<Material Name="synthetic" Shader="Illum">
            <Textures><Texture Map="Diffuse" File="Data/Test/synthetic_ddna.tif"/>
            <Texture Map="Bumpmap" File="Data/Test/synthetic_ddna.tif"/></Textures>
            </Material>"#,
        );
        let fixture = fixture::archive_with_extra(vec![
            ("Data\\Test\\door.cga", mesh.clone()),
            ("Data\\Test\\door.cgam", mesh),
            ("Data\\Test\\door.chrparams", Vec::new()),
            ("Data\\Test\\synthetic.mtl", material),
        ]);
        let data = assembly_fixture::database_bytes();
        let db = Database::from_bytes(&data).unwrap();
        let identity = glam::Mat4::IDENTITY.to_cols_array_2d();
        let placement = || crate::types::InteriorPlacement {
            mesh_index: 0,
            transform: identity,
            palette: None,
            ui_bindings: Vec::new(),
            identity: Default::default(),
        };
        let load = |material_mode: MaterialMode| {
            let mut interiors = LoadedInteriors::default();
            interiors.unique_cgfs.push(InteriorCgfEntry {
                animation_controller: None,
                cgf_path: "Test/door.cga".into(),
                material_path: Some("Test/synthetic.mtl".into()),
                name: "door".into(),
            });
            interiors.containers.push(InteriorContainerData {
                name: "container".into(),
                parent_entity_name: None,
                parent_node_name: None,
                container_transform: identity,
                placements: vec![placement(), placement()],
                lights: Vec::new(),
                room_volumes: Vec::new(),
                audio: Default::default(),
                environment_probes: Vec::new(),
                fog_volumes: Vec::new(),
                projectors: Vec::new(),
                projector_refusals: Vec::new(),
                palette: None,
                proximity_sensors: Vec::new(),
                inventory_containers: Vec::new(),
                entities: Vec::new(),
                lifts: Vec::new(),
                loading_platforms: Vec::new(),
            });
            let opts = ExportOptions {
                kind: crate::ExportKind::Decomposed,
                texture_container: TextureContainer::Dds,
                texture_mip: 0,
                lod_level: 0,
                material_mode,
                ..Default::default()
            };
            BUNDLED_TEXTURE_LOADS.set(0);
            let children = extract_animated_interior_children(&db, &fixture.p4k, &mut interiors, &opts, None).unwrap();
            assert!(interiors.containers[0].placements.is_empty(), "both placements became children");
            (children, BUNDLED_TEXTURE_LOADS.get())
        };
        for mode in [MaterialMode::Textures, MaterialMode::All, MaterialMode::Colors] {
            let (children, loads) = load(mode);
            assert_eq!(children.len(), 2);
            assert!(children.iter().all(|c| c.textures.is_none() && c.materials.is_some()), "{mode:?}");
            assert_eq!(loads, 0, "{mode:?}");
        }
    });
}

#[test]
fn sound_only_fragment_is_exported_without_an_animation_sidecar() {
    let fixture = archive_with_extra(vec![
        (r"Data\Animations\Mannequin\ADB\synthetic.adb", crate::test_xml::encode(r#"
            <AnimDB><FragmentList><Gear>
                <Fragment FragTags="Deploy">
                    <AnimLayer><Animation name=""/></AnimLayer>
                    <ProcLayer>
                        <Blend ExitTime="0.5"/>
                        <Procedural type="PlaySound">
                            <ProceduralParams><StartTrigger value="fixture_gear"/><AttachmentJoint value="leg"/></ProceduralParams>
                        </Procedural>
                        <Blend ExitTime="1.25"/><Procedural/>
                    </ProcLayer>
                </Fragment>
                <Fragment FragTags="Retract">
                    <AnimLayer><Animation name="missing"/></AnimLayer>
                    <ProcLayer><Procedural type="Audio"><ProceduralParams><StartTrigger value="fixture_missing"/></ProceduralParams></Procedural></ProcLayer>
                </Fragment>
                <Fragment FragTags="Idle"/>
            </Gear></FragmentList></AnimDB>
        "#)),
        (r"Data\Animations\Mannequin\ADB\synthetic.xml", crate::test_xml::encode(r#"
            <ControllerDef><FragmentDefs><Gear scopes="Leg"/></FragmentDefs>
            <ScopeDefs><Leg context="Leg"/></ScopeDefs></ControllerDef>
        "#)),
    ]);
    let data = starbreaker_datacore::dcb_builder::DcbBuilder::new().build();
    let db = Database::from_bytes(&data).unwrap();
    let mut mesh = super::super::tests::sample_mesh(vec![crate::types::SubMesh {
        zone: None,
        material_name: None,
        material_id: 0,
        source_material_id: None,
        first_index: 0,
        num_indices: 3,
        first_vertex: 0,
        num_vertices: 3,
        node_parent_index: 0,
    }]);
    mesh.positions = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    let input = DecomposedInput {
        entity_name: "synthetic".into(),
        geometry_path: "Data/Test/synthetic.cgf".into(),
        material_path: String::new(),
        assembly_kind: None,
        weapon_assembly: None,
        weapon_assembly_diagnostics: None,
        root_mesh: mesh,
        root_materials: None,
        root_nmc: None,
        root_palette: None,
        available_palettes: vec![],
        root_bones: vec![],
        animation_sources: vec![],
        root_animation_controller: Some(crate::animation::AnimationControllerSource {
            animation_database: "synthetic.adb".into(),
            animation_controller: "synthetic.xml".into(),
            ..Default::default()
        }),
        children: vec![],
        interiors: LoadedInteriors::default(),
        paint_variants: vec![],
        child_looks: vec![],
        animations: vec![],
        physics_grid: None,
        inventory_containers: vec![],
        root_item: serde_json::Map::new(),
        landing: None,
    };
    let opts = ExportOptions { kind: crate::ExportKind::Decomposed, include_animations: true, ..Default::default() };
    let export = write_decomposed_export(
        &db, &fixture.p4k, input, &opts, None, None, None,
        PngCache::new(), RoughnessCache::new(), HashMap::new(),
        &mut |_| panic!("no interiors in synthetic fixture"),
    ).unwrap();
    let scene = export.files.iter().find(|f| f.relative_path.ends_with("/scene.json")).unwrap();
    let scene: serde_json::Value = serde_json::from_slice(&scene.bytes).unwrap();
    let root = &scene["root_entity"];
    assert!(root.get("animations").is_none());
    let fragments = root["fragments"].as_array().expect("sound-only options in scene.json");
    assert_eq!(fragments.len(), 1);
    let fragment = &fragments[0];
    assert_eq!(fragment["fragment"], "Gear");
    assert_eq!(fragment["frag_tags"], serde_json::json!(["Deploy"]));
    assert_eq!(fragment["scopes"], serde_json::json!(["Leg"]));
    assert_eq!(fragment["animations"], serde_json::json!([]));
    let sound = &fragment["procedurals"][0];
    assert_eq!(sound["params"]["StartTrigger"], "fixture_gear");
    assert_eq!(sound["params"]["AttachmentJoint"], "leg");
    assert_eq!(sound["time"], 0.5);
    assert_eq!(sound["end"], 1.75);
}
