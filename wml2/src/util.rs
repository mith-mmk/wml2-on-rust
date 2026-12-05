//! Format detection helpers and shared image format identifiers.

use bin_rs::io::read_string;

/// Image formats recognized by [`format_check`].
#[non_exhaustive]
pub enum ImageFormat {
    Gif,  // GIF87a , GIF89a
    Jpeg, // 0xfffe
    Bmp,  // BM
    Ico,  // 00 00 01 00
    Tiff, // II/MM
    Png,  // [0x89,0x50,0x4E,0x47,0x0D,0x0A,0x1A,0x0A]
    #[cfg(feature = "psd")]
    Psd, // 8BPS, version checked by the decoder
    Webp, // RIFF . . . . WEBP
    #[cfg(feature = "avif")]
    Avif, // ISO BMFF ftyp avif/avis
    #[cfg(feature = "tga")]
    Tga,
    #[cfg(feature = "pcx")]
    Pcx,
    #[cfg(feature = "dds")]
    Dds,
    //
    // Japanse old format
    #[cfg(feature = "mag")]
    Mag,
    #[cfg(feature = "maki")]
    Maki,
    #[cfg(feature = "pi")]
    Pi,
    #[cfg(feature = "pic")]
    Pic,
    #[cfg(feature = "pic2")]
    Pic2,
    #[cfg(feature = "q4")]
    Q4,
    #[cfg(feature = "vsp")]
    Vsp,
    #[cfg(feature = "pcd")]
    Pcd,
    RiffFormat(String),
    Unknown,
    #[cfg(feature = "jpeg2000")]
    Jpeg2000, // Raw SOC or JP2 signature
    #[cfg(feature = "jpeg-xl")]
    JpegXl,
}

/// Detects an image format from the leading bytes of `buffer`.
pub fn format_check(buffer: &[u8]) -> ImageFormat {
    #[cfg(feature = "jpeg-xl")]
    if buffer.starts_with(&[0xff, 0x0a])
        || buffer.starts_with(b"\x00\x00\x00\x0cJXL \x0d\x0a\x87\x0a")
    {
        return ImageFormat::JpegXl;
    }
    #[cfg(feature = "jpeg2000")]
    if buffer.starts_with(&[0xff, 0x4f])
        || buffer.starts_with(b"\x00\x00\x00\x0cjP  \x0d\x0a\x87\x0a")
    {
        return ImageFormat::Jpeg2000;
    }
    #[cfg(feature = "psd")]
    if buffer.len() >= 4 && buffer.starts_with(b"8BPS") {
        return ImageFormat::Psd;
    }
    if buffer.len() >= 4 && buffer.starts_with(&[0x00, 0x00, 0x01, 0x00]) {
        return ImageFormat::Ico;
    }
    if buffer.len() >= 6
        && buffer[0] == b'G'
        && buffer[1] == b'I'
        && buffer[2] == b'F'
        && buffer[3] == b'8'
        && (buffer[4] == b'7' || buffer[4] == b'9')
        && buffer[5] == b'a'
    {
        return ImageFormat::Gif;
    }
    if buffer.len() >= 2 && buffer[0] == b'B' && buffer[1] == b'M' {
        return ImageFormat::Bmp;
    }
    if buffer.len() >= 4 && buffer[0] == b'I' && buffer[1] == b'I' {
        let ver = bin_rs::io::read_u16_le(buffer, 2);
        if matches!(ver, 42 | 43) {
            return ImageFormat::Tiff;
        }
    }
    if buffer.len() >= 4 && buffer[0] == b'M' && buffer[1] == b'M' {
        let ver = bin_rs::io::read_u16_be(buffer, 2);
        if matches!(ver, 42 | 43) {
            return ImageFormat::Tiff;
        }
        return ImageFormat::Tiff;
    }
    #[cfg(feature = "mag")]
    if buffer.len() >= 6 && buffer.starts_with(b"MAKI02") {
        return ImageFormat::Mag;
    }
    #[cfg(feature = "maki")]
    if buffer.len() >= 6 && buffer.starts_with(b"MAKI01") {
        return ImageFormat::Maki;
    }
    #[cfg(feature = "pi")]
    if buffer.len() >= 2 && buffer[0] == b'P' && buffer[1] == b'i' {
        return ImageFormat::Pi;
    }
    #[cfg(feature = "pic")]
    if buffer.len() >= 3 && buffer[0] == b'P' && buffer[1] == b'I' && buffer[2] == b'C' {
        return ImageFormat::Pic;
    }
    if buffer.len() >= 12 && buffer.starts_with(b"RIFF") {
        if &buffer[8..12] == b"WEBP" {
            return ImageFormat::Webp;
        }
        let s = read_string(buffer, 8, 4);
        return ImageFormat::RiffFormat(s);
    }
    #[cfg(feature = "avif")]
    if buffer.len() >= 16 && &buffer[4..8] == b"ftyp" {
        let major_brand = &buffer[8..12];
        if major_brand == b"avif" || major_brand == b"avis" {
            return ImageFormat::Avif;
        }
        let mut offset = 16;
        while offset + 4 <= buffer.len() {
            let brand = &buffer[offset..offset + 4];
            if brand == b"avif" || brand == b"avis" {
                return ImageFormat::Avif;
            }
            offset += 4;
        }
    }
    if buffer.len() >= 8
        && buffer[0] == 0x89
        && buffer[1] == 0x50
        && buffer[2] == 0x4e
        && buffer[3] == 0x47
        && buffer[4] == 0x0d
        && buffer[5] == 0x0a
        && buffer[6] == 0x1a
        && buffer[7] == 0x0a
    {
        return ImageFormat::Png;
    }
    if buffer.len() >= 2 && buffer[0] == 0xff && buffer[1] == 0xd8 {
        return ImageFormat::Jpeg;
    }

    // PCX has a stronger signature than the broad TGA/VSP heuristics.
    // In particular, version 0 PCX starts with the VSP page count 10.
    #[cfg(feature = "pcx")]
    if buffer.len() >= 128
        && buffer[0] == 0x0a
        && buffer[2] == 1
        && matches!(buffer[3], 1 | 2 | 4 | 8)
        && buffer[65] > 0
        && buffer[65] <= 4
        && bin_rs::io::read_u16_le(buffer, 8) >= bin_rs::io::read_u16_le(buffer, 4)
        && bin_rs::io::read_u16_le(buffer, 10) >= bin_rs::io::read_u16_le(buffer, 6)
    {
        return ImageFormat::Pcx;
    }

    // A valid VSP header can satisfy this broad TGA signature. VSP intentionally
    // has lower priority here, so keep the TGA-first order unchanged.
    #[cfg(feature = "tga")]
    if buffer.len() >= 18
        && buffer[1] <= 1
        && matches!(buffer[2], 1 | 2 | 3 | 9 | 10 | 11)
        && bin_rs::io::read_u16_le(buffer, 12) > 0
        && bin_rs::io::read_u16_le(buffer, 14) > 0
        && matches!(buffer[16], 8 | 15 | 16 | 24 | 32)
    {
        return ImageFormat::Tga;
    }

    #[cfg(feature = "vsp")]
    if buffer.len() >= 58 {
        let pixel = buffer[8];
        let start_x = bin_rs::io::read_u16_le(buffer, 0);
        let start_y = bin_rs::io::read_u16_le(buffer, 2);
        let end_x = bin_rs::io::read_u16_le(buffer, 4);
        let end_y = bin_rs::io::read_u16_le(buffer, 6);
        let valid_dimensions = if pixel == 1 {
            start_x <= end_x && start_y <= end_y
        } else {
            start_x < end_x && start_y < end_y
        };
        if (pixel == 0 || pixel == 1 || pixel == 8)
            && valid_dimensions
            && start_x <= 80
            && (end_x <= 80 || pixel == 1)
        {
            return ImageFormat::Vsp;
        }
        let page_count = bin_rs::io::read_u16_le(buffer, 0);
        if page_count > 0 && page_count <= 0x10 {
            return ImageFormat::Vsp;
        }
    }

    #[cfg(feature = "dds")]
    if buffer.len() >= 4 && buffer.starts_with(b"DDS ") {
        return ImageFormat::Dds;
    }
    #[cfg(feature = "pic2")]
    if buffer.starts_with(b"P2DT") || (buffer.len() >= 132 && buffer[128..].starts_with(b"P2DT")) {
        return ImageFormat::Pic2;
    }
    #[cfg(feature = "q4")]
    if buffer.len() >= 16
        && buffer[11..16] == *b"MAJYO"
        && (buffer[2] == 2 || (buffer[1] <= 1 && buffer[3] <= 1))
    {
        return ImageFormat::Q4;
    }
    ImageFormat::Unknown
}

#[cfg(test)]
mod tests {
    use super::{ImageFormat, format_check};

    #[test]
    fn short_buffers_return_unknown_instead_of_panicking() {
        for len in 0..12 {
            let buffer = vec![0; len];
            let _ = format_check(&buffer);
        }
    }

    #[test]
    fn short_riff_header_does_not_panic() {
        let buffer = b"RIFF\x00\x00\x00\x00".to_vec();
        assert!(matches!(format_check(&buffer), ImageFormat::Unknown));
    }
}

/// Returns whether a decoder for `format` is enabled in the current build.
pub fn decoder_supports_format(format: &ImageFormat) -> bool {
    match format {
        #[cfg(feature = "jpeg2000")]
        ImageFormat::Jpeg2000 => true,
        #[cfg(feature = "jpeg-xl")]
        ImageFormat::JpegXl => true,
        #[cfg(feature = "gif")]
        ImageFormat::Gif => true,
        #[cfg(feature = "jpeg")]
        ImageFormat::Jpeg => true,
        #[cfg(feature = "bmp")]
        ImageFormat::Bmp => true,
        #[cfg(feature = "ico")]
        ImageFormat::Ico => true,
        #[cfg(feature = "tiff")]
        ImageFormat::Tiff => true,
        #[cfg(feature = "png")]
        ImageFormat::Png => true,
        #[cfg(feature = "psd")]
        ImageFormat::Psd => true,
        #[cfg(feature = "webp")]
        ImageFormat::Webp => true,
        #[cfg(feature = "avif")]
        ImageFormat::Avif => true,
        #[cfg(feature = "tga")]
        ImageFormat::Tga => true,
        #[cfg(feature = "pcx")]
        ImageFormat::Pcx => true,
        #[cfg(feature = "dds")]
        ImageFormat::Dds => true,
        #[cfg(feature = "pic2")]
        ImageFormat::Pic2 => true,
        #[cfg(feature = "q4")]
        ImageFormat::Q4 => true,
        #[cfg(feature = "mag")]
        ImageFormat::Mag => true,
        #[cfg(feature = "maki")]
        ImageFormat::Maki => true,
        #[cfg(feature = "pi")]
        ImageFormat::Pi => true,
        #[cfg(feature = "pic")]
        ImageFormat::Pic => true,
        #[cfg(feature = "vsp")]
        ImageFormat::Vsp => true,
        #[cfg(feature = "pcd")]
        ImageFormat::Pcd => true,
        _ => false,
    }
}

/// Returns whether an encoder for `format` is enabled in the current build.
pub fn encoder_supports_format(format: &ImageFormat) -> bool {
    match format {
        #[cfg(feature = "dds")]
        ImageFormat::Dds => true,
        #[cfg(feature = "pcx")]
        ImageFormat::Pcx => true,
        #[cfg(feature = "tga")]
        ImageFormat::Tga => true,
        #[cfg(feature = "gif")]
        ImageFormat::Gif => true,
        #[cfg(feature = "jpeg")]
        ImageFormat::Jpeg => true,
        #[cfg(feature = "bmp")]
        ImageFormat::Bmp => true,
        #[cfg(feature = "png")]
        ImageFormat::Png => true,
        #[cfg(feature = "tiff")]
        ImageFormat::Tiff => true,
        #[cfg(feature = "webp")]
        ImageFormat::Webp => true,
        #[cfg(feature = "avifenc")]
        ImageFormat::Avif => true,
        _ => false,
    }
}
