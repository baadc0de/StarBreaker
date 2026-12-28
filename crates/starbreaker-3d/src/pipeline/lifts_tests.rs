//! Lift chain rule (synthetic graphs), and the C2 Hercules lift and the shaft
//! doors of the Corsair and the Reclaimer resolved from the game's own data
//! (their `.socpak` + DataCore, LIVE 4.10.2; skipped without a Data.p4k).
use super::*;

fn graph(edges: &[(&str, &[&str])]) -> HashMap<String, Vec<String>> {
    edges.iter().map(|(from, to)| (from.to_string(), to.iter().map(|s| s.to_string()).collect())).collect()
}

#[test]
fn the_chain_starts_at_the_node_nothing_links() {
    // The C2: ground -> hold -> top; the carriage rests at the hold.
    let next = graph(&[("top", &[]), ("hold", &["top"]), ("ground", &["hold"])]);
    assert_eq!(order_stops("hold", &next), Ok(vec!["ground".to_string(), "hold".into(), "top".into()]));
    assert_eq!(order_stops("top", &next).unwrap()[0], "ground");
}

#[test]
fn a_branched_graph_is_rejected() {
    let fork = graph(&[("a", &["b", "c"]), ("b", &[]), ("c", &[])]);
    assert_eq!(order_stops("a", &fork), Err(ChainError::Branched("a".into())));
    let join = graph(&[("a", &["c"]), ("b", &["c"]), ("c", &[])]);
    assert_eq!(order_stops("c", &join), Err(ChainError::Branched("c".into())));
}

#[test]
fn a_cyclic_graph_is_rejected() {
    let cycle = graph(&[("a", &["b"]), ("b", &["c"]), ("c", &["a"])]);
    assert_eq!(order_stops("a", &cycle), Err(ChainError::NoSingleHead(0)));
}

#[test]
fn nodes_of_another_lift_are_not_this_lifts_stops() {
    let two = graph(&[("a", &["b"]), ("b", &[]), ("x", &["y"]), ("y", &[])]);
    assert_eq!(order_stops("b", &two), Ok(vec!["a".to_string(), "b".into()]));
}

#[test]
fn port_links_do_not_list_a_shaft_door_as_a_switch() {
    use crate::types::{PointInteraction, SocEntityRef};

    let mut facts = super::super::interior_interactions::ClassFacts {
        door: Some(DoorTiming::default()),
        interaction_points: vec![InteractionPoint {
            index: 0,
            helper_name: "call".into(),
            radius: Some(1.0),
            angle_range: None,
            view_angle_limit: None,
            helper_transform: None,
            interactions: vec![PointInteraction {
                name: "OpenTrigger".into(),
                display_name_key: None,
                display_name: None,
                primary: true,
            }],
        }],
        ..Default::default()
    };
    let entity = SocEntityRef::default();
    let ports = [ItemPortLink {
        source_slot: "OpenTrigger".into(),
        target_port: "cargo_door".into(),
        target_slot: "Open".into(),
    }];
    assert_eq!(entity_kind(&facts, &entity, Some(&ports), false, true), Some("door"));
    assert_eq!(entity_kind(&facts, &entity, Some(&ports), false, false), None);
    facts.door = None;
    assert_eq!(entity_kind(&facts, &entity, Some(&ports), false, false), Some("interaction"));
}

const PLATFORM: &str = "42d29922-9f0a-b30b-33a9-05929f61d2bb";
const FLOOR_000: &str = "45276da2-b394-114c-bd1d-65441c12c7a0";
const FLOOR_001: &str = "4bed6723-a0f2-97a7-4123-48d75b9a98ab";
const FLOOR_003: &str = "4418aa71-e2b5-cff1-eb52-4cc6e9958890";
const HOLD_DOOR: &str = "4376aaa1-530b-5d53-88fb-a81eea7ca6b2";
const TOP_DOOR: &str = "4edb736f-b03a-ee7b-e220-1df68f498194";
const INNER_PANEL: &str = "4e867e5a-7436-4974-761c-883613ff8998";
const INNER_GATE: &str = "4b931226-afcb-d0de-0a46-b7760215b5b4";
const GROUND_BUTTONS: [&str; 2] = ["49bd738e-4318-f2b7-487a-8fee884c3a93", "472581fe-5b39-a869-4a7c-7d22444152bd"];

/// The interiors of `.socpak`s below `Data\ObjectContainers\Ships\`, one container each; `None` (and a line) without an
/// installed Data.p4k.
fn ship_interiors(socpaks: &[&str], ship: Option<&str>) -> Option<crate::pipeline::LoadedInteriors> {
    let Ok(found) = starbreaker_common::discover::find_p4k() else {
        eprintln!("skipping: no Data.p4k installed");
        return None;
    };
    let p4k = starbreaker_p4k::MappedP4k::open(found.path).unwrap();
    let dcb = p4k.read_file("Data\\Game2.dcb").or_else(|_| p4k.read_file("Data\\Game.dcb")).unwrap();
    let db = starbreaker_datacore::database::Database::from_bytes(&dcb).unwrap();
    let identity = glam::Mat4::IDENTITY.to_cols_array_2d();
    let payloads: Vec<_> = socpaks
        .iter()
        .map(|socpak| {
            let path = format!("Data\\ObjectContainers\\Ships\\{socpak}");
            crate::socpak::load_interior_from_socpak(&p4k, &path, identity, identity, &[]).expect(socpak)
        })
        .collect();
    let mut lights = crate::socpak::light_component::LightResolver::new(&db);
    let vehicle = ship.map(|name| {
        use starbreaker_datacore::loadout::{EntityIndex, resolve_loadout_indexed};
        let index = EntityIndex::new(&db);
        let record = index.find_record(name).unwrap();
        let tree = resolve_loadout_indexed(&index, record);
        super::super::resolve_loadout_meshes(&db, &p4k, record, &tree, &crate::ExportOptions::default()).unwrap()
    });
    let children = vehicle.as_ref().map(|root| root.children.as_slice());
    Some(super::super::build_interiors_from_payloads(&db, &p4k, &payloads, false, 0, &mut lights, children))
}

/// Real-P4K regression: a lift shaft's door that has collision proxies and no mesh is listed with what it passes on. The
/// call button and the floor lever of the Corsair open such a door at the ground and at the roof, the Reclaimer's floor
/// buttons one at the ground; its class's traversal tree opens the door of the hull.
#[test]
fn a_shaft_door_without_a_mesh_opens_the_hulls_door() {
    for (ship, socpak, doors) in [
        ("DRAK_Corsair", "DRAK\\Corsair\\base_int_body_main.socpak", &[
            ("46ca3a8e-6400-e09e-d3bb-27f85fe130a6", "hardpoint_elevator_door_ext_lower"),
            ("4231eaef-9b80-8e34-dc1c-ad0e6215af9b", "hardpoint_elevator_door_ext_upper"),
        ] as &[_]),
        ("AEGS_Reclaimer", "AEGS\\Reclaimer\\back.socpak", &[
            ("460e7303-97b2-b4e0-40eb-484ef20746ac", "hardpoint_door_cargo"),
        ]),
    ] {
        for vehicle in [None, Some(ship)] {
            let Some(interiors) = ship_interiors(&[socpak], vehicle) else { return };
            for &(id, port) in doors {
                let door = interiors.containers[0].entities.iter()
                    .find(|e| e.entity_id == id).unwrap_or_else(|| panic!("{port} with vehicle {vehicle:?}"));
                assert_eq!(door.kind, "door", "{port} with vehicle {vehicle:?}");
                assert_eq!(door.door.as_ref().and_then(|d| d.is_opened), Some(false), "{port}");
                let links: Vec<(&str, &str, &str)> = door.item_port_links.iter()
                    .map(|l| (l.source_slot.as_str(), l.target_port.as_str(), l.target_slot.as_str())).collect();
                assert_eq!(links, [("OpenTrigger", port, "Open"), ("CloseTrigger", port, "Close")]);
            }
        }
    }
}

/// Real-P4K regression (WP-P5): the C2's lift, stops, riders, ground buttons and floor panel as the exporter
/// resolves them from `top_deck_c2.socpak` and DataCore.
#[test]
fn c2_lift_resolves_from_game_data() {
    let Some(interiors) = ship_interiors(&["CRUS\\Starlifter\\top_deck_c2.socpak"], None) else { return };
    let container = &interiors.containers[0];

    assert_eq!(container.lifts.len(), 1);
    let lift = &container.lifts[0];
    assert_eq!(lift.entity_id, PLATFORM);
    assert_eq!(lift.entity_class, "CRUS_Hercules_Lift_Platform");
    assert_eq!(lift.rest_node_id, FLOOR_001);
    let stops: Vec<&str> = lift.stops.iter().map(|s| s.node_entity_id.as_str()).collect();
    assert_eq!(stops, [FLOOR_003, FLOOR_001, FLOOR_000], "ground, hold, top");
    let z: Vec<f32> = lift.stops.iter().map(|s| s.position[2]).collect();
    assert!((z[0] + 14.65).abs() < 1e-4 && (z[1] + 7.875).abs() < 1e-4 && (z[2] + 0.5).abs() < 1e-4, "{z:?}");
    assert!(lift.stops.iter().all(|s| s.kind == "stop" && s.teleport_time_scale == Some(1.0)));
    assert_eq!(lift.stops[0].landing_door_ids, Vec::<String>::new());
    assert_eq!(lift.stops[1].landing_door_ids, [HOLD_DOOR]);
    assert_eq!(lift.stops[2].landing_door_ids, [TOP_DOOR]);
    assert_eq!(lift.stops[0].accessibility.as_ref().map(|a| a.accessible_timing_in_transit), Some(Some(0.5)));
    assert_eq!(lift.stops[0].gateway_timing_in_transit, Some(0.5));
    let mut riders = vec![INNER_GATE.to_string(), INNER_PANEL.to_string()];
    riders.sort();
    assert_eq!(lift.riders, riders);
    let p = &lift.params;
    assert_eq!((p.max_speed, p.easing_distance, p.open_wait_time, p.queue_wait_time, p.idling_period), (Some(3.5), Some(5.1), Some(4.0), Some(5.0), Some(120.0)));
    assert_eq!(p.slow_down_at_bends, Some(false));
    assert_eq!(p.open_inner_door_interaction.as_deref(), Some("OpenInnerDoor"));
    assert_eq!(p.close_all_doors_interaction.as_deref(), Some("CloseAllDoors"));
    assert!(lift.grid_geometry.as_deref().is_some_and(|g| g.ends_with("LocalGrid_Lift_Platform.cgf")), "{:?}", lift.grid_geometry);

    // Geometry-less entities: the three stops and both ground buttons (helpers only), with their links.
    let kinds: HashMap<&str, &str> = container.entities.iter().map(|e| (e.entity_id.as_str(), e.kind)).collect();
    for node in [FLOOR_000, FLOOR_001, FLOOR_003] {
        assert_eq!(kinds.get(node), Some(&"path_node"), "{node}");
    }
    for button in GROUND_BUTTONS {
        assert_eq!(kinds.get(button), Some(&"interaction"), "{button}");
        let entity = container.entities.iter().find(|e| e.entity_id == button).unwrap();
        let slots: Vec<(&str, &str)> =
            entity.interaction_links.iter().map(|l| (l.source_slot.as_str(), l.target_slot.as_str())).collect();
        assert_eq!(slots, [("Descend", "DescentRequest"), ("Descend", "Open")]);
        let point = &entity.interaction_points[0];
        assert_eq!(point.interactions[0].name, "Descend");
        assert_eq!(point.interactions[0].display_name.as_deref(), Some("Call Elevator"));
        assert!(point.helper_transform.is_some(), "the helper frame comes from the helper-only geometry: {}", point.helper_name);
    }
    let ground = container.entities.iter().find(|e| e.entity_id == FLOOR_003).unwrap();
    assert_eq!(ground.traversal_links[0].local_interaction.as_deref(), Some("GatewayOpen"));
    assert_eq!(ground.traversal_links[0].linked_interaction_name, "OpenSelf");

    // Placements: the floor panel's three choices, door timing, and one carriage (no item-port duplicate).
    let placement = |id: &str| container.placements.iter().find(|p| p.identity.entity_id.as_deref() == Some(id)).unwrap();
    let panel = placement(INNER_PANEL);
    let choices: Vec<(&str, Option<&str>, bool)> = panel.identity.interaction_points[0]
        .interactions
        .iter()
        .map(|i| (i.name.as_str(), i.display_name.as_deref(), i.primary))
        .collect();
    assert_eq!(
        choices,
        [("RequestFloor1", Some("Top Deck"), true), ("RequestFloor0", Some("Lower Deck"), false), ("RequestSurface", Some("Exit Ship"), false)]
    );
    assert_eq!(panel.identity.interaction_links.len(), 4);
    assert_eq!(panel.identity.parent.as_ref().map(|p| p.parent_entity_id.as_str()), Some(PLATFORM));
    let hold_door = placement(HOLD_DOOR).identity.door.clone().expect("door timing");
    assert_eq!((hold_door.animation_speed, hold_door.use_auto_close_delay), (Some(1.0), Some(false)));
    // The belly hatch instance authors its point 0 with no interactions: that point is not exported.
    let hatch = placement("405af200-ec86-04b3-b5d2-4eb715112589");
    assert!(hatch.identity.interaction_points.iter().all(|p| p.index != 0), "{:?}", hatch.identity.interaction_points);
    assert!(placement(PLATFORM).identity.door.is_none());
    let carriages = container.placements.iter().filter(|p| p.identity.entity_class_guid.is_none() && {
        let mesh = &interiors.unique_cgfs[p.mesh_index];
        mesh.cgf_path.ends_with("CRUS_Starlifter_Elevator_Platform.cga")
    });
    assert_eq!(carriages.count(), 0, "the root item port of the carriage is the carriage, not a second one");
}

/// Sparse traversal trees in the LIVE archive override the class port at the same node index.
#[test]
#[ignore = "reads the installed LIVE archive"]
fn placed_switches_use_the_instance_port() {
    use starbreaker_datacore::loadout::{EntityIndex, resolve_loadout_indexed};
    let p4k = starbreaker_p4k::open_p4k().expect("installed LIVE archive");
    let dcb = p4k.read_file("Data\\Game2.dcb").or_else(|_| p4k.read_file("Data\\Game.dcb")).unwrap();
    let db = starbreaker_datacore::database::Database::from_bytes(&dcb).unwrap();
    let index = EntityIndex::new(&db);
    let options = crate::ExportOptions::default();
    let mut lights = crate::socpak::light_component::LightResolver::new(&db);
    for (ship, switches) in [
        ("DRAK_Caterpillar", &[
            ("Door_Ship_Switch-028", "hardpoint_door_MainElevator"),
            ("Switch_Module04_Starboard_Lower", "hardpoint_door_Room4_Right"),
            ("Switch_Module04_Port_Upper", "hardpoint_door_Room4_Left"),
        ] as &[_]),
        ("DRAK_Cutlass_Black", &[
            ("DRAK_Cutlass_Switch_SideDoor-001-Left", "hardpoint_door_left"),
            ("DRAK_Cutlass_Switch_SideDoor-002-Right", "hardpoint_door_right"),
        ]),
    ] {
        let record = index.find_record(ship).unwrap();
        let tree = resolve_loadout_indexed(&index, record);
        let root = super::super::resolve_loadout_meshes(&db, &p4k, record, &tree, &options).unwrap();
        let interiors = super::super::interiors::load_interiors(
            &db, &p4k, record, &options, &mut lights, Some(&root.children),
        );
        for &(name, port) in switches {
            let (links, points) = interiors.containers.iter().find_map(|c| {
                c.placements.iter().find(|p| p.identity.entity_name.as_deref() == Some(name))
                    .map(|p| (&p.identity.item_port_links, &p.identity.interaction_points))
                    .or_else(|| c.entities.iter().find(|e| e.entity_name.as_deref() == Some(name))
                        .map(|e| (&e.item_port_links, &e.interaction_points)))
            }).unwrap_or_else(|| panic!("missing {name}"));
            for command in ["Open", "Close"] {
                assert!(links.iter().any(|l| l.target_port == port && l.source_slot == command && l.target_slot == command), "{name}: {links:?}");
                assert!(points.iter().flat_map(|p| &p.interactions).any(|p| p.name == command), "{name}: {points:?}");
            }
            assert!(!links.iter().any(|l| l.target_port != port && (l.target_port == "hardpoint_door_MainElevator" || l.target_port == "hardpoint_door_rear")), "{name}: {links:?}");
        }
    }
}

#[test]
#[ignore = "reads the installed LIVE archive"]
fn placed_transport_door_links_use_instance_interaction_names() {
    use starbreaker_datacore::loadout::{EntityIndex, resolve_loadout_indexed};

    let p4k = starbreaker_p4k::open_p4k().expect("installed LIVE archive");
    let dcb = p4k.read_file("Data\\Game2.dcb").or_else(|_| p4k.read_file("Data\\Game.dcb")).unwrap();
    let db = starbreaker_datacore::database::Database::from_bytes(&dcb).unwrap();
    let index = EntityIndex::new(&db);
    let options = crate::ExportOptions::default();
    let mut lights = crate::socpak::light_component::LightResolver::new(&db);
    for (ship, triggers) in [
        ("RSI_Polaris", &[(
            "TransportEventTriggerableETT_Exterior_Elevator", "hardpoint_door_exterior_elevator", "Exterior",
        )] as &[_]),
        ("ANVL_Liberator", &[
            ("TransportEventTriggerableETT_Left", "hardpoint_elevator_door_left", ""),
            ("TransportEventTriggerableETT_Right", "hardpoint_elevator_door_right", ""),
        ]),
        ("RSI_Galaxy", &[("TransportEventTriggerableETT", "hardpoint_elevator_door", "")]),
    ] {
        let record = index.find_record(ship).unwrap();
        let tree = resolve_loadout_indexed(&index, record);
        let root = super::super::resolve_loadout_meshes(&db, &p4k, record, &tree, &options).unwrap();
        let interiors = super::super::interiors::load_interiors(
            &db, &p4k, record, &options, &mut lights, Some(&root.children),
        );
        for &(name, port, suffix) in triggers {
            let links = interiors.containers.iter()
                .flat_map(|container| &container.entities)
                .find(|entity| entity.entity_name.as_deref() == Some(name))
                .map(|entity| entity.item_port_links.as_slice())
                .unwrap_or_default();
            for command in ["Open", "Close"] {
                let source = format!("{command}{suffix}");
                assert!(links.iter().any(|link| {
                    link.target_port == port && link.source_slot == source && link.target_slot == command
                }), "{ship}: {name} has no {source} -> {port}/{command}: {links:?}");
            }
        }
    }
}
