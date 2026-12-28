//! A kit sheet ranks below the styles of the canvases that hold the component.
//!
//! A component template is a canvas of its own, and its kit sheet
//! (`sk_<brand>_buttonsecondarystyles`) is part of that canvas's styles. The game
//! styles a node with its own canvas first and then with each canvas around it, so
//! the outer canvas wins (StarCitizen.exe 4.10.201.48085 sub_1422f1fb0, and
//! sub_1422939c0 for the default "optimised" path). The light panel relies on it:
//! `LightControl_Component` gives its buttons' icons `SizeY 0.55` over the kit's
//! `RootIcon SizeY 1`, and its rows a look of their own for the selected state.

use super::*;
use crate::bb_scene::BbScene;
use crate::bb_style_engine::{StyleSheet, Tier};
use crate::defaults::DefaultValueRegistry;

const ROOT_TAG: &str = "21788313-6aff-45b4-a3ad-fdc62b1cf849";
const ICON_TAG: &str = "91fd1afb-05f3-4736-bfbe-704b9e16fef1";
const SELECTED_TAG: &str = "797684dc-56d9-452f-9496-e0b7a2ae8dac";
const PANEL_URL: &str = "file://./test_light_control.json";

fn number(field: &str, value: f64) -> serde_json::Value {
    serde_json::json!({"_Type_": "BuildingBlocks_FieldModifierNumber", "field": field, "value": value})
}

fn has_tag(tag: &str) -> serde_json::Value {
    serde_json::json!({"_Type_": "BuildingBlocks_StyleSelectorConditionTag", "tag": {"_RecordId_": tag}})
}

fn entry(name: &str, conditions: Vec<serde_json::Value>, modifiers: Vec<serde_json::Value>) -> serde_json::Value {
    serde_json::json!({
        "_Type_": "BuildingBlocks_StyleEntry", "name": name,
        "conditionsList": [{"conditions": conditions}], "modifiers": modifiers
    })
}

fn icon_entry(name: &str, modifiers: Vec<serde_json::Value>) -> serde_json::Value {
    entry(name, vec![has_tag(ICON_TAG)], modifiers)
}

fn background(role: &str, alpha: f64) -> serde_json::Value {
    serde_json::json!({"_Type_": "BuildingBlocks_FieldModifierColor", "field": "BackgroundColor",
        "color": {"_Type_": "BuildingBlocks_ColorStyle", "color": role, "alpha": alpha}})
}

/// A row of the light control: a button that the state variable `variable` selects.
fn row(name: &str, id: u32) -> serde_json::Value {
    serde_json::json!({
        "_Pointer_": format!("ptr:{id}"), "_Type_": "BuildingBlocks_ComponentGeneralButtonSecondary", "name": name,
        "parent": "_PointsTo_:ptr:1", "sizing": full_size(),
        "iconProperties": {"_Type_": "BuildingBlocks_ComponentIconProperties", "show": true, "iconPreset": "_None", "customIcon": ""}
    })
}

fn selects(variable: &str, id: u32) -> [serde_json::Value; 3] {
    let (value, tag) = (format!("ptr:{}", id + 10), format!("ptr:{}", id + 20));
    [
        serde_json::json!({"_Pointer_": value, "_Type_": "BuildingBlocks_BindingsBooleanVariable", "path": [], "binding": variable}),
        serde_json::json!({"_Pointer_": tag, "_Type_": "BuildingBlocks_BindingsTagFromBoolean",
            "isTrue": {"_RecordId_": SELECTED_TAG}, "isFalse": null, "input": format!("_PointsTo_:{value}")}),
        serde_json::json!({"_Type_": "BuildingBlocks_BindingsStringField", "field": "PrimaryStateTag",
            "widget": format!("_PointsTo_:ptr:{id}"), "input": format!("_PointsTo_:{tag}")}),
    ]
}

fn full_size() -> serde_json::Value {
    serde_json::json!({
        "_Type_": "BuildingBlocks_Size",
        "width": {"_Type_": "BuildingBlocks_FixedOrRelativeValue", "value": 1.0, "behavior": "Percent"},
        "height": {"_Type_": "BuildingBlocks_FixedOrRelativeValue", "value": 1.0, "behavior": "Percent"}
    })
}

fn canvas(name: &str, extra: serde_json::Value) -> serde_json::Value {
    let mut value = serde_json::json!({
        "_Type_": "BuildingBlocks_Canvas",
        "size": {"_Type_": "Vec3", "x": 1920.0, "y": 1080.0, "z": 0.0},
        "operations": []
    });
    value.as_object_mut().expect("object").extend(extra.as_object().expect("object").clone());
    serde_json::json!({"_RecordName_": format!("BuildingBlocks_Canvas.{name}"), "_RecordValue_": value})
}

/// The panel screen (brand `s_test_env`) holding the light control, which holds two buttons.
fn fetch(path: &str) -> Result<serde_json::Value, String> {
    if path == PANEL_URL {
        let operations = [selects("state.lightswitchon", 2), selects("state.lightswitchlow", 3)].concat();
        Ok(canvas("LightControl_Component", serde_json::json!({
            "scene": [
                {"_Pointer_": "ptr:1", "_Type_": "BuildingBlocks_DisplayWidget", "name": "panel", "sizing": full_size()},
                row("OnLightsButton", 2), row("AuxLightsButton", 3)
            ],
            "operations": operations,
            "defaultStyles": {"sharedStyles": null, "entries": [
                entry("Root", vec![has_tag(ROOT_TAG)], vec![background("Background", 1.0)]),
                entry("Root Selected", vec![has_tag(ROOT_TAG), serde_json::json!({
                    "_Type_": "BuildingBlocks_StyleSelectorConditionParent", "conditions": [has_tag(SELECTED_TAG)]
                })], vec![background("Selected", 0.5)]),
                icon_entry("IconWidgetInstance", vec![number("SizeY", 0.55)])
            ]}
        })))
    } else if path == tag_database_path() {
        Ok(serde_json::json!({"tags": [
            {"tagName": "canvas-proxy-root", "_RecordId_": ROOT_TAG},
            {"tagName": "icon-widget-instance", "_RecordId_": ICON_TAG}
        ]}))
    } else if path == button_secondary_component_standard_path() {
        Ok(canvas("ButtonGeneralSecondaryComponentStandard", serde_json::json!({
            "scene": [
                {"_Pointer_": "ptr:1", "_Type_": "BuildingBlocks_DisplayWidget", "name": "ComponentRoot",
                 "styleTags": [{"_RecordId_": ROOT_TAG}], "sizing": full_size()},
                {"_Pointer_": "ptr:2", "_Type_": "BuildingBlocks_WidgetIcon", "name": "IconWidgetInstance",
                 "parent": "_PointsTo_:ptr:1", "styleTags": [{"_RecordId_": ICON_TAG}], "sizing": full_size(),
                 "iconProperties": {"_Type_": "BuildingBlocks_ComponentIconProperties", "show": true, "iconPreset": "_None", "customIcon": ""}}
            ]
        })))
    } else if path.ends_with("sk_test_env/sk_test_env_buttonsecondarystyles.json") {
        Ok(serde_json::json!({"_RecordValue_": {"entries": [
            icon_entry("RootIcon", vec![number("SizeX", 1.0), number("SizeY", 1.0), number("PaddingTop", 3.0)]),
            entry("RootFilled", vec![has_tag(ROOT_TAG)], vec![background("Base", 0.175)])
        ]}}))
    } else {
        Err(format!("no record for '{path}'"))
    }
}

/// The panel while the lights are dimmed.
fn panel_scene() -> BbScene {
    let root = canvas("Screen_LightControl", serde_json::json!({
        "scene": [
            {"_Pointer_": "ptr:1", "_Type_": "BuildingBlocks_DisplayWidget", "name": "screen", "sizing": full_size()},
            {"_Pointer_": "ptr:2", "_Type_": "BuildingBlocks_WidgetCanvas", "name": "Canvas_LightControl",
             "parent": "_PointsTo_:ptr:1", "canvas": PANEL_URL, "sizing": full_size()}
        ]
    }));
    let mut state = DefaultValueRegistry::default();
    state.insert_path("state.lightswitchon", crate::canvas::Value::Bool(false));
    state.insert_path("state.lightswitchlow", crate::canvas::Value::Bool(true));
    resolve_canvas_graph_with_defaults_and_host_stage(&root, Some("test"), &fetch, None, None, &state, None, Some("s_test_env"))
        .expect("resolve")
}

fn icon(scene: &BbScene) -> &crate::bb_scene::BbNode {
    scene.nodes.values().find(|n| n.name == "IconWidgetInstance").expect("the button's icon")
}

fn icon_share_of_the_row(scene: &BbScene) -> f32 {
    let rects = crate::bb_layout::layout(scene, 1920, 1080).rects;
    let row = scene.nodes.values().find(|n| n.name == "ComponentRoot").expect("the button's root");
    rects[&icon(scene).id].h / rects[&row.id].h
}

/// The icon takes 0.55 of its row, as the light control's canvas says, and keeps what
/// only the kit sets; the sheets' second application by the pipeline changes neither.
#[test]
fn the_icon_of_the_light_panel_takes_the_height_its_canvas_gives_it() {
    let mut scene = panel_scene();
    assert!((icon_share_of_the_row(&scene) - 0.55).abs() < 0.01, "{}", icon_share_of_the_row(&scene));
    assert_eq!(icon(&scene).padding.top, 3.0, "the kit's own field");

    apply_modular_kit_sheets(&mut scene, "s_test_env", &fetch, None);
    assert!((icon_share_of_the_row(&scene) - 0.55).abs() < 0.01, "{}", icon_share_of_the_row(&scene));
}

/// The selected row's look stands in the same list of the canvas (its `defaultStyles`: no brand matches), gated on the
/// state's tag. The other row is not selected, which leaves the tag open for the level: the entry is applied late, and
/// must reach the row then. Its role waits for the screen's palette, and its alpha with it.
#[test]
fn the_selected_row_of_the_light_panel_shows_it() {
    let mut scene = panel_scene();
    apply_modular_kit_sheets(&mut scene, "s_test_env", &fetch, None);
    let ir = crate::ui_ir::compile_ui_ir_from_scene(
        &scene, None, "guid", None, (1920, 1080), &DefaultValueRegistry::default(), None, None, &[], Vec::new(), Vec::new(), 100,
    );
    let look = |button: &str| {
        let host = scene.nodes.values().find(|n| n.name == button).expect("the row");
        let root = ir.nodes.iter().find(|n| n.name == "ComponentRoot" && n.parent_id == Some(host.id)).expect("its root");
        (root.background_fill_colour_token.clone().unwrap_or_default(), root.background_fill_alpha.unwrap_or(1.0))
    };
    assert_eq!(look("OnLightsButton"), ("Background".to_string(), 1.0));
    assert_eq!(look("AuxLightsButton"), ("Selected".to_string(), 0.5));
}

/// Every style list of a canvas around the component outranks the kit, except the canvas's
/// `style` record, which the game applies before all others.
#[test]
fn the_kit_overrides_only_the_canvas_style_record() {
    let palette = serde_json::json!({});
    let (outer, kit) = ([icon_entry("outer", vec![number("PaddingTop", 20.0)])], [icon_entry("kit", vec![number("PaddingTop", 3.0)])]);
    for (tier, expected) in [(Tier::StyleLink, 3.0), (Tier::Shared, 20.0), (Tier::Embedded, 20.0), (Tier::Brand, 20.0)] {
        let mut scene = panel_scene();
        let sheets = [
            StyleSheet::uniform(tier, "outer", &palette, &outer),
            StyleSheet::uniform(Tier::StandardModule, "kit", &palette, &kit),
        ];
        crate::bb_style_engine::apply(&mut scene, &sheets, None);
        assert_eq!(icon(&scene).padding.top, expected, "{tier:?}");
    }
}
