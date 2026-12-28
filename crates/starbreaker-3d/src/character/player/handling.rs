//! What is heard when a player draws a weapon and puts it away. The game plays these sounds as fragments of the
//! player's own sound database (`SAnimatedCharacterComponentParams.soundDatabase`, beside the animation database), in
//! the audio scopes that its action controller gives the fragment; the scopes add their tags to the query.
//!
//! [`add_sounds`] fills the `sounds` field of the player-kit weapon entries.
use super::{
    loadouts::read,
    motion::{self, resolve},
    ports::{text, words},
    xml::{self, Node, Result},
};
use serde_json::{Value, json};
use starbreaker_p4k::MappedP4k;
use std::collections::{BTreeMap, BTreeSet};

/// The fragments of drawing a weapon and of putting it away, as the game's code requests them.
const FRAGMENTS: [&str; 2] = ["select", "deselect"];

/// The tags of the audio scopes that `fragment` plays in, or `None` when it plays in no such scope.
pub(super) fn audio_scope_tags(controller: &Node, fragment: &str) -> Option<Vec<String>> {
    let scopes = controller.child("ScopeDefs")?;
    let names = words(controller.child("FragmentDefs")?.child(fragment)?.attr("scopes"));
    let audio: Vec<&Node> = names.iter().filter_map(|n| scopes.child(n)).filter(|s| s.attr("context") == "Audio").collect();
    (!audio.is_empty()).then(|| audio.iter().flat_map(|s| words(s.attr("Tags"))).collect())
}

/// The trigger that starts a fragment's sound.
fn start_trigger(fragment: &Value) -> Option<&str> {
    let audio = fragment["procedurals"].as_array()?.iter().filter(|p| p["type"] == "Audio");
    audio
        .flat_map(|p| p["params"]["children"].as_array().into_iter().flatten())
        .filter(|p| p["name"] == "StartTrigger")
        .find_map(|p| p["attributes"]["value"].as_str().filter(|t| !t.is_empty()))
}

/// The item's own Mannequin tags (`AttachDef.mannequinTags`: its class, type and base) that its `Tags` do not name.
pub(super) fn class_tags(attach: &Value, tags: &[String]) -> Vec<String> {
    ["mannequinClassTag", "mannequinTypeTag", "mannequinBaseTag"]
        .iter()
        .flat_map(|field| words(text(&attach["mannequinTags"][field])))
        .filter(|tag| !tags.iter().any(|t| t.eq_ignore_ascii_case(tag)))
        .collect()
}

/// All tags a weapon entry asks the player's databases with: its `mannequin_tags` and its `class_tags`.
pub(super) fn weapon_tags(weapon: &Value) -> Vec<String> {
    ["mannequin_tags", "class_tags"]
        .iter()
        .flat_map(|field| weapon[field].as_array().into_iter().flatten())
        .filter_map(|t| t.as_str().map(str::to_owned))
        .collect()
}

/// Gives every weapon entry its `sounds`: `{fragment, trigger}` for each of [`FRAGMENTS`] that has one for the
/// weapon's `mannequin_tags` and `class_tags`. `character` is the player's `SAnimatedCharacterComponentParams`.
pub(super) fn add_sounds(p4k: &MappedP4k, character: &Value, weapons: &mut [Value]) -> Result<()> {
    let database = text(&character["soundDatabase"]);
    let controller = xml::parse(&read(p4k, text(&character["actionController"]))?)?;
    let mut docs = BTreeMap::new();
    for weapon in weapons {
        let mut sounds = Vec::new();
        for name in FRAGMENTS.into_iter().filter(|_| !database.is_empty()) {
            let Some(scope) = audio_scope_tags(&controller, name) else { continue };
            let mut tags = weapon_tags(weapon);
            tags.extend(scope);
            let mut fragments = Vec::new();
            motion::adb(p4k, database, &BTreeSet::from([name.to_owned()]), &tags, &mut BTreeSet::new(), &mut fragments, &mut docs)?;
            if let Some(trigger) = resolve(&fragments, name, &tags, &[]).and_then(start_trigger) {
                sounds.push(json!({"fragment":name,"trigger":trigger}));
            }
        }
        weapon["sounds"] = json!(sounds);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fragment_asks_with_the_tags_of_its_audio_scopes() {
        let controller = xml::parse(
            br#"<ControllerDef><FragmentDefs><select scopes="Hands+WeaponSound"/><walk scopes="Hands"/></FragmentDefs>
            <ScopeDefs><Hands context="Char3P" Tags="hands"/><WeaponSound context="Audio" Tags="sound"/></ScopeDefs></ControllerDef>"#,
        )
        .unwrap();
        let controller = controller.child("ControllerDef").cloned().unwrap_or(controller);
        assert_eq!(audio_scope_tags(&controller, "select"), Some(vec!["sound".to_owned()]));
        assert_eq!(audio_scope_tags(&controller, "walk"), None);
        assert_eq!(audio_scope_tags(&controller, "reload"), None);
    }

    #[test]
    fn class_tags_are_those_the_items_tags_do_not_name() {
        let attach = |class: &str| json!({"mannequinTags":{"mannequinClassTag":class,"mannequinTypeTag":"","mannequinBaseTag":""}});
        let tags = ["pistol".to_owned(), "Gun_01".to_owned()];
        assert_eq!(class_tags(&attach("gun_02"), &tags), ["gun_02"]);
        assert!(class_tags(&attach("gun_01"), &tags).is_empty());
        assert!(class_tags(&json!({}), &tags).is_empty());
    }

    /// Game data (skips without a Data.p4k): a weapon's own sounds, by its tags. One without sounds of its own has the
    /// database's fragment without tags, which there is for putting away only.
    #[test]
    fn a_rifle_is_heard_when_it_is_drawn_and_put_away() {
        let Some(p4k) = crate::test_p4k::p4k() else { return };
        let character = json!({"soundDatabase":"Animations/Mannequin/ADB/playerSounds.adb",
            "actionController":"Animations/Mannequin/ADB/playerControllerDefs.xml"});
        let mut weapons = [
            json!({"mannequin_tags":["behr_rifle_ballistic_01","stocked"]}),
            json!({"mannequin_tags":["no_such_weapon"]}),
            json!({"mannequin_tags":["pistol"],"class_tags":["behr_pistol_ballistic_01"]}),
        ];
        add_sounds(p4k, &character, &mut weapons).unwrap();
        assert_eq!(
            weapons[0]["sounds"],
            json!([{"fragment":"select","trigger":"Play_WPFA_Handling_BEHR_Rifle_P4AR_Select"},
                   {"fragment":"deselect","trigger":"Play_WPFA_Handling_BEHR_Rifle_P4AR_DeSelect"}])
        );
        assert_eq!(weapons[1]["sounds"], json!([{"fragment":"deselect","trigger":"Play_CMMB_Stow_Backpack"}]));
        assert_eq!(weapons[2]["sounds"][0]["trigger"], "Play_WPFA_Handling_BEHR_Pistol_S38_Handling_Select");
    }
}
