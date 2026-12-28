//! A planet's surface. [`GlobalElevation`] reads the native precision of its global elevation texture and locates a
//! body-frame direction on it; [`layers`] reads what its ground consists of and which climate gets what,
//! [`object_preset`] what stands on it, [`biome`] joins both for one biome and [`biome_export`] exports that.
pub mod biome;
pub mod biome_export;
pub mod layers;
pub mod object_preset;
#[cfg(test)]
mod biome_tests;

use starbreaker_dds::{DdsError, DdsFile};
use std::f64::consts::{PI, TAU};

/// One tightly packed legacy DDS surface with a single 16-bit unsigned red channel.
/// Samples are stored codes. Conversion to body-relative altitude depends on the terrain configuration.
pub struct GlobalElevation<'a> {
    width: u32,
    height: u32,
    pixels: &'a [u8],
}

impl<'a> GlobalElevation<'a> {
    pub fn from_dds(bytes: &'a [u8]) -> Result<Self, DdsError> {
        let header = DdsFile::headers_only(bytes)?.header;
        let pf = header.pixel_format;
        let (width, height) = (header.width, header.height);
        if header.size != 124
            || pf.size != 32
            || pf.flags != 0x40
            || pf.four_cc != [0; 4]
            || pf.rgb_bit_count != 16
            || pf.r_bit_mask != 0xffff
            || (pf.g_bit_mask | pf.b_bit_mask | pf.a_bit_mask) != 0
            || header.mipmap_count > 1
            || header.depth > 1
            || header.cubemap_flags != 0
            || width == 0
            || height == 0
            || (header.flags & 8 != 0
                && u64::from(header.pitch_or_linear_size) != u64::from(width) * 2)
        {
            return Err(DdsError::UnsupportedFormat(
                "expected a single tightly packed 16-bit red elevation plane".into(),
            ));
        }
        let pixels = &bytes[4 + size_of::<starbreaker_dds::DdsHeader>()..];
        if (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(2))
            != Some(pixels.len())
        {
            return Err(DdsError::Decode(
                "elevation payload does not match DDS dimensions".into(),
            ));
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Nearest native cell in the inferred Z-up longitude/latitude map. Longitude
    /// increases from +X towards +Y, row zero is north. At a pole longitude is arbitrary.
    pub fn texel(&self, direction: [f64; 3]) -> Option<(u32, u32)> {
        let [x, y, z] = direction;
        if !direction.iter().all(|v| v.is_finite()) || direction == [0.; 3] {
            return None;
        }
        let longitude = y.atan2(x).rem_euclid(TAU);
        let latitude = z.atan2(x.hypot(y));
        let col = (longitude / TAU * f64::from(self.width)) as u32 % self.width;
        let row = ((0.5 - latitude / PI) * f64::from(self.height)) as u32;
        Some((col, row.min(self.height - 1)))
    }

    pub fn sample(&self, col: u32, row: u32) -> Option<u16> {
        if col >= self.width || row >= self.height {
            return None;
        }
        let offset = 2 * (row as usize * self.width as usize + col as usize);
        Some(u16::from_le_bytes([
            self.pixels[offset],
            self.pixels[offset + 1],
        ]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Synthetic rectangular DDS with distinguishable rows, columns and byte order.
    fn elevation_dds() -> Vec<u8> {
        let mut bytes = vec![0; 128];
        bytes[..4].copy_from_slice(b"DDS ");
        for (at, value) in [
            (4, 124u32),
            (12, 2),
            (16, 4),
            (76, 32),
            (80, 0x40),
            (88, 16),
            (92, 0xffff),
            (108, 0x1000),
        ] {
            bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        for i in 0..8u16 {
            bytes.extend((0x1200 + i).to_le_bytes());
        }
        bytes
    }

    #[test]
    fn preserves_r16_at_native_texels() {
        let bytes = elevation_dds();
        let map = GlobalElevation::from_dds(&bytes).unwrap();
        assert_eq!(map.dimensions(), (4, 2));
        assert_eq!(map.sample(1, 1), Some(0x1205));
        assert_eq!(map.sample(4, 0), None);
        assert_eq!(map.sample(0, 2), None);
    }

    #[test]
    fn rejects_other_formats_and_incomplete_payloads() {
        let mut bytes = elevation_dds();
        assert!(GlobalElevation::from_dds(&bytes[..143]).is_err());
        bytes[96] = 1; // Green mask makes this a different pixel layout.
        assert!(GlobalElevation::from_dds(&bytes).is_err());
    }

    #[test]
    fn maps_body_directions_with_a_positive_x_seam_and_north_first() {
        let bytes = elevation_dds();
        let map = GlobalElevation::from_dds(&bytes).unwrap();
        assert_eq!(map.texel([5., 0., 0.]), Some((0, 1)));
        assert_eq!(map.texel([1., -0.01, 0.]), Some((3, 1)));
        assert_eq!(map.texel([0., 1., 1.]), Some((1, 0)));
        assert_eq!(map.texel([0., 0., -1.]), Some((0, 1)));
        assert_eq!(map.texel([0.; 3]), None);
        assert_eq!(map.texel([f64::NAN, 0., 1.]), None);
    }
}
