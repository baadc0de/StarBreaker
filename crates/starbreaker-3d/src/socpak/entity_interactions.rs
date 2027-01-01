//! Interaction wiring of `.soc` `<Entity>` nodes (WP-P5): what an entity sends
//! to which other entity, what it rides, and the instance overrides that shape
//! its behaviour.
//!
//! - [`interaction_links`]: `InteractionLinkController/Link` (source slot →
//!   target entity, target slot), in authored order.
//! - [`parent_attachment`]: `ParentEntityCryGUID` + `AttachmentType` /
//!   `AttachmentTarget` / `ParentOffset*` (a lift gate riding its carriage).
//! - [`tile_port_name`]: `TileAttachmentParams@ItemPortName`, the root
//!   container item port the entity occupies.
//! - [`overrides`]: `PropertiesDataCore` values by component `__type`
//!   (`SCItemDoorParams`, `SCItemElevatorPathNodeParams`,
//!   `SInteractionLinkParams`, `SEntityTraversingTreeParams`,
//!   `SCLoadingPlatformManagerParams`).
//!
//! Nothing here consults an entity class or name: the components are known by
//! their authored `__type`.

use starbreaker_cryxml::{CryXml, CryXmlNode};

use crate::types::{Accessibility, EntityOverrides, InteractionLink, ParentAttachment, TraversalLink};

fn children<'a, 'x>(xml: &'x CryXml<'a>, node: &'x CryXmlNode) -> impl Iterator<Item = &'a CryXmlNode> + 'x {
    xml.node_children(node)
}

fn child<'a>(xml: &CryXml<'a>, node: &CryXmlNode, tag: &str) -> Option<&'a CryXmlNode> {
    xml.node_children(node).find(|c| xml.node_tag(c) == tag)
}

fn attr<'a>(xml: &CryXml<'a>, node: &CryXmlNode, name: &str) -> Option<&'a str> {
    xml.node_attributes(node).find(|(key, _)| *key == name).map(|(_, value)| value)
}

/// An authored boolean attribute (`1` / `0`, `true` / `false`).
fn xml_bool(value: &str) -> Option<bool> {
    match value.trim() {
        "1" => Some(true),
        "0" => Some(false),
        other => other.parse().ok(),
    }
}

fn csv(text: &str) -> Vec<f64> {
    text.split(',').filter_map(|s| s.trim().parse().ok()).collect()
}

/// `InteractionLinkController/Link`s with a non-null target, in authored order.
pub(crate) fn interaction_links(xml: &CryXml, entity: &CryXmlNode) -> Vec<InteractionLink> {
    let Some(controller) = child(xml, entity, "InteractionLinkController") else {
        return Vec::new();
    };
    children(xml, controller)
        .filter(|link| xml.node_tag(link) == "Link")
        .filter_map(|link| {
            let target = attr(xml, link, "TargetCryGUID").filter(|t| super::is_nonzero_guid(t))?;
            Some(InteractionLink {
                source_slot: attr(xml, link, "SourceSlotName").unwrap_or_default().to_string(),
                target_entity_id: target.to_string(),
                target_slot: attr(xml, link, "TargetSlotName").unwrap_or_default().to_string(),
            })
        })
        .collect()
}

/// The entity's parent attachment, when it names a parent entity.
pub(crate) fn parent_attachment(xml: &CryXml, entity: &CryXmlNode) -> Option<ParentAttachment> {
    let parent = attr(xml, entity, "ParentEntityCryGUID").filter(|g| super::is_nonzero_guid(g))?;
    let position = attr(xml, entity, "ParentOffsetPos").map(csv).unwrap_or_default();
    let rotation = attr(xml, entity, "ParentOffsetRot").map(csv).unwrap_or_default();
    let scale = attr(xml, entity, "ParentOffsetScale").map(csv).unwrap_or_default();
    Some(ParentAttachment {
        parent_entity_id: parent.to_string(),
        attachment_type: attr(xml, entity, "AttachmentType").filter(|s| !s.is_empty()).map(str::to_string),
        attachment_target: attr(xml, entity, "AttachmentTarget").filter(|s| !s.is_empty()).map(str::to_string),
        offset_position: <[f64; 3]>::try_from(position.as_slice()).unwrap_or([0.0; 3]),
        offset_rotation: <[f64; 4]>::try_from(rotation.as_slice()).unwrap_or([1.0, 0.0, 0.0, 0.0]),
        // A uniform scale is authored as one value; per-axis as three.
        offset_scale: match scale.as_slice() {
            [s] => [*s; 3],
            [x, y, z] => [*x, *y, *z],
            _ => [1.0; 3],
        },
    })
}

/// `TileAttachmentParams@ItemPortName`.
pub(crate) fn tile_port_name(xml: &CryXml, entity: &CryXmlNode) -> Option<String> {
    let tile = child(xml, entity, "TileAttachmentParams")?;
    attr(xml, tile, "ItemPortName").filter(|s| !s.is_empty()).map(str::to_string)
}

/// The `PropertiesDataCore` component of `__type` `type_name` (the live
/// values; `specialWeakPointers` repeats component names without values).
fn component<'a>(xml: &CryXml<'a>, entity: &CryXmlNode, type_name: &str) -> Option<&'a CryXmlNode> {
    let properties = child(xml, entity, "PropertiesDataCore")?;
    xml.node_children(properties).find(|c| attr(xml, c, "__type") == Some(type_name))
}

fn ladder_mid_points(xml: &CryXml, ladder: &CryXmlNode) -> Option<Vec<serde_json::Value>> {
    let points = child(xml, ladder, "midAccessPoints")?;
    xml.node_children(points).map(|point| {
        let rung = attr(xml, point, "rungNumber")?.parse::<i32>().ok()?;
        let mut row = serde_json::json!({"rungNumber": rung});
        for (enabled, params) in [
            ("directionIncludesFront", "frontEntryParams"),
            ("directionIncludesLeft", "leftEntryParams"),
            ("directionIncludesRight", "rightEntryParams"),
        ] {
            if let Some(value) = attr(xml, point, enabled).and_then(xml_bool) {
                row[enabled] = value.into();
            }
            if let Some(entry) = child(xml, point, params) {
                let mut fields = serde_json::Map::new();
                for key in ["autoMountRadius", "autoMountRadiusOffset", "approachAngle", "facingAngle"] {
                    if let Some(number) = attr(xml, entry, key)
                        .and_then(|v| v.parse().ok())
                        .and_then(serde_json::Number::from_f64)
                    {
                        fields.insert(key.into(), number.into());
                    }
                }
                if let Some(value) = attr(xml, entry, "enterAnimWillGoUnderneath").and_then(xml_bool) {
                    fields.insert("enterAnimWillGoUnderneath".into(), value.into());
                }
                row[params] = fields.into();
            }
        }
        Some(row)
    }).collect()
}

/// Instance overrides of the components this exporter reads.
pub(crate) fn overrides(xml: &CryXml, entity: &CryXmlNode) -> EntityOverrides {
    let mut out = EntityOverrides::default();
    if let Some(ladder) = component(xml, entity, "LadderComponentParams") {
        out.ladder_fields = xml.node_attributes(ladder)
            .filter(|(key, _)| !key.starts_with("__"))
            .map(|(key, value)| (key.to_owned(), value.to_owned()))
            .collect();
        for node in xml.node_children(ladder).filter(|n| attr(xml, n, "__type") == Some("AutoMountRadiusParams")) {
            let group = xml.node_tag(node);
            out.ladder_fields.extend(xml.node_attributes(node)
                .filter(|(key, _)| !key.starts_with("__"))
                .map(|(key, value)| (format!("{group}.{key}"), value.to_owned())));
        }
        out.ladder_mid_points = ladder_mid_points(xml, ladder);
    }
    if let Some(manager) = component(xml, entity, "SCLoadingPlatformManagerParams") {
        let values = |node: &CryXmlNode, group: &str| -> Vec<(String, String)> {
            xml.node_attributes(node)
                .filter(|(key, _)| !key.starts_with("__"))
                .map(|(key, value)| (format!("{group}{key}"), value.to_owned()))
                .collect()
        };
        out.loading_platform_fields.extend(values(manager, ""));
        for group in xml.node_children(manager) {
            out.loading_platform_fields.extend(values(group, &format!("{}.", xml.node_tag(group))));
        }
    }
    if let Some(door) = component(xml, entity, "SCItemDoorParams") {
        out.door_animation_speed = attr(xml, door, "DoorAnimationSpeed").and_then(|v| v.parse().ok());
        out.use_auto_close_delay = attr(xml, door, "UseAutoCloseDelay").map(|v| v == "1" || v.eq_ignore_ascii_case("true"));
        out.auto_close_delay = attr(xml, door, "AutoCloseDelay").and_then(|v| v.parse().ok());
        out.door_is_opened = attr(xml, door, "IsOpened").and_then(xml_bool);
        out.door_is_locked = attr(xml, door, "IsLocked").and_then(xml_bool);
        out.door_animation = child(xml, door, "AnimationParams").map(|a| {
            let text = |name: &str| attr(xml, a, name).filter(|s| !s.is_empty()).map(str::to_string);
            crate::types::DoorAnimationOverride {
                type_name: text("__type").filter(|t| t != "<NullPtr>"),
                transition_tag: text("TransitionTag"),
                open_tag: text("OpenTag"),
                close_tag: text("CloseTag"),
            }
        });
    }
    if let Some(node) = component(xml, entity, "SCItemElevatorPathNodeParams") {
        if let Some(gateway) = child(xml, node, "gatewayParams") {
            out.gateway_interaction = attr(xml, gateway, "interaction").filter(|s| !s.is_empty()).map(str::to_string);
            out.gateway_timing_in_transit = attr(xml, gateway, "timingInTransit").and_then(|v| v.parse().ok());
        }
        out.accessibility = child(xml, node, "accessibilityParams").and_then(|a| {
            let kind = attr(xml, a, "__type").filter(|t| !t.is_empty() && *t != "<NullPtr>")?;
            Some(Accessibility {
                kind: kind.to_string(),
                accessible_timing_in_transit: attr(xml, a, "accessibleTimingInTransit").and_then(|v| v.parse().ok()),
            })
        });
    }
    let interactable = component(xml, entity, "SEntityInteractableParams")
        .and_then(|c| child(xml, c, "Interactable"));
    if let Some(shared) = interactable.and_then(|i| child(xml, i, "SharedInteractions")) {
        out.replaces_shared_interactions = attr(xml, shared, "__fullyInstanced") == Some("1")
            || attr(xml, shared, "__arraySize") == Some("0");
        out.shared_interaction_names = children(xml, shared)
            .filter_map(|entry| {
                let index = attr(xml, entry, "__index")?.parse().ok()?;
                let name = attr(xml, entry, "Name")?;
                Some((index, name.to_owned()))
            })
            .collect();
    }
    // An `Interactions` array authored empty clears the point at that index.
    if let Some(points) = interactable.and_then(|i| child(xml, i, "InteractionPoints")) {
        for point in children(xml, points) {
            let (Some(index), Some(list)) = (attr(xml, point, "__index").and_then(|i| i.parse().ok()), child(xml, point, "Interactions")) else {
                continue;
            };
            match attr(xml, list, "__arraySize").and_then(|n| n.parse::<usize>().ok()) {
                Some(0) => out.cleared_interaction_points.push(index),
                _ => out.replaced_interaction_points.push(index),
            }
        }
    }
    // User-variable instance values, by array and `__index` (the arrays' entries carry `defaultValue`).
    if let Some(variables) = component(xml, entity, "UserVariablesComponentParams") {
        for array in children(xml, variables) {
            let array_name = xml.node_tag(array);
            for entry in children(xml, array) {
                let (Some(index), Some(value)) =
                    (attr(xml, entry, "__index").and_then(|i| i.parse().ok()), attr(xml, entry, "defaultValue"))
                else {
                    continue;
                };
                out.user_variables.push(crate::types::UserVariableOverride {
                    array: array_name.to_string(),
                    index,
                    value: value.to_string(),
                });
            }
        }
    }
    if let Some(links) = component(xml, entity, "SInteractionLinkParams")
        .and_then(|c| child(xml, c, "vehicleItemPortInteractionLinks"))
    {
        out.item_port_overrides = children(xml, links)
            .filter_map(|link| {
                let index = attr(xml, link, "__index")?.parse().ok()?;
                let port = attr(xml, link, "itemPort")?;
                Some((index, port.to_owned()))
            })
            .collect();
    }
    if let Some(tree) = component(xml, entity, "SEntityTraversingTreeParams")
        && let Some(nodes) = child(xml, tree, "TraversingNodes")
    {
        for node in children(xml, nodes) {
            traverse(xml, node, &mut Vec::new(), None, &mut out.traversal_links);
        }
        out.replaces_traversal_tree = attr(xml, nodes, "__fullyInstanced") == Some("1")
            || attr(xml, nodes, "__arraySize") == Some("0");
        if !out.replaces_traversal_tree {
            traversal_ports(xml, nodes, &mut Vec::new(), &mut out.traversal_ports);
        }
    }
    out
}

/// A sparse instance tree carries only the changed fields under each `__index`.
fn traversal_ports(
    xml: &CryXml, nodes: &CryXmlNode, path: &mut Vec<usize>, out: &mut Vec<(Vec<usize>, String)>,
) {
    for node in children(xml, nodes) {
        let Some(index) = attr(xml, node, "__index").and_then(|i| i.parse().ok()) else { continue };
        path.push(index);
        if let Some(kind) = child(xml, node, "entityTraversingType")
            && attr(xml, kind, "__type") == Some("SEntityTraversingNodeTypeItemPort")
            && let Some(port) = attr(xml, kind, "itemPortName")
        {
            out.push((path.clone(), port.to_string()));
        }
        if let Some(next) = child(xml, node, "nextNodes") {
            traversal_ports(xml, next, path, out);
        }
        path.pop();
    }
}

/// Walks one `SEntityTraversingNodeBase`: its type joins the path, its
/// `executeNodes` that create an interaction link become [`TraversalLink`]s,
/// and its `nextNodes` continue the walk.
fn traverse(xml: &CryXml, node: &CryXmlNode, via: &mut Vec<String>, port: Option<String>, out: &mut Vec<TraversalLink>) {
    let kind = child(xml, node, "entityTraversingType");
    let kind_name = kind.and_then(|k| attr(xml, k, "__type")).unwrap_or_default();
    let local_port = kind.and_then(|k| attr(xml, k, "itemPortName"));
    if kind_name == "SEntityTraversingNodeTypeItemPort" && local_port == Some("") {
        return;
    }
    via.push(kind_name.strip_prefix("SEntityTraversingNodeType").unwrap_or(kind_name).to_string());
    let port = local_port.filter(|s| !s.is_empty()).map(str::to_string).or(port);
    if let Some(execute) = child(xml, node, "executeNodes") {
        for exec in children(xml, execute) {
            if attr(xml, exec, "__type") != Some("SInteractionLinkExecuteCreateInteractionLinkNode") {
                continue;
            }
            out.push(TraversalLink {
                via: via.clone(),
                item_port_name: port.clone(),
                linked_interaction_name: attr(xml, exec, "linkedInteractionName").unwrap_or_default().to_string(),
                local_interaction_path: attr(xml, exec, "localInteraction").unwrap_or_default().to_string(),
                local_interaction: None,
            });
        }
    }
    if let Some(next) = child(xml, node, "nextNodes") {
        for n in children(xml, next) {
            traverse(xml, n, via, port.clone(), out);
        }
    }
    via.pop();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cleared_port_in_a_complete_override_routes_nothing() {
        let bytes = crate::test_xml::encode(r#"<Entity><PropertiesDataCore>
          <Tree __type="SEntityTraversingTreeParams"><TraversingNodes __fullyInstanced="1">
            <Root><entityTraversingType __type="SEntityTraversingNodeTypeZoneHostVehicle"/>
              <nextNodes><Port><entityTraversingType __type="SEntityTraversingNodeTypeItemPort" itemPortName=""/>
                <executeNodes><Forward __type="SInteractionLinkExecuteCreateInteractionLinkNode" linkedInteractionName="Open"/></executeNodes>
              </Port></nextNodes>
            </Root>
          </TraversingNodes></Tree>
        </PropertiesDataCore></Entity>"#);
        let xml = starbreaker_cryxml::from_bytes(&bytes).unwrap();
        let instance = overrides(&xml, xml.root());
        assert!(instance.replaces_traversal_tree);
        assert!(instance.traversal_links.is_empty());
    }

    #[test]
    fn ladder_mid_access_overrides() {
        let bytes = crate::test_xml::encode(r#"<Entity><PropertiesDataCore>
          <Ladder __type="LadderComponentParams" autoDismountOnHighestMidPointWhenNoTopAvailable="1">
            <autoMountableRadiusParametersAtBottom __type="AutoMountRadiusParams" radiusWhenWalking="0.45" />
            <midAccessPoints>
              <Element __type="LadderAccessPointParams" rungNumber="13" directionIncludesLeft="1">
                <leftEntryParams __type="LadderAccessClimbParams" autoMountRadius="0.85"
                  autoMountRadiusOffset="-0.2" approachAngle="55" facingAngle="62" />
              </Element>
            </midAccessPoints>
          </Ladder>
        </PropertiesDataCore></Entity>"#);
        let xml = starbreaker_cryxml::from_bytes(&bytes).unwrap();
        let values = overrides(&xml, xml.root());
        assert_eq!(values.ladder_fields["autoMountableRadiusParametersAtBottom.radiusWhenWalking"], "0.45");
        let mut ladder = serde_json::json!({
            "autoDismountOnHighestMidPointWhenNoTopAvailable": false,
            "directionAtTopIncludesLeft": false
        });
        crate::character::player::ladder_motion::apply_overrides(&mut ladder, &values.ladder_fields);
        assert_eq!(ladder, serde_json::json!({
            "autoDismountOnHighestMidPointWhenNoTopAvailable": true,
            "directionAtTopIncludesLeft": false
        }));
        assert_eq!(values.ladder_mid_points.unwrap(), vec![serde_json::json!({
            "rungNumber": 13,
            "directionIncludesLeft": true,
            "leftEntryParams": {"autoMountRadius": 0.85, "autoMountRadiusOffset": -0.2, "approachAngle": 55.0, "facingAngle": 62.0}
        })]);
    }
}
