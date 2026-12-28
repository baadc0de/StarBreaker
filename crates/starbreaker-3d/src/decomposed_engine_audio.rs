//! Bind ship, loadout thruster and placed audio-point records to the package's audio manifest.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::Value as Json;
use starbreaker_datacore::database::Database;
use starbreaker_datacore::query::value::Value;
use starbreaker_datacore::types::Record;

#[derive(Default, Serialize)]
pub(crate) struct EngineAudio {
    emitters: Vec<EngineEmitter>,
}

#[derive(Clone, Default, Serialize)]
struct EngineEmitter {
    #[serde(skip_serializing_if = "Option::is_none")]
    group: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    port_path: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    point: Option<EnginePoint>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bone: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    offset: Option<[f32; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rotation: Option<[f32; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    spool_seconds: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    time_since_boost_on_rtpc: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    time_since_boost_off_rtpc: Option<String>,
    /// Old group declarations remain inspectable even when the ship uses item audio.
    inactive: bool,
    events: BTreeMap<&'static str, String>,
    switches: BTreeMap<String, String>,
    parameters: Vec<Parameter>,
}

#[derive(Clone, Serialize)]
struct EnginePoint {
    interior: usize,
    entity_id: String,
    position: [f32; 3],
    room: Option<String>,
}

#[derive(Clone, Serialize)]
struct Parameter {
    name: String,
    source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    behavior: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    attack_slew: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    release_slew: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    clamped_below: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lerping_factor: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    frame_count: Option<u32>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    player_only: bool,
}

impl EngineAudio {
    pub(crate) fn triggers(&self) -> BTreeSet<&str> {
        self.emitters
            .iter()
            .flat_map(|e| e.events.values().map(String::as_str))
            .collect()
    }

    pub(crate) fn switches(&self) -> impl Iterator<Item = (&str, &str)> {
        self.emitters.iter().flat_map(|e| {
            e.switches
                .iter()
                .map(|(group, value)| (group.as_str(), value.as_str()))
        })
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.emitters.is_empty()
    }
}

fn field<'a, 'v>(value: &'v Value<'a>, name: &str) -> Option<&'v Value<'a>> {
    let Value::Object { fields, .. } = value else {
        return None;
    };
    fields.iter().find(|(key, _)| *key == name).map(|(_, v)| v)
}

fn text<'a>(value: Option<&Value<'a>>) -> Option<&'a str> {
    match value {
        Some(Value::String(s) | Value::Enum(s)) => Some(*s).filter(|s| !s.is_empty()),
        _ => None,
    }
}

fn number(value: Option<&Value<'_>>) -> Option<f32> {
    match value {
        Some(Value::Float(f)) => Some(*f).filter(|f| f.is_finite()),
        _ => None,
    }
}

fn xyz(value: Option<&Value<'_>>) -> Option<[f32; 3]> {
    let v = value?;
    Some([
        number(field(v, "x"))?,
        number(field(v, "y"))?,
        number(field(v, "z"))?,
    ])
}

fn array<'a, 'v>(value: Option<&'v Value<'a>>) -> &'v [Value<'a>] {
    match value {
        Some(Value::Array(rows)) => rows,
        _ => &[],
    }
}

fn enabled(value: Option<&Value<'_>>) -> bool {
    matches!(value, Some(Value::Bool(true)))
}

fn trigger<'a>(value: Option<&Value<'a>>) -> Option<&'a str> {
    text(field(value?, "audioTrigger"))
}

fn rtpc<'a>(value: Option<&Value<'a>>) -> Option<&'a str> {
    text(field(value?, "rtpc"))
}

fn events(value: &Value<'_>, names: &[(&str, &'static str)]) -> BTreeMap<&'static str, String> {
    names
        .iter()
        .filter_map(|(field_name, role)| {
            Some((*role, trigger(field(value, field_name))?.to_owned()))
        })
        .collect()
}

fn switch(value: &Value<'_>, name: &str) -> Option<(String, String)> {
    let name = text(field(field(value, name)?, "switch"))?;
    let (group, state) = name.split_once(':')?;
    (!group.is_empty() && !state.is_empty()).then(|| (group.to_owned(), state.to_owned()))
}

fn parameter(
    name: &str,
    source: &str,
    value: Option<f32>,
    behavior: Option<&Value<'_>>,
    player_only: bool,
) -> Parameter {
    let property = |name| behavior.and_then(|b| field(b, name));
    Parameter {
        name: name.to_owned(),
        source: source.to_owned(),
        value,
        behavior: match behavior {
            Some(Value::Object { type_name, .. }) => Some((*type_name).to_owned()),
            _ => None,
        },
        attack_slew: number(property("attackSlew")),
        release_slew: number(property("releaseSlew")),
        clamped_below: number(property("clampedBelow")),
        lerping_factor: number(property("lerpingFactor")),
        frame_count: match property("frameCount") {
            Some(Value::UInt32(n)) => Some(*n),
            Some(Value::Int32(n)) => (*n).try_into().ok(),
            _ => None,
        },
        player_only,
    }
}

fn outputs(rows: Option<&Value<'_>>, source_field: &str, child: bool) -> Vec<Parameter> {
    let mut result = Vec::new();
    for row in array(rows) {
        let Some(source) = text(field(row, source_field)) else {
            continue;
        };
        // The item's engine bank can mix against ship-wide boost as well as local thruster boost.
        let ship_boost = matches!(
            source,
            "Ship_AfterburnerEnabled" | "Ship_AfterburnerCommanded" | "Ship_AfterburnerRampUpRatio"
        );
        if child && !ship_boost && !enabled(field(row, "sendToChildEmitters")) {
            continue;
        }
        let default = number(field(row, "defaultValue"));
        let player_only = enabled(field(row, "calculateOnlyOnPlayerVehicle"));
        for binding in array(field(row, "RTPCs")) {
            if let Some(name) = rtpc(field(binding, "rtpc")) {
                result.push(parameter(
                    name,
                    source,
                    default,
                    field(binding, "behavior"),
                    player_only,
                ));
            }
        }
    }
    result
}

const LEGACY_EVENTS: &[(&str, &str)] = &[
    ("startOneShot", "start"),
    ("startLoop", "play"),
    ("stopLoop", "stop"),
    ("stopOneShot", "shutdown"),
    ("afterburnerEnabledOneShot", "boost_on"),
    ("afterburnerStartLoop", "boost_play"),
    ("afterburnerStopLoop", "boost_stop"),
    ("afterburnerDisabledOneShot", "boost_off"),
];

const ITEM_EVENTS: &[(&str, &str)] = &[
    ("spoolUpStarted", "start"),
    ("thrusterLoopStart", "play"),
    ("thrusterLoopStop", "stop"),
    ("spoolDownStarted", "shutdown"),
    ("spoolStart", "spool_play"),
    ("spoolStop", "spool_stop"),
    ("spoolUpCompleted", "spool_up_completed"),
    ("spoolDownCompleted", "spool_down_completed"),
    ("afterburnerEnabledOneShot", "boost_on"),
    ("afterburnerEnabledLoopStart", "boost_play"),
    ("afterburnerEnabledLoopStop", "boost_stop"),
    ("afterburnerDisabledOneShot", "boost_off"),
    ("thrusterOnOneShot", "fire"),
    ("thrusterOffOneShot", "fire_end"),
];

pub(crate) const POINT_EVENTS: &[(&str, &str)] = &[
    ("shipAudioOnOneshot", "start"),
    ("loopStart", "play"),
    ("loopStop", "stop"),
    ("shipAudioOffOneshot", "shutdown"),
    ("soundSimOnOneshot", "sound_sim_on"),
    ("soundSimOffOneshot", "sound_sim_off"),
];

fn ship_parameters(ship: &Value<'_>, child: bool) -> Vec<Parameter> {
    let mut result = outputs(field(ship, "ifcsOutputsToRtpcs"), "ifcsOutput", child);
    for (field_name, source) in [
        ("shipEnginePowerRtpc", "EnginePower"),
        ("shipPowerRtpc", "ShipPower"),
        ("thrustersSpoolStateRtpc", "Spool"),
        ("shipBuildQualityRtpc", "Constant"),
    ] {
        if let Some(name) = rtpc(field(ship, field_name)) {
            result.push(parameter(
                name,
                source,
                number(field(ship, "shipBuildQualityRtpcValue")).filter(|_| source == "Constant"),
                None,
                false,
            ));
        }
    }
    result
}

fn collect_bindings<'a, 'v>(
    ship: Option<&Value<'a>>,
    items: impl IntoIterator<Item = (Vec<String>, &'a str, &'v Value<'a>)>,
    points: impl IntoIterator<Item = EngineEmitter>,
) -> EngineAudio
where
    'a: 'v,
{
    let mut audio = EngineAudio::default();
    let switches: BTreeMap<_, _> = ship
        .and_then(|ship| switch(ship, "shipSizeSwitch"))
        .into_iter()
        .collect();
    let ship_outputs = ship.map(|s| ship_parameters(s, false)).unwrap_or_default();
    let child_outputs = ship.map(|s| ship_parameters(s, true)).unwrap_or_default();
    let player = ship.and_then(|ship| field(ship, "playerParams"));
    let legacy = enabled(player.and_then(|p| field(p, "useDeprecatedAudioModel")));
    if let Some(ship) = ship {
        let offset = xyz(field(ship, "offsetTranslation"));
        let rotation = xyz(field(ship, "offsetRotation"));
        let root_events = events(
            ship,
            &[
                ("shipPowerOnAudioTrigger", "start"),
                ("shipPowerOffAudioTrigger", "shutdown"),
            ],
        );
        if !root_events.is_empty() {
            audio.emitters.push(EngineEmitter {
                events: root_events,
                offset,
                rotation,
                switches: switches.clone(),
                parameters: ship_outputs.clone(),
                ..EngineEmitter::default()
            });
        }
        for group in array(player.and_then(|p| field(p, "thrusterParams"))) {
            let Some(kind) = text(field(group, "thrusterType")) else {
                continue;
            };
            let mut events = events(group, LEGACY_EVENTS);
            if let Some(fire) =
                trigger(field(group, "thrusterFire").and_then(|f| field(f, "fireOneShot")))
            {
                events.insert("fire", fire.to_owned());
            }
            if events.is_empty() {
                continue;
            }
            let mut parameters = ship_outputs.clone();
            if let Some(name) = rtpc(field(group, "thrusterStrengthSmoothedRtpc")) {
                parameters.push(parameter(name, "FireStrengthSmoothed", None, None, false));
            }
            audio.emitters.push(EngineEmitter {
                group: Some(kind.to_owned()),
                time_since_boost_on_rtpc: rtpc(field(group, "timeSinceLastAfterburnerEnabledRtpc"))
                    .map(str::to_owned),
                inactive: !legacy,
                events,
                offset,
                rotation,
                switches: switches.clone(),
                parameters,
                ..EngineEmitter::default()
            });
        }
    }

    for (port_path, group, item) in items {
        let events = events(item, ITEM_EVENTS);
        if events.is_empty() {
            continue;
        }
        let mut item_switches = switches.clone();
        item_switches.extend(
            [
                "manufacturerAudioSwitch",
                "sizeAudioSwitch",
                "classAudioSwitch",
                "thrusterPanningAudioSwitch",
            ]
            .into_iter()
            .filter_map(|name| switch(item, name)),
        );
        let mut parameters = child_outputs.clone();
        parameters.extend(outputs(
            field(item, "thrustersOutputsToRtpcs"),
            "thrusterOutput",
            false,
        ));
        if let Some(name) = rtpc(field(item, "spoolRTPC")) {
            parameters.push(parameter(name, "Spool", None, None, false));
        }
        audio.emitters.push(EngineEmitter {
            group: Some(group.to_owned()),
            port_path,
            bone: text(field(item, "boneName")).map(str::to_owned),
            offset: xyz(field(item, "offsetTranslation")),
            rotation: xyz(field(item, "offsetRotation")),
            spool_seconds: number(field(item, "spoolTime")),
            time_since_boost_on_rtpc: rtpc(field(item, "timeSinceLastAfterburnerEnabledRtpc"))
                .map(str::to_owned),
            time_since_boost_off_rtpc: rtpc(field(item, "timeSinceLastAfterburnerDisabledRtpc"))
                .map(str::to_owned),
            events,
            switches: item_switches,
            parameters,
            ..EngineEmitter::default()
        });
    }

    audio.emitters.extend(points.into_iter().map(|mut point| {
        point.switches.clone_from(&switches);
        point.parameters.extend(child_outputs.iter().cloned());
        point
    }));
    for emitter in &mut audio.emitters {
        let parameters = std::mem::take(&mut emitter.parameters);
        let by_name: BTreeMap<_, _> = parameters
            .into_iter()
            .map(|p| (p.name.clone(), p))
            .collect();
        emitter.parameters = by_name.into_values().collect();
    }
    audio
}

fn component<'a>(db: &'a Database<'a>, record: &Record, name: &str) -> Option<Value<'a>> {
    let path = db
        .compile_path::<Value>(record.struct_id(), &format!("Components[{name}]"))
        .ok()?;
    db.query_no_references(&path, record)
        .ok()?
        .into_iter()
        .next()
}

/// Read ship parameters, the actual installed items' components, and the points placed in the ship's containers.
pub(crate) fn package<'a>(
    db: &'a Database<'a>,
    root: Option<&Record>,
    scene: &Json,
    record_of: impl Fn(&str) -> Option<&'a Record>,
) -> EngineAudio {
    let ship = root.and_then(|r| component(db, r, "ShipAudioComponentParams"));
    let mut items = BTreeMap::new();
    let mut bindings = Vec::new();
    for child in scene["children"].as_array().into_iter().flatten() {
        let (Some(name), Some(path)) =
            (child["entity_name"].as_str(), child["port_path"].as_array())
        else {
            continue;
        };
        if path.is_empty() {
            continue;
        }
        items.entry(name).or_insert_with(|| {
            let r = record_of(name)?;
            let audio = component(db, r, "ThrusterAudioComponentParams")?;
            let thruster = component(db, r, "SCItemThrusterParams")?;
            Some((text(field(&thruster, "thrusterType"))?, audio))
        });
        let Some(path) = path
            .iter()
            .map(|p| p.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        bindings.push((name, path));
    }
    let items = bindings.into_iter().filter_map(|(name, path)| {
        let (group, item) = items.get(name)?.as_ref()?;
        Some((path, *group, item))
    });
    let points = scene["interiors"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .flat_map(|(interior, record)| {
            record["vehicle_audio_points"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(move |p| {
                    let events = POINT_EVENTS
                        .iter()
                        .filter_map(|(_, role)| {
                            Some((*role, p["events"][*role].as_str()?.to_owned()))
                        })
                        .collect();
                    Some(EngineEmitter {
                        point: Some(EnginePoint {
                            interior,
                            entity_id: p["entity_id"].as_str()?.to_owned(),
                            position: serde_json::from_value(p["position"].clone()).ok()?,
                            room: p["room"].as_str().map(str::to_owned),
                        }),
                        events,
                        ..EngineEmitter::default()
                    })
                })
        });
    collect_bindings(ship.as_ref(), items, points)
}

#[cfg(test)]
#[path = "decomposed_engine_audio_tests.rs"]
mod tests;
