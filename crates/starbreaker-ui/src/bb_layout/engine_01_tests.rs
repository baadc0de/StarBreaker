//! Regression tests for canvas layout, flow, and scaling.

#![allow(unused_imports, dead_code)]

use super::*;
use crate::bb_scene::parse_bb_canvas;

fn load_fixture(name: &str) -> serde_json::Value {
    let path = format!(
        "{}/tests/fixtures/canvas/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read fixture {name}: {e}"));
    serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("cannot parse fixture {name}: {e}"))
}

/// R5.I-A: `PercentOfX` height (and `PercentOfY` width) must be evaluated
/// against THIS NODE's OWN other-axis dimension, not the parent's other
/// dimension.
#[test]
fn percent_of_x_uses_own_width_not_parent() {
    use crate::bb_scene::{BbNode, BbNodeType, BbSizing, BbTrbl, BbValue, Vec2, Vec3};

    let parent = BbNode {
        id: 1,
        parent: None,
        children: vec![2, 3],
        ty: BbNodeType::DisplayWidget, name: "parent".into(),
        style_tag_uuids: vec![], is_active: true, layer: 0, alpha: 1.0,
        position: Vec3::default(), position_offset: Vec3::default(),
        sizing: BbSizing { width: BbValue::Fixed(200.0), height: BbValue::Fixed(400.0) },
        padding: BbTrbl::default(), margin: BbTrbl::default(),
        pivot: Vec2::default(), anchor: Vec2::default(),
        background: None, border: None, radial: None, text: None, icon: None,
        raw: serde_json::Value::Null,
    };
    let child = BbNode {
        id: 2, parent: Some(1), children: vec![],
        ty: BbNodeType::WidgetIcon, name: "icon".into(),
        style_tag_uuids: vec![], is_active: true, layer: 0, alpha: 1.0,
        position: Vec3::default(), position_offset: Vec3::default(),
        sizing: BbSizing {
            width: BbValue::Percent(0.8),
            height: BbValue::Other { value: 1.0, behavior: "PercentOfX".into() },
        },
        padding: BbTrbl::default(), margin: BbTrbl::default(),
        pivot: Vec2::default(), anchor: Vec2::default(),
        background: None, border: None, radial: None, text: None, icon: None,
        raw: serde_json::Value::Null,
    };

    let mut nodes = BTreeMap::new();
    nodes.insert(1, parent);
    nodes.insert(2, child);
    let scene = BbScene { coordinate_method: crate::bb_scene::BbCoordinateMethod::UseRaw, canvas_size: (200.0, 400.0), roots: vec![1], nodes, operations: vec![] };

    let result = layout(&scene, 200, 400);
    let r = result.rects[&2];
    // width = 0.8 × parent_w(200) = 160
    // height = 1.0 × own_w(160)   = 160   (NOT 1.0 × parent_w(200) = 200 or × parent_h(400))
    assert!((r.w - 160.0).abs() < 0.5, "expected width ≈ 160, got {}", r.w);
    assert!((r.h - 160.0).abs() < 0.5, "expected height ≈ 160 (square), got {}", r.h);
}

#[test]
fn texture_body_background_fills_canvas_surface() {
    use crate::bb_scene::{BbNode, BbNodeType, BbSizing, BbTrbl, BbValue, Vec2, Vec3};

    let background = BbNode {
        id: 1,
        parent: None,
        children: vec![],
        ty: BbNodeType::WidgetBodyBackground,
        name: "body background".into(),
        style_tag_uuids: vec![],
        is_active: true,
        layer: 0,
        alpha: 1.0,
        position: Vec3::default(),
        position_offset: Vec3::default(),
        sizing: BbSizing { width: BbValue::Fixed(64.0), height: BbValue::Fixed(64.0) },
        padding: BbTrbl::default(),
        margin: BbTrbl::default(),
        pivot: Vec2 { x: 0.5, y: 0.5 },
        anchor: Vec2 { x: 0.5, y: 0.5 },
        background: None,
        border: None,
        radial: None,
        text: None,
        icon: None,
        raw: serde_json::json!({
            "backgroundType": "Texture",
            "textureProperties": {
                "_Type_": "BuildingBlocks_ComponentTextureProperties",
                "orientation": "Landscape"
            }
        }),
    };

    let mut nodes = BTreeMap::new();
    nodes.insert(1, background);
    let scene = BbScene { coordinate_method: crate::bb_scene::BbCoordinateMethod::UseRaw, canvas_size: (800.0, 450.0), roots: vec![1], nodes, operations: vec![] };

    let result = layout(&scene, 800, 450);
    let rect = result.rects[&1];
    assert_eq!(rect, Rect { x: 0.0, y: 0.0, w: 800.0, h: 450.0 });
}

/// A `useRaw` 16:9 canvas in a SQUARE target LETTERBOXES (uniform contain +
/// centre → 1920×1080 at y=420), while the same canvas under
/// `AspectOverridesWidth` FILLS the target (root rect = full target; content
/// reflows and any overflow crops). The g-force / velocity ball gauges are
/// authored `useRaw` but their cockpit screen MESH is square, so the pipeline
/// forces `AspectOverridesWidth` when the per-screen mesh aspect is applied —
/// the ball fills the square instead of letterboxing and the readouts overflow
/// off-screen. This guards both branches of the canvas-rect rule.
#[test]
fn aspect_overrides_fills_square_target_where_useraw_letterboxes() {
    use crate::bb_scene::{BbCoordinateMethod, BbNode, BbNodeType, BbSizing, BbTrbl, BbValue, Vec2, Vec3};
    let mk_scene = |method: BbCoordinateMethod| {
        let root = BbNode {
            id: 1, parent: None, children: vec![],
            ty: BbNodeType::WidgetCanvas, name: "root".into(),
            style_tag_uuids: vec![], is_active: true, layer: 0, alpha: 1.0,
            position: Vec3::default(), position_offset: Vec3::default(),
            sizing: BbSizing { width: BbValue::Percent(1.0), height: BbValue::Percent(1.0) },
            padding: BbTrbl::default(), margin: BbTrbl::default(),
            pivot: Vec2::default(), anchor: Vec2::default(),
            background: None, border: None, radial: None, text: None, icon: None,
            raw: serde_json::Value::Null,
        };
        let mut nodes = BTreeMap::new();
        nodes.insert(1, root);
        BbScene { coordinate_method: method, canvas_size: (1920.0, 1080.0), roots: vec![1], nodes, operations: vec![] }
    };
    let raw = layout(&mk_scene(BbCoordinateMethod::UseRaw), 1920, 1920).rects[&1];
    assert!(
        (raw.h - 1080.0).abs() < 1.0 && (raw.y - 420.0).abs() < 1.0,
        "useRaw must letterbox the 16:9 canvas in a square target, got {raw:?}"
    );
    let fill = layout(&mk_scene(BbCoordinateMethod::AspectOverridesWidth), 1920, 1920).rects[&1];
    assert_eq!(
        fill,
        Rect { x: 0.0, y: 0.0, w: 1920.0, h: 1920.0 },
        "AspectOverrides must fill the square target"
    );
}

/// `coordinateMethod: "auto"` FILLS the target (non-uniform, like
/// `aspectOverrides*`), NOT the uniform contain/cover of `useRaw`. The Clipper
/// compass authors `auto` on a WIDE (3.27) screen with a 16:9 canvas; under the
/// `useRaw` uniform fit the 1080-tall canvas overflows the 587 target and its
/// bottom-anchored tick band falls off-screen, whereas `auto` fills the target
/// so the ticks span the width and fit the height. No frozen cockpit screen is
/// `auto` (they are `useRaw` / `aspectOverridesWidth`), so this is compass-only.
#[test]
fn auto_coordinate_method_fills_target_unlike_useraw() {
    use crate::bb_scene::{BbCoordinateMethod, BbNode, BbNodeType, BbSizing, BbTrbl, BbValue, Vec2, Vec3};
    let mk_scene = |method: BbCoordinateMethod| {
        let root = BbNode {
            id: 1, parent: None, children: vec![],
            ty: BbNodeType::WidgetCanvas, name: "root".into(),
            style_tag_uuids: vec![], is_active: true, layer: 0, alpha: 1.0,
            position: Vec3::default(), position_offset: Vec3::default(),
            sizing: BbSizing { width: BbValue::Percent(1.0), height: BbValue::Percent(1.0) },
            padding: BbTrbl::default(), margin: BbTrbl::default(),
            pivot: Vec2::default(), anchor: Vec2::default(),
            background: None, border: None, radial: None, text: None, icon: None,
            raw: serde_json::Value::Null,
        };
        let mut nodes = BTreeMap::new();
        nodes.insert(1, root);
        BbScene { coordinate_method: method, canvas_size: (1920.0, 1080.0), roots: vec![1], nodes, operations: vec![] }
    };
    // Compass strip: a 16:9 canvas in a wide 1920×587 target.
    let auto = layout(&mk_scene(BbCoordinateMethod::Auto), 1920, 587).rects[&1];
    assert_eq!(
        auto,
        Rect { x: 0.0, y: 0.0, w: 1920.0, h: 587.0 },
        "auto must FILL the wide target, got {auto:?}"
    );
    let raw = layout(&mk_scene(BbCoordinateMethod::UseRaw), 1920, 587).rects[&1];
    assert!(
        raw.w < 1100.0 && raw.x > 1.0,
        "useRaw must letterbox (uniform contain), not fill, got {raw:?}"
    );
}

/// `cover_fit_recentre` centres the gauge BALL-AREA — the largest LOCALISED
/// node (excludes the full-bleed background/root) — clamped to keep coverage.
/// Models the VELOCITY ball: a cover-scaled 3413×1920 canvas with the ball-area
/// (1920², larger than the readouts panel) at canvas-RIGHT. The ball must move
/// to screen centre; the full-canvas background must NOT be chosen; the leading
/// edge must not gap (dx ≤ 0).
#[test]
fn cover_fit_recentre_centres_ball_area_velocity_mirror() {
    let mut rects: BTreeMap<BbNodeId, Rect> = BTreeMap::new();
    // node 1: full-bleed background/root 3413×1920 — must be EXCLUDED.
    rects.insert(1, Rect { x: 0.0, y: 0.0, w: 3413.0, h: 1920.0 });
    // node 2: ball-area at canvas-RIGHT (centre x = 2453), the largest localised.
    rects.insert(2, Rect { x: 1493.0, y: 0.0, w: 1920.0, h: 1920.0 });
    // node 3: readouts panel (smaller) at canvas-LEFT.
    rects.insert(3, Rect { x: 0.0, y: 384.0, w: 1615.0, h: 1152.0 });
    cover_fit_recentre(&mut rects, |_| true, 1920.0, 1920.0, 3413.0, 1920.0);
    let ball = rects[&2];
    assert!((ball.x + ball.w * 0.5 - 960.0).abs() <= 1.0, "ball-area must centre, got {ball:?}");
    assert!(rects[&1].x <= 0.0 && rects[&1].x + 3413.0 >= 1920.0, "canvas must still cover target");
}

/// The MIRROR — g-force: a ball-area at canvas-LEFT (and NOT square —
/// 1795×1920, the horizontal layout constrains its width) wants a POSITIVE
/// shift toward centre. The full-bleed background (snapped to the viewport by
/// `cover_fit_full_bleed_to_viewport`, applied right after) fills the screen
/// independently, so centring the ball-area exposes no gap — it CENTRES
/// (the in-game g-force ball is centred; it rendered ~63px left before this).
/// Clamped only to keep the ball-area on-screen. Proves the rule is size-based
/// (not square-based, which previously mis-picked the coincidentally-square
/// readouts container) and generic for both mirrored layouts.
#[test]
fn cover_fit_recentre_left_ball_centres() {
    let mut rects: BTreeMap<BbNodeId, Rect> = BTreeMap::new();
    rects.insert(1, Rect { x: 0.0, y: 0.0, w: 3413.0, h: 1920.0 });
    // non-square ball-area at canvas-left (centre x = 897.5), largest localised.
    rects.insert(2, Rect { x: 0.0, y: 0.0, w: 1795.0, h: 1920.0 });
    rects.insert(3, Rect { x: 1795.0, y: 384.0, w: 1615.0, h: 1152.0 });
    cover_fit_recentre(&mut rects, |_| true, 1920.0, 1920.0, 3413.0, 1920.0);
    let ball = rects[&2];
    assert!(
        (ball.x + ball.w * 0.5 - 960.0).abs() <= 1.0,
        "left ball-area must centre, got {ball:?}"
    );
}

/// An aspectOverrides screen (door / annunciator) lays its canvas out at the
/// FULL target (canvas == target on both axes), so there is no overflow to
/// re-frame: cover_fit_recentre must be a NO-OP. Centring its largest content
/// node would push the door/annunciator content off-place (a regression the
/// whole-image visual guard caught). Only an axis whose cover-scaled canvas
/// exceeds the target shifts.
#[test]
fn cover_fit_recentre_full_target_canvas_does_not_shift() {
    let mut rects: BTreeMap<BbNodeId, Rect> = BTreeMap::new();
    // canvas == target (aspectOverrides fill): no overflow on either axis.
    rects.insert(1, Rect { x: 0.0, y: 0.0, w: 1920.0, h: 1132.0 });
    // a localised content node, NOT centred (a header strip near the top).
    rects.insert(2, Rect { x: 0.0, y: 0.0, w: 1920.0, h: 200.0 });
    cover_fit_recentre(&mut rects, |_| true, 1920.0, 1132.0, 1920.0, 1132.0);
    assert_eq!(
        rects[&2].y, 0.0,
        "full-target (aspectOverrides) canvas must not be re-centred vertically"
    );
    assert_eq!(rects[&2].x, 0.0, "nor horizontally");
}

/// An OFF-CANVAS animation overlay must never be chosen as the ball-area.
/// Models the COUNTERMEASURES screen: a cover-scaled 3413×1920 canvas whose
/// largest localised rect by area is the hold-to-fire circle overlay
/// (`card_CountermeasureFireHoldCirlce`, 2304²), parked far off-canvas
/// (centre x ≈ −2922) by an authored pivot of x=22 — at rest it sits outside
/// the canvas and slides in only while firing. Centring on it shoves all the
/// real content (the two countermeasure panels) +3882px off the right edge,
/// blanking the screen. The recentre must instead ignore it and centre the
/// on-canvas content, so the canvas keeps covering the target.
#[test]
fn cover_fit_recentre_ignores_off_canvas_overlay() {
    let mut rects: BTreeMap<BbNodeId, Rect> = BTreeMap::new();
    // node 1: full-canvas background/root 3413×1920 — must keep covering target.
    rects.insert(1, Rect { x: 0.0, y: 0.0, w: 3413.0, h: 1920.0 });
    // node 2: real content (countermeasure list), localised, centred in canvas
    // (centre x = 1706.5) — the largest ON-canvas localised node.
    rects.insert(2, Rect { x: 341.5, y: 0.0, w: 2730.0, h: 1920.0 });
    // node 3: hold-to-fire overlay — LARGER (2304² > 2730×1920) but off-canvas
    // (centre x = −2922), parked there by the authored pivot.x=22.
    rects.insert(3, Rect { x: -4074.0, y: -192.0, w: 2304.0, h: 2304.0 });
    cover_fit_recentre(&mut rects, |_| true, 1920.0, 1920.0, 3413.0, 1920.0);
    assert!(
        rects[&1].x <= 0.0 && rects[&1].x + 3413.0 >= 1920.0,
        "off-canvas overlay must not be centred; canvas must cover target, got {:?}",
        rects[&1]
    );
    let content = rects[&2];
    assert!(
        (content.x + content.w * 0.5 - 960.0).abs() <= 1.0,
        "on-canvas content must centre, got {content:?}"
    );
}

#[test]
fn sampled_size_animation_overrides_sizing_value() {
    use crate::bb_scene::{BbNode, BbNodeType, BbSizing, BbTrbl, BbValue, Vec2, Vec3};

    let parent = BbNode {
        id: 1,
        parent: None,
        children: vec![2, 3],
        ty: BbNodeType::DisplayWidget,
        name: "parent".into(),
        style_tag_uuids: vec![],
        is_active: true,
        layer: 0,
        alpha: 1.0,
        position: Vec3::default(),
        position_offset: Vec3::default(),
        sizing: BbSizing { width: BbValue::Fixed(400.0), height: BbValue::Fixed(300.0) },
        padding: BbTrbl::default(),
        margin: BbTrbl::default(),
        pivot: Vec2::default(),
        anchor: Vec2::default(),
        background: None,
        border: None,
        radial: None,
        text: None,
        icon: None,
        raw: serde_json::Value::Null,
    };
    let child = BbNode {
        id: 2,
        parent: Some(1),
        children: vec![],
        ty: BbNodeType::WidgetCustomShape,
        name: "animated shape".into(),
        style_tag_uuids: vec![],
        is_active: true,
        layer: 0,
        alpha: 1.0,
        position: Vec3::default(),
        position_offset: Vec3::default(),
        sizing: BbSizing { width: BbValue::Percent(0.85), height: BbValue::Percent(0.85) },
        padding: BbTrbl::default(),
        margin: BbTrbl::default(),
        pivot: Vec2::default(),
        anchor: Vec2::default(),
        background: None,
        border: None,
        radial: None,
        text: None,
        icon: None,
        raw: serde_json::json!({
            "animation": {
                "animationTimeline": {
                    "keyframes": [
                        {
                            "percent": 0.0,
                            "modifiers": [
                                {"modifier": {"_Type_": "BuildingBlocks_FieldModifierNumber", "field": "SizeX", "value": 0.77}},
                                {"modifier": {"_Type_": "BuildingBlocks_FieldModifierNumber", "field": "SizeY", "value": 0.77}}
                            ]
                        },
                        {
                            "percent": 1.0,
                            "modifiers": [
                                {"modifier": {"_Type_": "BuildingBlocks_FieldModifierNumber", "field": "SizeX", "value": 0.9}},
                                {"modifier": {"_Type_": "BuildingBlocks_FieldModifierNumber", "field": "SizeY", "value": 0.9}}
                            ]
                        }
                    ]
                }
            }
        }),
    };

    let mut nodes = BTreeMap::new();
    nodes.insert(1, parent);
    nodes.insert(2, child);
    let scene = BbScene { coordinate_method: crate::bb_scene::BbCoordinateMethod::UseRaw, canvas_size: (400.0, 300.0), roots: vec![1], nodes, operations: vec![] };

    let static_result = layout(&scene, 400, 300);
    let sampled_result = layout_with_animation_sample(&scene, 400, 300, Some(50.0), false, false);
    assert!((static_result.rects[&2].w - 340.0).abs() < 0.5);
    assert!((sampled_result.rects[&2].w - 334.0).abs() < 0.5);
    assert!((sampled_result.rects[&2].h - 250.5).abs() < 0.5);
}

#[test]
fn sampled_position_offset_animation_moves_rect() {
    use crate::bb_scene::{BbNode, BbNodeType, BbSizing, BbTrbl, BbValue, Vec2, Vec3};

    let node = BbNode {
        id: 1,
        parent: None,
        children: vec![],
        ty: BbNodeType::WidgetImage,
        name: "animated image".into(),
        style_tag_uuids: vec![],
        is_active: true,
        layer: 0,
        alpha: 1.0,
        position: Vec3::default(),
        position_offset: Vec3::default(),
        sizing: BbSizing { width: BbValue::Fixed(100.0), height: BbValue::Fixed(50.0) },
        padding: BbTrbl::default(),
        margin: BbTrbl::default(),
        pivot: Vec2::default(),
        anchor: Vec2::default(),
        background: None,
        border: None,
        radial: None,
        text: None,
        icon: None,
        raw: serde_json::json!({
            "animation": {
                "animationTimeline": {
                    "keyframes": [
                        {
                            "percent": 0.0,
                            "modifiers": [
                                {"modifier": {"_Type_": "BuildingBlocks_FieldModifierNumber", "field": "PosXOffset", "value": 50.0}}
                            ]
                        },
                        {
                            "percent": 1.0,
                            "modifiers": [
                                {"modifier": {"_Type_": "BuildingBlocks_FieldModifierNumber", "field": "PosXOffset", "value": 0.0}}
                            ]
                        }
                    ]
                }
            }
        }),
    };

    let mut nodes = BTreeMap::new();
    nodes.insert(1, node);
    let scene = BbScene { coordinate_method: crate::bb_scene::BbCoordinateMethod::UseRaw, canvas_size: (200.0, 100.0), roots: vec![1], nodes, operations: vec![] };

    let result = layout_with_animation_sample(&scene, 200, 100, Some(50.0), false, false);
    let rect = result.rects[&1];
    assert!((rect.x - 25.0).abs() < 0.5, "expected sampled PosXOffset x 25, got {}", rect.x);
}

#[test]
fn alternate_reverse_position_animation_samples_at_midpoint() {
    use crate::bb_scene::{BbNode, BbNodeType, BbSizing, BbTrbl, BbValue, Vec2, Vec3};

    let node = BbNode {
        id: 1,
        parent: None,
        children: vec![],
        ty: BbNodeType::WidgetImage,
        name: "looping slide image".into(),
        style_tag_uuids: vec![],
        is_active: true,
        layer: 0,
        alpha: 1.0,
        position: Vec3::default(),
        position_offset: Vec3::default(),
        sizing: BbSizing { width: BbValue::Fixed(100.0), height: BbValue::Fixed(50.0) },
        padding: BbTrbl::default(),
        margin: BbTrbl::default(),
        pivot: Vec2::default(),
        anchor: Vec2::default(),
        background: None,
        border: None,
        radial: None,
        text: None,
        icon: None,
        raw: serde_json::json!({
            "animation": {
                "animationTimeline": {
                    "keyframes": [
                        {
                            "percent": 0.0,
                            "modifiers": [
                                {"modifier": {"_Type_": "BuildingBlocks_FieldModifierNumber", "field": "PosXOffset", "value": 50.0}}
                            ]
                        },
                        {
                            "percent": 1.0,
                            "modifiers": [
                                {"modifier": {"_Type_": "BuildingBlocks_FieldModifierNumber", "field": "PosXOffset", "value": 0.0}}
                            ]
                        }
                    ]
                },
                "direction": "AlternateReverse",
                "loopIndefinitely": true,
                "additive": true
            }
        }),
    };

    let mut nodes = BTreeMap::new();
    nodes.insert(1, node);
    let scene = BbScene { coordinate_method: crate::bb_scene::BbCoordinateMethod::UseRaw, canvas_size: (200.0, 100.0), roots: vec![1], nodes, operations: vec![] };

    let result = layout_with_animation_sample(&scene, 200, 100, Some(50.0), false, false);
    let rect = result.rects[&1];
    // The hand-tuned 2/3 phase ratio was deleted (remediation plan
    // Phase 4 audit: no frozen pin referenced it) — additive
    // AlternateReverse loops sample at the requested midpoint like
    // every other animation.
    assert!((rect.x - 25.0).abs() < 0.5, "expected midpoint-sampled PosXOffset x 25, got {}", rect.x);
}

#[test]
fn full_fill_flex_container_preserves_authored_pivot() {
    use crate::bb_scene::{BbNode, BbNodeType, BbSizing, BbTrbl, BbValue, Vec2, Vec3};

    let root = BbNode {
        id: 1,
        parent: None,
        children: vec![2],
        ty: BbNodeType::DisplayWidget,
        name: "root".into(),
        style_tag_uuids: vec![],
        is_active: true,
        layer: 0,
        alpha: 1.0,
        position: Vec3::default(),
        position_offset: Vec3::default(),
        sizing: BbSizing { width: BbValue::Percent(1.0), height: BbValue::Percent(1.0) },
        padding: BbTrbl::default(),
        margin: BbTrbl::default(),
        pivot: Vec2 { x: 0.0, y: 0.03 },
        anchor: Vec2::default(),
        background: None,
        border: None,
        radial: None,
        text: None,
        icon: None,
        raw: serde_json::json!({
            "layoutPolicy": {
                "_Type_": "BuildingBlocks_FlexContainer",
                "direction": "Row",
                "wrap": "Wrap",
                "axisJustification": "Start",
                "crossAxisJustification": "Start"
            }
        }),
    };
    let child = BbNode {
        id: 2,
        parent: Some(1),
        children: vec![],
        ty: BbNodeType::DisplayWidget,
        name: "child".into(),
        style_tag_uuids: vec![],
        is_active: true,
        layer: 0,
        alpha: 1.0,
        position: Vec3::default(),
        position_offset: Vec3::default(),
        sizing: BbSizing { width: BbValue::Fixed(50.0), height: BbValue::Fixed(20.0) },
        padding: BbTrbl::default(),
        margin: BbTrbl::default(),
        pivot: Vec2::default(),
        anchor: Vec2::default(),
        background: None,
        border: None,
        radial: None,
        text: None,
        icon: None,
        raw: serde_json::Value::Null,
    };

    let mut nodes = BTreeMap::new();
    nodes.insert(1, root);
    nodes.insert(2, child);
    let scene = BbScene { coordinate_method: crate::bb_scene::BbCoordinateMethod::UseRaw, canvas_size: (200.0, 100.0), roots: vec![1], nodes, operations: vec![] };

    let result = layout(&scene, 200, 100);
    let root_rect = result.rects[&1];
    let child_rect = result.rects[&2];
    assert!((root_rect.y + 3.0).abs() < 0.5, "expected root y -3, got {}", root_rect.y);
    assert!((child_rect.y + 3.0).abs() < 0.5, "expected child y -3, got {}", child_rect.y);
}

#[test]
fn child_canvas_surface_root_uses_host_origin() {
    use crate::bb_scene::{BbNode, BbNodeType, BbSizing, BbTrbl, BbValue, Vec2, Vec3};

    let host = BbNode {
        id: 1,
        parent: None,
        children: vec![2],
        ty: BbNodeType::WidgetCanvas,
        name: "host_canvas".into(),
        style_tag_uuids: vec![],
        is_active: true,
        layer: 0,
        alpha: 1.0,
        position: Vec3::default(),
        position_offset: Vec3::default(),
        sizing: BbSizing { width: BbValue::Percent(1.0), height: BbValue::Percent(0.94) },
        padding: BbTrbl::default(),
        margin: BbTrbl::default(),
        pivot: Vec2 { x: 0.5, y: 0.45 },
        anchor: Vec2 { x: 0.5, y: 0.5 },
        background: None,
        border: None,
        radial: None,
        text: None,
        icon: None,
        raw: serde_json::Value::Null,
    };
    let child_root = BbNode {
        id: 2,
        parent: Some(1),
        children: vec![3],
        ty: BbNodeType::DisplayWidget,
        name: "root".into(),
        style_tag_uuids: vec![],
        is_active: true,
        layer: 0,
        alpha: 1.0,
        position: Vec3::default(),
        position_offset: Vec3::default(),
        sizing: BbSizing { width: BbValue::Percent(1.0), height: BbValue::Percent(1.0) },
        padding: BbTrbl::default(),
        margin: BbTrbl::default(),
        pivot: Vec2 { x: 0.5, y: 0.5 },
        anchor: Vec2 { x: 0.5, y: 0.4 },
        background: None,
        border: None,
        radial: None,
        text: None,
        icon: None,
        raw: serde_json::Value::Null,
    };
    let child = BbNode {
        id: 3,
        parent: Some(2),
        children: vec![],
        ty: BbNodeType::DisplayWidget,
        name: "child".into(),
        style_tag_uuids: vec![],
        is_active: true,
        layer: 0,
        alpha: 1.0,
        position: Vec3::default(),
        position_offset: Vec3::default(),
        sizing: BbSizing { width: BbValue::Fixed(50.0), height: BbValue::Fixed(20.0) },
        padding: BbTrbl::default(),
        margin: BbTrbl::default(),
        pivot: Vec2::default(),
        anchor: Vec2::default(),
        background: None,
        border: None,
        radial: None,
        text: None,
        icon: None,
        raw: serde_json::Value::Null,
    };

    let mut nodes = BTreeMap::new();
    nodes.insert(1, host);
    nodes.insert(2, child_root);
    nodes.insert(3, child);
    let scene = BbScene { coordinate_method: crate::bb_scene::BbCoordinateMethod::UseRaw, canvas_size: (200.0, 100.0), roots: vec![1], nodes, operations: vec![] };

    let result = layout(&scene, 200, 100);
    let host_rect = result.rects[&1];
    let root_rect = result.rects[&2];
    assert!((host_rect.y - 0.0).abs() < 0.5, "expected host y 0, got {}", host_rect.y);
    assert!((root_rect.y - host_rect.y).abs() < 0.5, "expected child root y {}, got {}", host_rect.y, root_rect.y);
}
