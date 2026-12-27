//! The scopes that a motion fragment plays in beside the body's own: the hold of the upper body, the aim pose, the
//! hands. The action controller gives each a tag, which it adds to the query and which the entry has to carry, and
//! the layers of the skeleton that it plays on.
use super::{
    motion::matches_query,
    ports::{subset, words},
    xml::{Node, Result},
};
use serde_json::{Value, json};

pub(super) struct Scope {
    pub name: String,
    first_layer: usize,
    layers: usize,
    pub tags: Vec<String>,
}

/// The scopes of the body (the root scope's context) that have a tag of their own, in the order of their layers.
pub(super) fn tagged(controller: &Node) -> Result<Vec<Scope>> {
    let Some(defs) = controller.child("ScopeDefs") else { return Ok(Vec::new()) };
    let Some(root) = defs.children.iter().find(|s| s.attr("alwaysRootScope") == "1") else { return Ok(Vec::new()) };
    let mut scopes = Vec::new();
    for s in defs.children.iter().filter(|s| s.attr("context") == root.attr("context")) {
        let tags = words(s.attr("Tags"));
        if !tags.is_empty() {
            let (first, count) = (s.number("layer", 0.0)?, s.number("numLayers", 0.0)?);
            scopes.push(Scope { name: s.tag.clone(), first_layer: first as usize, layers: count as usize, tags });
        }
    }
    scopes.sort_by_key(|s| s.first_layer);
    Ok(scopes)
}

/// The first skeleton layer of the body's scope among `names`; `None` when none of them is the body's.
pub(super) fn first_layer(controller: &Node, names: &[String]) -> Option<usize> {
    let defs = controller.child("ScopeDefs")?;
    let root = defs.children.iter().find(|s| s.attr("alwaysRootScope") == "1")?;
    let own = names.iter().filter_map(|n| defs.child(n)).filter(|s| s.attr("context") == root.attr("context"));
    own.filter_map(|s| s.attr("layer").parse().ok()).min()
}

/// The names of the scopes that `fragment` plays in for a state: the first override that fits, else its own.
pub(super) fn names(controller: &Node, fragment: &str, tags: &[String], frag_tags: &[String]) -> Option<Vec<String>> {
    let def = controller.child("FragmentDefs")?.child(fragment)?;
    let fits = |d: &&Node| subset(&words(d.attr("tags")), tags) && subset(&words(d.attr("fragTags")), frag_tags);
    Some(words(def.children.iter().find(fits).unwrap_or(def).attr("scopes")))
}

/// What `scope` plays for the fragment: the first entry that fits and carries the scope's tag. `None` when there is
/// none, or when that entry has neither a clip nor a procedural (it turns the scope off).
pub(super) fn entry(fragments: &[Value], scope: &Scope, fragment: &str, tags: &[String], frag_tags: &[String]) -> Option<Value> {
    let mut query = tags.to_vec();
    query.extend(scope.tags.iter().cloned());
    let own = |f: &&Value| {
        let tags: Vec<String> = f["tags"].as_array().into_iter().flatten().filter_map(|t| t.as_str().map(str::to_owned)).collect();
        subset(&scope.tags, &tags)
    };
    let mut entry = fragments.iter().filter(own).find(|f| matches_query(f, fragment, &query, frag_tags))?.clone();
    if let Some(layers) = entry["layers"].as_array_mut() {
        layers.retain(|l| l["layer"].as_u64().is_some_and(|n| (n as usize) < scope.layers));
    }
    let empty = |field: &str| entry[field].as_array().is_none_or(Vec::is_empty);
    if empty("layers") && empty("procedurals") {
        return None;
    }
    entry["scope"] = json!(scope.name);
    entry["first_layer"] = json!(scope.first_layer);
    Some(entry)
}

#[cfg(test)]
mod tests {
    use super::super::xml;
    use super::*;

    fn controller() -> Node {
        xml::parse(
            br#"<ControllerDef><FragmentDefs><Idle scopes="Body+Aim+Face"><Override tags="gun" scopes="Body+Aim+Hands"/></Idle></FragmentDefs>
            <ScopeDefs><Body layer="0" numLayers="3" context="Char" alwaysRootScope="1"/>
            <Hands layer="14" numLayers="1" context="Char" Tags="hands"/><Aim layer="10" numLayers="1" context="Char" Tags="aim"/>
            <Sound layer="0" numLayers="0" context="Audio" Tags="sound"/></ScopeDefs></ControllerDef>"#,
        )
        .unwrap()
    }
    fn tags(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn only_the_bodys_scopes_with_a_tag_count_in_the_order_of_their_layers() {
        let scopes = tagged(&controller()).unwrap();
        assert_eq!(scopes.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Aim", "Hands"]);
        assert_eq!(names(&controller(), "Idle", &tags(&["gun"]), &[]).unwrap(), ["Body", "Aim", "Hands"]);
        assert_eq!(names(&controller(), "Idle", &[], &[]).unwrap(), ["Body", "Aim", "Face"]);
        assert_eq!(first_layer(&controller(), &tags(&["Sound", "Hands", "Aim"])), Some(10));
        assert_eq!(first_layer(&controller(), &tags(&["Sound"])), None);
    }

    #[test]
    fn a_scope_plays_only_entries_that_carry_its_tag() {
        let scopes = tagged(&controller()).unwrap();
        let clip = |layer: u32| json!({"animation":"a","layer":layer});
        let entries = [
            json!({"fragment":"Idle","guid":"body","tags":["gun"],"frag_tags":[],"layers":[clip(0)],"procedurals":[]}),
            json!({"fragment":"Idle","guid":"off","tags":["aim","crouch"],"frag_tags":[],"layers":[],"procedurals":[]}),
            json!({"fragment":"Idle","guid":"aim","tags":["aim","gun"],"frag_tags":[],"layers":[clip(0),clip(1)],"procedurals":[]}),
        ];
        let found = entry(&entries, &scopes[0], "Idle", &tags(&["gun"]), &[]).unwrap();
        assert_eq!((&found["guid"], &found["scope"], &found["first_layer"]), (&json!("aim"), &json!("Aim"), &json!(10)));
        assert_eq!(found["layers"].as_array().unwrap().len(), 1, "a scope has no more layers than its own");
        assert!(entry(&entries, &scopes[0], "Idle", &tags(&["gun", "crouch"]), &[]).is_none(), "an empty entry wins and turns it off");
        assert!(entry(&entries, &scopes[1], "Idle", &tags(&["gun"]), &[]).is_none(), "the body's entry is not the hands'");
    }
}
