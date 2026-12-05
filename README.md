[![crates.io](https://img.shields.io/crates/v/wml2)](https://crates.io/crates/wml2) ![license](https://img.shields.io/crates/l/wml2)
[Japanese](./README.ja.md)

> [!NOTE]
> WML2Viewer is moved new repository [WML2Viwer](https://github.com/mith-mmk/wml2viewer)

# WML2 - Web graphic Multi format Library To Rust

`wml2` is a callback-based image I/O library for Rust.

- decodes and encodes images in memory
- works with the built-in RGBA `ImageBuffer` or custom callbacks
- supports still images and selected animation / multi-page formats
- includes native file helpers on non-WASM targets

File conversion now commits output through a sibling temporary file, keeping
existing output intact on ordinary encoding/write failures. Decode entry
points apply configurable resource budgets; use `image_from_with_limits` or
`image_decoder_with_limits` with `DecodeLimits` for large trusted inputs.
`FrameTransform` reuses compiled ICC conversions while preserving meaningful
precision, alpha, and timing. Native AVIF encoding requires explicit precision
reduction. ImageBuffer WebP animation encoding borrows frame pixels.
See the [implementation and compatibility record](docs/review-plan-progress.md)
for defaults, API scope, validation, and [measured tradeoffs](docs/review-performance.md).

Use `ImgError::kind()` and `Error::source()` instead of parsing error text.
`image_load_with_warnings` / `image_from_with_limits_and_warnings` retain
recoverable warnings, and `ImgWarnings::iter()` exposes each message separately.
See [errors and warnings](docs/diagnostics.md) for the compatibility contract,
typed shared-limit causes, and codec-specific limits of this information.

## Examples

See `wml2-test/examples`.

### Decode to BMP

```console
$ cargo run -p wml2-test --example to_bmp --release -- <inputfile> <output_dir>
```

### Read metadata

```console
$ cargo run -p wml2-test --example metadata --release -- <inputfile>
```

### Convert formats

```console
$ cargo run -p wml2-test --example converter -- <inputfiles...> -o <output_dir> [-f gif|png|jpeg|bmp|tiff|webp] [-q <quality>] [-z <0-9>] [-c <none|lzw|lzw_msb|lzw_lsb|deflate|jpeg|lossy|lossless>] [--bigtiff] [--predictor none|horizontal] [--exif copy] [--split]
```

## Supported formats

| format  | enc | dec | notes                                                                                                               |
| ------- | --- | --- | ------------------------------------------------------------------------------------------------------------------- |
| BMP     | O   | O   | encoder writes uncompressed BMP                                                                                     |
| JPEG    | O   | O   | baseline encoder; baseline and Huffman progressive decoder; [baseline reduced IDCT](docs/jpeg-scaled.md) |
| GIF     | O   | O   | palette/LZW encoder, animation supported                                                                            |
| ICO     | x   | O   | decoder for BMP/PNG embedded icon images                                                                            |
| PNG     | O   | O   | PNG/APNG; encoder writes RGBA truecolor                                                                             |
| TIFF    | O   | O   | encode: none/LZW/Deflate/JPEG(new); decode: none/LZW/PackBits/JPEG(new)/old-style baseline JPEG/Adobe Deflate/YCbCr/RGBA8/CCITT Huffman RLE/CCITT Group 3/4 Fax/T.6 extension 7 |
| TGA     | O   | O   | `tga`: raw/RLE true-color, grayscale and exact indexed encoding; decode also supports legacy 2/4-way interleave |
| PCX | O | O | `pcx`: RGB / exact indexed encoding; legacy palette and multi-plane decoding |
| DDS | O | O | `dds`: BGRA8 encoding; uncompressed / BC1–5 / BC7 decoding, first mip of one 2D surface |
| PIC2    | x   | O   | optional `pic2` feature; block-based decode                                                                        |
| Q4 | x | O | `q4`: Q4/XLD4 raster decoding with corrected repeat-color runs |
| WEBP    | O   | O   | pure Rust still/animated decoder and still/animated encoder; lossless/lossy output                                  |
| AVIF    | O   | O   | decoder: `avif`; encoder: `avifenc` (`avifenc-rust`)                                                               |
| JPEG XL | x | O | optional `jpeg-xl` (`jxl 0.8.0`); integer 8/9/10/12/16-bit still decode (straight/associated/subsampled alpha, `DecodeLimits`-governed pixels), embedded `preview_from`, and bounded RGB/Gray8/16 animation, native EX output; [profile and limits](docs/jpeg-xl.md) |
| JPEG2000 | x | O | opt-in `jpeg2000`; 1–8bit Gray/RGB/alpha, 5/3+9/7 and HTJ2K J2K/JP2 [profile and validation](docs/jpeg2000.md) |
| PSD     | x   | O   | optional, non-default `psd` feature; Pure Rust PSD v1 merged-image and basic raster-layer decoding                 |
| MAG     | x   | O   | Japanese legacy image format, opt-in via `retro` (or `mag`)                                                        |
| MAKI    | x   | O   | Japanese legacy image format, opt-in via `retro` (or `maki`)                                                       |
| PI      | x   | O   | Japanese legacy image format, opt-in via `retro` (or `pi`)                                                         |
| PIC     | x   | O   | Japanese legacy image format, opt-in via `retro` (or `pic`)                                                        |
| VSP/DAT | x   | O   | Japanese legacy image format/container, opt-in via `retro` (or `vsp`)                                              |
| PCD     | x   | O   | Photo CD base4 decode, opt-in via `retro` (or `pcd`)                                                               |

Retro decoder pixel compatibility follows ImageMagick where practical. A
single-plane 1-bit PCX uses binary black/white output (bit 0 is white and bit 1
is black), TGA 5-bit channels use `floor(value * 255 / 31)`, and TGA pixels
with alpha 0 have their RGB channels normalized to zero. WML2 continues to
accept true-color TGA files with an unused color map, including
`b5-unused-cmap.tga`, even though ImageMagick rejects that input.

AVIF decoding is enabled with the `avif` feature, and AVIF encoding with the
`avifenc` feature. The additive `high-bit-depth` feature exposes typed U8/U16
planes and native AVIF 8/10/12-bit still decode; `color-management` adds the
explicit Gray/RGB ICC adapter. Existing RGBA8 decode and callback APIs remain
unchanged. Run the retro-format external regression gate from the workspace
root with `pwsh -File wml2-test/scripts/verify_retro_examples.ps1
-SampleRoot <sample_root> -OutputRoot <output_dir>`.

## Optional TGA / PCX / DDS / Q4 codecs

These optional codecs are not enabled by default.

```toml
[dependencies]
wml2 = { version = "0.1.0", features = ["tga", "pcx", "dds", "q4"] }
```

TGA encoder: `color_type = Ascii("truecolor"|"grayscale"|"indexed")` defaults to truecolor; `compression = Ascii("none"|"rle")` defaults to RLE. Truecolor `depth = UInt(24|32)` defaults to32; 24 explicitly discards alpha. Grayscale depth8/16 defaults to16, requires equal RGB channels, and depth8 rejects nonopaque pixels. Indexed depth8 uses at most256 exact colors, with `palette_depth = UInt(24|32)` default32; palette24 rejects nonopaque pixels. No implicit luminance conversion or quantization occurs. 16-bit index encoding is deferred because common external decoders disagree. Straight alpha and transparent RGB are retained on wire; existing zero-alpha decode normalization remains. Output is top-left with row-bounded packets. TGA 2.0 extension alpha types0/1 ignore stored alpha, type3 uses straight alpha, and type4 converts premultiplied samples to straight RGBA8 using nearest rounding and saturation. Type2 (undefined alpha that must be retained) and reserved types are explicitly unsupported because RGBA8 cannot preserve unused attribute bits independently of alpha. Explicit useful alpha must agree with the header/storage. Without an extension, legacy alpha behavior is retained. Pixel reads stop before the v2 footer and referenced ancillary areas; invalid offsets and truncated metadata are rejected. Other extension metadata and Huffman image types32/33 remain unsupported.

PCX encoding uses version-5 RGB (`color_type = Ascii("rgb")`, default) or exact indexed output (`color_type = Ascii("indexed")`, at most 256 RGB colors). Both use row-local RLE and even scanline padding. Indexed output never quantizes colors and rejects more than 256 colors. Nonopaque RGBA8 input is rejected by default; `alpha = DataMap::Ascii("discard")` explicitly discards alpha. Low-bit layouts requiring more than the header’s 16 palette colors are rejected. Encoded size, including the 128-byte header, RLE expansion and indexed palette footer, is checked incrementally against the active expanded-byte limit. The decoder uses the default EGA palette for version0/3 low-bit color images without palette information. For old version0/2/3 packed 2-bit single-plane images, it interprets the CGA background/P/I fields; the C=1 monochrome setting is explicitly unsupported because its RGB reconstruction is ambiguous. Version4/5 packed images use the RGB header palette. Existing single-plane 1-bit white/black behavior remains unchanged. Unknown versions are rejected. PCX header detection precedes broad TGA/VSP heuristics so old files reach the PCX decoder.

DDS encoding preserves straight RGBA8 in uncompressed BGRA8 storage (one 2D image, no mipmaps). Legacy cubemap/volume decoding is explicitly rejected. DX10 BC7 (DXGI 98/99) decoding supports all eight modes, including partitioned modes and fixup anchors. The sRGB variant retains encoded channel values without an implicit transfer conversion. DX10 alpha modes0/1 retain straight interpretation, mode2 is unpremultiplied, and mode3 forces opaque alpha. Custom/reserved alpha modes are rejected. BC6H, texture arrays and additional surface selection remain unsupported. Encoded DDS size is checked against the active expanded-byte limit.

TGA/PCX/DDS remaining decoder gaps and optional extensions: [codec status](docs/codec-status.md).

Q4/XLD4 decoding uses the repeat-color run semantics recovered from `ifxld4.spi`,
fixing the previous horizontal bands. All RGB pixels matched RECOIL 6.4.5
for 28 reference images. See the [Q4 validation record](docs/q4-status.md).

## ImageBufferEx

WML2 0.0.37 adds the non-default `image-buffer-ex` feature.
[Current support and precision/compatibility contracts](docs/image-buffer-ex.md)
cover checked Gray/RGBA8/12/16 storage, native borrowed pixels, explicit conversion,
static PNG/TIFF/AVIF and bounded JPEG2000 source declarations, and legacy encoder views.

[Callback guide and runnable sample](docs/image-buffer-ex-callbacks.md) separate
input declarations, storage and encoder output requests, including late ICC
metadata collection and Exact/Round failure behavior.

With `image-buffer-ex`, `draw::ImageBufferEx` stores bytes in `PixelFormatEx`:
Gray8/12/16 or Rgba8/12/16 (straight alpha), defaulting to Rgba8. Twelve- and
sixteen-bit samples occupy two little-endian bytes; twelve-bit values must
have zero high four bits. Bounded JPEG XL animation is available in 0.0.42
through immutable `AnimationFrameEx` records. Typed alignment, YUV, ten-bit
storage, animation encoding and native codec output negotiation remain outside this API.

`DrawCallback::init_ex` and `InitOptionsEx` declare the **source** format and
optional byte stride for subsequent draw rectangles. `InitOptions::with_format`
adds this declaration to existing options. `ImageBufferEx::with_storage`
separately selects internal storage and `PrecisionConversion::Exact` or `Round`.
Exact rejects nonintegral normalized range scaling; Round explicitly rounds to
nearest, including alpha. Gray expands to RGB with opaque alpha; RGBA to Gray
requires an external color conversion. Backgrounds remain declared as RGBA8,
scaled with the same policy; Gray backgrounds must be opaque neutral colors.

Source strides include final row padding; strict EX draws require exactly
stride times height bytes and validate even pixels clipped off the canvas.
A stride describes each tile, so it may be smaller than a full canvas row.
Canvas source budgets use the larger of the packed canvas row and declared
stride, multiplied by height; EX storage is budgeted independently. Existing
`ImageBuffer` fields and legacy permissive clipping remain compatible.
Failed EX initialization invalidates its previous drawing target; legacy
`ImageBuffer` retains its atomic failure behavior. Any callback Abort prevents
further init/draw/next forwarding within that decode operation. A callback
implementing only the old methods accepts packed RGBA8 `init_ex`
declarations and rejects other formats or explicit strides before calling init.
If a custom type already defines `init_ex`, use `DrawCallback::init_ex` to
explicitly select the trait method.

`convert_pixels_ex` is the public source-to-output byte converter shared by EX
drawing and picking. It validates declared source dimensions, stride, exact
byte length, and all addressed samples before conversion, and checks source
and output budgets before allocation. `PixelOutputEx` requires an explicit
format and Exact/Round policy; its optional byte stride describes each output
rectangle, including final row padding. Output padding is zeroed. The returned
`PixelBytesEx` carries actual dimensions, format, stride, and owned bytes.

`PickCallbackEx` is separate from the unchanged legacy `PickCallback`, and is
implemented for `ImageBufferEx` and existing `ImageBuffer`. `encode_start_ex`
returns `ImageProfilesEx`, wrapping the unchanged legacy profile plus the
**storage** format/stride. Initialization backgrounds remain RGBA8 in that
profile, and legacy callback metadata is retained. `encode_pick_ex` requires
an explicit **output** `PixelOutputEx` alongside optional legacy `PickOptions`;
it accepts only nonempty rectangles fully inside the canvas and checks
precision without modifying storage. The picker also checks current canvas
pixel/source-byte budgets, including existing padding. Publicly mutable
legacy buffer fields are revalidated at each EX start/pick. EX animation
picking is unsupported. EncoderOptions and EndOptions keep their old meaning.

```rust
use wml2::draw::{ImageBufferEx, PickCallbackEx, PixelFormatEx,
    PixelOutputEx, PrecisionConversion};

let mut image = ImageBufferEx::from_bytes(
    1, 1, PixelFormatEx::Gray12, None, vec![0xff, 0x0f]).unwrap();
let rgba = image.encode_pick_ex(0, 0, 1, 1,
    PixelOutputEx::new(PixelFormatEx::Rgba16, PrecisionConversion::Exact),
    None).unwrap().unwrap();
assert_eq!(rgba.bytes(), &[0xff; 8]);
```

With `image-buffer-ex` plus `png` and/or `tiff`, `image_from_ex(bytes,
storage_format, precision)` and `image_decoder_ex` explicitly select the new
static decode path. PNG filtering/inflate/Adam7 remain shared with legacy
decoding. Native 16-bit PNG samples arrive as LE Gray16/Rgba16 without losing
their low byte; 8-bit PNG remains Gray8/Rgba8. Packed Gray expands to Gray8,
and palette, RGB and GrayAlpha expand to straight RGBA. TIFF reuses native
strip/tile, compression, endian, planar and Predictor 1/2 reconstruction for
uniform unsigned 8/16-bit Gray/RGB and optional explicitly straight alpha.
EX TIFF compression supports None/LZW/PackBits/Deflate; JPEG and CCITT remain
on the legacy path.
WhiteIsZero is inverted at source precision; orientation is metadata and does
not rotate pixels. Source declarations describe codec output, while the
caller chooses independent storage and Exact/Round conversion. The ordinary
RGBA8 entry points and their legacy 16-to-8 high-byte reduction are unchanged.

EX PNG preserves bKGD as raw `PNG Background` metadata (PNG wire byte order),
instead of narrowing it through the legacy RGBA8 background or compositing
straight-alpha pixels. ICC data is retained as `Source ICC Profile`; no
ICC/gamma/HDR transform is performed or implied by Gray-to-RGBA expansion.
APNG, multi-display-page TIFF, premultiplied/unspecified TIFF alpha, other
photometric models/depths/codecs remain unsupported in the PNG/TIFF EX paths.
Bounded static AVIF is now connected through the
[EX AVIF adapter](docs/image-buffer-ex-avif.md): decoding declares RGBA16LE
without ICC application, and `image_encoder_ex` explicitly requests8/12-bit
Gray/RGBA output using the callback's Exact/Round policy. Native YUV/10-bit
APIs remain separate; sixteen-bit EX storage is not silently narrowed.
`image_from_ex_with_limits`/`image_decoder_ex_with_limits` enforce existing
limits independently on input, source, storage, output rows and metadata;
the TIFF native reconstruction also budgets its temporary u16 sample storage.
EX Abort stops subsequent callback forwarding for enabled EX codecs.

Both AVIF codecs use published registry0.1.2 with one shared
`avif-image-buffer0.1.0`. Direct consumers of re-exported standalone AVIF types
must align versions and sources. **AVIS remains unguaranteed** with these
published dependencies; this release covers still-image integration.

Legacy encoders use an explicit RGBA8 adapter. EX-aware AVIF encoding uses
`EncodeOptionsEx`; existing encoders do not automatically reduce precision. With both
`image-buffer-ex` and `high-bit-depth`, `from_highres_pixels` and
`to_highres_pixels` copy representable full-resolution Gray or straight RGBA
pixels through the existing `highres::ImageFrame`/`PixelBuffer` types. These
pixel-only adapters keep highres metadata, timing, and color information
separate; callers must retain and attach them explicitly. Premultiplied alpha,
YUV, F32, and ten-bit frames are rejected.

## Features

- `default`: enables the standard decoders/encoders, EXIF/C2PA support, and `idct_llm`; optional codecs such as `psd`, `jpeg2000`, `jpeg-xl`, `avif`, `avifenc`, and `retro` codecs are not enabled
- format features: `bmp`, `gif`, `ico`, `jpeg`, `png`, `tiff`, `tga`, `pcx`, `dds`, `pic2`, `q4`, `webp`, `psd`, `jpeg2000`, `jpeg-xl`, `avif`, `avifenc`, `mag`, `maki`, `pcd`, `pi`, `pic`, `vsp`
- `psd`: enables Pure Rust PSD v1 decoding for 8/16-bit RGB, Grayscale, and CMYK plus 8-bit Indexed images; Raw, PackBits RLE, ZIP, and ZIP prediction are supported for both merged-image and layer-channel data
- `avif`: enables AVIF decoding through `avif-rust`; `avifenc`: additionally enables AVIF encoding through the published `avifenc-rust 0.1.2` crate
- `high-bit-depth`: additive typed U8/U16/F32 buffer and native metadata APIs; it has no ICC dependency
- `image-buffer-ex`: default-off checked byte-based Gray/RGBA 8/12/16-bit callback storage, independent of `high-bit-depth`
- `color-management`: depends on `high-bit-depth` and adds explicit Gray/RGB ICC transforms through `icc-profile`
- metadata feature: `exif`
- JPEG IDCT features: choose exactly one of `idct_llm` (default), `idct_aan`, or `idct_slower`
- JPEG encoder toggle: `fdct_slower`
- miscellaneous toggles: `multithread`, `sjis`, `retro`
- `multithread`: enables the existing JPEG threading path and, when combined with `avifenc`, opts into `avifenc-rust`'s native parallel keyframe search; it is not enabled by default, which keeps the default/WASM build single-threaded
- `retro`: opt-in umbrella feature enabling the legacy retro codecs (`mag`, `maki`, `pcd`, `pi`, `pic`, `vsp`, `tga`, `pcx`, `dds`, `pic2`, `q4`); disabled by default
- `c2pa`: enables parsing of C2PA manifest stores in PNG and JPEG metadata

## JPEG2000 decoding

Available since 0.0.36 through the non-default `jpeg2000` feature:

```toml
wml2 = { version = "0.1.0", features = ["jpeg2000"] }
```

The pure Rust decoder returns RGBA8 from signed/unsigned 1–8bit Gray/RGB, alpha, palette and
sYCC inputs, with reversible5/3 or irreversible9/7. It supports multiple quality
layers, all five Part 1 progression orders, precincts, subsampling, ROI and
HTJ2K HTONLY blocks. ICC remains deferred. See the
[current profile and validation evidence](docs/jpeg2000.md)
for dimensions, coding/framing limits, budgets and reproduction commands.
The feature adds `ImageFormat::Jpeg2000`; feature-off format detection and the
existing enum surface remain unchanged when the feature is disabled.

WML2 0.0.37 adds `jpeg2000,image-buffer-ex` decoding for unsigned uniform
Gray/RGB/declared straight RGBA12/16, retaining little-endian native samples.
[High-depth profile](docs/jpeg2000-ex-97.md),
[owned output and memory](docs/jpeg2000-ex-memory.md), and
[native resolution reduction](docs/jpeg2000-reduced.md) describe the bounded
profiles. The three explicit `*_with_reduction` APIs discard DWT resolutions;
existing entry points and explicit zero remain full resolution. Discarded
high-resolution entropy is not fully validated; whole input/canvas and
conservative logical budgets remain. EX animation and unsupported colour/HT/ROI
reduction profiles are deferred.

## JPEG XL decoding

Enable `jpeg-xl` for integer still images and bounded RGB8/16 & Gray8/16 animation.
Decoding uses published `jxl = 0.8.0` directly (without `jxl 0.7.4` preflight).
Still images support straight, associated (unpremultiplied to straight RGBA), and
subsampled (`dim_shift <= 3`) integer alpha, and `jpegxl::preview_from` /
`preview_from_with_limits` extract an embedded preview frame when present.
Main-image pixel counts are governed by `DecodeLimits` (no hardcoded 4M-pixel cap).
Add `image-buffer-ex` for native-precision output or `color-management` for
explicit sRGB conversion.

Common callbacks and `ImageBufferEx` expose complete coalesced animation frames.
Their clock requires exact integer-millisecond waits; the native RGBA16 API
preserves rational ticks. Arbitrary Gray reconstruction ICC expansion,
animation previews/timecodes, HDR, general extra channels, and JPEG XL encoding
are not supported. Resource caps still apply, including to large images.
See the [current JPEG XL guide](docs/jpeg-xl.md),
[animation contract](docs/jpeg-xl-focused-animation.md) and
[0.0.43 release notes](docs/releases/0.0.43.md).

## PSD decoding

The `psd` feature is not included in the default feature set. Enable it
explicitly:

```toml
[dependencies]
wml2 = { version = "0.0.48", features = ["psd"] }
```

The decoder converts supported input to RGBA8. It rounds 16-bit samples down to
8-bit, uses the first merged-image channel after the color channels as alpha,
and uses layer channel ID `-1` as alpha before multiplying it by the layer
opacity. Indexed color requires an 8-bit, 256-entry palette. CMYK uses a device
CMYK approximation; an embedded ICC profile is preserved as metadata but is
not applied during conversion.

The merged image is stored in `ImageBuffer::buffer`. Pixel-bearing raster
layers with all required color channels are stored in PSD record order in
`ImageBuffer::animation`. Each layer retains its signed rectangle coordinates,
has zero delay and no disposal, and keeps its pixels even when marked hidden.
The Unicode `luni` name is preferred over the Pascal name. Layer opacity is
already reflected in the stored RGBA alpha.

PSD metadata includes `Format`, `width`, `height`, `channels`,
`bits per channel`, `color mode`, and merged-image `compression`. Image
resources are exposed as `ICC Profile`, `XMP` (or `XMP Raw` for invalid UTF-8),
and `EXIF Raw`. When at least one raster layer is exposed, the pseudo-layer
contract uses:

- `wml2.psd.layer_model = "animation"`
- `wml2.psd.layer_record_count`: all layer records in the PSD
- `wml2.psd.layer_count`: raster layers actually exposed in `animation`
- `wml2.psd.layer.{i}.source_index|name|visible|opacity|blend_mode`

The marker prevents the pseudo-layers from being transported as GIF, APNG,
WebP, or another animation when the `ImageBuffer` is encoded; only the merged
image is written. Custom callbacks receive
`set_metadata -> init -> composite draw -> layer next/draw... -> terminate`.
Returning `Abort` stops successfully without later callbacks or `terminate`.

PSB, 1/32-bit channels, Lab, and Multichannel are rejected as unsupported.
Masks, clipping, effects, adjustment contents, and groups are validated and
skipped rather than rendered. A missing or corrupt merged image fails closed;
the decoder does not approximate it by compositing layers.

```toml
[dependencies]
wml2 = "0.1.0"
```

```toml
[dependencies]
wml2 = { version = "0.1.0", features = ["retro"] }
```

```toml
[dependencies]
wml2 = { version = "0.1.0", default-features = false, features = ["jpeg", "png", "exif", "idct_aan"] }
```

## Encode and convert options

`draw::image_to()` encodes an `ImageBuffer` directly into a `Vec<u8>`.

`draw::convert()` chooses the encoder from the output extension:
`.gif`, `.png`, `.apng`, `.jpg`, `.jpeg`, `.bmp`, `.tif`, `.tiff`, `.webp`,
and `.avif` when the `avifenc` feature is enabled.

Supported option keys in `EncodeOptions::options` / `draw::convert(..., options)`:

- JPEG: `quality`
- TIFF: `compression = none|lzw|lzw_msb|lzw_lsb|deflate|jpeg`
- TIFF with `compression=jpeg`: `quality`
- WebP: `optimize` (`0..=9`)
- WebP lossy: `quality`
- AVIF with the `avifenc` feature: `quality`, `qcolor`, `qalpha`, `speed`, and `lossless`
- WebP low-level encoder: `LossyEncodingConfig.method` (`0..=6`) and
  `LosslessEncodingConfig.z_level` (`0..=9`)
- PNG/JPEG/TIFF/WebP: `exif`
  - raw EXIF bytes via `DataMap::Raw`
  - TIFF-style EXIF via `DataMap::Exif`
  - `DataMap::Ascii("copy".to_string())` to preserve decoded EXIF during `convert()`

`wml2-test/examples/converter` options:

- `-q`: JPEG quality, WebP lossy quality, or TIFF JPEG quality
- `-z`: WebP optimize level
- `-c`: TIFF compression or WebP `lossy|lossless`
- `--exif copy`: copy source EXIF to PNG/JPEG/TIFF/WebP output
- `--split`: split animation / multi-frame output for GIF/PNG/TIFF/WebP

## TIFF compression details

Encode supports:

- no compression
- LZW
- Deflate
- JPEG (new-style TIFF JPEG, RGB only)

Decode supports:

- no compression
- LZW
- PackBits
- JPEG (new-style TIFF JPEG and the supported old-style baseline YCbCr form)
- raw YCbCr (8-bit decode to RGBA8; none/LZW strip/tile)
- Deflate (8 / 32946)
- CCITT Huffman RLE
- CCITT Group 3 Fax
- CCITT Group 4 Fax
- CCITT Group 4 T.6 extension 7 (other extensions, including IBM MMR variants, are rejected explicitly)

TIFF decoding supports Classic TIFF and BigTIFF in both byte orders, including
strip/tile storage and multiple image IFDs. Unsigned 16-bit Gray/RGB/RGBA samples
are available through `highres::tiff::decode_native()` when `high-bit-depth` is
enabled; the legacy decoding API still returns RGBA8. Device CMYK uses a basic
K-aware approximation; ICC and orientation are retained as metadata.

TIFF encode options also include `predictor = none|horizontal` and an explicit
`bigtiff = DataMap::UInt(1)`. The converter exposes `--predictor` and `--bigtiff`.
See [TIFF extension details](docs/tiff-extend.md) for scope and examples.

## Basic decoding

For simple in-memory decoding, use `draw::image_load()`. For native file I/O,
use `draw::image_from_file()`.

```rust
use std::error::Error;
use wml2::draw::{PickCallback, image_from_file};

fn main() -> Result<(), Box<dyn Error>> {
    let mut image = image_from_file("foo.webp".to_string())?;
    println!("{}x{}", image.width, image.height);

    if let Some(metadata) = image.metadata()? {
        if let Some(format) = metadata.get("Format") {
            println!("format: {:?}", format);
        }
    }

    Ok(())
}
```

Use `draw::image_loader()` or `draw::image_reader()` when you want decoders to
write into a custom `DrawCallback`.

`ImageBuffer` implements `DrawCallback` and receives:

- `init`: initialize the canvas
- `draw`: write RGBA pixels into a rectangle
- `next`: receive `NextOptions` for animation or multi-image transitions
- `terminate`: finalize decoding
- `verbose`: decoder-specific debug output
- `set_metadata`: decoded metadata

## Basic encoding

Use `draw::image_to()` for `ImageBuffer`, or `draw::image_encoder()` /
`draw::image_writer()` when you want to encode a custom `PickCallback`.

```rust
use std::collections::HashMap;
use std::error::Error;
use wml2::draw::{ImageBuffer, image_to};
use wml2::metadata::DataMap;
use wml2::util::ImageFormat;

fn main() -> Result<(), Box<dyn Error>> {
    let mut image = ImageBuffer::from_buffer(1, 1, vec![255, 0, 0, 255]);
    let mut options = HashMap::new();
    options.insert("quality".to_string(), DataMap::UInt(90));

    let jpeg = image_to(&mut image, ImageFormat::Jpeg, Some(options))?;
    assert!(jpeg.starts_with(&[0xff, 0xd8]));
    Ok(())
}
```

`ImageBuffer` implements `PickCallback` and provides:

- `encode_start`
- `encode_pick`
- `encode_end`
- `metadata`

For direct WebP encoder control, use the 0.3.0-style Config API:

```rust
use wml2::webp::encoder::{
    LossyEncodingConfig, encode_lossy_image_to_webp_with_config,
};

let config = LossyEncodingConfig {
    quality: 75.0,
    method: 4,
    ..Default::default()
};
let webp = encode_lossy_image_to_webp_with_config(&image, &config)?;
```

The older `LossyEncodingOptions` / `LosslessEncodingOptions` and
`*_with_options` functions remain available as compatibility wrappers.

## Metadata

Metadata is stored as `HashMap<String, DataMap>`.

- `metadata::exif` provides helpers to parse, serialize, and edit TIFF-style EXIF/GPS tags.
- With the `c2pa` feature enabled, PNG `caBX` and JPEG APP11 C2PA manifest stores are exposed as `"C2PA"` `DataMap::JSON` and `"C2PA Raw"` bytes. Signature and certificate validation is intentionally left to a higher-level C2PA validator. `metadata::c2pa::c2pa_to_text()` returns a compact display summary with claim generator names and actions while omitting byte payloads, hashes, and signatures.

```rust
use std::error::Error;
use wml2::draw::{PickCallback, image_from_file};
use wml2::metadata::DataMap;

fn main() -> Result<(), Box<dyn Error>> {
    let mut image = image_from_file("foo.jpg".to_string())?;
    let metadata = image.metadata()?.unwrap_or_default();

    if let Some(DataMap::ICCProfile(profile)) = metadata.get("ICC Profile") {
        println!("ICC profile: {} bytes", profile.len());
    }

    Ok(())
}
```

## Test samples

- The test data is not included in the repository due to rights issues. Please provide appropriate samples.
- integration tests use generic names such as `sample.mki`, `sample.pi`, `sample.pic`, `sample.dat`
- original sample filenames are intentionally not referenced in public test code
- optional external sample paths can be configured in `wml2/tests/test_samples.txt`
- `wml2/tests/test_samples.txt` is ignored by git; use `wml2/tests/test_samples.example.txt` as a template
- `wm2/tests/error_samples.rs` looks for environ variable `WML2_ERROR_SAMPLES_DIR` pointing to a directory of intentionally malformed files for testing error handling
- C2PA/EXIF local samples are read from `WML2_C2PA_EXIF_SAMPLES_DIR` or `.test/c2pa+exif` when present; the test skips when the directory is missing

## Debug flags

### JPEG

- `0x01`: basic header
- `0x02`: Huffman table
- `0x04`: extracted Huffman table
- `0x08`: quantization table
- `0x10`: EXIF
- `0x20`: ICC profile header
- `0x40`: ICC profile detail
- `0x60`: ICC profile all

## Release history

- `0.0.1`: baseline JPEG
- `0.0.2`: BMP OS/2 and Windows RGB/RLE4/RLE8/bit fields, baseline JPEG
- `0.0.3`: GIF decoder
- `0.0.4`: error message updates
- `0.0.5`: reader and error propagation changes
- `0.0.6`: RST marker read bug fix
- `0.0.7`: PNG decoder
- `0.0.8`: pipelined JPEG, BMP saver, animation GIF work
- `0.0.9`: PNG saver
- `0.0.10`: progressive JPEG fix
- `0.0.11`: TIFF Group 3/4 Fax and multipage TIFF decode improvements
- `0.0.12`: encode option changes
- `0.0.13`: MAG decoder
- `0.0.14`: MAKI/PI/PIC/VSP(DAT)/PCD decoders and `noretoro`
- `0.0.15`: baseline JPEG encoder
- `0.0.16`: pure Rust WebP decoder and APNG encoder
- `0.0.17`: pure Rust WebP encoder and animated WebP encode
- `0.0.18`: GIF encoder, TIFF encoder, EXIF writer
- `0.0.19`: ICO decoder, feature restructuring, and LL&M as the default JPEG decoder IDCT
- `0.0.20`: Enhancement of boundary check, Decoding bug in PNG with palette
- `0.0.21`: fix gif decode bug
- `0.0.22`: fix png decode enbug
- `0.0.23`: add decode for c2pa manifest store
- `0.0.24`: avif decoder
- `0.0.26`: WebP 0.3.0 integration, Config API compatibility, and WebP option metrics
- `0.0.27`: standalone `avifenc-rust` integration through the `avifenc` feature
- `0.0.28`: optional Pure Rust PSD v1 decoder for merged images and basic raster-layer previews
- `0.0.29`: additive typed high-bit-depth buffers, explicit Gray/RGB ICC transforms, and native AVIF 8/10/12-bit still integration
- `0.0.30`: resource-limit hardening, callback-abort safety, high-resolution ICC/AVIF regressions, and WebP core compatibility cleanup
- `0.0.31`: extended TIFF/BigTIFF decoding and encoding, bounded block decompression, predictor support, and high-depth native TIFF frames
- `0.0.32`: PCX, TGA, DDS, PIC2, and Q4 decoder support, ImageMagick-compatible PCX/TGA pixel normalization, and converter/metadata regression coverage
- [0.1.0 release notes](docs/releases/0.1.0.md)
- [0.0.48 release notes](docs/releases/0.0.48.md)
- [0.0.47 release notes](docs/releases/0.0.47.md)
- [0.0.46 release notes](docs/releases/0.0.46.md)
- [0.0.45 release notes](docs/releases/0.0.45.md)
- [0.0.44 release notes](docs/releases/0.0.44.md)
- [0.0.43 release notes](docs/releases/0.0.43.md)
- [0.0.42 release notes](docs/releases/0.0.42.md)
- [0.0.41 release notes](docs/releases/0.0.41.md)
- [0.0.40 release notes](docs/releases/0.0.40.md)
- [0.0.39 release notes](docs/releases/0.0.39.md)
- [0.0.38 release notes](docs/releases/0.0.38.md)
- [0.0.37 release notes](docs/releases/0.0.37.md)
- [0.0.36 release notes](docs/releases/0.0.36.md)
- [0.0.35 release notes](docs/releases/0.0.35.md)
- [0.0.34 release notes](docs/releases/0.0.34.md)
- [0.0.33 release notes](docs/releases/0.0.33.md)

For subsequent releases, maintain the version-specific notes using the
[release maintenance guide](docs/RELEASING.md).

## License

MIT License (C) 2022-2026

## Author

MITH@mmk https://mith-mmk.github.io/
