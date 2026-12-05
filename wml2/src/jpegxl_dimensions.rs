//! Dimension-only projection: stop before sample/channel/profile descriptions.
//! Reads only the ISO/IEC 18181-1 codestream prefix without initializing a
//! decoder, ICC reader, frame/TOC parser, or output buffer.
use crate::image_info::{ImageDimensions, ImageSize};
use jxl_codec::api::Orientation;

#[derive(Debug)]
pub(crate) enum PrefixError {
    Truncated,
    Invalid(&'static str),
}

impl std::fmt::Display for PrefixError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Truncated => f.write_str("truncated JPEG XL header prefix"),
            Self::Invalid(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for PrefixError {}

struct BitReader<'a> {
    bytes: &'a [u8],
    bit_pos: usize,
}

impl<'a> BitReader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, bit_pos: 0 }
    }

    fn read(&mut self, n: usize) -> Result<u64, PrefixError> {
        if n == 0 {
            return Ok(0);
        }
        let end_bit = self.bit_pos.checked_add(n).ok_or(PrefixError::Truncated)?;
        if end_bit > self.bytes.len().saturating_mul(8) {
            return Err(PrefixError::Truncated);
        }
        let mut val = 0u64;
        for i in 0..n {
            let pos = self.bit_pos + i;
            let bit = (self.bytes[pos / 8] >> (pos % 8)) & 1;
            val |= u64::from(bit) << i;
        }
        self.bit_pos = end_bit;
        Ok(val)
    }
}

fn read_u32_selector(
    br: &mut BitReader<'_>,
    bits: [Option<usize>; 4],
    bases: [u32; 4],
) -> Result<u32, PrefixError> {
    let sel = br.read(2)? as usize;
    let extra = match bits[sel] {
        Some(n) => br.read(n)? as u32,
        None => 0,
    };
    bases[sel]
        .checked_add(extra)
        .ok_or(PrefixError::Invalid("JPEG XL dimension overflow"))
}

fn map_aspect_ratio<F: FnOnce() -> Result<u64, PrefixError>>(
    ysize: u32,
    ratio: u64,
    fallback: F,
) -> Result<u32, PrefixError> {
    let x = match ratio {
        0 => fallback()?,
        1 => ysize as u64,
        2 => ysize as u64 * 12 / 10,
        3 => ysize as u64 * 4 / 3,
        4 => ysize as u64 * 3 / 2,
        5 => ysize as u64 * 16 / 9,
        6 => ysize as u64 * 5 / 4,
        7 => ysize as u64 * 2,
        _ => return Err(PrefixError::Invalid("invalid JPEG XL aspect ratio")),
    };
    u32::try_from(x).map_err(|_| PrefixError::Invalid("JPEG XL dimension overflow"))
}

fn read_size(br: &mut BitReader<'_>) -> Result<ImageSize, PrefixError> {
    let small = br.read(1)? != 0;
    let ysize = if small {
        (br.read(5)? as u32 + 1) * 8
    } else {
        let raw = read_u32_selector(br, [Some(9), Some(13), Some(18), Some(30)], [0, 0, 0, 0])?;
        raw.checked_add(1)
            .ok_or(PrefixError::Invalid("JPEG XL ysize overflow"))?
    };
    let ratio = br.read(3)?;
    let xsize = map_aspect_ratio(ysize, ratio, || {
        if small {
            Ok((br.read(5)? + 1) * 8)
        } else {
            let raw = read_u32_selector(br, [Some(9), Some(13), Some(18), Some(30)], [0, 0, 0, 0])?;
            u64::from(raw)
                .checked_add(1)
                .ok_or(PrefixError::Invalid("JPEG XL xsize overflow"))
        }
    })?;
    if xsize == 0
        || ysize == 0
        || xsize > (1 << 30)
        || ysize > (1 << 30)
        || (xsize as u64) * (ysize as u64) > (1 << 40)
    {
        return Err(PrefixError::Invalid("JPEG XL dimensions out of range"));
    }
    Ok(ImageSize {
        width: xsize,
        height: ysize,
    })
}

fn read_preview(br: &mut BitReader<'_>) -> Result<ImageSize, PrefixError> {
    let div8 = br.read(1)? != 0;
    let ysize = if div8 {
        read_u32_selector(br, [None, None, Some(5), Some(9)], [16, 32, 1, 33])? * 8
    } else {
        read_u32_selector(
            br,
            [Some(6), Some(8), Some(10), Some(12)],
            [0, 64, 320, 1344],
        )? + 1
    };
    let ratio = br.read(3)?;
    let xsize = map_aspect_ratio(ysize, ratio, || {
        if div8 {
            Ok(u64::from(read_u32_selector(
                br,
                [None, None, Some(5), Some(9)],
                [16, 32, 1, 33],
            )?) * 8)
        } else {
            Ok(u64::from(read_u32_selector(
                br,
                [Some(6), Some(8), Some(10), Some(12)],
                [0, 64, 320, 1344],
            )?) + 1)
        }
    })?;
    if xsize == 0 || ysize == 0 {
        return Err(PrefixError::Invalid(
            "JPEG XL preview dimensions must be non-zero",
        ));
    }
    Ok(ImageSize {
        width: xsize,
        height: ysize,
    })
}

pub(crate) fn mapped(
    coded: ImageSize,
    orientation: Orientation,
    intrinsic: Option<ImageSize>,
) -> ImageDimensions {
    let orient = |s: ImageSize| {
        if orientation.is_transposing() {
            ImageSize {
                width: s.height,
                height: s.width,
            }
        } else {
            s
        }
    };
    ImageDimensions {
        coded,
        output: Some(orient(coded)),
        intrinsic_display: intrinsic.map(orient),
    }
}

pub(crate) struct Prefix {
    pub dimensions: ImageDimensions,
    pub orientation: u16,
    pub animated: bool,
    pub preview: Option<ImageSize>,
}

#[derive(Clone, Copy)]
pub(crate) struct AlphaChannelHeader {
    pub bits: u8,
    pub floating_point: bool,
    pub dim_shift: u32,
}

fn read_bit_depth(br: &mut BitReader<'_>) -> Result<(u32, bool), PrefixError> {
    let floating = br.read(1)? != 0;
    let bits = if floating {
        let b = read_u32_selector(br, [None, None, None, Some(6)], [32, 16, 24, 1])?;
        let _exp = br.read(4)? + 1;
        b
    } else {
        read_u32_selector(br, [None, None, None, Some(6)], [8, 10, 12, 1])?
    };
    Ok((bits, floating))
}

fn read_enum(br: &mut BitReader<'_>) -> Result<u32, PrefixError> {
    read_u32_selector(br, [None, None, Some(4), Some(6)], [0, 1, 2, 18])
}

pub(crate) fn first_extra_channel(bytes: &[u8]) -> Result<Option<AlphaChannelHeader>, PrefixError> {
    let mut br = BitReader::new(bytes);
    if br.read(16)? != 0x0aff {
        return Err(PrefixError::Invalid("invalid JPEG XL signature"));
    }
    let _coded = read_size(&mut br)?;
    let all_default = br.read(1)? != 0;
    if all_default {
        return Ok(None);
    }
    let extra_fields = br.read(1)? != 0;
    let mut have_animation = false;
    if extra_fields {
        let _orientation = br.read(3)?;
        if br.read(1)? != 0 {
            let _intrinsic = read_size(&mut br)?;
        }
        if br.read(1)? != 0 {
            let _ = read_preview(&mut br)?;
        }
        have_animation = br.read(1)? != 0;
    }
    if have_animation {
        let _tps_num =
            read_u32_selector(&mut br, [None, None, Some(10), Some(30)], [100, 1000, 1, 1])?;
        let _tps_den =
            read_u32_selector(&mut br, [None, None, Some(8), Some(10)], [1, 1001, 1, 1])?;
        let _num_loops =
            read_u32_selector(&mut br, [None, Some(3), Some(16), Some(32)], [0, 0, 0, 0])?;
        let _have_timecodes = br.read(1)?;
    }
    let _ = read_bit_depth(&mut br)?;
    let _modular_16bit_sufficient = br.read(1)?;
    let num_extra = read_u32_selector(&mut br, [None, None, Some(4), Some(12)], [0, 1, 2, 1])?;
    if num_extra == 0 {
        return Ok(None);
    }
    let ec_all_default = br.read(1)? != 0;
    if ec_all_default {
        return Ok(Some(AlphaChannelHeader {
            bits: 8,
            floating_point: false,
            dim_shift: 0,
        }));
    }
    let _ec_type = read_enum(&mut br)?;
    let (ec_bits, ec_floating) = read_bit_depth(&mut br)?;
    let dim_shift = read_u32_selector(&mut br, [None, None, None, Some(3)], [0, 3, 4, 1])?;
    Ok(Some(AlphaChannelHeader {
        bits: ec_bits as u8,
        floating_point: ec_floating,
        dim_shift,
    }))
}

pub(crate) fn prefix(bytes: &[u8]) -> Result<Prefix, PrefixError> {
    let mut br = BitReader::new(bytes);
    if br.read(16)? != 0x0aff {
        return Err(PrefixError::Invalid("invalid JPEG XL signature"));
    }
    let coded = read_size(&mut br)?;
    let all_default = br.read(1)? != 0;
    let extra = !all_default && br.read(1)? != 0;
    let mut orientation = Orientation::Identity;
    let mut intrinsic = None;
    let mut animated = false;
    let mut preview = None;
    if extra {
        orientation = match br.read(3)? {
            0 => Orientation::Identity,
            1 => Orientation::FlipHorizontal,
            2 => Orientation::Rotate180,
            3 => Orientation::FlipVertical,
            4 => Orientation::Transpose,
            5 => Orientation::Rotate90Cw,
            6 => Orientation::AntiTranspose,
            _ => Orientation::Rotate90Ccw,
        };
        if br.read(1)? != 0 {
            intrinsic = Some(read_size(&mut br)?);
        }
        if br.read(1)? != 0 {
            preview = Some(read_preview(&mut br)?);
        }
        animated = br.read(1)? != 0;
    }
    Ok(Prefix {
        dimensions: mapped(coded, orientation, intrinsic),
        orientation: orientation as u16,
        animated,
        preview,
    })
}
