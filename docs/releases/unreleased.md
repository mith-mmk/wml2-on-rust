# Unreleased (0.1.0)

## Breaking / Public API Cleanup
- Renamed `DataMap::*Allay` variants to `DataMap::*Array` (`UIntArray`, `SIntArray`, `FloatArray`) and added `#[non_exhaustive]` to public enums.
- Replaced the opt-out `noretoro` feature with opt-in `retro` (retro codecs are disabled by default), lowercased `SJIS` to `sjis`, and removed explicit embedded-format bridge features (`bmp-jpeg`, `bmp-png`, `tiff-jpeg`, `ico-bmp`, `ico-png`), deriving bridges automatically from enabled format features.
- Decoupled `exif` from `pub mod tiff` (EXIF parsing no longer exposes or requires the `tiff` codec module).
- Removed `avif` / `avifenc` git submodules; dependencies are resolved cleanly via crates.io.

## JPEG XL
- Dropped the duplicate `jxl 0.7.4` (`jxl_preflight`) dependency and simplified `jpegxl` / `jpegxl_animation` to a single `jxl 0.8.0` wrapper with a minimal internal `BitReader` for header prefix inspection (#125).
- Removed the hardcoded `MAX_PIXELS = 4 * 1024 * 1024` limit on main images; `DecodeLimits` now governs main-image pixel admission (#37, #125).
- Added `wml2::jpegxl::preview_from` and `wml2::jpegxl::preview_from_with_limits` for embedded preview extraction (#44, #126).
- Added Stage 1 alpha support for associated (premultiplied, unpremultiplied to straight RGBA) and subsampled (`dim_shift <= 3`) integer alpha channels (#42, #126).
