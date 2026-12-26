//! What a texture is for follows from the shader and the slot it is bound to, never from its file name.
//!
//! The table was read from the shader sources in the game's `Engine/ShaderCache_Vulkan.pak` (4.10.2): the texture
//! declarations and the code that samples them. Each block names its source file. The slot numbers are the client's
//! own names of those declarations (`StarCitizen.exe` 4.10.201.48085, `sub_140aa0500`).

use crate::mtl::TextureSemanticRole::{self, *};

/// `(slot, when, role)`. `when` is a condition on the material's `StringGenMask` tokens: terms separated by spaces
/// must all hold, `A|B` is either, `!A` is absent. Of several rows that hold, the first counts.
type Row = (u8, &'static str, TextureSemanticRole);

/// LayerBlend_V2 draws its decals (`%DECALS`) unless `%WEAR_DIRT_AO_VERTEX`, which turns them off.
const LAYER_BLEND_DECALS: &str = "DECALS !WEAR_DIRT_AO_VERTEX";

/// A slot without a row for its shader has no role: the shader does not read it with these tokens, or it reads it for
/// something that nothing here draws (animated glow, interior mapping, damage, wrinkles, frost).
const TABLE: &[(&[&str], &[Row])] = &[
    // Illum.cfxb GetMaterialAttribs, ParallaxOcclusionReadHeight; IllumValidations.cfib (which tokens cancel which).
    (&["Illum"], &[
        (1, "", BaseColor), // alpha: opacity, alpha test or glow mask
        (2, "", NormalGloss),
        (3, "BLENDLAYER", SecondaryNormalGloss),
        (4, "", SpecularSupport),
        (6, "DETAIL_MAPPING", Detail),
        (8, "PARALLAX_OCCLUSION_MAPPING|DISPLACEMENT_MAPPING", Height),
        (9, "BLENDLAYER", AlternateBaseColor),
        (10, "BLENDLAYER", SecondarySpecular),
        (11, "BLENDLAYER PARALLAX_OCCLUSION_MAPPING|DISPLACEMENT_MAPPING", SecondaryHeight),
        (12, "BLENDLAYER", BlendMask), // BLENDLAYER cancels DECAL
        (12, "DECAL DECAL_OPACITY_MAP", Opacity),
        (13, "BLENDLAYER DETAIL_MAPPING", SecondaryDetail),
        (17, "TRANSMITTANCE_LIGHTING", Subsurface),
    ]),
    // HardSurface.cfxb, HardSurfaceParallax, stencilLib.cfib. INTERIOR_MAPPING puts rooms into slots 7 to 14.
    (&["HardSurface"], &[
        (1, "MACRO_AO_MAP", MacroOcclusion),
        (3, "MACRO_NORMAL_MAP", NormalGloss),
        (6, "MACRO_HEIGHT_MAP PARALLAX_OCCLUSION_MAPPING", Height),
        (7, "STENCIL_MAP !INTERIOR_MAPPING", Stencil),
        (8, "STENCIL_MAP !INTERIOR_MAPPING", Breakup),
        (9, "STENCIL_MAP STENCIL_AS_STICKER !INTERIOR_MAPPING", StencilWear),
        (10, "IRIDESCENCE !INTERIOR_MAPPING", Iridescence),
        (14, "MACRO_EMISSIVE_MAP !ANIM_GLOW !INTERIOR_MAPPING", Emissive),
    ]),
    // Layer.cfxb, layerLib.cfib, heightLib. Which of these a layer is read for is up to the material that uses it.
    (&["Layer"], &[
        (1, "", BaseColor),
        (2, "", NormalGloss),
        (3, "", Height),
        (6, "", SpecularSupport),
        (7, "", Detail),
        (8, "", BlendMask),
    ]),
    // LayerBlend_V2.cfxb surface function.
    (&["LayerBlend_V2"], &[
        (1, LAYER_BLEND_DECALS, DecalBaseColor),
        (2, LAYER_BLEND_DECALS, DecalNormalGloss),
        (3, "NORMAL_MAP", NormalGloss),
        (4, LAYER_BLEND_DECALS, DecalSpecular),
        (5, "IRIDESCENCE", Iridescence),
        (6, LAYER_BLEND_DECALS, Stencil),
        (7, LAYER_BLEND_DECALS, Breakup),
        (8, "HEIGHT_MAP !DECALS", Height),
        (8, LAYER_BLEND_DECALS, DecalHeight),
        (9, LAYER_BLEND_DECALS, DecalSheet),
        (11, "", WearMask),
        (12, "BLEND_MAP", BlendMask),
        (13, "", HalControl),
        (14, "OPACITY_MAP", Opacity),
        (15, "", Emissive),
    ]),
    // MeshDecal.cfxb GetDiffuseDecal, ApplyTintAndWear, GetDecalAttribs; stencilLib.cfib.
    (&["MeshDecal"], &[
        (1, "DIFFUSE_MAP", BaseColor),
        (2, "DIFFUSE_MAP", SpecularSupport),
        (3, "", NormalGloss),
        (4, "PARALLAX_OCCLUSION_MAPPING", Height),
        (5, "", WearMask), // where wear and dirt begin, at WearTiling
        (6, "DIFFUSE_MAP !STENCIL_MAP", TintMask),
        (7, "STENCIL_MAP", Stencil),
        (8, "STENCIL_MAP", Breakup),
        (9, "STENCIL_MAP STENCIL_AS_STICKER", StencilWear),
    ]),
    // GlassPBR.cfxb and DisplayScreen.cfxb share glassLib.cfib GlassShared and MonitorEffects.cfib.
    (&["GlassPBR", "DisplayScreen"], &[
        (2, "NORMAL_MAP", NormalGloss),
        (3, "CRACKS", CrackNormalGloss),
        (4, "TINT_MAP", TintMap),
        (6, "", WearGloss),
        (8, "HEIGHT_MAP", Height),
        (9, "EMISSIVE_MAP", Emissive),
        (10, "CRACKS", CrackMask),
        (11, "DIRT", Dirt),
        (13, "DECAL !SCREENSPACE_LIGHTING", DecalSheet),
        (15, "CONDENSATION", CondensationNormal),
        (16, "BLEND_MASK", WearMask), // where wear, dirt and cracks begin
        (17, "EMISSIVE_MAP", ScreenPixelLayout),
    ]),
    // ScopePBR.cfxb.
    (&["ScopePBR"], &[(1, "!MASK", Emissive), (2, "!MASK", NormalGloss)]),
    // Monitor.cfxb: the normal is read in the depth pass only.
    (&["Monitor"], &[(1, "", BaseColor), (2, "", NormalGloss)]),
    // UIPlane.cfxb.
    (&["UIPlane"], &[
        (1, "!RTT_COMPOSITE", Opacity),
        (9, "!RTT_COMPOSITE", Emissive),
        (17, "!RTT_COMPOSITE", ScreenPixelLayout),
    ]),
    // UIMesh.cfxb: slot 1 is the picture.
    (&["UIMesh"], &[(1, "", BaseColor), (17, "", ScreenPixelLayout)]),
    // HologramCIG.cfxb; Hologram.cfxb.
    (&["HologramCIG"], &[(1, "USE_DIFFUSE_MAP", BaseColor)]),
    (&["Hologram"], &[(1, "", BaseColor), (2, "", NormalGloss), (9, "", DecalSheet)]),
    // Organic.cfxb GetLayerAttribs, OrganicTess.
    (&["Organic"], &[
        (1, "", BlendMask), // the weights of layers 2, 3 and 4 over layer 1
        (2, "LAYERS_AS_DETAIL|MACRO_NORMAL_MAP", NormalGloss),
        (3, "LAYERS_AS_DETAIL", BaseColor),
        (9, "DISPLACEMENT_MAPPING", Height),
    ]),
    // VFX_Transparent.cfxb: slot 2 shifts the UV and lights nothing.
    (&["VFX_Transparent"], &[(1, "", BaseColor)]),
    // HairPBR.cfxb. The tokens win in the order cards, strands, coat, cap.
    (&["HairPBR"], &[
        (1, "HAIR_CARDS|HAIR_COAT", Opacity),
        (1, "HAIR_CAP !HAIR_STRANDS", BaseColor), // alpha: the cap's coverage
        (4, "HAIR_CARDS|HAIR_COAT", HairId),
        (6, "HAIR_CARDS|HAIR_COAT DIRECTION_MAP", HairDirection),
    ]),
    // HumanSkin_V2.cfxb, HumanSkinValidations.cfib.
    (&["HumanSkin_V2"], &[
        (1, "", BaseColor),
        (2, "", NormalGloss),
        (4, "", SpecularSupport),
        (12, "", Subsurface), // how much light passes through
    ]),
    // Eye.cfxb: iris, then cornea.
    (&["Eye"], &[(1, "", BaseColor), (2, "", NormalGloss), (3, "", NormalGloss)]),
    // Vegetation.cfxb GetMaterialAttribs: with seasons the colour is slot 1 looked up by season and by slot 3.
    (&["Vegetation"], &[
        (1, "DISABLE_SEASON", BaseColor),
        (1, "", ColorLookup),
        (2, "", NormalGloss),
        (3, "!DISABLE_SEASON", ColorIndex),
        (5, "DETAIL_MAPPING", Detail),
        (6, "", Subsurface),
    ]),
    // Cloth.cfxb, ClothValidations.cfib.
    (&["Cloth"], &[(1, "", BaseColor), (2, "NORMAL_MAP", NormalGloss), (6, "DETAIL_MAPPING", Detail)]),
    // Ping.cfxb: noises and gradients. GeometryBeam.cfxb: slots 2 and 4 are dust noise.
    (&["Ping"], &[]),
    (&["GeometryBeam"], &[(1, "", BaseColor)]),
];

/// The client's names of the first slots (diffuse, bump, specular), for a shader that is not in the table.
const OTHER_SHADERS: &[Row] = &[(1, "", BaseColor), (2, "", NormalGloss), (4, "", SpecularSupport)];

/// The role of the texture in `slot` (`TexSlot<n>`) of a material with this shader and these `StringGenMask` tokens.
pub(crate) fn texture_role(shader: &str, tokens: &[String], slot: &str) -> TextureSemanticRole {
    let Some(slot) = slot.strip_prefix("TexSlot").and_then(|n| n.parse::<u8>().ok()) else {
        return Unknown;
    };
    let rows = TABLE
        .iter()
        .find(|(shaders, _)| shaders.contains(&shader))
        .map_or(OTHER_SHADERS, |(_, rows)| *rows);
    rows.iter()
        .find(|(number, when, _)| *number == slot && holds(when, tokens))
        .map_or(Unknown, |(_, _, role)| *role)
}

fn holds(when: &str, tokens: &[String]) -> bool {
    let has = |token: &str| tokens.iter().any(|t| t.eq_ignore_ascii_case(token));
    when.split_whitespace().all(|term| {
        term.split('|').any(|token| match token.strip_prefix('!') {
            Some(token) => !has(token),
            None => has(token),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn role(shader: &str, tokens: &str, slot: &str) -> TextureSemanticRole {
        let tokens: Vec<String> = tokens.split_whitespace().map(str::to_string).collect();
        texture_role(shader, &tokens, slot)
    }

    #[test]
    fn a_slot_means_what_the_shader_reads_it_for() {
        for (shader, tokens, slot, expected) in [
            // The crack map is not the glass's normal, and a sheet on the glass is a decal sheet.
            ("GlassPBR", "CRACKS DECAL", "TexSlot3", CrackNormalGloss),
            ("GlassPBR", "CRACKS DECAL", "TexSlot13", DecalSheet),
            ("GlassPBR", "DECAL SCREENSPACE_LIGHTING", "TexSlot13", Unknown),
            ("GlassPBR", "", "TexSlot1", Unknown),
            ("DisplayScreen", "", "TexSlot6", WearGloss),
            // The second blend layer, never a decal sheet or the surface's own normal.
            ("Illum", "BLENDLAYER", "TexSlot3", SecondaryNormalGloss),
            ("Illum", "BLENDLAYER DECAL", "TexSlot9", AlternateBaseColor),
            ("Illum", "", "TexSlot9", Unknown),
            // One slot with two meanings: BLENDLAYER cancels the decal's opacity map.
            ("Illum", "BLENDLAYER DECAL DECAL_OPACITY_MAP", "TexSlot12", BlendMask),
            ("Illum", "DECAL DECAL_OPACITY_MAP", "TexSlot12", Opacity),
            ("Illum", "displacement_mapping", "TexSlot8", Height),
            // Dirt is masked by slot 5; slots 8 and 9 belong to the stencil.
            ("MeshDecal", "STENCIL_MAP STENCIL_AS_STICKER", "TexSlot5", WearMask),
            ("MeshDecal", "STENCIL_MAP STENCIL_AS_STICKER", "TexSlot8", Breakup),
            ("MeshDecal", "STENCIL_MAP STENCIL_AS_STICKER", "TexSlot9", StencilWear),
            ("MeshDecal", "", "TexSlot4", Unknown),
            ("HardSurface", "MACRO_AO_MAP", "TexSlot1", MacroOcclusion),
            ("HardSurface", "STENCIL_MAP INTERIOR_MAPPING", "TexSlot8", Unknown),
            ("LayerBlend_V2", "DECALS", "TexSlot8", DecalHeight),
            ("LayerBlend_V2", "HEIGHT_MAP", "TexSlot8", Height),
            ("LayerBlend_V2", "DECALS WEAR_DIRT_AO_VERTEX", "TexSlot9", Unknown),
            ("HairPBR", "HAIR_CAP", "TexSlot1", BaseColor),
            ("HairPBR", "HAIR_CAP HAIR_CARDS", "TexSlot1", Opacity),
            ("VFX_Transparent", "DEFORMATION", "TexSlot2", Unknown),
            ("NotInTheTable", "", "TexSlot2", NormalGloss),
            ("Illum", "", "TexSlot2Attached", Unknown),
        ] {
            assert_eq!(role(shader, tokens, slot), expected, "{shader} [{tokens}] {slot}");
        }
    }

    #[test]
    fn a_shader_has_one_block_and_no_row_behind_one_that_always_holds() {
        for (index, (shaders, rows)) in TABLE.iter().enumerate() {
            for shader in *shaders {
                assert!(!TABLE[..index].iter().any(|(others, _)| others.contains(shader)), "{shader} twice");
            }
            for (at, (slot, _, role)) in rows.iter().enumerate() {
                let hidden = rows[..at].iter().any(|(other, when, _)| other == slot && when.is_empty());
                assert!(!hidden, "{shaders:?} slot {slot}: the row of {role:?} never counts");
            }
        }
    }
}
