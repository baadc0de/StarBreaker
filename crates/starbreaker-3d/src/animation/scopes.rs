//! Which option of a Mannequin fragment plays in which scope of its controller.
//!
//! A fragment is installed on every scope its controller names for it, and each scope chooses its own option: the
//! one whose tags are all among the scope's own tags (`ScopeDefs`) and the entity's (`SAnimationControllerParams.Tags`),
//! the most specific first. A ship's landing gear is one fragment with the legs in the tagged option and the hull doors
//! in the untagged one, and both play. A scope also names the character it animates (its context: the entity itself, or
//! a leg), so the hull's clip does not move the legs that have one of the same name. [`ControllerScopes`] reads the
//! controller, [`assign_option_scopes`] writes the result as each option's `scopes`, `contexts` and `when_tags`.

use std::collections::HashMap;

use serde_json::Value;

use super::AnimationControllerSource;
use super::matching::split_tag_list;

/// The entry of an option's `contexts` for the entity itself and its children without a scope context of their own.
const OWN: &str = "Self";

/// The scopes that a fragment takes when its tags fit: its own definition has none, an override some.
#[derive(Debug)]
struct Definition {
    tags: Vec<String>,
    frag_tags: Vec<String>,
    scopes: Vec<String>,
}

/// The scopes of a controller: which a fragment takes, and the tags each asks with. A name is not always written in one
/// case (the Freelancer MAX lists `LandingGearRight` and defines `LandingGearright`), so all keys are lower-case.
#[derive(Debug, Default)]
pub(super) struct ControllerScopes {
    /// By fragment: its overrides in the controller's order, its own definition last.
    fragments: HashMap<String, Vec<Definition>>,
    /// Lower-case tags by scope name.
    tags: HashMap<String, Vec<String>>,
    /// The context by scope name.
    contexts: HashMap<String, String>,
    /// Authored metadata for export, keyed the same way as scope matching.
    scope_defs: HashMap<String, Value>,
}

impl ControllerScopes {
    pub(super) fn read(xml: &starbreaker_cryxml::CryXml) -> Self {
        // Names are written in more than one case (`Tags` in most controllers' scopes, `tags` in the others).
        let words = |node, key: &str| {
            let value = xml.node_attributes(node).find(|(name, _)| name.eq_ignore_ascii_case(key)).map(|(_, value)| value);
            split_tag_list(value.unwrap_or_default())
        };
        let definition = |node| Definition {
            tags: lower_tags(words(node, "tags")),
            frag_tags: lower_tags(words(node, "fragTags")),
            scopes: words(node, "scopes"),
        };
        let mut result = Self::default();
        for section in xml.node_children(xml.root()) {
            for node in xml.node_children(section) {
                let name = xml.node_tag(node).to_ascii_lowercase();
                match xml.node_tag(section) {
                    "FragmentDefs" => {
                        let own = Definition { tags: Vec::new(), frag_tags: Vec::new(), scopes: words(node, "scopes") };
                        let all = xml.node_children(node).map(definition).chain([own]).collect();
                        result.fragments.insert(name, all);
                    }
                    "ScopeDefs" => {
                        let context = words(node, "context").concat();
                        let tags = words(node, "tags");
                        let mut scope = serde_json::json!({"tags": tags});
                        if !context.is_empty() {
                            scope["context"] = serde_json::json!(context);
                        }
                        if let Some(layer) = xml.node_attributes(node)
                            .find(|(key, _)| key.eq_ignore_ascii_case("layer"))
                            .and_then(|(_, layer)| layer.parse::<i64>().ok())
                        {
                            scope["layer"] = serde_json::json!(layer);
                        }
                        result.scope_defs.insert(name.clone(), scope);
                        result.contexts.insert(name.clone(), context);
                        result.tags.insert(name, lower_tags(tags));
                    }
                    _ => {}
                }
            }
        }
        result
    }

    /// The scopes that `fragment` takes with these tags; `None` when the controller names none for it.
    fn of(&self, fragment: &str, frag_tags: &[String], entity_tags: &[String]) -> Option<&[String]> {
        let within = |tags: &[String], all: &[String]| tags.iter().all(|tag| all.contains(tag));
        let mut definitions = self.fragments.get(&fragment.to_ascii_lowercase())?.iter();
        let fits = definitions.find(|d| within(&d.tags, entity_tags) && within(&d.frag_tags, frag_tags))?;
        Some(fits.scopes.as_slice()).filter(|scopes| !scopes.is_empty())
    }

    fn tags_of(&self, scope: &str) -> &[String] {
        self.tags.get(&scope.to_ascii_lowercase()).map(Vec::as_slice).unwrap_or_default()
    }

    fn scope_definition(&self, name: &str) -> Value {
        let mut scope = self.scope_defs.get(&name.to_ascii_lowercase()).cloned()
            .unwrap_or_else(|| serde_json::json!({"tags": []}));
        scope["name"] = serde_json::json!(name);
        scope
    }
}

fn lower_tags(tags: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut tags: Vec<String> = tags.into_iter().map(|tag| tag.to_ascii_lowercase()).filter(|tag| !tag.is_empty()).collect();
    tags.sort();
    tags.dedup();
    tags
}

fn option_tags(option: &Value, key: &str) -> Vec<String> {
    lower_tags(option[key].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string))
}

/// Write each option's `scopes`: those of its fragment's scopes in which it is chosen among the options with the same
/// `frag_tags`. Several options stay in one scope when their tags are the same (the game draws one by weight). Where
/// none matches, those that want a tag no scope has stay (only the running game sets such a tag: a weapon's fire mode, a
/// ship's state). Where one matches, such an option is chosen only once its tags are set: `scopes` are then the scopes
/// that would choose it, and `when_tags` the tags it waits for. An option that no scope can choose gets an empty list;
/// one whose fragment the controller names no scopes for gets no list.
///
/// For an entity with children of their own contexts, also `contexts`: the characters those scopes animate, `Self` and
/// the children's. Without any that is known the field is left out.
pub(super) fn assign_option_scopes(options: &mut [Value], controller: &ControllerScopes, source: &AnimationControllerSource) {
    let entity_tags = lower_tags(source.tags.iter().cloned());
    let context_of = |scope: &&str| {
        let context = controller.contexts.get(&scope.to_ascii_lowercase())?;
        let named = |contexts: &[String]| contexts.iter().find(|c| c.eq_ignore_ascii_case(context)).cloned();
        named(&source.child_contexts).or_else(|| named(&source.own_contexts).map(|_| OWN.to_string()))
    };
    let mut groups: HashMap<(String, Vec<String>), Vec<usize>> = HashMap::new();
    for (index, option) in options.iter().enumerate() {
        let fragment = option["fragment"].as_str().unwrap_or_default().to_string();
        groups.entry((fragment, option_tags(option, "frag_tags"))).or_default().push(index);
    }
    for ((fragment, frag_tags), members) in groups {
        let Some(scopes) = controller.of(&fragment, &frag_tags, &entity_tags) else { continue };
        let tags: Vec<Vec<String>> = members.iter().map(|&index| option_tags(&options[index], "tags")).collect();
        // For each option the scopes that choose it, and those that would with more tags set.
        let mut chosen: Vec<(Vec<&str>, Vec<&str>)> = vec![Default::default(); members.len()];
        for scope in scopes {
            let scope_tags = controller.tags_of(scope);
            let matches = |tags: &Vec<String>| tags.iter().all(|tag| scope_tags.contains(tag) || entity_tags.contains(tag));
            // Whether a tag that is missing here is the running game's to set, and not another scope's.
            let open = |tags: &Vec<String>| {
                tags.iter().all(|tag| scope_tags.contains(tag) || !controller.tags.values().any(|tags| tags.contains(tag)))
            };
            let most = tags.iter().filter(|tags| matches(tags)).map(Vec::len).max();
            for ((now, later), tags) in chosen.iter_mut().zip(&tags) {
                if most.map_or_else(|| open(tags), |most| tags.len() == most && matches(tags)) {
                    now.push(scope);
                } else if most.is_some_and(|most| tags.len() >= most && !matches(tags) && open(tags)) {
                    later.push(scope);
                }
            }
        }
        for (&index, (now, later)) in members.iter().zip(&chosen) {
            let waits = now.is_empty() && !later.is_empty();
            let chosen = if waits { later } else { now };
            options[index]["scopes"] = serde_json::json!(chosen);
            options[index]["scope_defs"] = chosen.iter().map(|name| controller.scope_definition(name)).collect();
            if waits {
                let missing = |tag: &&Value| {
                    let tag = tag.as_str().unwrap_or_default().to_ascii_lowercase();
                    !tag.is_empty() && !entity_tags.contains(&tag) && !chosen.iter().any(|scope| controller.tags_of(scope).contains(&tag))
                };
                options[index]["when_tags"] = options[index]["tags"].as_array().into_iter().flatten().filter(missing).cloned().collect();
            }
            let mut contexts: Vec<String> = Vec::new();
            for context in chosen.iter().filter_map(context_of) {
                if !contexts.contains(&context) {
                    contexts.push(context);
                }
            }
            if !source.child_contexts.is_empty() && !contexts.is_empty() {
                options[index]["contexts"] = serde_json::json!(contexts);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn controller(text: &str) -> ControllerScopes {
        ControllerScopes::read(&starbreaker_cryxml::from_bytes(&crate::test_xml::encode(text)).unwrap())
    }

    /// The shape of a ship's controller: three gear scopes with a tag of their own, one for the ship itself.
    const GEAR: &str = r#"<ControllerDef>
        <Tags filename="tags.xml"/><Fragments filename="fragments.xml"/>
        <FragmentDefs><Gear scopes="front+Left+Whole"/>
            <Turret scopes="Turret"><Override tags="" fragTags="Stow" scopes="Turret+Whole"/></Turret></FragmentDefs>
        <ScopeDefs>
            <Front layer="0" context="Front" Tags="Gear_Leg"/><Left layer="0" context="Left" tags="gear_leg"/>
            <Whole layer="6" context="Ship"/><Turret layer="7" context="Ship"/>
        </ScopeDefs></ControllerDef>"#;

    fn option(fragment: &str, tags: &[&str], frag_tags: &[&str]) -> Value {
        json!({"fragment": fragment, "tags": tags, "frag_tags": frag_tags})
    }

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    fn scopes(mut options: Vec<Value>, entity: &[&str]) -> Vec<Value> {
        assign_option_scopes(&mut options, &controller(GEAR), &AnimationControllerSource { tags: strings(entity), ..Default::default() });
        options.iter().map(|option| option.get("scopes").cloned().unwrap_or(Value::Null)).collect()
    }

    #[test]
    fn each_scope_takes_the_option_with_its_own_tag_and_the_rest_the_untagged_one() {
        assert_eq!(
            scopes(vec![option("Gear", &[], &["Deploy"]), option("Gear", &["Gear_Leg"], &["Deploy"])], &[]),
            [json!(["Whole"]), json!(["front", "Left"])],
            "also where the fragment writes a scope's name in another case"
        );
    }

    #[test]
    fn an_option_names_the_characters_its_scopes_animate_when_there_are_several() {
        let contexts = |children: &[&str], frag_tags: &[&str]| {
            let mut options = vec![option("Gear", &[], frag_tags), option("Gear", &["Gear_Leg"], frag_tags), option("Turret", &[], frag_tags)];
            let source = AnimationControllerSource { own_contexts: strings(&["Ship"]), child_contexts: strings(children), ..Default::default() };
            assign_option_scopes(&mut options, &controller(GEAR), &source);
            options.iter().map(|option| option["contexts"].clone()).collect::<Vec<_>>()
        };
        assert_eq!(contexts(&["front", "Left"], &[]), [json!(["Self"]), json!(["front", "Left"]), json!(["Self"])]);
        assert_eq!(contexts(&["Front"], &[]), [json!(["Self"]), json!(["Front"]), json!(["Self"])], "a leg that the ship has not");
        assert_eq!(contexts(&["Right"], &[]), [json!(["Self"]), Value::Null, json!(["Self"])], "no character is known");
        assert_eq!(contexts(&[], &[]), [Value::Null, Value::Null, Value::Null], "one character: nothing to tell apart");
    }

    #[test]
    fn frag_tags_are_chosen_by_the_caller_and_do_not_compete() {
        assert_eq!(
            scopes(vec![option("Gear", &[], &["Deploy"]), option("Gear", &["Gear_Leg"], &["Retract"])], &[]),
            [json!(["front", "Left", "Whole"]), json!(["front", "Left"])],
            "nothing plays on the ship's own scope for a fragment that only has the legs"
        );
    }

    #[test]
    fn the_entity_s_own_tag_is_the_more_specific_one() {
        let options = || vec![option("Turret", &[], &[]), option("Turret", &["Ship_A"], &[]), option("Turret", &["Ship_B"], &[])];
        assert_eq!(scopes(options(), &["ship_a"])[..2], [json!([]), json!(["Turret"])]);
        assert_eq!(scopes(options(), &[""])[0], json!(["Turret"]));
        let mut foreign = vec![option("Turret", &[], &[]), option("Turret", &["Gear_Leg"], &[])];
        assign_option_scopes(&mut foreign, &controller(GEAR), &AnimationControllerSource::default());
        assert_eq!(foreign[1]["scopes"], json!([]), "a tag of another scope is never set here");
        assert!(foreign[1].get("when_tags").is_none());
    }

    #[test]
    fn an_option_for_a_state_of_the_running_game_waits_for_its_tags() {
        let mut options = vec![
            option("Turret", &["ship_a"], &[]),
            option("Turret", &["Ship_A", "Single"], &[]),
            option("Turret", &["Fast"], &[]),
            option("Gear", &["Gear_Leg", "Damaged"], &[]),
            option("Gear", &["Gear_Leg"], &[]),
            option("Gear", &["Damaged"], &["Fold"]),
        ];
        assign_option_scopes(&mut options, &controller(GEAR), &AnimationControllerSource { tags: strings(&["Ship_A"]), ..Default::default() });
        let result = |index: usize| (options[index]["scopes"].clone(), options[index]["when_tags"].clone());
        assert_eq!(result(0), (json!(["Turret"]), Value::Null));
        assert_eq!(result(1), (json!(["Turret"]), json!(["Single"])), "only what the entity has not");
        assert_eq!(result(2), (json!(["Turret"]), json!(["Fast"])));
        assert_eq!(result(3), (json!(["front", "Left"]), json!(["Damaged"])));
        assert_eq!(result(4), (json!(["front", "Left"]), Value::Null));
        assert_eq!(result(5), (json!(["front", "Left", "Whole"]), Value::Null), "nothing else to play: it does not wait");
    }

    #[test]
    fn equal_options_share_a_scope_and_unknown_tags_leave_it_to_all() {
        assert_eq!(scopes(vec![option("Turret", &[], &[]), option("Turret", &[], &[])], &[]), [json!(["Turret"]), json!(["Turret"])]);
        assert_eq!(
            scopes(vec![option("Turret", &["Combat"], &[]), option("Turret", &["Combat", "Fast"], &[])], &[]),
            [json!(["Turret"]), json!(["Turret"])]
        );
        assert_eq!(scopes(vec![option("Other", &[], &[])], &[]), [Value::Null], "a fragment the controller does not name");
    }

    #[test]
    fn an_override_gives_a_fragment_other_scopes_for_its_frag_tags() {
        assert_eq!(
            scopes(vec![option("Turret", &[], &["Aim"]), option("Turret", &[], &["Stow", "Fast"])], &[]),
            [json!(["Turret"]), json!(["Turret", "Whole"])]
        );
    }
}
