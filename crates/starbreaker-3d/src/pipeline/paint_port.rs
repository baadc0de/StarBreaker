//! The hull's paint port and the paint items it accepts.
//!
//! A vehicle's paint port is the `<ItemPort>` in its implementation XML whose
//! `<Types>` list `Paints`. Its `requiredTags` must all be among a paint
//! item's `AttachDef.Tags` for the item to fit; a hull's modification sets the
//! value for it (`vehicle_xml`), so hulls sharing one geometry each accept only
//! their own paints.
//!
//! - [`paint_ports`]: the paint ports of a vehicle XML.
//! - [`port_accepts`]: whether an item's tags satisfy a port's required tags.
//! - [`accepted_paint_tags`]: the `@Tag` selectors of every paint item an
//!   entity's paint port accepts, plus the item its default loadout fits there.

use std::collections::HashSet;

use starbreaker_cryxml::{CryXml, CryXmlNode};
use starbreaker_datacore::database::Database;
use starbreaker_datacore::loadout::LoadoutNode;
use starbreaker_datacore::types::Record;
use starbreaker_p4k::MappedP4k;

/// `AttachDef.Type` of a paint item and the `<Type type=…>` of its port.
const PAINT_ITEM_TYPE: &str = "Paints";

/// A paint port: its part name (the loadout port name) and required tags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PaintPort {
    pub name: String,
    pub required_tags: Vec<String>,
}

fn attr<'x>(xml: &'x CryXml, node: &'x CryXmlNode, name: &str) -> Option<&'x str> {
    xml.node_attributes(node)
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v)
}

fn words(s: &str) -> Vec<String> {
    s.split_whitespace().map(str::to_owned).collect()
}

fn is_paint_item_port(xml: &CryXml, port: &CryXmlNode) -> bool {
    xml.node_children(port)
        .filter(|c| xml.node_tag(c) == "Types")
        .flat_map(|types| xml.node_children(types))
        .any(|t| xml.node_tag(t) == "Type" && attr(xml, t, "type").is_some_and(|v| v.eq_ignore_ascii_case(PAINT_ITEM_TYPE)))
}

fn collect_paint_ports(xml: &CryXml, node: &CryXmlNode, out: &mut Vec<PaintPort>) {
    if xml.node_tag(node) == "Part" {
        let name = attr(xml, node, "name").unwrap_or("");
        for port in xml.node_children(node).filter(|c| xml.node_tag(c) == "ItemPort") {
            if !name.is_empty() && is_paint_item_port(xml, port) {
                out.push(PaintPort { name: name.to_owned(), required_tags: words(attr(xml, port, "requiredTags").unwrap_or("")) });
            }
        }
    }
    for child in xml.node_children(node) {
        collect_paint_ports(xml, child, out);
    }
}

/// The paint ports of a vehicle XML.
pub(crate) fn paint_ports(xml: &CryXml) -> Vec<PaintPort> {
    let mut found = Vec::new();
    collect_paint_ports(xml, xml.root(), &mut found);
    found
}

/// Whether an item whose `AttachDef.Tags` are `item_tags` fits a port
/// requiring `required_tags`: every required tag is one of the item's tags
/// (any case).
pub(crate) fn port_accepts(required_tags: &[String], item_tags: &str) -> bool {
    required_tags
        .iter()
        .all(|req| item_tags.split_whitespace().any(|t| t.eq_ignore_ascii_case(req)))
}

/// The `@Tag` selector of a paint item's `AttachDef.Tags`.
pub(crate) fn paint_selector(item_tags: &str) -> Option<&str> {
    item_tags.split_whitespace().find_map(|t| t.strip_prefix('@'))
}

fn vehicle_paint_ports(db: &Database, p4k: &MappedP4k, record: &Record) -> Vec<PaintPort> {
    let mut ports = Vec::new();
    super::vehicle_xml::visit_vehicle_xml(db, p4k, record, |xml, _| ports = paint_ports(xml));
    ports
}

/// The `@Tag` selectors (lower-case) of every paint item the entity's paint
/// port accepts, plus that of the item its default loadout fits on the port.
/// `None` when the entity has no paint port, so nothing is filtered.
pub(crate) fn accepted_paint_tags(
    db: &Database,
    p4k: &MappedP4k,
    record: &Record,
    root: &LoadoutNode,
) -> Option<HashSet<String>> {
    let ports = vehicle_paint_ports(db, p4k, record);
    if ports.is_empty() {
        return None;
    }
    let type_path = db
        .compile_rooted::<String>("EntityClassDefinition.Components[SAttachableComponentParams].AttachDef.Type")
        .ok()?;
    let tags_path = db
        .compile_rooted::<String>("EntityClassDefinition.Components[SAttachableComponentParams].AttachDef.Tags")
        .ok()?;
    let item_tags = |item: &Record| db.query_single::<String>(&tags_path, item).ok().flatten().unwrap_or_default();

    let mut accepted = HashSet::new();
    for item in db.records_by_type_name("EntityClassDefinition") {
        if !db.is_main_record(item) {
            continue;
        }
        let is_paint = db
            .query_single::<String>(&type_path, item)
            .ok()
            .flatten()
            .is_some_and(|t| t.eq_ignore_ascii_case(PAINT_ITEM_TYPE));
        if !is_paint {
            continue;
        }
        let tags = item_tags(item);
        if ports.iter().any(|port| port_accepts(&port.required_tags, &tags)) {
            accepted.extend(paint_selector(&tags).map(str::to_ascii_lowercase));
        }
    }
    for port in &ports {
        let equipped = root.children.iter().find(|c| c.item_port_name.eq_ignore_ascii_case(&port.name));
        if let Some(node) = equipped {
            accepted.extend(paint_selector(&item_tags(&node.record)).map(str::to_ascii_lowercase));
        }
    }
    Some(accepted)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HULL: &str = r#"<Vehicle name="SyntheticHull">
  <Parts>
    <Part name="body">
      <Parts>
        <Part name="hardpoint_paint" class="ItemPort">
          <ItemPort minSize="1" maxSize="1" requiredTags="HullA_Paint" id="modPaint">
            <Types><Type type="Paints" /></Types>
          </ItemPort>
        </Part>
        <Part name="hardpoint_seat_paint" class="ItemPort">
          <ItemPort minSize="1" maxSize="1" requiredTags="HullA_Seat">
            <Types><Type type="Misc" /></Types>
          </ItemPort>
        </Part>
      </Parts>
    </Part>
  </Parts>
</Vehicle>"#;

    #[test]
    fn the_paint_port_is_the_item_port_typed_paints() {
        let bytes = crate::test_xml::encode(HULL);
        assert_eq!(
            paint_ports(&starbreaker_cryxml::from_bytes(&bytes).unwrap()),
            vec![PaintPort { name: "hardpoint_paint".into(), required_tags: vec!["HullA_Paint".into()] }]
        );
    }

    #[test]
    fn a_port_accepts_items_carrying_all_its_required_tags() {
        let a = vec!["HullA_Paint".to_string()];
        assert!(port_accepts(&a, "Family_Base hulla_paint webcustom @HullA_Red"));
        assert!(port_accepts(&a, "Family_Base webcustom @Shared_Blue HullA_Paint HullB_Paint"));
        assert!(!port_accepts(&a, "Family_Base HullB_Paint webcustom @HullB_Red"), "a sibling hull's paint");
        assert!(!port_accepts(&a, "Family_Base webcustom @HullA_Selector_Only"), "an @selector is not a tag");
        assert!(port_accepts(&[], "anything"));
    }

    #[test]
    fn the_paint_selector_is_the_at_token() {
        assert_eq!(paint_selector("Family_Base HullA_Paint webcustom @HullA_Red"), Some("HullA_Red"));
        assert_eq!(paint_selector("Family_Base"), None);
    }
}
