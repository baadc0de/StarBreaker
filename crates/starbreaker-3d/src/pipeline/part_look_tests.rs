//! Synthetic attached-part look selection and paint override cases.
use super::*;

fn node(material: Option<&str>, palette: Option<&str>) -> Option<Look> {
    Some(Look {
        material: material.map(str::to_owned),
        palette: palette.map(|name| TintPalette {
            source_name: Some(name.into()),
            ..Default::default()
        }),
        from_host: false,
    })
}

fn names(look: &Look) -> (Option<&str>, Option<&str>) {
    (
        look.material.as_deref(),
        look.palette.as_ref().and_then(|p| p.source_name.as_deref()),
    )
}

#[test]
fn part_look_follower_uses_the_first_counting_pair() {
    let root = Nodes {
        material: node(Some("root.mtl"), Some("root")),
        geometry: node(None, Some("geometry")),
    };
    let part = Nodes {
        material: None,
        geometry: node(Some("part.mtl"), Some("part")),
    };
    let selected = select(PartKind::Follower, &root, &part);
    assert_eq!(names(&selected), (Some("root.mtl"), Some("root")));
    let root = Nodes {
        material: None,
        ..root
    };
    let part = Nodes {
        material: node(Some("override.mtl"), None),
        ..part
    };
    assert_eq!(
        names(&select(PartKind::Follower, &root, &part)),
        (Some("override.mtl"), None)
    );
    let part = Nodes {
        material: None,
        ..part
    };
    assert_eq!(
        names(&select(PartKind::Follower, &root, &part)),
        (None, Some("geometry"))
    );
}

#[test]
fn part_look_empty_host_geometry_replaces_the_part_geometry_pair() {
    let part = Nodes {
        material: None,
        geometry: node(Some("record.mtl"), Some("part")),
    };
    let host = Nodes::default();
    assert_eq!(
        names(&select(PartKind::Follower, &host, &part)),
        (None, None)
    );
    let paint = paint_for_part(
        0,
        PartKind::Follower,
        &host,
        &Selection {
            nodes: part,
            tagged: true,
            tagged_geometry: None,
        },
    )
    .unwrap();
    assert_eq!(names(&paint.look), (None, None));
}

#[test]
fn part_look_non_follower_keeps_its_own_pair_without_a_palette() {
    let root = Nodes {
        material: node(Some("root.mtl"), Some("root")),
        geometry: None,
    };
    let part = Nodes {
        material: node(Some("own.mtl"), None),
        geometry: node(None, Some("geometry")),
    };
    assert_eq!(
        names(&select(PartKind::Own, &root, &part)),
        (Some("own.mtl"), None)
    );
}

#[test]
fn part_look_flags_require_ports_but_nested_items_can_follow() {
    assert_eq!(
        PartKind::from_record_flags(true, false, PortContainer::Absent, true),
        PartKind::Own
    );
    assert_eq!(
        PartKind::from_record_flags(false, true, PortContainer::Item, true),
        PartKind::Follower
    );
    assert_eq!(
        PartKind::from_record_flags(true, false, PortContainer::Item, true),
        PartKind::Follower
    );
    assert_eq!(
        PartKind::from_record_flags(true, false, PortContainer::Item, false),
        PartKind::Own
    );
}

fn object(fields: Vec<(&'static str, Value<'static>)>) -> Value<'static> {
    Value::Object {
        type_name: "Synthetic",
        fields,
        record_id: None,
    }
}

fn material(path: &'static str) -> Value<'static> {
    object(vec![("path", Value::String(path))])
}

#[test]
fn part_look_one_tagged_non_follower_override_and_no_geometry_swap() {
    let bytes = starbreaker_datacore::dcb_builder::DcbBuilder::new().build();
    let db = Database::from_bytes(&bytes).unwrap();
    let part = [object(vec![(
        "Geometry",
        object(vec![
            ("Geometry", object(vec![("Material", material("base.mtl"))])),
            (
                "SubGeometry",
                Value::Array(vec![object(vec![
                    ("Tags", Value::String("blue")),
                    (
                        "Geometry",
                        object(vec![
                            ("Material", material("blue.mtl")),
                            (
                                "Geometry",
                                object(vec![("path", Value::String("alternate.cgf"))]),
                            ),
                        ]),
                    ),
                ])]),
            ),
        ]),
    )])];
    let blue = selected_nodes(&db, &part, Some("blue"));
    assert_eq!(blue.tagged_geometry, Some("alternate.cgf"));
    let paints: Vec<_> = ["blue", "green"]
        .iter()
        .enumerate()
        .filter_map(|(index, tag)| {
            paint_for_part(
                index,
                PartKind::Own,
                &Nodes::default(),
                &selected_nodes(&db, &part, Some(tag)),
            )
        })
        .collect();
    assert_eq!(paints.len(), 1);
    assert_eq!(paints[0].tag_index, 0);
    assert_eq!(names(&paints[0].look), (Some("blue.mtl"), None));
    let nested = selected_nodes(&db, &part, None);
    assert_eq!(
        names(&select(PartKind::Own, &Nodes::default(), &nested.nodes)),
        (Some("base.mtl"), None)
    );
}

#[test]
fn part_look_nested_material_uses_the_matching_child_pair() {
    let bytes = starbreaker_datacore::dcb_builder::DcbBuilder::new().build();
    let db = Database::from_bytes(&bytes).unwrap();
    let part = [object(vec![(
        "Material",
        object(vec![
            ("Material", material("base.mtl")),
            (
                "materialVariants",
                Value::Array(vec![object(vec![
                    ("Tags", Value::String("blue")),
                    ("Material", material("parent.mtl")),
                    (
                        "materialVariants",
                        Value::Array(vec![
                            object(vec![
                                ("Tags", Value::String("other")),
                                ("Material", material("other.mtl")),
                            ]),
                            object(vec![
                                ("Tags", Value::String("")),
                                ("Material", material("selected.mtl")),
                            ]),
                        ]),
                    ),
                ])]),
            ),
        ]),
    )])];
    let blue = selected_nodes(&db, &part, Some("blue"));
    assert_eq!(
        names(&select(PartKind::Own, &Nodes::default(), &blue.nodes)),
        (Some("selected.mtl"), None)
    );
}

#[path = "part_look_host_tests.rs"]
mod host_tests;

#[test]
fn part_look_xml_uses_general_rule_for_every_paint() {
    let ship = ShipLooks {
        id: starbreaker_datacore::types::CigGuid::EMPTY,
        default: Nodes::default(),
        paints: vec![(
            "blue".to_owned(),
            Nodes {
                material: node(Some("blue.mtl"), Some("blue")),
                geometry: None,
            },
        )],
        equipped_tag: None,
        has_controller: true,
        root_palette: Some(TintPalette {
            source_name: Some("package-root".to_owned()),
            ..Default::default()
        }),
    };
    let plan = ship.xml_plan();
    assert!(plan.manifest.follows_root);
    assert!(plan.manifest.keep_material);
    assert!(plan.manifest.paints.is_empty());
    assert_eq!(names(&plan.default), (None, Some("package-root")));
}
