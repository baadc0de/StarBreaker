//! Tests for `item_surface`: the table, the rule on synthetic colliders and materials, and boxes of the game.
use super::*;
use crate::test_xml::encode;

/// Synthetic names, but for the default row's, which the engine fixes.
const TABLE: &str = r#"<SurfaceTypes>
  <FXGroups><FXGroup name="tin" /><FXGroup name="felt" /></FXGroups>
  <SurfaceType name="Tin_Dense" fxGroup="tin"><Physics friction="1" /></SurfaceType>
  <SurfaceType name="felt_soft" fxGroup="felt" />
  <SurfaceType name="no_group" />
  <SurfaceType name="mat_default" fxGroup="plain"><Physics friction="1" /></SurfaceType>
</SurfaceTypes>"#;

fn types() -> SurfaceTypes {
    parse_surface_types(TABLE.as_bytes()).unwrap()
}

/// A multi-material of submaterials with these (shader, surface type) pairs, read as the exporter reads one.
fn multi(submaterials: &[(&str, &str)]) -> MtlFile {
    let list: String = submaterials
        .iter()
        .map(|(shader, surface)| format!(r#"<Material Name="m" Shader="{shader}" SurfaceType="{surface}"/>"#))
        .collect();
    parse_mtl(&encode(&format!("<Material><SubMaterials>{list}</SubMaterials></Material>"))).unwrap()
}

fn collider(part: u16, surface: Option<u32>, geometry: PhysicsGeometry) -> PhysicsEntry {
    PhysicsEntry { node: None, part, surface, geometry }
}

fn sphere(surface: u32) -> PhysicsEntry {
    collider(1, Some(surface), PhysicsGeometry::Sphere { center: [0.0; 3], radius: 1.0 })
}

fn trimesh(surface: Option<u32>, material_ids: &[u8]) -> PhysicsEntry {
    let geometry = PhysicsGeometry::Trimesh {
        vertices: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        triangles: vec![[0, 1, 2]; material_ids.len()],
        material_ids: material_ids.to_vec(),
    };
    collider(1, surface, geometry)
}

/// The surface type and group of these colliders with this material.
fn surface(entries: &[PhysicsEntry], materials: &MtlFile) -> Option<(String, String)> {
    item_surface(entries, materials, &types()).map(|s| (s.surface_type, s.fx_group))
}

fn named(surface_type: &str, fx_group: &str) -> Option<(String, String)> {
    Some((surface_type.into(), fx_group.into()))
}

#[test]
fn the_table_reads_as_text_and_as_cryxmlb_in_any_case() {
    for table in [types(), parse_surface_types(&encode(TABLE)).unwrap()] {
        assert_eq!(table.rows.len(), 3, "the row without a group is no surface type");
        let tin = ItemSurface { surface_type: "Tin_Dense".into(), fx_group: "tin".into() };
        assert_eq!(*table.get("tin_dense"), tin);
        assert_eq!(*table.get("TIN_DENSE"), tin);
        assert_eq!(table.get("").fx_group, "plain");
        assert_eq!(table.get("no_group").fx_group, "plain");
    }
    assert!(parse_surface_types(b"<SurfaceTypes><SurfaceType name=\"tin\" fxGroup=\"tin\"/></SurfaceTypes>").is_err(), "no default row");
    assert!(parse_surface_types(b"<SurfaceTypes><SurfaceType name=").is_err());
}

/// The cargo boxes' case: the colliders name a `NoDraw` proxy, whose surface no drawn submaterial has.
#[test]
fn a_nodraw_submaterial_gives_the_surface() {
    let materials = multi(&[("NoDraw", "tin_dense"), ("Illum", "felt_soft"), ("Illum", "felt_soft")]);
    assert_eq!(surface(&[sphere(0), sphere(0)], &materials), named("Tin_Dense", "tin"));
}

#[test]
fn the_surface_of_most_colliders_wins_and_the_lowest_index_a_tie() {
    let materials = multi(&[("NoDraw", "felt_soft"), ("Illum", "tin_dense"), ("Illum", "TIN_DENSE")]);
    // Two submaterials of one surface type are one surface.
    assert_eq!(surface(&[sphere(0), sphere(0), sphere(1), sphere(2), sphere(2)], &materials), named("Tin_Dense", "tin"));
    // Two against two, in both orders.
    assert_eq!(surface(&[sphere(2), sphere(1), sphere(0), sphere(0)], &materials), named("felt_soft", "felt"));
    assert_eq!(surface(&[sphere(0), sphere(0), sphere(1), sphere(2)], &materials), named("felt_soft", "felt"));
}

/// A trimesh is one collider, however many triangles it has.
#[test]
fn a_trimesh_votes_once_for_the_surface_of_most_of_its_triangles() {
    let materials = multi(&[("NoDraw", "felt_soft"), ("Illum", "tin_dense")]);
    let mesh = trimesh(Some(0), &[1, 1, 0, 255, 255, 255]);
    assert_eq!(surface(std::slice::from_ref(&mesh), &materials), named("Tin_Dense", "tin"), "its triangles, not its header");
    assert_eq!(surface(&[mesh, sphere(0), sphere(0)], &materials), named("felt_soft", "felt"));
    assert_eq!(surface(&[trimesh(Some(1), &[0, 1])], &materials), named("felt_soft", "felt"), "a tie within the mesh");
    assert_eq!(surface(&[trimesh(Some(1), &[255, 255])], &materials), named("Tin_Dense", "tin"), "no triangle has one");
}

#[test]
fn an_empty_unknown_or_missing_surface_type_is_the_default_one() {
    let materials = multi(&[("Illum", ""), ("Illum", "synthetic_unknown")]);
    for index in [0, 1, 2, 200] {
        assert_eq!(surface(&[sphere(index)], &materials), named("mat_default", "plain"), "index {index}");
    }
}

#[test]
fn a_material_without_submaterials_is_the_surface_of_every_index() {
    let materials = parse_mtl(&encode(r#"<Material Shader="Illum" SurfaceType="felt_soft"/>"#)).unwrap();
    assert_eq!(surface(&[sphere(0)], &materials), named("felt_soft", "felt"));
    assert_eq!(surface(&[sphere(4), trimesh(None, &[7])], &materials), named("felt_soft", "felt"));
}

#[test]
fn filtered_and_damage_physics_have_no_vote() {
    let materials = multi(&[("NoDraw", "tin_dense"), ("Illum", "felt_soft")]);
    let filtered = collider(0, Some(1), PhysicsGeometry::Sphere { center: [0.0; 3], radius: 1.0 });
    let damage = collider(1, None, PhysicsGeometry::DamageMesh { bytes: 8 });
    let sdf = collider(1, None, PhysicsGeometry::Sdf { bytes: 8 });
    let others = [filtered.clone(), filtered, damage, sdf];
    assert_eq!(surface(&others, &materials), None, "no ordinary collider");
    assert_eq!(surface(&[&others[..], &[sphere(0)]].concat(), &materials), named("Tin_Dense", "tin"));
}

#[test]
fn without_a_collider_a_surface_index_or_a_material_it_is_unknown() {
    let materials = multi(&[("NoDraw", "tin_dense")]);
    assert_eq!(surface(&[], &materials), None);
    let unnamed = collider(1, None, PhysicsGeometry::Sphere { center: [0.0; 3], radius: 1.0 });
    assert_eq!(surface(&[unnamed, trimesh(None, &[255])], &materials), None);
    assert_eq!(surface(&[sphere(0)], &multi(&[])), None);
}

#[test]
fn a_character_definition_has_no_colliders_of_its_own() {
    assert!(geometry_physics(&encode("<CharacterDefinition/>")).unwrap().is_empty());
    assert!(geometry_physics(b"synthetic, not a chunk file").is_err());
}

#[test]
fn only_an_item_with_standard_cargo_units_has_a_surface() {
    let root = |units: serde_json::Value| serde_json::Map::from_iter([("standard_cargo_units".to_owned(), units)]);
    assert!(has_cargo_units(&root(serde_json::json!(0.5))));
    assert!(!has_cargo_units(&root(serde_json::json!(0.0))));
    assert!(!has_cargo_units(&root(serde_json::Value::Null)), "another volume unit");
    assert!(!has_cargo_units(&serde_json::Map::new()));
}

/// Live data (needs the game's Data.p4k): two boxes of different materials. The plastic one (0.5 m) has no standard
/// cargo units, so no export carries its surface: the function is called directly, with the material the exporter
/// resolves for the geometry.
#[test]
#[ignore = "needs Data.p4k"]
fn the_games_boxes_have_the_surface_of_their_colliders() {
    let Ok(p4k) = starbreaker_p4k::open_p4k() else { return };
    let read = |geometry: &str| {
        let (_, materials) = crate::pipeline::entity_export::load_nmc_and_material(&p4k, geometry, "");
        let material_path = materials.unwrap().source_path.unwrap();
        read_item_surface(&p4k, geometry, &material_path).unwrap().map(|s| (s.surface_type, s.fx_group))
    };
    let storage = "objects/buildingsets/human/lowtech/prop/storage";
    assert_eq!(read(&format!("{storage}/box/box_plastic_1_005x005x005_a.cgf")), named("plastic_dense", "plastic"));
    assert_eq!(read(&format!("{storage}/cargo/cargo_multipurpose_1_005x005x005_a.cgf")), named("metal_dense", "metal"));
}
