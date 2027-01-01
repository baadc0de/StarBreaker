//! Placed vehicle item-port link tests with synthetic class trees and loadouts.
use starbreaker_datacore::database::Database;
use starbreaker_datacore::dcb_builder::DcbBuilder;
use starbreaker_datacore::types::{CigGuid, Record, StringId, StringId2};

use super::*;

fn node(port: &str, children: Vec<ResolvedNode>) -> ResolvedNode {
    ResolvedNode {
        paint_tag: None,
        entity_name: port.into(),
        attachment_name: String::new(),
        item_port_name: Some(port.into()),
        no_rotation: false,
        offset_position: [0.0; 3],
        offset_rotation: [0.0; 3],
        offset_in_owner_frame: false,
        detach_direction: [0.0; 3],
        port_flags: String::new(),
        nmc: None,
        bones: Vec::new(),
        has_geometry: false,
        record: Record {
            name_offset: StringId2(-1),
            file_name_offset: StringId(0),
            tag_offset: StringId2(-1),
            struct_index: 0,
            id: CigGuid::EMPTY,
            instance_index: 0,
            struct_size: 0,
        },
        geometry_path: None,
        material_path: None,
        allows_child_object_containers: false,
        children,
    }
}

fn forward(ports: Vec<(Vec<usize>, String)>) -> PortTraversal {
    PortTraversal {
        ports,
        operation: Operation::Forward { source: Some("Send".into()), target: "Receive".into() },
    }
}

fn link(port: &str) -> ItemPortLink {
    ItemPortLink {
        source_slot: "Send".into(),
        target_port: port.into(),
        target_slot: "Receive".into(),
    }
}

#[test]
fn sparse_traversal_port_override_uses_the_node_index_path() {
    let dcb = DcbBuilder::new().build();
    let db = Database::from_bytes(&dcb).unwrap();
    let mut resolver = InteractionResolver::new(&db, None);
    let vehicle = [node("parent", vec![node("left", vec![]), node("right", vec![])])];
    let facts = ClassFacts {
        port_traversals: vec![forward(vec![
            (vec![0, 3], "parent".into()),
            (vec![0, 3, 5], "left".into()),
        ])],
        ..Default::default()
    };
    for (port, expected, warning_count) in [
        ("RIGHT", vec![link("parent/RIGHT")], 0),
        ("", vec![], 0),
        ("absent", vec![], 1),
    ] {
        let overrides = EntityOverrides {
            traversal_ports: vec![(vec![0, 5], "unrelated".into()), (vec![0, 3, 5], port.into())],
            ..Default::default()
        };
        let warnings = crate::socpak::light_field_tests::capture_warnings(|| {
            assert_eq!(
                placed_port_links(&mut resolver, Some(&vehicle), &facts, &overrides, &[], "switch"),
                expected,
            );
        });
        assert_eq!(warnings.len(), warning_count, "{port:?}: {warnings:?}");
    }
    let ambiguous = [node("parent", vec![node("left", vec![]), node("LEFT", vec![])])];
    assert!(placed_port_links(
        &mut resolver, Some(&ambiguous), &facts, &EntityOverrides::default(), &[], "switch",
    ).is_empty());
}

#[test]
fn a_replaced_tree_drops_the_placed_door_class_links() {
    let dcb = DcbBuilder::new().build();
    let db = Database::from_bytes(&dcb).unwrap();
    let mut resolver = InteractionResolver::new(&db, None);
    let vehicle = [node("old", vec![]), node("new", vec![])];
    let facts = ClassFacts {
        door_port_links: vec![link("old")],
        port_traversals: vec![forward(vec![(vec![0, 0], "old".into())])],
        ..Default::default()
    };
    let overrides = EntityOverrides { replaces_traversal_tree: true, ..Default::default() };
    assert!(placed_port_links(&mut resolver, Some(&vehicle), &facts, &overrides, &[], "door").is_empty());
    let replacement = crate::types::TraversalLink {
        via: vec!["ZoneHostVehicle".into(), "ItemPort".into()],
        item_port_name: Some("new".into()),
        linked_interaction_name: "Receive".into(),
        local_interaction_path: String::new(),
        local_interaction: Some("Send".into()),
    };
    assert_eq!(
        placed_port_links(&mut resolver, Some(&vehicle), &facts, &overrides, &[replacement], "door"),
        [link("new")],
    );
}

#[test]
fn tagged_links_pair_only_matching_tagged_interactions_in_authored_order() {
    let interaction = |name: &str, tag: Option<&str>| SendableInteraction {
        name: name.into(),
        linking_tag: tag.map(str::to_owned),
    };
    let sendable = [
        interaction("SendOpen", Some("OpenTag")),
        interaction("Untagged", None),
        interaction("SendClose", Some("CloseTag")),
        interaction("Unmatched", Some("AbsentTag")),
    ];
    let linkable = [
        interaction("ReceiveClose", Some("CloseTag")),
        interaction("NoTag", None),
        interaction("ReceiveOpen", Some("OpenTag")),
        interaction("SecondOpen", Some("OpenTag")),
    ];
    let links = tagged_links("port", &sendable, &linkable);
    let pairs: Vec<_> = links.iter()
        .map(|link| (link.source_slot.as_str(), link.target_slot.as_str()))
        .collect();
    assert_eq!(pairs, [
        ("SendOpen", "ReceiveOpen"),
        ("SendOpen", "SecondOpen"),
        ("SendClose", "ReceiveClose"),
    ]);
    assert!(links.iter().all(|link| link.target_port == "port"));
}
