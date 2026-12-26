//! Resolve light component enum semantics without copying game enum ordinals.
use crate::types::LightInfo;
use starbreaker_datacore::{Database, enums::DataType};

pub(crate) fn affect_gi(mode: Option<&str>, affects_objects: Option<bool>) -> Option<bool> {
    match mode {
        Some("InheritAffectsObjects") => affects_objects,
        Some("On" | "1" | "true" | "True" | "TRUE") => Some(true),
        Some("Off" | "0" | "false" | "False" | "FALSE") => Some(false),
        _ => None,
    }
}

/// The linear RGB (0..1) of a colour temperature in kelvin, as the game makes it from `LightStateParams.temperature`
/// (StarCitizen.exe 4.10.201.48085 sub_141da4f80): Neil Bartlett's fit of the black body, per channel in 0..255, for
/// 1000 to 15000 K, decoded with a plain power of 2.2. Above 6600 K the game's green takes the linear term at `x - 2`
/// where the published fit has `x - 50`.
pub(crate) fn temperature_rgb(kelvin: f32) -> [f32; 3] {
    let x = f64::from(kelvin.clamp(1000.0, 15000.0)) / 100.0;
    let red = if x <= 66.0 {
        255.0
    } else {
        351.976_905_668 + 0.114_206_453_784 * (x - 55.0) - 40.253_663_093 * (x - 55.0).ln()
    };
    let green = if x <= 66.0 {
        -155.254_855_627 - 0.445_969_504_696 * (x - 2.0) + 104.492_161_994 * (x - 2.0).ln()
    } else {
        325.449_412_571 + 0.079_434_565_366_6 * (x - 2.0) - 28.085_296_350_8 * (x - 50.0).ln()
    };
    let blue = if x >= 66.0 {
        255.0
    } else if x <= 20.0 {
        0.0
    } else {
        -254.769_351_841 + 0.827_409_606_401 * (x - 10.0) + 115.679_944_011 * (x - 10.0).ln()
    };
    [red, green, blue].map(|channel| (channel.clamp(0.0, 255.0) / 255.0).powf(2.2) as f32)
}

pub(crate) fn importance_options<'a>(db: &'a Database<'_>) -> Vec<&'a str> {
    let options = enum_options(db, "importance");
    if options.is_empty() {
        log::warn!(
            "Light importance enum unavailable in DataCore; preserving names with null ordinals"
        );
    }
    options
}

pub(crate) fn enum_options<'a>(db: &'a Database<'_>, name: &str) -> Vec<&'a str> {
    let Some(index) = db.struct_index_by_name("LightComponentParams") else {
        return Vec::new();
    };
    let Some(property) = db.all_properties(index).into_iter().find(|p| {
        db.resolve_string2(p.name_offset) == name && p.data_type == DataType::EnumChoice as u16
    }) else {
        return Vec::new();
    };
    db.enum_options(i32::from(property.struct_index))
        .iter()
        .map(|id| db.resolve_string2(*id))
        .collect()
}

pub(crate) fn resolve_importance(light: &mut LightInfo, options: &[&str]) {
    if light.importance.is_none() {
        if let Some(name) = &light.importance_name {
            light.importance = options
                .iter()
                .position(|option| option == name)
                .and_then(|index| i32::try_from(index).ok());
        }
    }
}
