//! A vehicle's implementation XML as the game reads it for one record.
//!
//! Several ships share one file (`VehicleComponentParams.vehicleDefinition`); a record picks its own among the file's
//! `<Modifications>` (`VehicleComponentParams.modification`). A `<Modification>` changes the file in this order:
//!
//! 1. its `parent`, another modification of the file, first;
//! 2. its `patchFile`, named relative to the base file's folder without `.xml`: each child of that file's root stands in
//!    for the element of the same `id`, whole, wherever the base file has it (the root `<Vehicle>` included);
//! 3. its `<Elems>`: `<Elem idRef name value/>` sets one attribute of the elements of that `id`, of one that came with a
//!    patch file too. The last line for an attribute counts; `idRef` and `name` are compared in any case.
//!
//! A `<Part>` with `skipPart` set, by the file itself or by a modification, does not exist in the game, nor do the parts
//! below it (reference: `StarCitizen.exe` 4.10.201.48085 `sub_1404ba310`, `sub_140588180`, `sub_1405b3000`).
//!
//! [`vehicle_file`] applies all of it, so that no reader of the file has to know about modifications.
use starbreaker_cryxml::{CryXml, Element};
use starbreaker_datacore::{Database, types::Record};
use starbreaker_p4k::MappedP4k;
use std::collections::{BTreeSet, HashMap};

/// The file of one record with its modification applied, without the parts that are skipped and the list of modifications.
#[derive(Debug, Clone, Default)]
pub struct VehicleFile {
    pub root: Element,
    /// The item ports that the file declares and this vehicle does not have, because their part is skipped or a patch file
    /// stands in for it: its default loadout can still name them, and the game fits nothing there. A port that the record
    /// itself declares (`SItemPortContainerComponentParams`) is there, whatever the file says about a part of its name.
    pub absent_ports: BTreeSet<String>,
}

/// The vehicle file of a record; `None` when the record names none. What a modification refers to and the archive does
/// not hold is left out with a warning, as the game does; a base file that cannot be read is an error.
pub fn vehicle_file(db: &Database, p4k: &MappedP4k, record: &Record) -> Result<Option<VehicleFile>, String> {
    let query = |path: &str| -> Result<Vec<String>, String> {
        let path = db.compile_path::<String>(record.struct_id(), path).map_err(|e| e.to_string())?;
        let values = db.query::<String>(&path, record).map_err(|e| e.to_string())?;
        Ok(values.into_iter().filter(|value| !value.is_empty()).collect())
    };
    let Some(base) = query("Components[VehicleComponentParams].vehicleDefinition")?.pop() else { return Ok(None) };
    let modification = query("Components[VehicleComponentParams].modification")?.pop();
    let own_ports = query("Components[SItemPortContainerComponentParams].Ports.Name")?;
    let read = |path: &str| -> Result<Element, String> {
        let path = super::datacore_path_to_p4k(path);
        let entry = p4k.entry_case_insensitive(&path).ok_or_else(|| format!("{path}: archive entry missing"))?;
        let bytes = p4k.read(entry).map_err(|e| format!("{path}: {e}"))?;
        starbreaker_cryxml::from_bytes(&bytes).map(|xml| Element::from(&xml)).map_err(|e| format!("{path}: {e}"))
    };
    let base = base.replace('\\', "/");
    let folder = base.rsplit_once('/').map_or("", |(folder, _)| folder);
    let patch = |name: &str| read(&format!("{folder}/{}.xml", name.replace('\\', "/")));
    Ok(Some(applied(&read(&base)?, modification.as_deref(), &patch, &own_ports)))
}

/// Visits the vehicle file of a record, when it has one. One that cannot be read must not prevent the export of geometry or
/// lights: it is diagnosed, and nothing is visited.
pub(super) fn visit_vehicle_xml(db: &Database, p4k: &MappedP4k, record: &Record, visit: impl FnOnce(&CryXml, &VehicleFile)) {
    match vehicle_file(db, p4k, record) {
        Ok(Some(file)) => {
            let bytes = file.root.to_cryxmlb();
            match starbreaker_cryxml::from_bytes(&bytes) {
                Ok(xml) => visit(&xml, &file),
                Err(error) => log::warn!("Vehicle XML: {error}; continuing without it"),
            }
        }
        Ok(None) => {}
        Err(error) => log::warn!("Vehicle XML {error}; continuing without it"),
    }
}

/// What a modification changes.
#[derive(Default)]
struct Changes {
    /// Element `id` -> the element that stands in for it.
    elements: HashMap<String, Element>,
    /// Element `id` in lower case -> the attributes set on it, in file order.
    attributes: HashMap<String, Vec<(String, String)>>,
}

impl Changes {
    fn take(&mut self, file: &Element, name: &str, patch: &dyn Fn(&str) -> Result<Element, String>, children: &mut Vec<String>) {
        let named = |m: &&Element| m.tag == "Modification" && m.attribute("name").is_some_and(|n| n.eq_ignore_ascii_case(name));
        let Some(modification) = file.child("Modifications").and_then(|m| m.children.iter().find(named)) else {
            log::warn!("Vehicle XML: no modification '{name}'; the vehicle is read without it");
            return;
        };
        children.push(name.to_ascii_lowercase());
        if let Some(parent) = modification.attribute("parent").filter(|p| !p.is_empty() && !children.contains(&p.to_ascii_lowercase())) {
            self.take(file, parent, patch, children);
        }
        if let Some(path) = modification.attribute("patchFile").filter(|path| !path.is_empty()) {
            match patch(path) {
                Ok(patch) => {
                    let by_id = patch.children.into_iter().filter_map(|e| Some((e.attribute("id")?.to_owned(), e)));
                    self.elements.extend(by_id);
                }
                Err(error) => log::warn!("Vehicle XML: modification '{name}': {error}; continuing without this file"),
            }
        }
        for elem in modification.child("Elems").map_or(&[][..], |elems| &elems.children) {
            if let (Some(id), Some(name), Some(value)) = (elem.attribute("idRef"), elem.attribute("name"), elem.attribute("value")) {
                self.attributes.entry(id.to_ascii_lowercase()).or_default().push((name.to_owned(), value.to_owned()));
            }
        }
    }

    /// `element` as changed. `within`: the ids of the elements it is inside of, which do not stand in for themselves again.
    fn apply(&self, element: &Element, within: &mut Vec<String>, skipped: &mut Vec<Element>) -> Element {
        let id = element.attribute("id").map(str::to_owned);
        let stand_in = id.as_ref().filter(|id| !within.contains(id)).and_then(|id| self.elements.get(id));
        let source = stand_in.unwrap_or(element);
        let mut out = Element { children: Vec::new(), ..source.clone() };
        if let Some(set) = source.attribute("id").and_then(|id| self.attributes.get(&id.to_ascii_lowercase())) {
            for (name, value) in set {
                out.set_attribute(name, value);
            }
        }
        if let Some(id) = &id {
            within.push(id.clone());
        }
        for child in &source.children {
            let child = self.apply(child, within, skipped);
            if child.tag == "Part" && child.attribute("skipPart").is_some_and(is_set) {
                skipped.push(child);
            } else {
                out.children.push(child);
            }
        }
        if id.is_some() {
            within.pop();
        }
        out
    }
}

/// A flag of the file: `true`, or a number other than zero.
fn is_set(value: &str) -> bool {
    let value = value.trim();
    value.eq_ignore_ascii_case("true") || value.parse::<f64>().is_ok_and(|n| n != 0.0)
}

fn applied(
    file: &Element,
    modification: Option<&str>,
    patch: &dyn Fn(&str) -> Result<Element, String>,
    own_ports: &[String],
) -> VehicleFile {
    let mut changes = Changes::default();
    if let Some(name) = modification {
        changes.take(file, name, patch, &mut Vec::new());
    }
    let mut skipped = Vec::new();
    let mut root = changes.apply(file, &mut Vec::new(), &mut skipped);
    root.children.retain(|child| child.tag != "Modifications");
    let mut absent_ports: BTreeSet<String> = std::iter::once(file).chain(&skipped).flat_map(item_ports).map(str::to_owned).collect();
    for port in item_ports(&root).chain(own_ports.iter().map(String::as_str)) {
        absent_ports.remove(port);
    }
    VehicleFile { root, absent_ports }
}

/// The names of the parts at or below `element` that carry an item port.
fn item_ports(element: &Element) -> impl Iterator<Item = &str> {
    element
        .descendants()
        .filter(|part| part.tag == "Part" && part.child("ItemPort").is_some())
        .filter_map(|part| part.attribute("name").filter(|name| !name.is_empty()))
}

#[cfg(test)]
#[path = "vehicle_xml_tests.rs"]
mod tests;
