//! Tests for `vehicle_xml`: a synthetic vehicle file and its modifications.
use super::*;

const FILE: &str = r#"<Vehicle name="Base" id="modVehicle">
  <Parts id="xmlParts">
    <Part name="body" mass="100" id="modBody">
      <Parts>
        <Part name="turret" skipPart="1" id="modTurret"><ItemPort flags="invisible" minSize="2" id="modPort"/>
          <Parts><Part name="turret_light"><ItemPort/></Part></Parts></Part>
        <Part name="rack" id="modRack"><ItemPort flags="left"/></Part>
        <Part name="either" skipPart="true"><ItemPort/></Part>
        <Part name="either"><ItemPort/></Part>
      </Parts>
    </Part>
  </Parts>
  <Modifications>
    <Modification name="Armed" patchFile="">
      <Elems>
        <Elem idRef="modBody" name="mass" value="110"/>
        <Elem idRef="modbody" name="mass" value="120"/>
        <Elem idRef="modTurret" name="skipPart" value="0"/>
        <Elem idRef="modPort" name="flags" value="uneditable"/>
        <Elem idRef="modPort" name="minsize" value="3"/>
        <Elem idRef="modPort" name="portTags" value="Armed_Mount"/>
        <Elem idRef="modRack" name="skippart" value="1"/>
        <Elem idRef="modRack" name="flags"/>
      </Elems>
    </Modification>
    <Modification name="Light" patchFile="Modifications/Other_Name">
      <Elems><Elem idRef="modBody" name="mass" value="80"/></Elems>
    </Modification>
    <Modification name="Lighter" parent="Light"><Elems><Elem idRef="modBody" name="damageMax" value="5"/></Elems></Modification>
    <Modification name="Lost" patchFile="Modifications/Lost"><Elems><Elem idRef="modBody" name="mass" value="90"/></Elems></Modification>
    <Modification name="Whole" patchFile="Modifications/Whole"/>
    <Modification name="Loop" parent="Loop2"/>
    <Modification name="Loop2" parent="Loop"/>
  </Modifications>
</Vehicle>"#;

fn element(text: &str) -> Element {
    Element::from(&starbreaker_cryxml::from_bytes(&crate::test_xml::encode(text)).unwrap())
}

fn read(modification: Option<&str>) -> VehicleFile {
    read_with(modification, &[])
}

fn read_with(modification: Option<&str>, own_ports: &[String]) -> VehicleFile {
    let patch = |path: &str| match path {
        "Modifications/Other_Name" => Ok(element(
            r#"<Modifications><Parts id="xmlParts"><Part name="hull" mass="1" id="modBody">
                 <Parts id="xmlParts"><Part name="fin"><ItemPort/></Part></Parts></Part></Parts>
               <Parts><Part name="nowhere"/></Parts><Parts id="modNowhere"><Part name="nowhere"/></Parts></Modifications>"#,
        )),
        "Modifications/Whole" => Ok(element(r#"<Modifications><Vehicle name="Whole" id="modVehicle"><Parts/></Vehicle></Modifications>"#)),
        other => Err(format!("{other}: archive entry missing")),
    };
    applied(&element(FILE), modification, &patch, own_ports)
}

fn part<'a>(element: &'a Element, name: &str) -> Option<&'a Element> {
    if element.tag == "Part" && element.attribute("name") == Some(name) {
        return Some(element);
    }
    element.children.iter().find_map(|child| part(child, name))
}

fn mass(file: &VehicleFile, name: &str) -> String {
    part(&file.root, name).unwrap().attribute("mass").unwrap().to_owned()
}

#[test]
fn a_skipped_part_is_not_there_and_its_ports_are_absent() {
    let base = read(None);
    assert!(part(&base.root, "turret").is_none() && part(&base.root, "turret_light").is_none());
    assert_eq!(part(&base.root, "rack").unwrap().child("ItemPort").unwrap().attribute("flags"), Some("left"));
    // A port that another part still carries is there.
    assert_eq!(base.absent_ports.iter().collect::<Vec<_>>(), ["turret", "turret_light"]);
    assert!(base.root.child("Modifications").is_none());
    // So is one that the record declares itself.
    assert_eq!(read_with(None, &["turret".to_owned()]).absent_ports.iter().collect::<Vec<_>>(), ["turret_light"]);
}

#[test]
fn the_lines_of_the_records_modification_set_attributes() {
    let armed = read(Some("armed"));
    assert_eq!(mass(&armed, "body"), "120", "the last line counts");
    let port = part(&armed.root, "turret").unwrap().child("ItemPort").unwrap();
    assert_eq!(port.attribute("flags"), Some("uneditable"));
    assert_eq!(port.attributes.iter().filter(|(k, _)| k.eq_ignore_ascii_case("minsize")).collect::<Vec<_>>(), [&("minSize".to_owned(), "3".to_owned())]);
    assert_eq!(port.attribute("portTags"), Some("Armed_Mount"));
    // The rack is skipped by a line that writes the attribute in another case; one without a value changes nothing.
    assert_eq!(armed.absent_ports.iter().collect::<Vec<_>>(), ["rack"]);
}

#[test]
fn a_patch_file_stands_in_for_elements_by_id_and_the_lines_win_over_it() {
    let light = read(Some("Light"));
    assert!(part(&light.root, "body").is_none() && part(&light.root, "nowhere").is_none());
    assert_eq!(mass(&light, "hull"), "80");
    assert!(part(&light.root, "fin").is_some(), "an element inside its own stand-in stays as it is");
    assert_eq!(light.absent_ports.iter().collect::<Vec<_>>(), ["either", "rack", "turret", "turret_light"], "the ports of what it replaced");
    let whole = read(Some("Whole"));
    assert_eq!(whole.root.attribute("name"), Some("Whole"), "the root too");
}

#[test]
fn a_parent_comes_first() {
    let lighter = read(Some("Lighter"));
    assert_eq!(mass(&lighter, "hull"), "80");
    assert_eq!(part(&lighter.root, "hull").unwrap().attribute("damageMax"), Some("5"));
    assert_eq!(mass(&read(Some("Loop")), "body"), "100", "parents that name each other end");
}

#[test]
fn what_is_missing_leaves_the_rest() {
    assert_eq!(mass(&read(Some("Lost")), "body"), "90", "a patch file that is not there");
    assert_eq!(mass(&read(Some("Unknown")), "body"), "100", "a modification that the file does not have");
}
