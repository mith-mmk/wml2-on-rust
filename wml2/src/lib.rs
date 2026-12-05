/*
 * WML2 - Web graphic Multi format Library To Rust
 *  (C)Mith@mmk 2022
 *
 *  use MIT Licnce
 */
//! Multi-format image decoding and encoding for RGBA buffers.
//!
//! `wml2` exposes a callback-based decoding API in [`draw`] and built-in
//! buffer-backed helpers via [`draw::ImageBuffer`]. The crate can decode still
//! images, PSD composite/layer previews, and animations into RGBA buffers,
//! preserve metadata, and encode BMP, GIF, JPEG, PNG/APNG, TIFF, and WebP output.
//! For basic header information without pixel expansion, see [`image_info`].
//!
//! # Example
//! The EXIF match arm is available with the `exif` feature. Decoding a file
//! also requires its format feature (for example, `png` or `jpeg`).
//!
//! ```rust
//! use wml2::draw::*;
//! use wml2::metadata::DataMap;
//! use std::error::Error;
//! use std::env;
//!
//! pub fn main()-> Result<(),Box<dyn Error>> {
//!     let args: Vec<String> = env::args().collect();
//!     if args.len() < 2 {
//!         println!("usage: metadata <inputfilename>");
//!         return Ok(())
//!     }
//!
//!     let filename = &args[1];
//!     let mut image = image_from_file(filename.to_string())?;
//!     let metadata = image.metadata()?;
//!     if let Some(metadata) = metadata {
//!         for (key,value) in metadata {
//!             match value {
//!                 DataMap::None => {
//!                     println!("{}",key);
//!                 },
//!                 DataMap::Raw(value) => {
//!                     println!("{}: {}bytes",key,value.len());
//!                 },
//!                 DataMap::Ascii(string) => {
//!                     println!("{}: {}",key,string);
//!                 },
//!                 #[cfg(feature = "exif")]
//!                 DataMap::Exif(value) => {
//!                     println!("=============== EXIF START ==============");
//!                     let string = value.to_string();
//!                     println!("{}", string);
//!                     println!("================ EXIF END ===============");
//!                 },
//!                 DataMap::ICCProfile(data) => {
//!                     println!("{}: {}bytes",key,data.len());
//!                 },
//!                 _ => {
//!                     println!("{}: {:?}",key,value);
//!                 }
//!             }
//!         }        
//!     }
//!     Ok(())
//! }
//! ```

use crate::util::ImageFormat;
use crate::util::decoder_supports_format;

// 0.0.20 new!
/// get_version get WML2 crate version
pub fn get_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

// 0.0.20 new!
/// get_decoder_extensions gets extensions of WML2's decoders
pub fn get_decoder_extensions() -> Vec<String> {
    vec![
        #[cfg(feature = "bmp")]
        "bmp".to_string(),
        #[cfg(feature = "gif")]
        "gif".to_string(),
        #[cfg(feature = "ico")]
        "ico".to_string(),
        #[cfg(feature = "jpeg")]
        "jpg".to_string(),
        #[cfg(feature = "jpeg")]
        "jpe".to_string(),
        #[cfg(feature = "jpeg")]
        "jpeg".to_string(),
        #[cfg(feature = "jpeg-xl")]
        "jxl".to_string(),
        #[cfg(feature = "jpeg2000")]
        "j2k".to_string(),
        #[cfg(feature = "jpeg2000")]
        "jp2".to_string(),
        #[cfg(feature = "png")]
        "png".to_string(),
        #[cfg(feature = "psd")]
        "psd".to_string(),
        #[cfg(feature = "tiff")]
        "tif".to_string(),
        #[cfg(feature = "tiff")]
        "tiff".to_string(),
        #[cfg(feature = "webp")]
        "webp".to_string(),
        #[cfg(feature = "avif")]
        "avif".to_string(),
        #[cfg(all(feature = "tga", not(feature = "noretoro")))]
        "tga".to_string(),
        #[cfg(all(feature = "pcx", not(feature = "noretoro")))]
        "pcx".to_string(),
        #[cfg(all(feature = "dds", not(feature = "noretoro")))]
        "dds".to_string(),
        #[cfg(all(feature = "pic2", not(feature = "noretoro")))]
        "p2".to_string(),
        #[cfg(all(feature = "q4", not(feature = "noretoro")))]
        "q4".to_string(),
        #[cfg(all(feature = "mag", not(feature = "noretoro")))]
        "mag".to_string(),
        #[cfg(all(feature = "maki", not(feature = "noretoro")))]
        "mki".to_string(),
        #[cfg(all(feature = "pi", not(feature = "noretoro")))]
        "pi".to_string(),
        #[cfg(all(feature = "pic", not(feature = "noretoro")))]
        "pic".to_string(),
    ]
}

// 0.0.20 new!
/// get_can_decode get WML2 crate decoder header check
pub fn get_can_decode(buffer: &[u8]) -> Result<bool, Box<dyn std::error::Error>> {
    let result = crate::util::format_check(buffer);
    match result {
        ImageFormat::Unknown => Ok(false),
        ImageFormat::RiffFormat(_) => Ok(false),
        _ => Ok(decoder_supports_format(&result)),
    }
}

// 0.0.20 new!
/// get_encoder_extensions gets extensions of WML2's encoders
pub fn get_encoder_extensions() -> Vec<String> {
    #[allow(unused_mut)]
    let mut exts = Vec::new();
    #[cfg(all(feature = "dds", not(feature = "noretoro")))]
    exts.push("dds".to_string());
    #[cfg(all(feature = "pcx", not(feature = "noretoro")))]
    exts.push("pcx".to_string());
    #[cfg(feature = "bmp")]
    exts.push("bmp".to_string());
    #[cfg(all(feature = "tga", not(feature = "noretoro")))]
    exts.push("tga".to_string());
    #[cfg(feature = "gif")]
    exts.push("gif".to_string());
    #[cfg(feature = "jpeg")]
    {
        exts.push("jpg".to_string());
        exts.push("jpe".to_string());
        exts.push("jpeg".to_string());
    }
    #[cfg(feature = "png")]
    exts.push("png".to_string());
    #[cfg(feature = "tiff")]
    {
        exts.push("tif".to_string());
        exts.push("tiff".to_string());
    }
    #[cfg(feature = "webp")]
    exts.push("webp".to_string());
    #[cfg(feature = "avifenc")]
    exts.push("avif".to_string());
    exts
}

//pub(crate) mod io; // move bin_rs crate
#[cfg(feature = "bmp")]
pub mod bmp;
#[cfg(any(
    feature = "avif",
    feature = "jpeg",
    feature = "tiff",
    feature = "psd",
    all(feature = "jpeg-xl", feature = "color-management")
))]
mod color_convert;
pub mod draw;
pub mod encoder;
pub mod error;
#[cfg(feature = "exif")]
mod exif;
#[cfg(feature = "gif")]
pub mod gif;
#[cfg(feature = "ico")]
pub mod ico;
#[cfg(feature = "jpeg")]
pub mod jpeg;
#[cfg(feature = "jpeg2000")]
pub mod jpeg2000;
#[cfg(feature = "jpeg-xl")]
pub mod jpegxl;
#[cfg(all(feature = "mag", not(feature = "noretoro")))]
pub mod mag;
#[cfg(all(feature = "maki", not(feature = "noretoro")))]
pub mod maki;
#[cfg(all(feature = "pcd", not(feature = "noretoro")))]
pub mod pcd;
#[cfg(all(feature = "pi", not(feature = "noretoro")))]
pub mod pi;
#[cfg(all(feature = "pic", not(feature = "noretoro")))]
pub mod pic;
#[cfg(feature = "png")]
pub mod png;
#[cfg(feature = "psd")]
pub mod psd;
#[cfg(any(
    all(feature = "maki", not(feature = "noretoro")),
    all(feature = "pcd", not(feature = "noretoro")),
    all(feature = "pi", not(feature = "noretoro")),
    all(feature = "pic", not(feature = "noretoro")),
    all(feature = "vsp", not(feature = "noretoro")),
    all(feature = "tga", not(feature = "noretoro")),
    all(feature = "pcx", not(feature = "noretoro")),
    all(feature = "dds", not(feature = "noretoro")),
    all(feature = "pic2", not(feature = "noretoro")),
    all(feature = "q4", not(feature = "noretoro"))
))]
mod retro;
#[cfg(feature = "tiff")]
pub mod tiff;
pub mod util;
#[cfg(all(feature = "vsp", not(feature = "noretoro")))]
pub mod vsp;
pub mod warning;
//pub mod iccprofile;
#[cfg(feature = "avif")]
pub mod avif;
pub mod color;
#[cfg(all(feature = "dds", not(feature = "noretoro")))]
pub mod dds;
pub mod decoder;
#[cfg(feature = "high-bit-depth")]
pub mod highres;
pub mod metadata;
#[cfg(all(feature = "pcx", not(feature = "noretoro")))]
pub mod pcx;
#[cfg(all(feature = "pic2", not(feature = "noretoro")))]
pub mod pic2;
#[cfg(all(feature = "q4", not(feature = "noretoro")))]
pub mod q4;
#[cfg(all(feature = "tga", not(feature = "noretoro")))]
pub mod tga;
#[cfg(feature = "webp")]
pub mod webp;

mod decode_guard;
/// Bounded image information without pixel decoding.
pub mod image_info;
pub mod limits;

/// Typed observations of actual color processing.
pub mod color_outcome;
