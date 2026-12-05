//! Buffered SDR Gray/RGB animation; exact rational timing, atomic publication.
use super::*;
#[non_exhaustive]
#[derive(Debug)]
pub struct JxlAnimationFrame {
    pub duration_ticks: u32,
    /// Coalesced full-canvas straight RGBA16, not a source-layer crop/blend.
    pub rgba16: Vec<u16>,
}
#[non_exhaustive]
#[derive(Debug)]
pub struct JxlAnimationImage {
    pub dimensions: crate::image_info::ImageDimensions,
    pub source_orientation: u8,
    pub bits_per_sample: u8,
    pub alpha_bits_per_sample: Option<u8>,
    pub ticks_per_second_numerator: u32,
    pub ticks_per_second_denominator: u32,
    /// Zero means indefinite repetition. Decoder does not sleep or replay.
    pub loop_count: u32,
    pub frames: Vec<JxlAnimationFrame>,
    pub source_icc: Vec<u8>,
    pub output_icc: Vec<u8>,
    pub source_header: Vec<u8>,
}
/// Decode every displayed frame privately, returning only after final validation.
/// Gray/RGB8/16 (original-profile or XYB), optional matching straight full-resolution Alpha;
/// no preview, SMPTE or HDR. Pixels use the reported output ICC, which may differ
/// from the source ICC for XYB or simple Gray expanded to RGB. Arbitrary Gray output ICC
/// expansion is refused. Exact raw ticks preserve fractional durations
/// and visible final-zero frames without inventing a millisecond display policy.
/// No poster duplicate, callbacks, playback, CMS or incremental publication.
pub fn animation_rgba16_from_with_limits_and_cancel(
    bytes: &[u8],
    limits: DecodeLimits,
    cancelled: &dyn Fn() -> bool,
) -> Result<JxlAnimationImage, Error> {
    animation_with_workspace(bytes, limits, cancelled, 0).map(|(image, _)| image)
}
fn animation_with_workspace(
    bytes: &[u8],
    limits: DecodeLimits,
    cancelled: &dyn Fn() -> bool,
    resident_bytes: usize,
) -> Result<(JxlAnimationImage, AnimationBudget), Error> {
    let cancellation = Cancellation {
        probe: Some(cancelled),
        cancelled: std::cell::Cell::new(false),
    };
    let check = || cancellation.check();
    check()?;
    let original_workspace = limits.expanded_bytes;
    limits::check(
        resident_bytes,
        original_workspace,
        "JPEG XL resident callback metadata",
    )?;
    // The outer reader and expanded metadata stay live during nested unpack,
    // Brotli, preflight and pixel decoding. Reserve them before any of these.
    let limits = DecodeLimits {
        expanded_bytes: original_workspace - resident_bytes,
        ..limits
    };
    limits::check(
        bytes.len(),
        limits.input_bytes.min(MAX_INPUT),
        "JPEG XL animation input",
    )?;
    limits::check(
        mul(bytes.len(), 3)?,
        limits.expanded_bytes,
        "JPEG XL animation assembly workspace",
    )?;
    let input = unpack(bytes, limits)?;
    check()?;
    let prefix = dimensions::prefix(&input.codestream[..input.codestream.len().min(MAX_HEADER)])
        .map_err(prefix_error)?;
    let header_workspace = add(1024 * 1024, mul(input.metadata_bytes, 2)?)?;
    limits::check(
        header_workspace,
        limits.expanded_bytes,
        "JPEG XL header workspace",
    )?;
    let mut options = JxlDecoderOptions::default();
    options.sample_limit = sample_limit_for_limits(limits);
    options.adjust_orientation = true;
    options.skip_preview = true;
    options.coalescing = true;
    options.alpha_mode = AlphaMode::AsIs;
    options.high_precision = true;
    options.render_spot_colors = false;
    options.max_profile_level = ProfileLevel::Main5;
    let mut runner = CancellableRunner(&cancellation);
    let mut decoder = JxlDecoder::new(options);
    decoder.close_input();
    let mut stream = input.codestream.as_slice();
    expect_event(
        decoder
            .process(&mut stream, None, Some(&mut runner))
            .map_err(|e| cancellation.codec_error(e))?,
        Event::BasicInfo,
    )?;
    check()?;
    let source_header_bytes = input.codestream.len().saturating_sub(stream.len());
    let info = decoder
        .basic_info()
        .ok_or_else(|| invalid("missing animation basic info"))?
        .clone();
    let a = info
        .animation
        .as_ref()
        .ok_or_else(|| unsupported("animation header required"))?;
    let bits = match info.bit_depth {
        JxlBitDepth::Int { bits_per_sample } if matches!(bits_per_sample, 8 | 16) => {
            bits_per_sample as u8
        }
        _ => {
            return Err(unsupported(
                "buffered animation requires Gray/RGB8/16, optional matching straight full-resolution Alpha, no preview/SMPTE",
            ));
        }
    };
    if a.have_timecodes
        || a.tps_numerator == 0
        || a.tps_denominator == 0
        || info.preview_size.is_some()
        || info.extra_channels.len() > 1
        || info
            .extra_channels
            .iter()
            .any(|c| c.ec_type != jxl_codec::api::ExtraChannel::Alpha || c.alpha_associated)
    {
        return Err(unsupported(
            "buffered animation requires Gray/RGB8/16, optional matching straight full-resolution Alpha, no preview/SMPTE",
        ));
    }
    let alpha_bits = info.extra_channels.first().map(|_| bits);
    let embedded_profile = decoder
        .embedded_color_profile()
        .ok_or_else(|| invalid("missing animation source profile"))?;
    let (_, color_channels) = validate_color_profile(embedded_profile, &info.tone_mapping)?;
    let (width, height) = info.size;
    if width == 0 || height == 0 {
        return Err(invalid("JPEG XL animation dimensions must be non-zero"));
    }
    let pixels = mul(width, height)?;
    limits::check(pixels, limits.pixels, "JPEG XL pixels")?;
    let frame_bytes = mul(pixels, 8)?;
    let descriptors = add(
        std::mem::size_of::<JxlAnimationImage>(),
        add(
            std::mem::size_of::<JxlPixelFormat>(),
            mul(
                usize::from(alpha_bits.is_some()),
                std::mem::size_of::<Option<JxlDataFormat>>(),
            )?,
        )?,
    )?;
    let base_metadata = add(add(input.metadata_bytes, source_header_bytes)?, 16 * 1024)?;
    limits::check(
        add(base_metadata, descriptors)?,
        limits.metadata_bytes,
        "JPEG XL animation descriptors",
    )?;
    let base_workspace = add(
        add(header_workspace, mul(input.codestream.len(), 2)?)?,
        mul(pixels, 128)?,
    )?;
    let mut workspace =
        AnimationBudget::new(add(base_workspace, resident_bytes)?, original_workspace)?;
    workspace.claim(descriptors, "JPEG XL animation descriptors")?;
    workspace.claim(64 * 1024, "JPEG XL animation profile temporary")?;
    let mut formats = Vec::new();
    let ec = info.extra_channels.len();
    formats.try_reserve_exact(ec)?;
    formats.resize(ec, None);
    decoder
        .set_pixel_format(JxlPixelFormat {
            color_type: JxlColorType::Rgba,
            color_data_format: Some(JxlDataFormat::U16 {
                endianness: Endianness::native(),
                bit_depth: 16,
            }),
            extra_channel_format: formats,
        })
        .map_err(|e| cancellation.codec_error(e))?;
    let mut metadata = add(base_metadata, descriptors)?;
    let mut copy = |key: &str, data: &[u8]| -> Result<Vec<u8>, Error> {
        let next = add(metadata, data.len())?;
        limits::check(
            next,
            limits.metadata_bytes,
            "JPEG XL retained animation metadata",
        )?;
        workspace.claim(data.len(), "JPEG XL retained animation metadata")?;
        let _ = key;
        let mut v = Vec::new();
        v.try_reserve_exact(data.len())?;
        v.extend_from_slice(data);
        metadata = next;
        check()?;
        Ok(v)
    };
    let source_header = copy(
        "animation source header",
        &input.codestream[..source_header_bytes],
    )?;
    let source_icc = {
        let p = decoder
            .embedded_color_profile()
            .ok_or_else(|| invalid("missing animation source profile"))?
            .try_as_icc()
            .ok_or_else(|| unsupported("animation source ICC unavailable"))?;
        validate_icc(&p, color_channels)?;
        copy("animation source ICC", &p)?
    };
    let output_icc = {
        let p = rgba_output_icc(decoder.output_color_profile())?;
        copy("animation output ICC", &p)?
    };
    let mut frames = Vec::new();
    loop {
        check()?;
        expect_event(
            decoder
                .process(&mut stream, None, Some(&mut runner))
                .map_err(|e| cancellation.codec_error(e))?,
            Event::FrameHeader,
        )?;
        check()?;
        let frame_count = add(frames.len(), 1)?;
        limits::check(frame_count, limits.frames, "JPEG XL animation frames")?;
        limits::check(
            mul(frame_bytes, frame_count)?,
            limits.animation_bytes,
            "JPEG XL cumulative buffered animation output",
        )?;
        workspace.claim(frame_bytes, "JPEG XL animation frame canvas")?;
        let next_meta = add(metadata, std::mem::size_of::<JxlAnimationFrame>())?;
        limits::check(
            next_meta,
            limits.metadata_bytes,
            "JPEG XL animation frame descriptor",
        )?;
        workspace.claim(
            std::mem::size_of::<JxlAnimationFrame>(),
            "JPEG XL animation frame descriptor",
        )?;
        metadata = next_meta;
        let scan = decoder
            .scanned_frames()
            .last()
            .ok_or_else(|| invalid("missing visible animation scan"))?
            .clone();
        let ticks = scan.duration_ticks;
        let mut rgba16 = Vec::new();
        rgba16.try_reserve_exact(mul(pixels, 4)?)?;
        rgba16.resize(mul(pixels, 4)?, 0u16);
        let has_more_frames = {
            // SAFETY: initialized exclusive native-endian u16 storage; checked
            // dimensions and byte extent cover exactly this owned full canvas.
            let data = unsafe {
                std::slice::from_raw_parts_mut(rgba16.as_mut_ptr().cast::<u8>(), frame_bytes)
            };
            let mut buffer = JxlOutputBuffer::new(data, height, mul(width, 8)?);
            let event = decoder
                .process(
                    &mut stream,
                    Some(std::slice::from_mut(&mut buffer)),
                    Some(&mut runner),
                )
                .map_err(|e| cancellation.codec_error(e))?;
            match event {
                Event::FrameComplete { has_more_frames } => has_more_frames,
                Event::NeedMoreInput { .. } => {
                    return Err(error(ImgErrorKind::UnexpectedEof, "truncated JPEG XL"));
                }
                _ => return Err(invalid("unexpected JPEG XL decoder event")),
            }
        };
        check()?;
        frames.push(JxlAnimationFrame {
            duration_ticks: ticks,
            rgba16,
        });
        if !has_more_frames {
            break;
        }
    }
    expect_event(
        decoder
            .process(&mut stream, None, Some(&mut runner))
            .map_err(|e| cancellation.codec_error(e))?,
        Event::Complete,
    )?;
    if decoder.file_length() != Some(input.codestream.len() as u64) || frames.is_empty() {
        return Err(invalid("trailing/incomplete animation stream"));
    }
    check()?;
    let final_profile = rgba_output_icc(decoder.output_color_profile())?;
    if final_profile.as_ref() != &output_icc {
        return Err(invalid("animation output profile changed"));
    }
    drop(final_profile);
    check()?;
    Ok((
        JxlAnimationImage {
            dimensions: prefix.dimensions,
            source_orientation: info.orientation as u8,
            bits_per_sample: bits,
            alpha_bits_per_sample: alpha_bits,
            ticks_per_second_numerator: a.tps_numerator,
            ticks_per_second_denominator: a.tps_denominator,
            loop_count: a.num_loops,
            frames,
            source_icc,
            output_icc,
            source_header,
        },
        workspace,
    ))
}

// A replicated simple Gray axis can be represented by an equivalent RGB
// profile, preserving its white point, transfer and intent. An arbitrary Gray
// ICC has no safe RGB relabeling; reject it rather than mis-tagging RGBA samples.
fn rgba_output_icc(
    profile: Option<&JxlColorProfile>,
) -> Result<std::borrow::Cow<'_, Vec<u8>>, Error> {
    let profile = profile.ok_or_else(|| invalid("missing animation output profile"))?;
    let icc = match profile {
        JxlColorProfile::Simple(JxlColorEncoding::GrayscaleColorSpace {
            white_point,
            transfer_function,
            rendering_intent,
        }) => std::borrow::Cow::Owned(
            JxlColorEncoding::RgbColorSpace {
                white_point: white_point.clone(),
                transfer_function: transfer_function.clone(),
                rendering_intent: *rendering_intent,
                primaries: JxlPrimaries::SRGB,
            }
            .maybe_create_profile()
            .map_err(codec_error)?
            .ok_or_else(|| unsupported("animation Gray profile cannot be represented as RGB"))?,
        ),
        _ if profile.channels() == 1 => {
            return Err(unsupported(
                "animation Gray ICC expansion to RGBA is unsupported",
            ));
        }
        _ => profile
            .try_as_icc()
            .ok_or_else(|| unsupported("animation output ICC unavailable"))?,
    };
    validate_icc(&icc, 3)?;
    Ok(icc)
}

// Common callback boundary: all codec/CMS work is completed before init/draw.
pub(super) fn deliver<const MANAGED: bool>(
    bytes: &[u8],
    option: &mut DecodeOptions,
    native: bool,
    limits: DecodeLimits,
    cancellation: &Cancellation<'_>,
    mut metadata: Vec<(String, DataMap)>,
    metadata_bytes: usize,
) -> Result<Option<ImgWarnings>, Error> {
    use crate::draw::{NextBlend, NextDispose, NextOption, NextOptions};
    let check = || cancellation.check();
    check()?;
    let resident_bytes = add(bytes.len(), mul(metadata_bytes, 2)?)?;
    let (image, mut workspace) = animation_with_workspace(
        bytes,
        limits,
        &|| cancellation.check().is_err(),
        resident_bytes,
    )?;
    #[cfg(feature = "color-management")]
    let mut image = image;
    let size = image
        .dimensions
        .output
        .ok_or_else(|| invalid("missing animation geometry"))?;
    let (w, h) = (size.width as usize, size.height as usize);
    let p = mul(w, h)?;
    let n = image.frames.len();
    let source_bytes = mul(mul(p, 8)?, n)?;
    let delivered_frame = mul(p, if native { 8 } else { 4 })?;
    let delivered = mul(delivered_frame, n)?;
    let collector = mul(delivered_frame, add(n, 1)?)?; // poster + every displayed frame
    let conversion = if native { mul(p, 8)? } else { 0 }; // EX storage precision scratch
    limits::check(
        add(add(source_bytes, delivered)?, add(collector, conversion)?)?,
        limits.animation_bytes,
        "JPEG XL cumulative animation delivery",
    )?;
    workspace.claim(delivered, "JPEG XL prepared callback frames")?;
    workspace.claim(collector, "JPEG XL collector poster and frames")?;
    workspace.claim(conversion, "JPEG XL EX storage conversion scratch")?;
    workspace.claim(
        mul(n, std::mem::size_of::<Vec<u8>>())?,
        "JPEG XL prepared frame records",
    )?;
    workspace.claim(mul(add(n, 1)?, 128)?, "JPEG XL collector frame records")?;
    let retained_metadata = add(
        metadata_bytes,
        add(
            add(image.source_icc.len(), image.output_icc.len())?,
            image.source_header.len(),
        )?,
    )?;
    let target_profile_bytes = if MANAGED {
        #[cfg(feature = "color-management")]
        {
            crate::color_convert::SRGB_ICC.len()
        }
        #[cfg(not(feature = "color-management"))]
        {
            image.output_icc.len()
        }
    } else {
        image.output_icc.len()
    };
    let callback_metadata = add(retained_metadata, add(target_profile_bytes, 4096)?)?;
    limits::check(
        callback_metadata,
        limits.metadata_bytes,
        "JPEG XL callback metadata",
    )?;
    workspace.claim(callback_metadata, "JPEG XL callback metadata copies")?;
    let mut delays = Vec::new();
    workspace.claim(mul(n, 8)?, "JPEG XL millisecond timing table")?;
    delays.try_reserve_exact(n)?;
    for f in &image.frames {
        let ms =
            u128::from(f.duration_ticks) * u128::from(image.ticks_per_second_denominator) * 1000;
        let num = u128::from(image.ticks_per_second_numerator);
        if ms % num != 0 {
            return Err(unsupported(
                "animation callback requires exact integer milliseconds; use native rational-tick API",
            ));
        }
        delays.push(u64::try_from(ms / num)?);
    }
    #[cfg(feature = "color-management")]
    if MANAGED {
        let parse = cms_profiles(&image.output_icc, crate::color_convert::SRGB_ICC)?;
        let scratch = 2 * 256 * 3 * std::mem::size_of::<f32>() + 256 * std::mem::size_of::<usize>();
        workspace.claim(parse, "JPEG XL animation CMS profiles")?;
        workspace.claim(scratch, "JPEG XL animation CMS batches")?;
        for f in &mut image.frames {
            check()?;
            crate::color_convert::rgba16_to_rgb_profile_with_cancel(
                &mut f.rgba16,
                &image.output_icc,
                crate::color_convert::SRGB_ICC,
                false,
                workspace.remaining(),
                &check,
            )?;
        }
        workspace.release(parse)?;
        workspace.release(scratch)?;
    }
    #[cfg(not(feature = "color-management"))]
    if MANAGED {
        return Err(unsupported("animation sRGB requires color-management"));
    }
    let mut prepared = Vec::new();
    prepared.try_reserve_exact(n)?;
    for (_index, f) in image.frames.iter().enumerate() {
        check()?;
        let mut out = Vec::new();
        out.try_reserve_exact(delivered_frame)?;
        for chunk in f.rgba16.chunks(256 * 4) {
            check()?;
            for &v in chunk {
                if native {
                    out.extend_from_slice(&v.to_le_bytes());
                } else {
                    out.push(((u32::from(v) * 255 + 32767) / 65535) as u8);
                }
            }
        }
        prepared.push(out);
    }
    // Reserve keys/profile copies before publication. Owned source buffers move;
    // only the output ICC is duplicated to preserve both provenance and tagging.
    metadata.try_reserve_exact(16)?;
    let actual_profile: &[u8] = if MANAGED {
        #[cfg(feature = "color-management")]
        {
            crate::color_convert::SRGB_ICC
        }
        #[cfg(not(feature = "color-management"))]
        {
            &image.output_icc
        }
    } else {
        &image.output_icc
    };
    let mut icc = Vec::new();
    icc.try_reserve_exact(actual_profile.len())?;
    icc.extend_from_slice(actual_profile);
    metadata.push(("ICC Profile".into(), DataMap::ICCProfile(icc)));
    metadata.push((
        "JPEG XL Source ICC Profile".into(),
        DataMap::ICCProfile(image.source_icc),
    ));
    metadata.push((
        "JPEG XL Reconstruction ICC Profile".into(),
        DataMap::ICCProfile(image.output_icc),
    ));
    metadata.push((
        "JPEG XL Source Header".into(),
        DataMap::Raw(image.source_header),
    ));
    metadata.push((
        "JPEG XL Source Orientation".into(),
        DataMap::UInt(image.source_orientation.into()),
    ));
    metadata.push((
        "JPEG XL Source Bits Per Sample".into(),
        DataMap::UInt(image.bits_per_sample.into()),
    ));
    metadata.push((
        "JPEG XL Animation Ticks Numerator".into(),
        DataMap::UInt(image.ticks_per_second_numerator.into()),
    ));
    metadata.push((
        "JPEG XL Animation Ticks Denominator".into(),
        DataMap::UInt(image.ticks_per_second_denominator.into()),
    ));
    for (key, value) in [
        ("coded_width", image.dimensions.coded.width),
        ("coded_height", image.dimensions.coded.height),
        ("output_width", size.width),
        ("output_height", size.height),
    ] {
        metadata.push((key.into(), DataMap::UInt(value.into())));
    }
    if let Some(bits) = image.alpha_bits_per_sample {
        metadata.push((
            "JPEG XL Source Alpha Bits Per Sample".into(),
            DataMap::UInt(bits.into()),
        ));
    }
    metadata.push(("orientation_applied".into(), DataMap::Bool(true)));
    // All frame conversions completed above; output zero is the poster and
    // outputs 1.. are playback frames (including the repeated first frame).
    let outcome = if MANAGED {
        crate::color_outcome::ColorOutcome {
            conversion: crate::color_outcome::Conversion::AppliedToSrgb,
            output: crate::color_outcome::OutputColorSpace::Srgb,
        }
    } else {
        crate::color_outcome::ColorOutcome {
            conversion: crate::color_outcome::Conversion::NotApplied(
                crate::color_outcome::NotAppliedReason::ReconstructionPreserved,
            ),
            output: crate::color_outcome::OutputColorSpace::Reconstruction,
        }
    };
    let outcome_bytes = (0..=prepared.len()).try_fold(0usize, |sum, index| {
        add(sum, crate::color_outcome::metadata_key(index).len() + 8)
    })?;
    limits::check(
        outcome_bytes,
        limits.metadata_bytes,
        "JPEG XL color outcomes",
    )?;
    workspace.claim(outcome_bytes, "JPEG XL color outcomes")?;
    metadata.try_reserve_exact(prepared.len() + 1)?;
    for index in 0..=prepared.len() {
        metadata.push((
            crate::color_outcome::metadata_key(index),
            outcome.to_metadata(),
        ));
    }
    let meta = metadata.iter().try_fold(0usize, |a, (k, v)| {
        add(
            a,
            add(
                k.len(),
                match v {
                    DataMap::Raw(v) | DataMap::ICCProfile(v) => v.len(),
                    DataMap::Ascii(v) => v.len(),
                    _ => 8,
                },
            )?,
        )
    })?;
    limits::check(
        meta,
        limits.metadata_bytes,
        "JPEG XL callback retained metadata",
    )?;
    let live = limits.expanded_bytes - workspace.remaining();
    let augmented = structured_metadata::augment(&mut metadata, limits, meta, live)?;
    workspace.claim(augmented - live, "JPEG XL structured animation metadata")?;
    check()?;
    let result = (|| {
        let init = InitOptions {
            loop_count: image.loop_count,
            background: None,
            animation: true,
        };
        #[cfg(feature = "image-buffer-ex")]
        if native {
            option.drawer.init_ex(
                w,
                h,
                Some(crate::draw::InitOptionsEx {
                    source_format: crate::draw::PixelFormatEx::Rgba16,
                    source_stride: None,
                    legacy: Some(init),
                }),
            )?;
        } else {
            option.drawer.init(w, h, Some(init))?;
        }
        #[cfg(not(feature = "image-buffer-ex"))]
        option.drawer.init(w, h, Some(init))?;
        check()?;
        for (key, value) in metadata {
            option.drawer.set_metadata(&key, value)?;
            check()?;
        }
        // Poster is the first coalesced frame; it has no extra playback delay.
        option.drawer.draw(0, 0, w, h, &prepared[0], None)?;
        check()?;
        for (index, data) in prepared.iter().enumerate() {
            option.drawer.next(Some(NextOptions {
                flag: if index == 0 {
                    NextOption::Continue
                } else {
                    NextOption::Next
                },
                await_time: delays[index],
                image_rect: None,
                dispose_option: Some(NextDispose::None),
                blend: Some(NextBlend::Override),
            }))?;
            check()?;
            option.drawer.draw(0, 0, w, h, data, None)?;
            check()?;
        }
        option.drawer.terminate(None)?;
        check()?;
        Ok(None)
    })();
    if result.is_err() {
        let _ = option.drawer.terminate(None);
    }
    result
}

// Operation-local allowance under the existing DecodeLimits. This is a conservative
// adapter/workspace estimate, not a codec-wide heap or process RSS guarantee.
struct AnimationBudget {
    used: usize,
    limit: usize,
}
impl AnimationBudget {
    fn new(used: usize, limit: usize) -> Result<Self, Error> {
        limits::check(used, limit, "JPEG XL animation workspace")?;
        Ok(Self { used, limit })
    }
    fn claim(&mut self, bytes: usize, name: &str) -> Result<(), Error> {
        let next = add(self.used, bytes)?;
        limits::check(next, self.limit, name)?;
        self.used = next;
        Ok(())
    }
    #[cfg(feature = "color-management")]
    fn release(&mut self, bytes: usize) -> Result<(), Error> {
        self.used = self
            .used
            .checked_sub(bytes)
            .ok_or_else(|| invalid("animation budget underflow"))?;
        Ok(())
    }
    fn remaining(&self) -> usize {
        self.limit - self.used
    }
}

#[cfg(feature = "color-management")]
fn cms_profiles(source: &[u8], destination: &[u8]) -> Result<usize, Error> {
    fn one(bytes: &[u8]) -> Result<usize, Error> {
        if bytes.len() < 132 {
            return Err(invalid("truncated JPEG XL CMS profile"));
        }
        let size = u32::from_be_bytes(bytes[..4].try_into()?) as usize;
        let tags = u32::from_be_bytes(bytes[128..132].try_into()?) as usize;
        if size < 132 || size > bytes.len() || tags > 4096 || add(132, mul(tags, 12)?)? > size {
            return Err(invalid("invalid JPEG XL CMS profile size/tag count"));
        }
        add(
            add(size, mul(tags, std::mem::size_of::<(u32, usize, usize)>())?)?,
            4096,
        )
    }
    add(one(source)?, one(destination)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    const INPUT: &[u8] = include_bytes!("../tests/fixtures/review/jxl-animation-variable.jxl");
    #[test]
    fn resident_storage_is_reserved_before_unpack_and_transferred_once() {
        let resident = 2 * 1024 * 1024;
        let calls = std::cell::Cell::new(0);
        let limits = DecodeLimits {
            expanded_bytes: resident + INPUT.len() * 3 - 1,
            ..Default::default()
        };
        let result = animation_with_workspace(
            INPUT,
            limits,
            &|| {
                calls.set(calls.get() + 1);
                false
            },
            resident,
        );
        assert!(
            result
                .err()
                .unwrap()
                .to_string()
                .contains("assembly workspace")
        );
        assert_eq!(
            calls.get(),
            1,
            "must reject before unpack and its post-unpack checkpoint"
        );
        assert!(animation_with_workspace(INPUT, limits, &|| false, usize::MAX).is_err());
        assert!(
            animation_with_workspace(INPUT, limits, &|| true, usize::MAX)
                .err()
                .unwrap()
                .is::<DecodeCancelled>()
        );
        let (mut low, mut high) = (0, 32 * 1024 * 1024);
        while low < high {
            let mid = low + (high - low) / 2;
            if animation_with_workspace(
                INPUT,
                DecodeLimits {
                    expanded_bytes: mid,
                    ..Default::default()
                },
                &|| false,
                0,
            )
            .is_ok()
            {
                high = mid
            } else {
                low = mid + 1
            }
        }
        for (cap, ok) in [(low + resident - 1, false), (low + resident, true)] {
            assert_eq!(
                animation_with_workspace(
                    INPUT,
                    DecodeLimits {
                        expanded_bytes: cap,
                        ..Default::default()
                    },
                    &|| false,
                    resident
                )
                .is_ok(),
                ok
            );
        }
        let (raw, base) =
            animation_with_workspace(INPUT, Default::default(), &|| false, 0).unwrap();
        let (nested, budget) =
            animation_with_workspace(INPUT, Default::default(), &|| false, resident).unwrap();
        assert_eq!(budget.used, base.used + resident);
        assert_eq!(nested.frames[0].rgba16, raw.frames[0].rgba16);
        assert!(
            animation_with_workspace(INPUT, Default::default(), &|| false, 0).is_ok(),
            "failed reservations must not poison later calls"
        );
    }
}
