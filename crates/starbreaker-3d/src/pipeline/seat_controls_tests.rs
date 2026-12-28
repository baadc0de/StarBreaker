//! Synthetic vehicle XML for seat roles and authored dashboard links.
use super::*;

#[test]
fn a_seat_with_usable_controls_and_no_user_definition_has_no_flight_grant() {
    let xml = crate::test_xml::encode(r#"<Vehicle><Parts>
        <Part name="seat"><ItemPort><Types><Type type="Seat"/></Types>
            <ControllerDef><UsableDef/></ControllerDef></ItemPort></Part>
        <Part name="unclassified"><ItemPort><Types><Type type="Seat"/></Types></ItemPort></Part>
    </Parts></Vehicle>"#);
    let xml = starbreaker_cryxml::from_bytes(&xml).unwrap();
    let mut ports = BTreeMap::new();
    collect(&xml, xml.root(), &mut ports);
    assert_eq!(route(&ports, "seat").can_drive, Some(false));
    assert_eq!(route(&ports, "unclassified").can_drive, None);
}

#[test]
fn seat_role_is_from_flight_priority_and_dashboard_follows_usable_tags() {
    let xml = crate::test_xml::encode(
        r#"<Vehicle><Parts>
        <Part name="alpha"><ItemPort><Types><Type type="Seat"/></Types><ControllerDef><UserDef><PriorityGroups>
            <PriorityGroup itemType="FlightController"/>
        </PriorityGroups></UserDef><UsableDef><PriorityGroups>
            <PriorityGroup itemType="SeatDashboard" defaultPriority="no_control">
              <tags tag="dash_a"><Priority value="exclusive_control"/></tags>
            </PriorityGroup>
        </PriorityGroups></UsableDef></ControllerDef></ItemPort></Part>
        <Part name="beta"><ItemPort><Types><Type type="Seat"/></Types><ControllerDef><UserDef><PriorityGroups>
            <PriorityGroup itemType="FlightController" defaultPriority="observe_only"/>
        </PriorityGroups></UserDef></ControllerDef></ItemPort></Part>
        <Part name="gamma"><ItemPort><Types><Type type="SeatDashboard"/></Types>
            <ControllerDef controllableTags="dash_a"/></ItemPort></Part>
        <Part name="delta"><ItemPort><Types><Type type="SeatDashboard"/></Types>
            <ControllerDef controllableTags="dash_b"/></ItemPort></Part>
    </Parts></Vehicle>"#,
    );
    let xml = starbreaker_cryxml::from_bytes(&xml).unwrap();
    let mut ports = BTreeMap::new();
    collect(&xml, xml.root(), &mut ports);
    let alpha = route(&ports, "ALPHA");
    assert_eq!(alpha.can_drive, Some(true));
    assert_eq!(alpha.dashboard_port.as_deref(), Some("gamma"));
    let beta = route(&ports, "beta");
    assert_eq!(beta.can_drive, Some(false));
    assert!(beta.dashboard_port.is_none());
    assert_eq!(route(&ports, "absent").can_drive, None);
}
#[test]
fn a_nested_vehicle_uses_its_own_seat_ports() {
    let bytes = br#"<Vehicle><Parts>
        <Part name="station"><ItemPort><Types><Type type="Seat"/></Types><ControllerDef><UserDef><PriorityGroups>
            <PriorityGroup itemType="FlightController" defaultPriority="100"/>
        </PriorityGroups></UserDef></ControllerDef></ItemPort></Part>
        <Part name="observer"><ItemPort><Types><Type type="Seat"/></Types><ControllerDef><UserDef><PriorityGroups>
            <PriorityGroup itemType="FlightController" defaultPriority="observe_only"/>
        </PriorityGroups></UserDef></ControllerDef></ItemPort></Part>
    </Parts></Vehicle>"#;
    let bytes = crate::test_xml::encode(std::str::from_utf8(bytes).unwrap());
    let xml = starbreaker_cryxml::from_bytes(&bytes).unwrap();
    let mut ports = BTreeMap::new();
    collect(&xml, xml.root(), &mut ports);
    let owners = BTreeMap::from([
        (vec!["module".to_owned()], BTreeMap::from([
            ("station".to_owned(), route(&ports, "station")),
            ("observer".to_owned(), route(&ports, "observer")),
        ])),
    ]);
    let get = |path: &[&str]| {
        let path: Vec<_> = path.iter().map(|p| p.to_ascii_lowercase()).collect();
        seat_route(&owners, &path).and_then(|route| route.can_drive)
    };
    assert_eq!(get(&["MODULE", "STATION"]), Some(true));
    assert_eq!(get(&["module", "observer"]), Some(false));
    assert_eq!(get(&["station"]), None);
    assert_eq!(get(&["other", "station"]), None);
}

#[test]
fn data_core_controls_keep_flight_and_dashboard_grants_separate() {
    let ports = serde_json::json!([
        {"Name":"a", "Types":[{"Type":"Seat"},{"Type":"SeatDashboard"}], "controllableTag":"own",
         "Flags":"uneditable", "control":{
            "userControl":{"priorityGroups":[{"itemType":"FlightController", "defaultPriority":255,
                "tags":[{"tag":"flight", "priority":253}]}]},
            "usableControl":{"priorityGroups":[{"itemType":"SeatDashboard", "defaultPriority":255,
                "tags":[{"tag":"own", "priority":253}]}]}
        }},
        {"Name":"b", "Types":[{"Type":"Seat"}], "Flags":"seat uneditable", "control":{
            "userControl":{"priorityGroups":[{"itemType":"FlightController", "defaultPriority":254}]}
        }},
        {"Name":"c", "Types":[{"Type":"Seat"}], "Flags":"seat uneditable", "control":{
            "usableControl":{"priorityGroups":[{"itemType":"SeatDashboard", "defaultPriority":253}]}
        }},
        {"Name":"d", "Types":[{"Type":"Seat"}], "Flags":"seat uneditable"},
        {"Name":"controller", "Types":[{"Type":"FlightController"}], "controllableTag":"flight"}
    ]);
    let controls = collect_data_ports(ports.as_array().unwrap().iter());
    assert_eq!(route(&controls, "a").can_drive, Some(true));
    assert_eq!(route(&controls, "a").dashboard_port.as_deref(), Some("a"));
    assert_eq!(route(&controls, "b").can_drive, Some(false));
    assert_eq!(route(&controls, "c").can_drive, Some(false));
    assert_eq!(route(&controls, "c").dashboard_port.as_deref(), Some("a"));
    assert_eq!(route(&controls, "d").can_drive, None);
}
