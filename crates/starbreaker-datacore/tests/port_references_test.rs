//! A synthetic DataCore graph for testing item-port metadata without expanding references.

use starbreaker_datacore::Database;
use starbreaker_datacore::dcb_builder::DcbBuilder;
use starbreaker_datacore::loadout::{EntityIndex, resolve_loadout_indexed};
use starbreaker_datacore::types::{
    CigGuid, DataMapping, PropertyDefinition, Record, StringId2, StructDefinition,
};

/// `(port, class, nested loadout)`; the nested index points into the loadout list.
/// The class `"Gun|Mount"` has the name `Gun` and a reference to `Mount`.
type Entry = (&'static str, &'static str, Option<usize>);

/// `(attachment type, [(item port, accepted type)])`
/// The accepted type `"WeaponGun|Gun"` also gives the port the default item `Gun`.
type Item = (&'static str, &'static [(&'static str, &'static str)]);

/// Entity `i` has loadout `i` as its default; later loadouts are nested ones.
/// Entity `i` has the type and the item ports of `items[i]`.
fn database_with_ports(entities: &[&str], loadouts: &[&[Entry]], items: &[Item]) -> Vec<u8> {
    let mut b = DcbBuilder::new();
    let filename = b.add_string1("test.xml");
    // Entity.Components[] -> DefaultLoadoutParams.loadout -> Manual.entries[] -> Entry
    //                     -> AttachableParams.AttachDef.Type
    //                     -> PortContainer.Ports[].Types[].Type
    //                                             .defaultItem.entityClass
    //                                             .AttachmentImplementation.Helper.Helper.Name
    for (name, parent, count, first, size) in [
        ("EntityClassDefinition", -1, 1, 0, 8),
        ("Component", -1, 0, 1, 0),
        ("SEntityComponentDefaultLoadoutParams", 1, 1, 1, 8),
        ("SItemPortLoadoutManualParams", -1, 1, 2, 8),
        ("SItemPortLoadoutEntryParams", -1, 4, 3, 36),
        ("SAttachableComponentParams", 1, 1, 7, 4),
        ("SItemDefinition", -1, 1, 8, 4),
        ("SItemPortContainerComponentParams", 1, 1, 9, 8),
        ("SItemPortDef", -1, 4, 10, 36),
        ("SItemPortDefTypes", -1, 1, 14, 4),
        ("SItemPortDefaultItemDef", -1, 1, 15, 20),
        ("SItemPortDefAttachmentImplementationBone", -1, 1, 16, 4),
        ("SItemPortDefHelperNode", -1, 1, 17, 4),
        ("SItemPortDefHelper", -1, 1, 18, 4),
    ] {
        let name_offset = b.add_string2(name);
        b.struct_defs.push(StructDefinition {
            name_offset,
            parent_type_index: parent,
            attribute_count: count,
            first_attribute_index: first,
            struct_size: size,
        });
    }
    for (name, struct_index, data_type, conversion_type) in [
        ("Components", 1, 0x110, 1),
        ("loadout", 3, 0x110, 0),
        ("entries", 4, 0x10, 1),
        ("itemPortName", 0, 0x0a, 0),
        ("entityClassName", 0, 0x0a, 0),
        ("loadout", 3, 0x110, 0),
        ("entityClassReference", 0, 0x310, 0),
        ("AttachDef", 6, 0x10, 0),
        ("Type", 0, 0x0f, 0),
        ("Ports", 8, 0x10, 1),
        ("Name", 0, 0x0a, 0),
        ("Types", 9, 0x10, 1),
        ("defaultItem", 10, 0x10, 0),
        ("AttachmentImplementation", 11, 0x10, 0),
        ("Type", 0, 0x0f, 0),
        ("entityClass", 0, 0x310, 0),
        ("Helper", 12, 0x10, 0),
        ("Helper", 13, 0x10, 0),
        ("Name", 0, 0x0a, 0),
    ] {
        let name_offset = b.add_string2(name);
        b.property_defs.push(PropertyDefinition {
            name_offset,
            struct_index,
            data_type,
            conversion_type,
            _padding: 0,
        });
    }
    let entry_count: usize = loadouts.iter().map(|entries| entries.len()).sum();
    let port_count: usize = items.iter().map(|(_, ports)| ports.len()).sum();
    let count = entities.len();
    let counts = [
        count,
        0,
        count,
        loadouts.len(),
        entry_count,
        count,
        0,
        count,
        port_count,
        port_count,
        0,
        0,
        0,
        0,
    ];
    for (struct_index, count) in counts.into_iter().enumerate() {
        b.data_mappings.push(DataMapping {
            struct_count: count as u32,
            struct_index: struct_index as i32,
        });
    }
    let put =
        |b: &mut DcbBuilder, value: i32| b.instance_data.extend_from_slice(&value.to_le_bytes());
    // Record GUIDs are `[index + 1; 16]`; the zero GUID is the null reference.
    let put_reference = |b: &mut DcbBuilder, name: &str| {
        let target = entities.iter().position(|entity| *entity == name);
        put(b, target.map_or(-1, |index| index as i32));
        b.instance_data
            .extend_from_slice(&[target.map_or(0, |index| index as u8 + 1); 16]);
    };
    for (i, name) in entities.iter().enumerate() {
        let name_offset = b.add_string2(&format!("EntityClassDefinition.{name}"));
        b.records.push(Record {
            name_offset,
            file_name_offset: filename,
            tag_offset: StringId2(-1),
            struct_index: 0,
            id: CigGuid::from_bytes([i as u8 + 1; 16]),
            instance_index: i as u16,
            struct_size: 8,
        });
        for struct_index in [2, 5, 7] {
            b.strong_values.push(starbreaker_datacore::types::Pointer {
                struct_index,
                instance_index: i as _,
            });
        }
        put(&mut b, 3);
        put(&mut b, 3 * i as i32);
    }
    for i in 0..entities.len() {
        put(&mut b, 3);
        put(&mut b, i as i32);
    }
    let mut first = 0;
    for entries in loadouts {
        put(&mut b, entries.len() as i32);
        put(&mut b, first);
        first += entries.len() as i32;
    }
    for (port, class, nested) in loadouts.iter().copied().flatten() {
        let (class, reference) = class.split_once('|').unwrap_or((class, ""));
        let (port, class) = (b.add_string1(port), b.add_string1(class));
        put(&mut b, port.0);
        put(&mut b, class.0);
        put(&mut b, if nested.is_some() { 3 } else { -1 });
        put(&mut b, nested.map_or(-1, |index| index as i32));
        put_reference(&mut b, reference);
    }
    for (item_type, _) in items {
        let item_type = b.add_string1(item_type);
        put(&mut b, item_type.0);
    }
    let mut first = 0;
    for (_, ports) in items {
        put(&mut b, ports.len() as i32);
        put(&mut b, first);
        first += ports.len() as i32;
    }
    let ports = || items.iter().flat_map(|(_, ports)| ports.iter());
    for (i, (port, accepted)) in ports().enumerate() {
        let (port, helper) = (b.add_string1(port), b.add_string1(&format!("$slot_{port}")));
        put(&mut b, port.0);
        put(&mut b, 1);
        put(&mut b, i as i32);
        put_reference(
            &mut b,
            accepted
                .split_once('|')
                .map_or("", |(_, default_item)| default_item),
        );
        put(&mut b, helper.0);
    }
    for (_, accepted) in ports() {
        let accepted = b.add_string1(accepted.split('|').next().unwrap());
        put(&mut b, accepted.0);
    }
    b.build()
}

/// The ports of an item can reference items that reference further items, so the
/// whole graph is far larger than the item. The port's own data is still read.
#[test]
fn a_port_keeps_its_helper_when_its_items_reference_a_large_graph() {
    const PORTS: &[(&str, &str)] = &[
        ("a", "Misc|A"),
        ("b", "Misc|B"),
        ("c", "Misc|C"),
        ("d", "Misc|D"),
        ("e", "Misc|E"),
        ("f", "Misc|F"),
        ("g", "Misc|G"),
        ("h", "Misc|H"),
    ];
    // Every port is named as empty, so the loadout tree itself stays small.
    const EMPTY: &[Entry] = &[
        ("a", "", None),
        ("b", "", None),
        ("c", "", None),
        ("d", "", None),
        ("e", "", None),
        ("f", "", None),
        ("g", "", None),
        ("h", "", None),
    ];
    let mut loadouts = [EMPTY; 10];
    loadouts[0] = &[
        ("a", "Panel", None),
        ("b", "", None),
        ("c", "", None),
        ("d", "", None),
        ("e", "", None),
        ("f", "", None),
        ("g", "", None),
        ("h", "", None),
    ];
    loadouts[9] = &[];
    let mut items = [("Misc", PORTS); 10];
    items[9] = ("Misc", &[]);
    let data = database_with_ports(
        &["Door", "A", "B", "C", "D", "E", "F", "G", "H", "Panel"],
        &loadouts,
        &items,
    );
    let db = Database::from_bytes(&data).unwrap();
    let idx = EntityIndex::new(&db);
    let door = resolve_loadout_indexed(&idx, idx.find_record("Door").unwrap());
    assert_eq!(door.root.children.len(), 1);
    assert_eq!(door.root.children[0].entity_name, "Panel");
    assert_eq!(
        door.root.children[0].helper_bone_name.as_deref(),
        Some("$slot_a")
    );
}
