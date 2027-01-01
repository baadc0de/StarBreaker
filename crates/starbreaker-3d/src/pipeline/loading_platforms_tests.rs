//! The manager's references: an instance's values over the class's, a container placed twice, and references that name
//! nothing (synthetic ids).
use super::*;

const TOP: &str = "00000000-0000-0000-0000-0000000000a0";
const LEFT: &str = "00000000-0000-0000-0000-0000000000a1";
const RIGHT: &str = "00000000-0000-0000-0000-0000000000a2";
const PAD_ROOM: &str = "00000000-0000-0000-0000-0000000000b1";
const PAD: &str = "00000000-0000-0000-0000-0000000000c1";
const GATE: &str = "00000000-0000-0000-0000-0000000000c2";
const LIGHTS: &str = "00000000-0000-0000-0000-0000000000c3";

fn container(path: &[&str], entities: &[(&str, Role)]) -> Container {
    Container {
        path: path.iter().map(|p| p.to_string()).collect(),
        entities: entities.iter().map(|(id, role)| (id.to_string(), *role)).collect(),
    }
}

/// A root with a module placed twice; the module has the gate and the lights, its child container the pad.
fn hangar() -> Vec<Container> {
    let module = [(GATE, Role::Door), (LIGHTS, Role::LightGroup)];
    vec![
        container(&[], &[(TOP, Role::Other)]),
        container(&[LEFT], &module),
        container(&[LEFT, PAD_ROOM], &[(PAD, Role::Door)]),
        container(&[RIGHT], &module),
        container(&[RIGHT, PAD_ROOM], &[(PAD, Role::Door)]),
    ]
}

fn params(xml: &str) -> ManagerParams {
    let class = ManagerParams {
        has_loading_gate: true,
        has_front_gate: true,
        light_states: LightStates {
            idle_closed: Some("Default".into()),
            in_transit: Some("Auxiliary".into()),
            idle_open: Some("Emergency".into()),
            obstructed: Some("Cinematic".into()),
        },
        ..Default::default()
    };
    let bytes = crate::test_xml::encode(xml);
    let xml = starbreaker_cryxml::from_bytes(&bytes).unwrap();
    class.with_overrides(&crate::socpak::entity_interactions::overrides(&xml, xml.root()).loading_platform_fields)
}

fn manager(interior: usize, params: ManagerParams) -> Manager {
    Manager { interior, entity_id: "manager".into(), entity_name: None, entity_class_guid: None, entity_class: "Manager".into(), params }
}

fn at(interior: usize, id: &str) -> Option<Target> {
    Some(Target { interior, entity_id: id.into() })
}

#[test]
fn references_stay_in_the_placed_copy_of_the_module() {
    let params = params(&format!(
        r#"<Entity><PropertiesDataCore><Manager __type="SCLoadingPlatformManagerParams" hasLoadingGate="0">
          <lightGroupParams __type="SCLoadingPlatformLightGroupParams" lightGroupEntityReference="{LIGHTS}"
            platformInTransitLightState="Emergency" platformIdleOpenLightState="Default" />
          <loadingPlatformEntityReferences __type="SCLoadingPlatformEntityReferences"
            loadingPlatform="{PAD_ROOM},{PAD}" frontGate="{GATE}" />
        </Manager></PropertiesDataCore></Entity>"#
    ));
    for module in [1, 3] {
        let found = resolve(manager(module, params.clone()), &hangar());
        assert_eq!(found.platform, at(module + 1, PAD));
        assert_eq!(found.front_gate, at(module, GATE));
        assert_eq!(found.light_group, at(module, LIGHTS));
        assert_eq!(found.loading_gate, None, "the instance has none");
        assert_eq!(found.unresolved, vec![]);
        // The instance's states over the class's.
        assert_eq!(found.light_states.in_transit.as_deref(), Some("Emergency"));
        assert_eq!(found.light_states.idle_open.as_deref(), Some("Default"));
        assert_eq!(found.light_states.idle_closed.as_deref(), Some("Default"));
    }
}

#[test]
fn references_stay_in_the_managers_subtree_without_a_parent_guid() {
    let make = |role| [(GATE, role)];
    let containers = [
        container(&[], &[]),
        container(&[""], &make(Role::Other)),
        container(&["", PAD_ROOM], &[(PAD, Role::Other)]),
        container(&[""], &make(Role::Door)),
        container(&["", PAD_ROOM], &[(PAD, Role::Door)]),
    ];
    let params = ManagerParams {
        platform: format!("{PAD_ROOM},{PAD}"),
        has_front_gate: true,
        front_gate: GATE.into(),
        ..Default::default()
    };
    let found = resolve(manager(3, params), &containers);
    assert_eq!(found.front_gate, at(3, GATE));
    assert_eq!(found.platform, at(4, PAD));
    assert!(found.unresolved.is_empty());
}

#[test]
fn what_names_nothing_is_reported() {
    let params = ManagerParams {
        has_loading_gate: true,
        has_front_gate: true,
        platform: format!("{LEFT},{PAD}"), // from the module there is no such child
        loading_gate: LIGHTS.into(),       // not a door
        front_gate: String::new(),         // wanted, not authored
        light_group: PAD.into(),           // in another container
        ..Default::default()
    };
    let found = resolve(manager(1, params), &hangar());
    assert_eq!((found.platform, found.loading_gate, found.front_gate, found.light_group), (None, None, None, None));
    let reasons: Vec<_> = found.unresolved.iter().map(|u| (u.reference, u.reason)).collect();
    assert_eq!(
        reasons,
        [
            ("platform", "no such container"),
            ("loading_gate", "an entity of another kind"),
            ("front_gate", "not authored"),
            ("light_group", "no such exported entity"),
        ]
    );
}

#[test]
fn another_tree_is_not_searched_and_merged_indices_move() {
    // Two hangars after another: the second root's own gate, never the first one's.
    let mut two = hangar();
    two.push(container(&[], &[(GATE, Role::Door)]));
    let only = |gate: &str| ManagerParams { platform: gate.into(), ..Default::default() };
    assert_eq!(resolve(manager(5, only(GATE)), &two).platform, at(5, GATE));
    assert_eq!(resolve(manager(0, only(GATE)), &two).platform, None);
    let mut found = resolve(manager(5, only(GATE)), &two);
    found.shift(3);
    assert_eq!(found.platform, at(8, GATE));
}
