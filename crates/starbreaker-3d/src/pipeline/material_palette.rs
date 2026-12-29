//! Authored material defaults and the palette a paint variant draws with.
//!
//! [`default_palette_path`] reads the material set's default and
//! [`collect_default_palette_paths`] gathers the defaults named in a sidecar.
//! [`palette_path_id`] is the id that such a name has in `palettes.json`, and
//! [`default_palette_id`] the one of the set's default. [`resolve_default`]
//! resolves a DataCore reference, and [`paint_palette`] picks the paint's own
//! palette, its material's default, or the no-palette record.

use std::collections::BTreeSet;

use starbreaker_datacore::Database;

use crate::mtl::{AuthoredAttribute, MtlFile, TintPalette};

/// Short name of the DataCore TintPaletteTree for a surface with no palette.
pub(crate) const NO_PALETTE_RECORD: &str = "default";
pub(crate) const MATERIAL_DEFAULT_ROLE: &str = "material_default";
pub(crate) const NO_PALETTE_ROLE: &str = "no_palette_default";

pub(crate) fn default_palette_path(materials: &MtlFile) -> Option<String> {
    let attributes = if !materials.material_set.sub_materials && materials.materials.len() == 1 {
        &materials.materials[0].authored_attributes
    } else {
        &materials.material_set.attributes
    };
    palette_paths(attributes).next()
}

/// The `palettes.json` id of a palette path, whether its record exists or not.
/// `None` when the path has a suffix that no palette path has.
pub(crate) fn palette_path_id(path: &str) -> Option<String> {
    let name = super::tint_palette_path::parse_tint_palette_path(path)?.source_name();
    Some(format!("palette/{}", crate::decomposed::sanitize_identifier(&name)))
}

/// The id of the palette that the game takes for a part with no palette of its
/// own: the `DefaultPalette` of the material set. The game asks the set for it,
/// never a submaterial (`StarCitizen.exe 4.10.201.48085 sub_146e6ffc0`).
pub(crate) fn default_palette_id(materials: &MtlFile) -> Option<String> {
    palette_path_id(&default_palette_path(materials)?)
}

fn palette_paths(attributes: &[AuthoredAttribute]) -> impl Iterator<Item = String> + '_ {
    attributes
        .iter()
        .filter(|attribute| attribute.name.eq_ignore_ascii_case("DefaultPalette"))
        .filter_map(|attribute| normalize_default_palette_path(&attribute.value))
}

pub(crate) fn normalize_default_palette_path(value: &str) -> Option<String> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let path = value.replace('\\', "/").to_ascii_lowercase();
    Some(path.strip_suffix(".xml").unwrap_or(&path).to_owned())
}

pub(crate) fn collect_default_palette_paths(materials: &MtlFile, paths: &mut BTreeSet<String>) {
    paths.extend(palette_paths(&materials.material_set.attributes));
    for material in &materials.materials {
        paths.extend(palette_paths(&material.authored_attributes));
        for layer in &material.layers {
            paths.extend(palette_paths(&layer.authored_attributes));
            if let Some(resolved) = &layer.resolved_material {
                paths.extend(palette_paths(&resolved.authored_attributes));
            }
        }
    }
}

pub(crate) fn resolve_default(db: &Database, path: &str) -> Option<TintPalette> {
    super::interiors::resolve_interior_palette(db, path)
}

pub(crate) fn material_default(db: &Database, materials: Option<&MtlFile>) -> Option<TintPalette> {
    resolve_default(db, &default_palette_path(materials?)?)
}

pub(crate) fn paint_palette(
    own: Option<TintPalette>,
    material: impl FnOnce() -> Option<TintPalette>,
    no_palette: impl FnOnce() -> Option<TintPalette>,
) -> Option<(TintPalette, &'static str)> {
    if let Some(palette) = own {
        return Some((palette, "paint"));
    }
    if let Some(palette) = material() {
        return Some((palette, MATERIAL_DEFAULT_ROLE));
    }
    no_palette().map(|palette| (palette, NO_PALETTE_ROLE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_palette_paths_strip_xml_case_insensitively() {
        let xml = crate::test_xml::encode(r#"<Material DefaultPalette="Palettes\Synthetic.XML"/>"#);
        let mtl = crate::mtl::parse_mtl(&xml).unwrap();
        assert_eq!(
            default_palette_path(&mtl).as_deref(),
            Some("palettes/synthetic")
        );
    }

    #[test]
    fn a_sidecar_collects_defaults_from_the_set_and_each_slot() {
        let xml = crate::test_xml::encode(r#"<Material DefaultPalette="Palettes/Set.xml">
            <SubMaterials>
                <Material Name="Slot A" DefaultPalette="Palettes/First.xml"/>
                <Material Name="Slot B" DefaultPalette="Palettes/Second.XML"/>
            </SubMaterials>
        </Material>"#);
        let mtl = crate::mtl::parse_mtl(&xml).unwrap();
        let mut paths = BTreeSet::new();
        collect_default_palette_paths(&mtl, &mut paths);
        assert_eq!(paths.iter().map(String::as_str).collect::<Vec<_>>(), ["palettes/first", "palettes/second", "palettes/set"]);
        assert_eq!(default_palette_path(&mtl).as_deref(), Some("palettes/set"));
    }

    #[test]
    fn the_default_id_is_the_id_of_the_resolved_palette() {
        let id = |xml: &str| default_palette_id(&crate::mtl::parse_mtl(&crate::test_xml::encode(xml)).unwrap());
        assert_eq!(
            id(r#"<Material DefaultPalette="Palettes\Brand_A<223>"><SubMaterials><Material Name="a" DefaultPalette="Palettes/Other"/></SubMaterials></Material>"#).as_deref(),
            Some("palette/brand_a_223_"),
        );
        assert_eq!(id(r#"<Material DefaultPalette="Palettes/Single.xml"/>"#).as_deref(), Some("palette/single"));
        assert_eq!(id(r#"<Material><SubMaterials><Material Name="a" DefaultPalette="Palettes/Other"/></SubMaterials></Material>"#), None);
        assert_eq!(id("<Material/>"), None);
    }

    #[test]
    fn paint_palette_checks_the_material_before_the_no_palette_record() {
        let default = || {
            Some(TintPalette {
                primary: [0.25; 3],
                ..Default::default()
            })
        };
        let material = || {
            Some(TintPalette {
                primary: [0.5; 3],
                ..Default::default()
            })
        };
        let own = Some(TintPalette {
            primary: [0.75; 3],
            ..Default::default()
        });
        for (result, expected) in [
            (paint_palette(own, material, default), ([0.75; 3], "paint")),
            (
                paint_palette(None, material, default),
                ([0.5; 3], MATERIAL_DEFAULT_ROLE),
            ),
            (
                paint_palette(None, || None, default),
                ([0.25; 3], NO_PALETTE_ROLE),
            ),
        ] {
            assert_eq!(
                result.map(|(palette, source)| (palette.primary, source)),
                Some(expected)
            );
        }
    }
}
