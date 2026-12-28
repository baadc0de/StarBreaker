//! Loading platforms of an interior (a hangar's ship elevator and freight pad): which platform, gates and light group
//! belong together, from the manager that operates them (`SCLoadingPlatformManagerParams`, an entity without geometry):
//!
//! - [`ManagerParams`]: the manager's fields this exporter reads, the class's values with the `.soc` instance's over them.
//! - [`resolve`]: its references as entities of the export. A reference is a path: the `guid`s of the child containers to
//!   go down through, seen from the manager's own container, then the entity's id (`<child guid>,<entity id>`). A container
//!   may be placed more than once, so a target is the placed container's index with the entity's id.
//! - A reference that names nothing exported, or something of another kind, is reported in `unresolved` (and logged), never
//!   guessed.

use std::collections::{BTreeMap, HashMap};

use starbreaker_datacore::query::value::Value;

use super::interior_entities::field;
use super::interior_interactions::{boolean, text};
use super::interiors::InteriorContainerData;

/// The light state the manager gives its light group while the platform is at rest, moving or blocked
/// (`lightGroupParams`): names of the group's own states (`light_group.interactions[].light_state`).
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub(crate) struct LightStates {
    pub idle_closed: Option<String>,
    pub in_transit: Option<String>,
    pub idle_open: Option<String>,
    pub obstructed: Option<String>,
}

/// `SCLoadingPlatformManagerParams`; a reference that is not authored is empty.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ManagerParams {
    pub has_loading_gate: bool,
    pub has_front_gate: bool,
    pub platform: String,
    pub loading_gate: String,
    pub front_gate: String,
    pub light_group: String,
    pub light_states: LightStates,
}

impl ManagerParams {
    pub(crate) fn of_class(component: &Value) -> Self {
        let mut params = Self::default();
        for name in ["hasLoadingGate", "hasFrontGate"] {
            if let Some(value) = field(component, name).and_then(boolean) {
                params.set(name, if value { "1" } else { "0" });
            }
        }
        for group in ["loadingPlatformEntityReferences", "lightGroupParams"] {
            if let Some(Value::Object { fields, .. }) = field(component, group) {
                for (name, value) in fields {
                    if let Some(value) = text(value) {
                        params.set(&format!("{group}.{name}"), value);
                    }
                }
            }
        }
        params
    }

    /// The instance's values (`EntityOverrides::loading_platform_fields`) over the class's.
    pub(crate) fn with_overrides(mut self, fields: &BTreeMap<String, String>) -> Self {
        for (path, value) in fields {
            self.set(path, value);
        }
        self
    }

    fn set(&mut self, path: &str, value: &str) {
        let flag = value == "1" || value.eq_ignore_ascii_case("true");
        let name = || Some(value.to_string()).filter(|v| !v.is_empty());
        match path {
            "hasLoadingGate" => self.has_loading_gate = flag,
            "hasFrontGate" => self.has_front_gate = flag,
            "loadingPlatformEntityReferences.loadingPlatform" => self.platform = value.to_string(),
            "loadingPlatformEntityReferences.loadingGate" => self.loading_gate = value.to_string(),
            "loadingPlatformEntityReferences.frontGate" => self.front_gate = value.to_string(),
            "lightGroupParams.lightGroupEntityReference" => self.light_group = value.to_string(),
            "lightGroupParams.platformIdleClosedLightState" => self.light_states.idle_closed = name(),
            "lightGroupParams.platformInTransitLightState" => self.light_states.in_transit = name(),
            "lightGroupParams.platformIdleOpenLightState" => self.light_states.idle_open = name(),
            "lightGroupParams.platformObstructedLightState" => self.light_states.obstructed = name(),
            _ => {}
        }
    }
}

/// An exported entity: the index of its container (`interiors[]`) and its id there.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub(crate) struct Target {
    pub interior: usize,
    pub entity_id: String,
}

/// A reference that names no exported entity of the kind it needs.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub(crate) struct Unresolved {
    /// `platform`, `loading_gate`, `front_gate` or `light_group`.
    pub reference: &'static str,
    /// As authored.
    pub value: String,
    pub reason: &'static str,
}

/// A loading platform with its gates and lights, listed in its manager's container.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub(crate) struct LoadingPlatform {
    /// The manager's.
    pub entity_id: String,
    pub entity_name: Option<String>,
    pub entity_class_guid: Option<String>,
    pub entity_class: String,
    pub platform: Option<Target>,
    /// Closes the shaft above the lowered platform; `None` also when the manager has none.
    pub loading_gate: Option<Target>,
    /// Closes the way onto the platform; `None` also when the manager has none.
    pub front_gate: Option<Target>,
    pub light_group: Option<Target>,
    pub light_states: LightStates,
    pub unresolved: Vec<Unresolved>,
}

impl LoadingPlatform {
    pub(crate) fn to_json(&self) -> serde_json::Value {
        serde_json::to_value(self).unwrap_or_default()
    }

    /// The containers were appended to others: every index moves by `by`.
    pub(crate) fn shift(&mut self, by: usize) {
        for target in [&mut self.platform, &mut self.loading_gate, &mut self.front_gate, &mut self.light_group].into_iter().flatten() {
            target.interior += by;
        }
    }
}

/// A manager met while the containers are built; its references need all of them.
pub(crate) struct Manager {
    pub interior: usize,
    pub entity_id: String,
    pub entity_name: Option<String>,
    pub entity_class_guid: Option<String>,
    pub entity_class: String,
    pub params: ManagerParams,
}

/// What an exported entity can be for a loading platform.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Role {
    Door,
    LightGroup,
    Other,
}

/// One placed container: the `guid`s of the child containers from its tree's root down to it, and its exported entities.
pub(crate) struct Container {
    pub path: Vec<String>,
    pub entities: HashMap<String, Role>,
}

impl Container {
    pub(crate) fn of(path: &[String], data: &InteriorContainerData) -> Self {
        let placements = data.placements.iter().filter_map(|p| {
            Some((p.identity.entity_id.clone()?, if p.identity.door.is_some() { Role::Door } else { Role::Other }))
        });
        let entities = data.entities.iter().map(|e| {
            let role = if e.light_group.is_some() { Role::LightGroup } else if e.door.is_some() { Role::Door } else { Role::Other };
            (e.entity_id.clone(), role)
        });
        Self { path: path.to_vec(), entities: placements.chain(entities).collect() }
    }
}

/// The entity `reference` names, seen from container `from`. An empty path starts a tree: the containers of another tree are
/// never searched.
fn target(containers: &[Container], from: usize, reference: &str, role: Role) -> Result<Target, &'static str> {
    let mut down: Vec<&str> = reference.split(',').map(str::trim).collect();
    let entity = down.pop().filter(|id| crate::socpak::is_nonzero_guid(id)).ok_or("not authored")?;
    let root = (0..=from).rev().find(|&i| containers[i].path.is_empty()).ok_or("the container has no root")?;
    let same = |a: &str, b: &str| !a.is_empty() && a.eq_ignore_ascii_case(b);
    let own = &containers[from].path;
    let mut tree = containers[root..].iter().enumerate().take_while(|(i, c)| *i == 0 || !c.path.is_empty());
    let (offset, container) = tree
        .find(|(_, c)| {
            c.path.len() == own.len() + down.len()
                && c.path.iter().map(String::as_str).zip(own.iter().map(String::as_str).chain(down.iter().copied())).all(|(a, b)| same(a, b))
        })
        .ok_or("no such container")?;
    let (id, found) = container.entities.iter().find(|(id, _)| same(id, entity)).ok_or("no such exported entity")?;
    if *found != role {
        return Err("an entity of another kind");
    }
    Ok(Target { interior: root + offset, entity_id: id.clone() })
}

/// The manager's loading platform with its references resolved.
pub(crate) fn resolve(manager: Manager, containers: &[Container]) -> LoadingPlatform {
    let ManagerParams { has_loading_gate, has_front_gate, platform, loading_gate, front_gate, light_group, light_states } = manager.params;
    let mut unresolved = Vec::new();
    let mut find = |reference: &'static str, wanted: bool, value: String, role: Role| {
        if !wanted {
            return None;
        }
        target(containers, manager.interior, &value, role)
            .map_err(|reason| {
                log::warn!("[interior] loading platform {} ({}): {reference} {value:?}: {reason}", manager.entity_class, manager.entity_id);
                unresolved.push(Unresolved { reference, value, reason });
            })
            .ok()
    };
    let platform = find("platform", true, platform, Role::Door);
    let loading_gate = find("loading_gate", has_loading_gate, loading_gate, Role::Door);
    let front_gate = find("front_gate", has_front_gate, front_gate, Role::Door);
    // A manager may have no light group.
    let light_group = find("light_group", !light_group.is_empty(), light_group, Role::LightGroup);
    LoadingPlatform {
        entity_id: manager.entity_id,
        entity_name: manager.entity_name,
        entity_class_guid: manager.entity_class_guid,
        entity_class: manager.entity_class,
        platform,
        loading_gate,
        front_gate,
        light_group,
        light_states,
        unresolved,
    }
}

#[cfg(test)]
#[path = "loading_platforms_tests.rs"]
mod tests;
