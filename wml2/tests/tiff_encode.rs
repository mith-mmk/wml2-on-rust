use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use bin_rs::Endian;
use bin_rs::reader::BytesReader;
use wml2::draw::{
    AnimationLayer, EncodeOptions, ImageBuffer, ImageRect, NextBlend, NextDispose, NextOption,
    NextOptions, convert, image_encoder, image_load,
};
use wml2::metadata::{DataMap, get_exif};
use wml2::tiff::header::{DataPack, Rational, TiffHeader, TiffHeaders, exif_to_bytes, read_tags};
use wml2::util::ImageFormat;

fn temp_path(name: &str, extension: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "wml2-{name}-{}-{unique}.{extension}",
        std::process::id()
    ))
}

fn solid_rgba(width: usize, height: usize, rgba: [u8; 4]) -> Vec<u8> {
    let mut buffer = Vec::with_capacity(width * height * 4);
    for _ in 0..(width * height) {
        buffer.extend_from_slice(&rgba);
    }
    buffer
}

fn apply_source_over(dst: &mut [u8], src: &[u8]) {
    let src_alpha = src[3] as u32;
    if src_alpha == 0 {
        return;
    }
    if src_alpha == 255 {
        dst.copy_from_slice(src);
        return;
    }

    let dst_alpha = dst[3] as u32;
    let out_alpha = src_alpha + ((dst_alpha * (255 - src_alpha) + 127) / 255);
    if out_alpha == 0 {
        dst.copy_from_slice(&[0, 0, 0, 0]);
        return;
    }

    for channel in 0..3 {
        let src_premul = src[channel] as u32 * src_alpha;
        let dst_premul = dst[channel] as u32 * dst_alpha;
        let out_premul = src_premul + ((dst_premul * (255 - src_alpha) + 127) / 255);
        dst[channel] = ((out_premul * 255 + (out_alpha / 2)) / out_alpha) as u8;
    }
    dst[3] = out_alpha as u8;
}

fn apply_frame(
    canvas: &mut [u8],
    canvas_width: usize,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    buffer: &[u8],
    blend: bool,
) {
    for row in 0..height {
        let src_row = row * width * 4;
        let dst_row = (y + row) * canvas_width * 4;
        for col in 0..width {
            let src_offset = src_row + col * 4;
            let dst_offset = dst_row + (x + col) * 4;
            if blend {
                apply_source_over(
                    &mut canvas[dst_offset..dst_offset + 4],
                    &buffer[src_offset..src_offset + 4],
                );
            } else {
                canvas[dst_offset..dst_offset + 4]
                    .copy_from_slice(&buffer[src_offset..src_offset + 4]);
            }
        }
    }
}

fn clear_rect(
    canvas: &mut [u8],
    canvas_width: usize,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
) {
    for row in 0..height {
        let dst_row = (y + row) * canvas_width * 4;
        for col in 0..width {
            let dst_offset = dst_row + (x + col) * 4;
            canvas[dst_offset..dst_offset + 4].copy_from_slice(&[0, 0, 0, 0]);
        }
    }
}

fn frame_control(
    x: i32,
    y: i32,
    width: usize,
    height: usize,
    delay_ms: u64,
    dispose: NextDispose,
    blend: NextBlend,
) -> NextOptions {
    NextOptions {
        flag: NextOption::Continue,
        await_time: delay_ms,
        image_rect: Some(ImageRect {
            start_x: x,
            start_y: y,
            width,
            height,
        }),
        dispose_option: Some(dispose),
        blend: Some(blend),
    }
}

fn animated_image() -> ImageBuffer {
    let frame0 = solid_rgba(2, 2, [255, 0, 0, 255]);
    let frame1 = solid_rgba(2, 2, [0, 0, 255, 128]);
    let frame2 = solid_rgba(2, 2, [0, 255, 0, 255]);

    let mut image = ImageBuffer::from_buffer(4, 4, vec![0; 4 * 4 * 4]);
    image.animation = Some(vec![
        AnimationLayer {
            width: 2,
            height: 2,
            start_x: 0,
            start_y: 0,
            buffer: frame0,
            control: frame_control(0, 0, 2, 2, 80, NextDispose::None, NextBlend::Override),
        },
        AnimationLayer {
            width: 2,
            height: 2,
            start_x: 1,
            start_y: 1,
            buffer: frame1,
            control: frame_control(1, 1, 2, 2, 120, NextDispose::Background, NextBlend::Source),
        },
        AnimationLayer {
            width: 2,
            height: 2,
            start_x: 2,
            start_y: 0,
            buffer: frame2,
            control: frame_control(2, 0, 2, 2, 40, NextDispose::None, NextBlend::Override),
        },
    ]);
    image
}

fn expected_animation_pages() -> Vec<Vec<u8>> {
    let frame0 = solid_rgba(2, 2, [255, 0, 0, 255]);
    let frame1 = solid_rgba(2, 2, [0, 0, 255, 128]);
    let frame2 = solid_rgba(2, 2, [0, 255, 0, 255]);
    let mut canvas = vec![0; 4 * 4 * 4];

    apply_frame(&mut canvas, 4, 0, 0, 2, 2, &frame0, false);
    let expected0 = canvas.clone();

    apply_frame(&mut canvas, 4, 1, 1, 2, 2, &frame1, true);
    let expected1 = canvas.clone();
    clear_rect(&mut canvas, 4, 1, 1, 2, 2);

    apply_frame(&mut canvas, 4, 2, 0, 2, 2, &frame2, false);
    let expected2 = canvas;

    vec![expected0, expected1, expected2]
}

fn first_ifd_tags(tags: &[TiffHeader]) -> &[TiffHeader] {
    let mut split_index = tags.len();
    for index in 1..tags.len() {
        if tags[index].tagid < tags[index - 1].tagid {
            split_index = index;
            break;
        }
    }
    &tags[..split_index]
}

fn exif_fixture() -> TiffHeaders {
    let mut headers = TiffHeaders::empty(Endian::LittleEndian);
    headers.headers.push(TiffHeader {
        tagid: 0x010f,
        data: DataPack::Ascii("wml2".to_string()),
        length: 4,
    });
    headers.headers.push(TiffHeader {
        tagid: 0x0110,
        data: DataPack::Ascii("test-model".to_string()),
        length: 10,
    });
    headers.exif = Some(vec![
        TiffHeader {
            tagid: 0x829a,
            data: DataPack::Rational(vec![Rational { n: 1, d: 30 }]),
            length: 1,
        },
        TiffHeader {
            tagid: 0x9000,
            data: DataPack::Undef(b"0231".to_vec()),
            length: 4,
        },
    ]);
    headers.gps = Some(vec![
        TiffHeader {
            tagid: 0x0000,
            data: DataPack::Bytes(vec![2, 3, 0, 0]),
            length: 4,
        },
        TiffHeader {
            tagid: 0x0001,
            data: DataPack::Ascii("N".to_string()),
            length: 1,
        },
    ]);
    headers
}

fn source_with_stale_sample_format() -> TiffHeaders {
    let mut headers = exif_fixture();
    // This is metadata from an RGBA source.  The encoder drops an opaque
    // alpha channel and emits RGB, so the four source SampleFormat values
    // must not be copied to the output IFD unchanged.
    headers.headers.push(TiffHeader {
        tagid: 0x0153,
        data: DataPack::Short(vec![1, 1, 1, 1]),
        length: 4,
    });
    headers
}

fn source_with_pixel_dependent_tags() -> TiffHeaders {
    let mut headers = source_with_stale_sample_format();
    for (tagid, data, length) in [
        (0x0118, DataPack::Short(vec![0]), 1),   // MinSampleValue
        (0x0119, DataPack::Short(vec![255]), 1), // MaxSampleValue
        (0x012d, DataPack::Short(vec![1]), 1),   // TransferFunction
        (0x013e, DataPack::Rational(vec![Rational { n: 1, d: 1 }]), 1), // WhitePoint
        (0x013f, DataPack::Rational(vec![Rational { n: 1, d: 1 }]), 1), // PrimaryChromaticities
        (0x014c, DataPack::Short(vec![1]), 1),   // InkSet
        (0x014d, DataPack::Ascii("Cyan\0Magenta".to_string()), 12), // InkNames
        (0x014e, DataPack::Short(vec![4]), 1),   // NumberOfInks
        (0x0154, DataPack::Short(vec![0]), 1),   // SMinSampleValue
        (0x0155, DataPack::Short(vec![255]), 1), // SMaxSampleValue
        (0x0156, DataPack::Short(vec![255]), 1), // TransferRange
    ] {
        headers.headers.push(TiffHeader {
            tagid,
            data,
            length,
        });
    }
    headers.headers.sort_by_key(|tag| tag.tagid);
    headers
}

fn animated_png_bytes() -> Vec<u8> {
    let mut image = animated_image();
    let mut encode = EncodeOptions {
        debug_flag: 0,
        drawer: &mut image,
        options: None,
    };
    image_encoder(&mut encode, ImageFormat::Png).unwrap()
}

fn jpeg_roundtrip(width: usize, height: usize, rgba: Vec<u8>, quality: u64) -> Vec<u8> {
    let mut image = ImageBuffer::from_buffer(width, height, rgba);
    let mut options = HashMap::new();
    options.insert("quality".to_string(), DataMap::UInt(quality));
    let mut encode = EncodeOptions {
        debug_flag: 0,
        drawer: &mut image,
        options: Some(options),
    };
    let data = image_encoder(&mut encode, ImageFormat::Jpeg).unwrap();
    image_load(&data).unwrap().buffer.unwrap()
}

#[test]
fn exif_writer_roundtrips_tiff_headers() {
    let headers = exif_fixture();
    let bytes = exif_to_bytes(&headers).unwrap();
    assert!(bytes.starts_with(b"II*\0"));

    let mut metadata = HashMap::new();
    metadata.insert("EXIF".to_string(), DataMap::Exif(headers.clone()));
    assert_eq!(get_exif(Some(&metadata)).unwrap(), Some(bytes.clone()));

    let mut reader = BytesReader::new(&bytes);
    let parsed = read_tags(&mut reader).unwrap();

    let make = first_ifd_tags(&parsed.headers)
        .iter()
        .find(|tag| tag.tagid == 0x010f)
        .unwrap();
    match &make.data {
        DataPack::Ascii(value) => assert_eq!(value.trim_end_matches('\0'), "wml2"),
        other => panic!("unexpected Make tag: {other:?}"),
    }

    let exif_version = parsed
        .exif
        .as_ref()
        .unwrap()
        .iter()
        .find(|tag| tag.tagid == 0x9000)
        .unwrap();
    match &exif_version.data {
        DataPack::Undef(value) => assert_eq!(value, b"0231"),
        other => panic!("unexpected ExifVersion tag: {other:?}"),
    }

    let gps_version = parsed
        .gps
        .as_ref()
        .unwrap()
        .iter()
        .find(|tag| tag.tagid == 0x0000)
        .unwrap();
    match &gps_version.data {
        DataPack::Bytes(value) => assert_eq!(value, &vec![2, 3, 0, 0]),
        other => panic!("unexpected GPSVersionID tag: {other:?}"),
    }
}

#[test]
fn encode_tiff_via_public_api_accepts_raw_exif_option() {
    let rgba = solid_rgba(4, 4, [12, 34, 56, 255]);
    let mut image = ImageBuffer::from_buffer(4, 4, rgba);
    let mut options = HashMap::new();
    options.insert(
        "exif".to_string(),
        DataMap::Raw(exif_to_bytes(&exif_fixture()).unwrap()),
    );
    let mut encode = EncodeOptions {
        debug_flag: 0,
        drawer: &mut image,
        options: Some(options),
    };

    let data = image_encoder(&mut encode, ImageFormat::Tiff).unwrap();
    let decoded = image_load(&data).unwrap();
    let headers = match decoded
        .metadata
        .as_ref()
        .unwrap()
        .get("Tiff headers")
        .unwrap()
    {
        DataMap::Exif(headers) => headers,
        other => panic!("unexpected TIFF metadata: {other:?}"),
    };
    assert!(
        first_ifd_tags(&headers.headers)
            .iter()
            .any(|tag| tag.tagid == 0x010f)
    );
    assert!(
        headers
            .exif
            .as_ref()
            .unwrap()
            .iter()
            .any(|tag| tag.tagid == 0x9000)
    );
}

#[test]
fn encode_tiff_via_public_api_roundtrips_pixels_and_metadata() {
    let mut rgba = Vec::with_capacity(7 * 5 * 4);
    for y in 0..5 {
        for x in 0..7 {
            rgba.push((x * 31 + y * 7) as u8);
            rgba.push((x * 13 + y * 17) as u8);
            rgba.push((x * 19 + y * 11) as u8);
            rgba.push(((x * 29 + y * 37) & 0xff) as u8);
        }
    }

    let mut image = ImageBuffer::from_buffer(7, 5, rgba.clone());
    let mut metadata = HashMap::new();
    metadata.insert("EXIF".to_string(), DataMap::Exif(exif_fixture()));
    metadata.insert(
        "ICC Profile".to_string(),
        DataMap::ICCProfile(vec![0x12, 0x34, 0x56, 0x78]),
    );
    image.metadata = Some(metadata);

    let mut encode = EncodeOptions {
        debug_flag: 0,
        drawer: &mut image,
        options: None,
    };
    let data = image_encoder(&mut encode, ImageFormat::Tiff).unwrap();

    assert!(data.starts_with(b"II*\0"));

    let decoded = image_load(&data).unwrap();
    assert_eq!(decoded.width, 7);
    assert_eq!(decoded.height, 5);
    assert_eq!(decoded.buffer.as_ref().unwrap(), &rgba);

    let metadata = decoded.metadata.as_ref().unwrap();
    match metadata.get("ICC Profile").unwrap() {
        DataMap::ICCProfile(profile) => assert_eq!(profile, &vec![0x12, 0x34, 0x56, 0x78]),
        other => panic!("unexpected ICC profile metadata: {other:?}"),
    }

    let headers = match metadata.get("Tiff headers").unwrap() {
        DataMap::Exif(headers) => headers,
        other => panic!("unexpected TIFF metadata: {other:?}"),
    };
    let make = first_ifd_tags(&headers.headers)
        .iter()
        .find(|tag| tag.tagid == 0x010f)
        .unwrap();
    match &make.data {
        DataPack::Ascii(value) => assert_eq!(value.trim_end_matches('\0'), "wml2"),
        other => panic!("unexpected Make tag: {other:?}"),
    }
    assert!(
        headers
            .exif
            .as_ref()
            .unwrap()
            .iter()
            .any(|tag| tag.tagid == 0x9000)
    );
    assert!(
        headers
            .gps
            .as_ref()
            .unwrap()
            .iter()
            .any(|tag| tag.tagid == 0x0000)
    );
}

#[test]
fn encode_lzw_tiff_via_public_api_roundtrips_pixels() {
    let mut rgba = Vec::with_capacity(13 * 9 * 4);
    for y in 0..9 {
        for x in 0..13 {
            rgba.push((x * 19 + y * 3) as u8);
            rgba.push((x * 7 + y * 23) as u8);
            rgba.push((x * 29 + y * 11) as u8);
            rgba.push(255);
        }
    }

    let mut image = ImageBuffer::from_buffer(13, 9, rgba.clone());
    let mut options = HashMap::new();
    options.insert("compression".to_string(), DataMap::Ascii("lzw".to_string()));
    let mut encode = EncodeOptions {
        debug_flag: 0,
        drawer: &mut image,
        options: Some(options),
    };
    let data = image_encoder(&mut encode, ImageFormat::Tiff).unwrap();

    let decoded = image_load(&data).unwrap();
    assert_eq!(decoded.width, 13);
    assert_eq!(decoded.height, 9);
    assert_eq!(decoded.buffer.as_ref().unwrap(), &rgba);

    let metadata = decoded.metadata.as_ref().unwrap();
    match metadata.get("compression").unwrap() {
        DataMap::Ascii(value) => assert_eq!(value, "LZW(Tiff)"),
        other => panic!("unexpected compression metadata: {other:?}"),
    }
}

#[test]
fn encode_lzw_modes_preserves_legacy_tags_across_code_width_boundaries() {
    let mut state = 17u32;
    let mut rgba = Vec::new();
    for _ in 0..4096 {
        for _ in 0..3 {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            rgba.push((state >> 24) as u8);
        }
        rgba.push(255);
    }
    for (compression, fill_order) in [("lzw", 1), ("lzw_lsb", 2)] {
        for bigtiff in [false, true] {
            for predictor in ["none", "horizontal"] {
                let mut image = ImageBuffer::from_buffer(64, 64, rgba.clone());
                let options = HashMap::from([
                    ("compression".into(), DataMap::Ascii(compression.into())),
                    ("bigtiff".into(), DataMap::Ascii(bigtiff.to_string())),
                    ("predictor".into(), DataMap::Ascii(predictor.into())),
                ]);
                let data = image_encoder(
                    &mut EncodeOptions {
                        debug_flag: 0,
                        drawer: &mut image,
                        options: Some(options),
                    },
                    ImageFormat::Tiff,
                )
                .unwrap();
                assert!(
                    data.len() > 4096,
                    "fixture must exercise dictionary width changes"
                );
                let tags = read_tags(&mut BytesReader::new(&data)).unwrap();
                let fill = tags.headers.iter().find(|tag| tag.tagid == 0x010a).unwrap();
                match &fill.data {
                    DataPack::Short(values) => assert_eq!(values, &[fill_order]),
                    other => panic!("unexpected FillOrder: {other:?}"),
                }
                let decoded = image_load(&data).unwrap();
                assert_eq!((decoded.width, decoded.height), (64, 64));
                assert_eq!(
                    decoded.buffer.as_ref().unwrap(),
                    &rgba,
                    "{compression}, bigtiff={bigtiff}, predictor={predictor}"
                );
            }
        }
    }
}

#[test]
fn encode_deflate_predictor_tiff_via_public_api_roundtrips_pixels() {
    let mut rgba = Vec::with_capacity(13 * 9 * 4);
    for y in 0..9 {
        for x in 0..13 {
            rgba.extend_from_slice(&[
                (x * 19 + y * 3) as u8,
                (x * 7 + y * 23) as u8,
                (x * 29 + y * 11) as u8,
                255,
            ]);
        }
    }
    let mut image = ImageBuffer::from_buffer(13, 9, rgba.clone());
    let mut options = HashMap::new();
    options.insert(
        "compression".to_string(),
        DataMap::Ascii("deflate".to_string()),
    );
    options.insert(
        "predictor".to_string(),
        DataMap::Ascii("horizontal".to_string()),
    );
    let mut encode = EncodeOptions {
        debug_flag: 0,
        drawer: &mut image,
        options: Some(options),
    };
    let data = image_encoder(&mut encode, ImageFormat::Tiff).unwrap();
    let decoded = image_load(&data).unwrap();
    assert_eq!(decoded.buffer.as_ref().unwrap(), &rgba);
    assert_eq!(
        decoded
            .metadata
            .as_ref()
            .unwrap()
            .get("compression")
            .unwrap()
            .to_string(),
        "Adobe Deflate"
    );
}

#[test]
fn encode_rebuilds_pixel_dependent_sample_format_for_classic_and_bigtiff() {
    let rgba = solid_rgba(5, 3, [12, 34, 56, 255]);
    let compression_names = ["none", "lzw", "deflate"];

    for bigtiff in [false, true] {
        for compression in compression_names {
            let mut image = ImageBuffer::from_buffer(5, 3, rgba.clone());
            let mut metadata = HashMap::new();
            metadata.insert(
                "Tiff headers".to_string(),
                DataMap::Exif(source_with_pixel_dependent_tags()),
            );
            image.metadata = Some(metadata);

            let mut options = HashMap::new();
            options.insert(
                "compression".to_string(),
                DataMap::Ascii(compression.to_string()),
            );
            if bigtiff {
                options.insert("bigtiff".to_string(), DataMap::UInt(1));
            }
            let mut encode = EncodeOptions {
                debug_flag: 0,
                drawer: &mut image,
                options: Some(options),
            };
            let data = image_encoder(&mut encode, ImageFormat::Tiff).unwrap();
            let decoded = image_load(&data).unwrap();
            assert_eq!(decoded.buffer.as_ref().unwrap(), &rgba);

            let headers = match decoded
                .metadata
                .as_ref()
                .unwrap()
                .get("Tiff headers")
                .unwrap()
            {
                DataMap::Exif(headers) => headers,
                other => panic!("unexpected TIFF metadata: {other:?}"),
            };
            let output_tags = first_ifd_tags(&headers.headers);
            for tagid in [
                0x0118, 0x0119, 0x012d, 0x013e, 0x013f, 0x014c, 0x014d, 0x014e, 0x0152, 0x0153,
                0x0154, 0x0155, 0x0156,
            ] {
                assert!(
                    output_tags.iter().all(|tag| tag.tagid != tagid),
                    "source pixel-dependent tag 0x{tagid:04x} must not be copied for {compression}, bigtiff={bigtiff}"
                );
            }
        }
    }

    #[cfg(all(feature = "tiff", feature = "jpeg"))]
    for bigtiff in [false, true] {
        let mut image = ImageBuffer::from_buffer(5, 3, rgba.clone());
        let mut metadata = HashMap::new();
        metadata.insert(
            "Tiff headers".to_string(),
            DataMap::Exif(source_with_stale_sample_format()),
        );
        image.metadata = Some(metadata);

        let mut options = HashMap::new();
        options.insert(
            "compression".to_string(),
            DataMap::Ascii("jpeg".to_string()),
        );
        options.insert("quality".to_string(), DataMap::UInt(90));
        if bigtiff {
            options.insert("bigtiff".to_string(), DataMap::UInt(1));
        }
        let mut encode = EncodeOptions {
            debug_flag: 0,
            drawer: &mut image,
            options: Some(options),
        };
        let data = image_encoder(&mut encode, ImageFormat::Tiff).unwrap();
        let decoded = image_load(&data).unwrap();
        assert_eq!(decoded.width, 5);
        assert_eq!(decoded.height, 3);
        let headers = match decoded
            .metadata
            .as_ref()
            .unwrap()
            .get("Tiff headers")
            .unwrap()
        {
            DataMap::Exif(headers) => headers,
            other => panic!("unexpected TIFF metadata: {other:?}"),
        };
        assert!(
            first_ifd_tags(&headers.headers)
                .iter()
                .all(|tag| tag.tagid != 0x0153)
        );
    }
}

#[test]
fn encode_does_not_attach_non_rgb_source_icc_to_rgb_output() {
    let rgba = solid_rgba(2, 2, [12, 34, 56, 255]);
    let mut source = source_with_stale_sample_format();
    source.headers.insert(
        0,
        TiffHeader {
            tagid: 0x0106,
            data: DataPack::Short(vec![5]), // CMYK
            length: 1,
        },
    );
    let mut image = ImageBuffer::from_buffer(2, 2, rgba);
    let mut metadata = HashMap::new();
    metadata.insert("Tiff headers".to_string(), DataMap::Exif(source));
    metadata.insert(
        "ICC Profile".to_string(),
        DataMap::ICCProfile(vec![1, 2, 3, 4]),
    );
    image.metadata = Some(metadata);

    let mut encode = EncodeOptions {
        debug_flag: 0,
        drawer: &mut image,
        options: None,
    };
    let data = image_encoder(&mut encode, ImageFormat::Tiff).unwrap();
    let decoded = image_load(&data).unwrap();
    let headers = match decoded
        .metadata
        .as_ref()
        .unwrap()
        .get("Tiff headers")
        .unwrap()
    {
        DataMap::Exif(headers) => headers,
        other => panic!("unexpected TIFF metadata: {other:?}"),
    };
    assert!(
        first_ifd_tags(&headers.headers)
            .iter()
            .all(|tag| tag.tagid != 0x8773)
    );
}

#[test]
fn encode_does_not_attach_non_rgb_icc_signature_to_rgb_output() {
    let rgba = solid_rgba(2, 2, [12, 34, 56, 255]);
    let mut source = source_with_stale_sample_format();
    source.headers.insert(
        0,
        TiffHeader {
            tagid: 0x0106,
            data: DataPack::Short(vec![2]), // RGB source
            length: 1,
        },
    );
    let mut image = ImageBuffer::from_buffer(2, 2, rgba);
    let mut non_rgb_icc = vec![0; 128];
    non_rgb_icc[16..20].copy_from_slice(b"CMYK");
    let mut metadata = HashMap::new();
    metadata.insert("Tiff headers".to_string(), DataMap::Exif(source));
    metadata.insert("ICC Profile".to_string(), DataMap::ICCProfile(non_rgb_icc));
    image.metadata = Some(metadata);

    let mut encode = EncodeOptions {
        debug_flag: 0,
        drawer: &mut image,
        options: None,
    };
    let data = image_encoder(&mut encode, ImageFormat::Tiff).unwrap();
    let decoded = image_load(&data).unwrap();
    let headers = match decoded
        .metadata
        .as_ref()
        .unwrap()
        .get("Tiff headers")
        .unwrap()
    {
        DataMap::Exif(headers) => headers,
        other => panic!("unexpected TIFF metadata: {other:?}"),
    };
    assert!(
        first_ifd_tags(&headers.headers)
            .iter()
            .all(|tag| tag.tagid != 0x8773)
    );
}

#[test]
fn encode_keeps_explicit_rgb_icc_after_non_rgb_source_conversion() {
    let rgba = solid_rgba(2, 2, [12, 34, 56, 255]);
    let mut source = source_with_stale_sample_format();
    source.headers.insert(
        0,
        TiffHeader {
            tagid: 0x0106,
            data: DataPack::Short(vec![5]), // CMYK source converted to RGB
            length: 1,
        },
    );
    let mut image = ImageBuffer::from_buffer(2, 2, rgba);
    let mut rgb_icc = vec![0; 128];
    rgb_icc[16..20].copy_from_slice(b"RGB ");
    let mut metadata = HashMap::new();
    metadata.insert("Tiff headers".to_string(), DataMap::Exif(source));
    metadata.insert(
        "ICC Profile".to_string(),
        DataMap::ICCProfile(rgb_icc.clone()),
    );
    image.metadata = Some(metadata);

    let mut encode = EncodeOptions {
        debug_flag: 0,
        drawer: &mut image,
        options: None,
    };
    let data = image_encoder(&mut encode, ImageFormat::Tiff).unwrap();
    let decoded = image_load(&data).unwrap();
    let headers = match decoded
        .metadata
        .as_ref()
        .unwrap()
        .get("Tiff headers")
        .unwrap()
    {
        DataMap::Exif(headers) => headers,
        other => panic!("unexpected TIFF metadata: {other:?}"),
    };
    let icc = first_ifd_tags(&headers.headers)
        .iter()
        .find(|tag| tag.tagid == 0x8773)
        .expect("explicit RGB ICC must be written to the RGB output");
    match &icc.data {
        DataPack::Undef(profile) => assert_eq!(profile, &rgb_icc),
        other => panic!("unexpected ICC tag data: {other:?}"),
    }
}

#[test]
fn encode_bigtiff_via_public_api_roundtrips_pixels() {
    let rgba = solid_rgba(3, 2, [12, 34, 56, 255]);
    let mut image = ImageBuffer::from_buffer(3, 2, rgba.clone());
    let mut options = HashMap::new();
    options.insert("bigtiff".to_string(), DataMap::UInt(1));
    let mut encode = EncodeOptions {
        debug_flag: 0,
        drawer: &mut image,
        options: Some(options),
    };
    let data = image_encoder(&mut encode, ImageFormat::Tiff).unwrap();
    assert_eq!(&data[..4], b"II+\0");
    let decoded = image_load(&data).unwrap();
    assert_eq!(decoded.buffer.as_ref().unwrap(), &rgba);
}

#[test]
fn reject_ambiguous_bigtiff_and_predictor_options() {
    let mut image = ImageBuffer::from_buffer(1, 1, vec![1, 2, 3, 255]);
    let mut options = HashMap::new();
    options.insert("bigtiff".to_string(), DataMap::Ascii("tru".to_string()));
    let mut encode = EncodeOptions {
        debug_flag: 0,
        drawer: &mut image,
        options: Some(options),
    };
    assert!(image_encoder(&mut encode, ImageFormat::Tiff).is_err());

    let mut image = ImageBuffer::from_buffer(1, 1, vec![1, 2, 3, 255]);
    let mut options = HashMap::new();
    options.insert(
        "compression".to_string(),
        DataMap::Ascii("none".to_string()),
    );
    options.insert(
        "predictor".to_string(),
        DataMap::Ascii("horizontal".to_string()),
    );
    let mut encode = EncodeOptions {
        debug_flag: 0,
        drawer: &mut image,
        options: Some(options),
    };
    assert!(image_encoder(&mut encode, ImageFormat::Tiff).is_err());
}

#[test]
#[cfg(all(feature = "tiff", feature = "jpeg"))]
fn encode_jpeg_tiff_via_public_api_matches_standalone_jpeg() {
    let mut rgba = Vec::with_capacity(11 * 7 * 4);
    for y in 0..7 {
        for x in 0..11 {
            rgba.push((x * 17 + y * 9) as u8);
            rgba.push((x * 5 + y * 21) as u8);
            rgba.push((x * 29 + y * 13) as u8);
            rgba.push(255);
        }
    }

    let expected = jpeg_roundtrip(11, 7, rgba.clone(), 91);

    let mut image = ImageBuffer::from_buffer(11, 7, rgba);
    let mut options = HashMap::new();
    options.insert(
        "compression".to_string(),
        DataMap::Ascii("jpeg".to_string()),
    );
    options.insert("quality".to_string(), DataMap::UInt(91));
    let mut encode = EncodeOptions {
        debug_flag: 0,
        drawer: &mut image,
        options: Some(options),
    };
    let data = image_encoder(&mut encode, ImageFormat::Tiff).unwrap();

    let decoded = image_load(&data).unwrap();
    assert_eq!(decoded.width, 11);
    assert_eq!(decoded.height, 7);
    assert_eq!(decoded.buffer.as_ref().unwrap(), &expected);

    let metadata = decoded.metadata.as_ref().unwrap();
    match metadata.get("compression").unwrap() {
        DataMap::Ascii(value) => assert_eq!(value, "Jpeg"),
        other => panic!("unexpected compression metadata: {other:?}"),
    }
    let headers = match metadata.get("Tiff headers").unwrap() {
        DataMap::Exif(headers) => headers,
        other => panic!("unexpected TIFF metadata: {other:?}"),
    };
    let tags = first_ifd_tags(&headers.headers);
    let photometric = tags.iter().find(|tag| tag.tagid == 0x0106).unwrap();
    match &photometric.data {
        DataPack::Short(values) => assert_eq!(values, &vec![6]),
        other => panic!("unexpected PhotometricInterpretation tag: {other:?}"),
    }
    let subsampling = tags.iter().find(|tag| tag.tagid == 0x0212).unwrap();
    match &subsampling.data {
        DataPack::Short(values) => assert_eq!(values, &vec![1, 1]),
        other => panic!("unexpected YCbCrSubSampling tag: {other:?}"),
    }
    let positioning = tags.iter().find(|tag| tag.tagid == 0x0213).unwrap();
    match &positioning.data {
        DataPack::Short(values) => assert_eq!(values, &vec![1]),
        other => panic!("unexpected YCbCrPositioning tag: {other:?}"),
    }
    assert!(tags.iter().all(|tag| tag.tagid != 0x0152));
    assert!(tags.iter().all(|tag| tag.tagid != 0x01b5));
}

#[test]
#[cfg(all(feature = "tiff", feature = "jpeg"))]
fn encode_animated_jpeg_tiff_via_public_api_matches_standalone_jpeg_pages() {
    let expected_pages = expected_animation_pages()
        .into_iter()
        .map(|page| jpeg_roundtrip(4, 4, page, 88))
        .collect::<Vec<_>>();

    let mut image = animated_image();
    let mut options = HashMap::new();
    options.insert(
        "compression".to_string(),
        DataMap::Ascii("jpeg".to_string()),
    );
    options.insert("quality".to_string(), DataMap::UInt(88));
    let mut encode = EncodeOptions {
        debug_flag: 0,
        drawer: &mut image,
        options: Some(options),
    };

    let data = image_encoder(&mut encode, ImageFormat::Tiff).unwrap();
    let decoded = image_load(&data).unwrap();
    assert_eq!(decoded.width, 4);
    assert_eq!(decoded.height, 4);
    assert_eq!(decoded.buffer.as_ref().unwrap(), &expected_pages[0]);
    assert_eq!(
        decoded.animation.as_ref().map(|frames| frames.len()),
        Some(2)
    );
    let frames = decoded.animation.as_ref().unwrap();
    assert_eq!(frames[0].buffer, expected_pages[1]);
    assert_eq!(frames[1].buffer, expected_pages[2]);
}

#[test]
fn encode_animated_tiff_via_public_api() {
    let expected = expected_animation_pages();
    let mut image = animated_image();
    let mut encode = EncodeOptions {
        debug_flag: 0,
        drawer: &mut image,
        options: None,
    };

    let data = image_encoder(&mut encode, ImageFormat::Tiff).unwrap();
    assert!(data.starts_with(b"II*\0"));

    let decoded = image_load(&data).unwrap();
    assert_eq!(decoded.width, 4);
    assert_eq!(decoded.height, 4);
    assert_eq!(decoded.buffer.as_ref().unwrap(), &expected[0]);
    assert_eq!(
        decoded.animation.as_ref().map(|frames| frames.len()),
        Some(2)
    );
    assert_eq!(decoded.animation.as_ref().unwrap()[0].buffer, expected[1]);
    assert_eq!(decoded.animation.as_ref().unwrap()[1].buffer, expected[2]);
}

#[cfg(feature = "png")]
#[test]
fn convert_animated_png_file_to_tiff_via_public_api() {
    let input_path = temp_path("convert-animation-input", "png");
    let output_path = temp_path("convert-animation-output", "tiff");
    fs::write(&input_path, animated_png_bytes()).unwrap();

    convert(
        input_path.to_string_lossy().into_owned(),
        output_path.to_string_lossy().into_owned(),
        None,
    )
    .unwrap();

    let data = fs::read(&output_path).unwrap();
    assert!(data.starts_with(b"II*\0"));

    let decoded = image_load(&data).unwrap();
    assert_eq!(decoded.width, 4);
    assert_eq!(decoded.height, 4);
    assert_eq!(
        decoded.animation.as_ref().map(|frames| frames.len()),
        Some(2)
    );

    let _ = fs::remove_file(input_path);
    let _ = fs::remove_file(output_path);
}
