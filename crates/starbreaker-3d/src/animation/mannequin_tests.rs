//! Mannequin fragment records carry their scopes' ScopeDefs (context, layer,
//! tags), one per name in `scopes` and in the same order.
use super::*;

/// Synthetic ControllerDef in the shape of a ship landing-gear controller:
/// a shared scope, a tagged body scope and a tagged per-gear scope.
const CONTROLLER: &str = r#"<ControllerDef>
  <Tags filename="tags.xml" />
  <FragmentDefs>
    <Gear scopes="Gear+LegA+LegA_Body+Undefined" />
  </FragmentDefs>
  <ScopeContextDefs>
    <Gear />
    <LegA />
  </ScopeContextDefs>
  <ScopeDefs>
    <Gear layer="1" numLayers="1" dynamic="0" context="Body" />
    <LegA_Body layer="2" numLayers="1" dynamic="0" context="Body" Tags="Tag_A+Tag_B" />
    <LegA layer="0" numLayers="1" dynamic="0" context="LegA" Tags="Tag_Leg" />
  </ScopeDefs>
</ControllerDef>"#;

const ADB: &str = r#"<AnimDB>
  <FragmentList>
    <Gear>
      <Fragment BlendOutDuration="0.2" Tags="" FragTags="Deploy">
        <AnimLayer><Animation name="gear_deploy" /></AnimLayer>
      </Fragment>
    </Gear>
  </FragmentList>
</AnimDB>"#;

#[test]
fn fragment_carries_scope_defs_in_scope_order() {
    let controller_bytes = crate::test_xml::encode(CONTROLLER);
    let controller = ControllerScopes::read(&starbreaker_cryxml::from_bytes(&controller_bytes).unwrap());
    let adb_bytes = crate::test_xml::encode(ADB);
    let adb = starbreaker_cryxml::from_bytes(&adb_bytes).unwrap();
    let mut fragments = Vec::new();
    collect_mannequin_fragments(&adb, adb.root(), None, false, &mut fragments);
    assign_option_scopes(&mut fragments, &controller, &AnimationControllerSource::default());

    assert_eq!(fragments.len(), 1);
    assert_eq!(
        fragments[0]["scopes"],
        serde_json::json!(["Gear", "LegA", "LegA_Body", "Undefined"])
    );
    assert_eq!(
        fragments[0]["scope_defs"],
        serde_json::json!([
            {"name": "Gear", "context": "Body", "layer": 1, "tags": []},
            {"name": "LegA", "context": "LegA", "layer": 0, "tags": ["Tag_Leg"]},
            {"name": "LegA_Body", "context": "Body", "layer": 2, "tags": ["Tag_A", "Tag_B"]},
            {"name": "Undefined", "tags": []},
        ])
    );
}

/// An ADB fragment with no `OptionWeight` attribute (most seat-item `SeatState`
/// fragments) has no `option_weight` key: never a `null` (WOR-1856). A weight the
/// ADB sets is kept.
#[test]
fn option_weight_absent_when_adb_has_none() {
    let adb_xml = ADB.replace(
        "</Gear>",
        r#"<Fragment Tags="" FragTags="Retract" OptionWeight="0.5">
        <AnimLayer><Animation name="gear_retract" /></AnimLayer>
      </Fragment>
    </Gear>"#,
    );
    let adb_bytes = crate::test_xml::encode(&adb_xml);
    let adb = starbreaker_cryxml::from_bytes(&adb_bytes).unwrap();
    let mut fragments = Vec::new();
    collect_mannequin_fragments(&adb, adb.root(), None, false, &mut fragments);

    assert_eq!(fragments.len(), 2);
    assert!(fragments[0].get("option_weight").is_none(), "{}", fragments[0]);
    assert_eq!(fragments[1]["option_weight"], serde_json::json!(0.5));
}


#[test]
fn a_procedural_starts_after_the_exit_times_before_it_in_its_own_layer() {
    let text = r#"<AnimDB><FragmentList><Gear>
        <Fragment BlendOutDuration="0.2" Tags="Leg" FragTags="Deploy">
            <AnimLayer><Blend ExitTime="0" StartTime="0" Duration="0"/><Animation name="gear_out"/></AnimLayer>
            <ProcLayer>
                <Blend ExitTime="0.5" StartTime="0" Duration="0.2"/>
                <Procedural type="Audio"><ProceduralParams><StartTrigger value="unlock"/></ProceduralParams></Procedural>
                <Blend ExitTime="1.25" StartTime="0" Duration="0.2"/>
                <Procedural type="Audio"><ProceduralParams><StartTrigger value="lock"/></ProceduralParams></Procedural>
                <Blend ExitTime="0.25" StartTime="0" Duration="0.2"/>
                <Procedural type=""/>
            </ProcLayer>
            <ProcLayer>
                <Blend StartTime="0" Duration="0.2"/>
                <Procedural type="Audio"><ProceduralParams><StartTrigger value="hiss"/></ProceduralParams></Procedural>
            </ProcLayer>
        </Fragment></Gear></FragmentList></AnimDB>"#;
    let bytes = crate::test_xml::encode(text);
    let xml = starbreaker_cryxml::from_bytes(&bytes).unwrap();
    let mut fragments = Vec::new();
    collect_mannequin_fragments(&xml, xml.root(), None, false, &mut fragments);
    assert_eq!(fragments.len(), 1);
    assert_eq!((&fragments[0]["fragment"], &fragments[0]["tags"][0]), (&"Gear".into(), &"Leg".into()));
    let sounds: Vec<(&str, f64, Option<f64>)> = fragments[0]["procedurals"].as_array().unwrap().iter()
        .map(|p| (p["params"]["StartTrigger"].as_str().unwrap_or(""), p["time"].as_f64().unwrap(), p["end"].as_f64())).collect();
    assert_eq!(sounds, [("unlock", 0.5, Some(1.75)), ("lock", 1.75, Some(2.0)), ("", 2.0, None), ("hiss", 0.0, None)]);
}
