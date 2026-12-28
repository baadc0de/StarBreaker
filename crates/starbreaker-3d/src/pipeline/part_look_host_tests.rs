//! Synthetic item-port controller boundaries exercised through attachment collection and look planning.

use super::*;
use crate::pipeline::collect_child_payload_specs;
use crate::types::ResolvedNode;

fn controller_fixture(tagged_docked: bool) -> Vec<u8> {
    use starbreaker_datacore::dcb_builder::DcbBuilder;
    use starbreaker_datacore::enums::{ConversionType, DataType};
    use starbreaker_datacore::types::{
        CigGuid, DataMapping, Pointer, PropertyDefinition, StringId2, StructDefinition,
    };

    let mut b = DcbBuilder::new();
    let file = b.add_string1("synthetic.xml");
    for (name, parent, count, first, size, instances) in [
        ("EntityClassDefinition", -1, 1, 0, 8, 3),
        ("Component", -1, 0, 1, 0, 0),
        ("SGeometryResourceParams", 1, 2, 1, 17, 3),
        ("MaterialNode", -1, 3, 3, 16, 1),
        ("MaterialPath", -1, 1, 6, 4, 0),
        ("SItemPortContainerComponentParams", 1, 1, 7, 8, 3),
        ("SItemPortMasterControllerParams", -1, 1, 8, 1, 1),
    ] {
        let name_offset = b.add_string2(name);
        b.data_mappings.push(DataMapping {
            struct_index: b.struct_defs.len() as i32,
            struct_count: instances,
        });
        b.struct_defs.push(StructDefinition {
            name_offset,
            parent_type_index: parent,
            attribute_count: count,
            first_attribute_index: first,
            struct_size: size,
        });
    }
    for (name, struct_index, data_type, conversion_type) in [
        (
            "Components",
            1,
            DataType::StrongPointer,
            ConversionType::ComplexArray,
        ),
        (
            "rootOverridePaint",
            0,
            DataType::Boolean,
            ConversionType::Attribute,
        ),
        ("Material", 3, DataType::Class, ConversionType::Attribute),
        ("Material", 4, DataType::Class, ConversionType::Attribute),
        ("Tags", 0, DataType::String, ConversionType::Attribute),
        (
            "materialVariants",
            3,
            DataType::StrongPointer,
            ConversionType::ComplexArray,
        ),
        ("path", 0, DataType::String, ConversionType::Attribute),
        (
            "masterController",
            6,
            DataType::StrongPointer,
            ConversionType::Attribute,
        ),
        ("enabled", 0, DataType::Boolean, ConversionType::Attribute),
    ] {
        let name_offset = b.add_string2(name);
        b.property_defs.push(PropertyDefinition {
            name_offset,
            struct_index,
            data_type: data_type as u16,
            conversion_type: conversion_type as u16,
            _padding: 0,
        });
    }
    for (i, name) in ["part", "carrier", "docked"].into_iter().enumerate() {
        let name_offset = b.add_string2(name);
        b.records.push(Record {
            name_offset,
            file_name_offset: file,
            tag_offset: StringId2(-1),
            struct_index: 0,
            id: CigGuid::from_bytes([i as u8 + 1; 16]),
            instance_index: i as u16,
            struct_size: 8,
        });
        for struct_index in [2, 5] {
            b.strong_values.push(Pointer {
                struct_index,
                instance_index: i as i32,
            });
        }
        b.instance_data.extend_from_slice(&2_i32.to_le_bytes());
        b.instance_data
            .extend_from_slice(&(2 * i as i32).to_le_bytes());
    }
    let variant_index = b.strong_values.len() as i32;
    b.strong_values.push(Pointer {
        struct_index: 3,
        instance_index: 0,
    });
    let write_material = |b: &mut DcbBuilder, path: &str, tag: &str, has_variant: bool| {
        let path = b.add_string1(path);
        let tag = b.add_string1(tag);
        for value in [path.0, tag.0, i32::from(has_variant), variant_index] {
            b.instance_data.extend_from_slice(&value.to_le_bytes());
        }
    };
    for (path, has_variant) in [
        ("", false),
        ("carrier.mtl", false),
        ("docked.mtl", tagged_docked),
    ] {
        b.instance_data.push(1);
        write_material(&mut b, path, "", has_variant);
    }
    write_material(&mut b, "docked-blue.mtl", "blue", false);
    for controller in [-1_i32, 6, 6] {
        b.instance_data.extend_from_slice(&controller.to_le_bytes());
        b.instance_data
            .extend_from_slice(&if controller < 0 { -1_i32 } else { 0 }.to_le_bytes());
    }
    b.instance_data.push(1);
    b.build()
}

fn attached(record: Record, name: &str, children: Vec<ResolvedNode>) -> ResolvedNode {
    let has_geometry = children.is_empty();
    ResolvedNode {
        entity_name: name.into(),
        item_port_name: Some(name.into()),
        attachment_name: name.into(),
        record,
        children,
        paint_tag: None,
        no_rotation: false,
        offset_position: [0.0; 3],
        offset_rotation: [0.0; 3],
        offset_in_owner_frame: false,
        detach_direction: [0.0; 3],
        port_flags: String::new(),
        nmc: None,
        bones: Vec::new(),
        has_geometry,
        geometry_path: None,
        material_path: None,
        allows_child_object_containers: true,
    }
}

fn controller_plans(tagged_docked: bool) -> Vec<PartPlan> {
    controller_plans_with_palette(tagged_docked, None)
}

fn controller_plans_with_palette(
    tagged_docked: bool,
    palette: Option<TintPalette>,
) -> Vec<PartPlan> {
    let bytes = controller_fixture(tagged_docked);
    let db = Database::from_bytes(&bytes).unwrap();
    let [part, carrier, docked] = db.records() else {
        panic!("three synthetic records")
    };
    let parts = [
        attached(*part, "outer_part", Vec::new()),
        attached(
            *docked,
            "docked",
            vec![attached(*part, "docked_part", Vec::new())],
        ),
    ];
    let mut default = selected_nodes(&db, &components(&db, carrier), None).nodes;
    let root_palette = palette.clone().map(|palette| TintPalette {
        source_name: Some("package-root".to_owned()),
        ..palette
    });
    default.material.as_mut().unwrap().palette = palette;
    let ship = ShipLooks {
        id: carrier.id,
        default,
        equipped_tag: tagged_docked.then(|| "blue".into()),
        has_controller: true,
        root_palette,
        paints: vec![
            (
                "blue".to_owned(),
                Nodes {
                    material: node(Some("blue.mtl"), None),
                    geometry: None,
                },
            ),
            ("green".to_owned(), Nodes::default()),
        ],
    };
    let mut specs = Vec::new();
    collect_child_payload_specs(&parts, "carrier", None, &mut specs);
    assert_eq!(specs[2].parent_entity_name, "carrier");
    ship.plan_parts(&db, &specs)
}

#[test]
fn part_look_follower_uses_the_package_palette_identity() {
    let plans = controller_plans_with_palette(
        false,
        Some(TintPalette {
            source_name: Some("authored-node".to_owned()),
            ..Default::default()
        }),
    );
    assert_eq!(
        names(&plans[0].default),
        (Some("carrier.mtl"), Some("package-root"))
    );
}

#[test]
fn part_look_controller_keeps_its_own_look_even_if_flagged() {
    let plans = controller_plans(false);
    assert_eq!(names(&plans[1].default), (Some("docked.mtl"), None));
    assert!(!plans[1].manifest.follows_root);
    assert!(plans[1].manifest.paints.is_empty());
}

#[test]
fn part_look_uses_the_nearest_controller_even_without_a_scene_parent() {
    let plans = controller_plans(false);
    assert_eq!(names(&plans[0].default), (Some("carrier.mtl"), None));
    assert!(plans[0].manifest.follows_root);
    assert_eq!(
        names(&plans[0].manifest.paints[0].look),
        (Some("blue.mtl"), None)
    );
    assert_eq!(names(&plans[2].default), (Some("docked.mtl"), None));
    assert!(!plans[2].manifest.follows_root);
    assert!(
        plans[2]
            .manifest
            .paints
            .iter()
            .all(|paint| names(&paint.look) == (Some("docked.mtl"), None))
    );
    assert_ne!(plans[0].cache_key, plans[2].cache_key);
}

#[test]
fn part_look_docked_follower_uses_its_controllers_base_after_an_unmatched_paint() {
    let plans = controller_plans(true);
    let child = &plans[2];
    assert!(!child.manifest.follows_root);
    assert_eq!(names(&child.default), (Some("docked-blue.mtl"), None));
    let green = child
        .manifest
        .paints
        .iter()
        .find(|paint| paint.tag_index == 1)
        .expect("green must restore the controller's untagged look");
    assert_eq!(names(&green.look), (Some("docked.mtl"), None));
}
