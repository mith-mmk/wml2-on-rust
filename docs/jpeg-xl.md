# JPEG XL decoding

WML2 0.0.43 supports bounded integer still images and SDR RGB/Gray8/16
animation. Still-image support began in 0.0.38; original-profile RGB animation
and the 0.8 pixel decoder shipped in 0.0.42. Version 0.0.43 adds bounded XYB
RGB8/16 and Gray/Gray+alpha animation. See [release notes](releases/0.0.43.md),
the [animation contract](jpeg-xl-focused-animation.md), and
[SDR validation and ICC scope](jpeg-xl-sdr-validation.md). Historical measurements
below retain their original revision and environment; they are not new release
verification or a promise of full JPEG XL conformance.

The opt-in `jpeg-xl` feature uses **published `jxl = 0.8.0`** directly for
decoding (without `jxl 0.7.4` preflight; a minimal internal `BitReader` handles
header/extra-channel prefix inspection). Defaults are unchanged; JPEG XL
encoding is unavailable. Add `image-buffer-ex` for high-precision callback
output. No C library, image-rs, CMS, SIMD or thread pool is pulled into the
runtime by this feature.

```toml
wml2 = { version = "0.0.44", features = ["jpeg-xl", "image-buffer-ex"] }
```

```rust
use wml2::draw::{image_from_ex, PixelFormatEx, PrecisionConversion};
# let input = include_bytes!("../wml2/tests/fixtures/review/jxl-rgba12.jxl");
let image = image_from_ex(input, PixelFormatEx::Rgba12, PrecisionConversion::Exact)?;
assert_eq!(image.source_format(), Some(PixelFormatEx::Rgba12));
# Ok::<(), Box<dyn std::error::Error>>(())
```

See the [open-issue reconciliation](issue-inventory-20261114.md) for released support versus remaining umbrella-issue scope.

## Still-image profile and precision

- Bare `ff 0a` codestreams and containers with `jxlc` or ordered `jxlp` chunks.
  Every box, including trailing boxes, is length-checked before decoding.
- Integer **8,9,10,12,16-bit** Gray/RGB, optionally one integer alpha channel
  (straight, associated — unpremultiplied to straight RGBA via `AlphaMode::Unpremultiplied` — or subsampled with `dim_shift <= 3`), with independently supported 8/9/10/12/16-bit integer depth.
  Orientation is applied once by
  the decoder. RGB becomes RGBA with opaque alpha; GrayAlpha becomes RGBA.
- The EX source is native Gray8/12/16 or Rgba8/12/16, packed, with12/16-bit
  samples in little-endian u16 slots. Coded9/10-bit inputs are normalized into
  Gray16/Rgba16, with coded depth retained separately. Promotion is within one
  u16 unit of the independent reference and preserves recoverable source codes.
  Mixed colour/alpha depths use normalized Rgba16 for every channel, retaining
  the original colour and alpha depths separately; same-depth layouts stay as
  before. The common16-bit format prevents silently narrowing a deeper alpha.
  Transparent RGB and low bits survive
  lossless decoding. Neither EX nor ordinary decoding goes through RGBA8 first.
- Ordinary `image_from`/`image_decoder` return RGBA8. High-depth samples,
  including alpha, are explicitly rounded over the full normalized range:
  `floor((sample*255 + source_max/2)/source_max)`. Upstream U8 dithering is
  deliberately avoided by decoding at source precision before this step.
- EX storage conversion uses the existing `Exact`/`Round` policy. `Exact` can
  reject12→16 as well as16→8 because normalized integer ranges differ. The
  `high_precision` decoder setting controls intermediate arithmetic; it is not
  a promise that lossy input becomes lossless.

Explicitly rejected: float sources/HDR PQ or HLG/tone-mapping requests,
animation outside the separately documented bounded profile (no silent first-frame fallback),
float or unsupported alpha depths, `dim_shift > 3`, multiple/other extra channels,
forbidden compressed control/nested boxes and unsupported depths.
Supported embedded previews are [bounded and skipped](jpeg-xl-preview.md) while
returning the main image; `jpegxl::preview_from` and `preview_from_with_limits`
extract the embedded preview frame (returning `Ok(None)` when absent, never
substituting the main image). Progressive-output mode is not added; preview
entropy is not validated by main-only decoding.
Explicit Level5 and Level10 `jxll` boxes are accepted; dimensions, workspace and
the supported sample profile remain independently bounded. This does not promise
the entire Level10 profile. Native JPEG bitstream reconstruction is not implemented.

## Colour and source metadata

JPEG XL's own XYB→RGB reconstruction stays inside `jxl`. The existing ordinary
and EX APIs return reconstruction-coordinate samples with their output profile. With
`jpeg-xl,color-management`, `jpegxl::image_from_srgb` and
`image_from_srgb_with_limits` explicitly produce sRGB RGBA8 through the own
ICC engine, after16-bit reconstruction and before final rounding. They support
Gray→RGB with separate channel spans and exclude alpha. No tone mapping is added. **Output samples need not be in the source
profile**: XYB may use an sRGB fallback when the embedded profile cannot be
used directly. The adapter queries the output profile after setting the pixel
format, not before.

| Metadata key | Meaning |
| --- | --- |
| `ICC Profile` | Profile for the adapter's delivered callback samples, generated from simple signaling when needed; explicit EX storage conversion does not transform this profile |
| `JPEG XL Source ICC Profile` | Original embedded ICC bytes, or equivalent generated ICC for original simple signaling |
| `JPEG XL Reconstruction ICC Profile` | Actual pre-CMS reconstruction profile, retained by the explicit sRGB display API; may differ from the original embedded profile |
| `coded_width` / `coded_height` | Source canvas axes (`DataMap::UInt`), before native orientation |
| `output_width` / `output_height` | Delivered canvas axes after native orientation; no intrinsic resizing |
| `intrinsic_display_width` / `intrinsic_display_height` | Explicit intrinsic display axes after native orientation, present only if declared; display units, not allocated pixels |
| `JPEG XL Source Intrinsic Width` / `JPEG XL Source Intrinsic Height` | Original intrinsic axes (`DataMap::UInt`), present only if declared |
| `JPEG XL Source Header` | Original bit-aligned codestream-header prefix; last byte may also contain following bits; not a standalone file |
| `JPEG XL Source Box <index> <hex-type>` | Exact outer auxiliary payload bytes, including unknown types and duplicate types with distinct indexes; a `brob` value includes its underlying type and compressed stream |
| `JPEG XL Decoded Box <index> <hex-type>` | Bounded decompressed raw payload for a `brob` box, indexed by its underlying type; no recursive box parsing |
| `JPEG XL Source Alpha Bit Depth` | Original integer alpha depth, present for mixed-depth input (`DataMap::UInt`); source colour depth remains separate |
| `JPEG XL Source Alpha Associated` | `DataMap::Bool(true)` when the source alpha channel was associated (premultiplied) |
| `JPEG XL Source Alpha Dim Shift` | Source alpha subsampling shift (`DataMap::UInt`), present when `dim_shift > 0` |
| `JPEG XL Preview` | `DataMap::Bool(true)` on `ImageBuffer` returned by `preview_from` / `preview_from_with_limits` |
| `JPEG XL Source Bit Depth` / `JPEG XL Output Bit Depth` | Coded colour depth / declared delivered sample depth |

Gray replicated into RGBA gets a matching neutral-axis RGB profile for simple
Gray signaling. Ordinary RGBA decoding of an arbitrary Gray ICC is explicitly
rejected because assigning a matching RGB profile would require a CMS; native
EX Gray callback output can retain it. Subsequent EX storage conversion copies
samples without transforming the ICC; its source format still identifies Gray.
Metadata is delivered after pixels, matching existing static adapters. Source
orientation remains in the raw header; output dimensions/pixels are oriented.
Raw EXIF/XMP boxes are preserved as source bytes. The first valid supported
payload also supplies common `EXIF` (`exif` feature) / `XMP` metadata through
[bounded interpretation](jpeg-xl-metadata.md). Common EXIF Orientation is 1;
codestream orientation is authoritative and is never applied a second time.
ICC headers, tag extents and Gray/RGB channel identity are validated; ICC CICP
PQ/HLG is rejected. Arbitrary opaque ICC transfer curves are preserved, not
interpreted as an HDR rendering promise. There is no HDR tone mapping or
semantic classification of arbitrary ICC LUTs.

## Cooperative display cancellation

`image_from_srgb_with_limits_and_cancel(input, limits, &probe)` adds cancellation
without changing the existing sRGB, ordinary or EX entry points. The synchronous
`Fn() -> bool` probe runs on the decoding thread; return true to cancel. A UI can
capture a shared atomic flag. Keep the probe cheap and nonblocking. It need not
be `Send` or `Sync`; WML2 does not move it to another thread. Panics from the probe
are not caught.

```rust,ignore
let probe = || cancelled.load(std::sync::atomic::Ordering::Relaxed);
match wml2::jpegxl::image_from_srgb_with_limits_and_cancel(bytes, limits, &probe) {
    Ok(image) => publish(image),
    Err(error) if error.is::<wml2::jpegxl::DecodeCancelled>() => {},
    Err(error) => return Err(error),
}
```

The boxed public `DecodeCancelled` error distinguishes cancellation from decode
and resource-limit errors. Cancellation is latched once observed. A cancelled
call returns no `ImageBuffer`; all partial buffers and metadata remain private
and are dropped. There is a final check after private image population and before
return. As with any cooperative API, a caller publishing later must also check
its request generation/flag to handle cancellation after this final check.

The adapter checks before work, after bounded preflight, around codec stages,
between sample-copy/rounding chunks, before private image initialization, and
after population. The **published `jxl 0.8.0`** provides a fallible
`JxlParallelRunner`, rather than libjxl's cancellation API. The cancellable path
uses a sequential runner, overriding both `run` and `run_ordered` (the latter's
default implementation bypasses `run` for one thread). Checks occur before each
LF-group/smoothing/render task and after each task batch. Its own cancellation
error is translated back to `DecodeCancelled`; genuine codec errors are retained.
The legacy routes still select the original codec runner.

ICC processing checks before parsing, before each **256-pixel** conversion batch,
and after the last batch. Alpha is excluded exactly as in the existing route;
conversion still uses the actual reconstruction ICC profile, followed by the
same RGBA8 rounding, and retains source profiles and orientation metadata.

**Non-interruptible sections:** container assembly/preflight, allocations and
individual memory copies, serial codec parsing/global/entropy work, an individual
codec runner task, and ICC profile parsing/transform compilation. No bounded
cancellation latency or ability to interrupt every codec operation is promised.
The existing input/pixel/expanded-workspace/metadata/frame/animation limits and
JPEG XL hard caps still apply. An already-true probe wins before validating input;
otherwise an error encountered before the next checkpoint wins. Cancellation
does not relax or reclassify a previously encountered limit/decode error.

## Still images with JPEG reconstruction side data

An uncompressed outer `jbrd` box no longer prevents pixel decoding. Its payload
is retained under the existing indexed `JPEG XL Source Box <index> 6a627264`
Raw key, with the same aggregate metadata, box-count and workspace checks as
other auxiliary data. Before/between/after-codestream placement, duplicate boxes,
extended sizes and final zero-size boxes follow the existing container rules.
Duplicate payloads remain separately indexed rather than overwriting each other.

**Opaque retention is not JPEG reconstruction or payload validation.** The
payload may itself contain compressed reconstruction information; WML2 never
parses or decompresses it, uses it for pixels/ICC, or promises it can reproduce
a JPEG file. An empty or invalid opaque payload can accompany valid pixels.
The outer container envelope and pixel codestream must still be valid.
Metadata `brob` boxes now have a bounded strict-Brotli path; see
[compressed metadata](jpeg-xl-brob.md). A `brob`-wrapped `jbrd` is forbidden and
remains rejected: this does not add JPEG reconstruction.
Unknown auxiliary data is also retained as bounded Raw bytes without execution
or semantic interpretation. Native JPEG reconstruction APIs are not added.

This follows pixel-only behavior in [libjxl0.11.2](https://github.com/libjxl/libjxl/blob/v0.11.2/lib/jxl/decode.cc#L1842)
and the auxiliary-data path of the published `jxl0.7.4` parser.
The independent fixtures use official [conformance data pinned to b1d0f990](https://github.com/libjxl/conformance/tree/b1d0f990b03e57bf6d137c365cd5dc8b470b9191/testcases).

| Official case | Ordinary RGBA8 | Native EX | ICC and orientation |
| --- | --- | --- | --- |
| `bench_oriented_brg` | Supported | Rgba8 | Exact official RGB ICC; coded orientation5 applied once,606x500 output |
| `grayscale_jpeg` | Explicit Gray ICC/CMS refusal remains | Gray8 | Exact official Gray ICC;200x200 output |

Request native `PixelFormatEx::Gray8` for the Gray sample. Explicit EX storage
conversions do not perform CMS transforms; a request to copy Gray samples into
RGBA storage does not establish a matching RGB profile. The ordinary decoder's
existing CMS refusal is preserved rather than changing or discarding the ICC.

`generate_jpegxl_jbrd_fixtures.py` pins input hashes, fetches official ICC/float
reference objects by SHA-256, and obtains a second oracle from `djxl0.11.2`.
Native/ordinary tests compare every supported output pixel with both oracles
within2/255, plus exact ICC/Raw side data. Float references are quantized to the
declared integer8 domain; the unquantized float RMS bound is not an integer8
output requirement. The actual cloud maximum difference was1/255 for both cases.
Fixture oracles are zlib-compressed test data, unrelated to runtime `brob` support.
The WASM harness checks25 spatial probes per official image, full ICC/dimensions,
limit failures and the ordinary Gray refusal. Provenance, hashes and testing
permissions are in `wml2/tests/fixtures/review/jxl-jbrd-fixtures.json`.

## Limits and cancellation

Both entry points use `DecodeLimits` and the shared callback guard. Input,
canvas pixels/bytes, frame count, source/output metadata and callback forwarding
are checked independently. Abort stops later draws/metadata and terminates
once, including the ordinary RGBA8 path. Malformed/truncated container envelopes
and pixel codestreams are rejected before initialization; opaque auxiliary payloads
are retained without semantic validation. There is no partial-image success.

Additional fixed profile caps: 64 MiB input (`MAX_INPUT`), 64 KiB header prefix
(`MAX_HEADER`), 4 Mi preview pixels (`MAX_PREVIEW_PIXELS`), and auxiliary metadata
insertion before box index 1025. Main-image pixel counts are governed by
`DecodeLimits.pixels` (there is no hardcoded 4 Mi main-pixel cap). The
conservative workspace estimate includes input assembly, 128 bytes per main
pixel, 1 MiB header workspace, and retained metadata/ICC storage. `sample_limit`
on `jxl 0.8.0` is derived from `DecodeLimits.expanded_bytes` so internal layers
larger than the output canvas remain decodable while staying bounded. Caller
`unlimited()` does not disable fixed caps.

For embedded ICC, `Event::BasicInfo` and `embedded_color_profile()` validate the
profile envelope and check `metadata_bytes` (including a 16 KiB allowance and 2x
retained profile budget) before pixel decoding and callback initialization.

## Historical still-image verification

`wml2-test/scripts/generate_jpegxl_fixtures.py` and
`jpegxl_fixture_encoder.c` use **libjxl0.11.2**, independently of WML2/jxl-rs.
Lossless expected values are deterministic original sample bytes, including
alpha0/1/mid/max and nonzero RGB under alpha0. Twelve Gray/GrayAlpha/RGB/RGBA depth
combinations also have `djxl` oracle output. A LittleCMS2 Gray gamma2 profile
checks native Gray ICC retention and explicit RGBA-expansion refusal. Fixture
regeneration requires Pillow and a system LittleCMS2 library. Hashes/provenance are in
`wml2/tests/fixtures/review/jxl-fixtures.json`.

Lossy checks use at most2 output units at8-bit and32 at16-bit against `djxl`.
The ICC/XYB comparison explicitly requests the same sRGB output profile in
`djxl`; comparing its source-profile output to sRGB samples would be invalid.
Other tests cover source/output ICC identity, orientation, EX precision,
containers/chunks/metadata, unsupported inputs, truncations, limits and Abort.

```console
cargo test -p wml2 --locked --no-default-features --features jpeg-xl,image-buffer-ex --test jpeg_xl
cargo test -p wml2 --locked --no-default-features --test jpeg_xl
python3 wml2-test/scripts/generate_jpegxl_fixtures.py --tools /path/to/libjxl/usr --work .test-jxl-fixtures
```

The original fixtures and validation used published `jxl 0.7.4`.
[Focused integration](jpeg-xl-focused-integration.md) records the later 0.8
migration, event API, parser-only compatibility dependency and measured tradeoffs.
Do not use the old typestate API description as a guide to the current decoder.

## Historical validation snapshot

See [machine-readable results](jpeg-xl-validation.json) for commands, source
hashes, local results, measured allocations and the actual WASM artifact hash.
The portable helper runs55 cases in Node without host imports:

```console
python3 wml2-test/scripts/verify_jpegxl_wasm.py --output .test-jxl-wasm
```

Independent read-only review findings were fixed before the final checks.
Clippy is run in the same warning mode as repository CI: existing unrelated
warnings remain; the JPEG XL implementation/tests introduce none. Windows and
macOS execution, browser UI integration, general ICC/HDR rendering, SIMD and
threaded decoding are not covered by this local validation.

## Current CI coverage

The shared `checks` workflow also runs dedicated JPEG XL jobs on Windows and
macOS, with ordinary, EX and disabled-feature tests. Windows additionally
executes those contracts as32-bit MSVC binaries. These dedicated jobs do not
wait for the slower existing JPEG2000/TIFF platform regressions.

The WASM compile job executes the committed Node harness and uploads its report.
The number of cases has grown since the original 55-case snapshot. A
feature-contract job checks the expected mutually exclusive IDCT failure for
`--all-features`, then checks all targets with only one IDCT enabled.

Checks run for pull requests and main pushes, plus manual/reusable invocations.
The tag-triggered release workflow invokes the shared checks at the tag commit.
An arbitrary feature-branch push without a PR does not trigger those checks.
See [CI selection](ci-selection.md). For a revision's actual result use its
Actions run and exact commit SHA; historical snapshots are not current CI passes.

## Historical review and local-corpus evidence

The October18 independent still-image review found and fixed rejection of a
valid explicit Level5 container. Its regression fails on revision
`4467931cceb30071d4d77891aed10e808650b7da` and passes with the fix. Both levels
are checked with `jxlc`/`jxlp`, ordinary/native pixels, ordering and limits.
Seven additional independently generated RGB/Gray/RGBA and thin-canvas inputs
matched original samples;2,100 deterministic corruption/truncation probes did
not panic. The subsequent read-only diff review checked fixture hashes, sample
formulas, Gray gamma2 identity and the EX/ordinary regression suites. These
finite probes do not establish general decoder correctness.

The local Windows owner is responsible for real display testing against the
25-file corpus at `D:\data\samples\images\jxl\wml2_static_selection_20261018`
and its `manifest.json`. The earlier local report identified `jbrd` refusals for
the two official cases above at revision1b8007c; a local rerun of this patch is
pending. The local collection/manifest is unavailable in the cloud; official
copies were obtained independently. Hosted CI and cloud image checks are separate.
The [hosted56-job success for revision1b8007c](https://github.com/mith-mmk/wml2-on-rust/actions/runs/39112081722)
is prior evidence, not a result for this patch. Normal pushes run existing CI automatically;
no separate Windows execution or workflow dispatch is needed for this review.

The preceding October review describes that checkpoint only. Since then,
0.0.41 added bounded compressed metadata, intrinsic dimensions and mixed-depth
straight alpha; 0.0.42 added the focused 0.8 migration and bounded animation.
The still-image tests now cover all eight orientation values. Current remaining
limits include fixed resource caps, arbitrary Gray ICC expansion without a CMS,
float/HDR output or tone mapping, preview extraction, resumable/provisional
output, associated/subsampled alpha, general extra channels, original JPEG
reconstruction and JPEG XL encoding. XYB and SDR Gray animation are added in
0.0.43; they were not part of 0.0.42.

## Output orientation contract

`orientation_applied` is a format-independent metadata key whose value is `DataMap::Bool`. `true` means the output pixels already include the source orientation; consumers must not apply source EXIF or other source orientation again. `false` means this marker does not suppress the consumer's existing orientation handling. An absent key likewise retains the legacy behavior. A value of another type is invalid; consumers should treat it as absent rather than infer a boolean. This affects automatic orientation only, not user-requested rotation.

JPEG XL sets the marker to `true` and stores the original coded 1–8 value separately as `JPEG XL Source Orientation` (`DataMap::UInt`), alongside the raw source header. That original value describes the input, not a remaining transform on the delivered pixels. The current jxl 0.8 decoder applies the coded transform to its output; WML2 cross-checks the resulting dimensions against its bounded preflight. The eight fixture tests check pixels against independent references so a change to that behavior is detected. Other formats do not acquire this marker merely because it is absent; their existing metadata and consumer behavior remain unchanged.


## Intrinsic display dimensions and information query

An explicit intrinsic size is retained as metadata and does not resample pixels.
All eight native orientations keep the existing ordinary/EX/CMS behavior.
`wml2::image_info` can obtain coded, oriented output and optional intrinsic
geometry without pixel/profile expansion. Its JPEG XL route intentionally leaves
encoded sample/color/alpha fields unknown and stops before those descriptions.
See [the dimension contract and bounded-prefix limitations](jpeg-xl-intrinsic.md).

## Mixed-depth straight alpha

One full-resolution straight alpha channel can independently use integer
8/9/10/12/16-bit depth with the existing supported Gray/RGB colour depths.
Mixed-depth native EX output is normalized Rgba16; Exact requests for narrower
formats reject, while Round applies the existing conversion to every channel.
Ordinary/CMS output remains deterministic RGBA8, with alpha excluded from ICC
conversion. `animation_bytes` admits the common8-byte-per-pixel native working
canvas before codec work, even for ordinary output. Existing same-depth/native
Gray layouts and refusal of associated/subsampled/general extra planes remain.
See [the bounded subset, independent oracles and upstream evaluation](jpeg-xl-alpha.md).

## Bounded animation in 0.0.43

Common/EX callbacks and explicit sRGB APIs accept coalesced RGB8/16 animations
(original-profile or XYB) and SDR Gray/Gray+alpha8/16, with optional matching
straight full-resolution alpha. Version 0.0.42 introduced the original-profile
RGB subset; 0.0.43 extends it to XYB and Gray.
Every displayed frame is a complete oriented canvas; crop/reference/blend work
is done by the codec. Loop count zero means indefinite repetition, and the
poster is the first frame rather than an extra delay.

Callbacks require waits exactly representable as integer milliseconds. The
native `animation_rgba16_from_with_limits_and_cancel` API preserves rational
ticks without inventing rounding or playback policy. `ImageBufferEx::animation()`
returns immutable frames; animated state is refused by static picking/encoding
and conversion APIs rather than silently dropping frames.

Pixel decode, final input validation, CMS and output preparation complete before
callback initialization. Callback Abort/error behavior remains explicit and
owned-output failure/cancellation returns no partial image. Existing resource
limits and the 64-internal-layer bound remain. Preview-bearing animation,
timecodes, HDR/float/tone mapping, arbitrary Gray reconstruction ICC expansion,
associated/subsampled or mixed-depth animation alpha and general extra channels
remain unsupported. See the
[full animation contract and historical validation](jpeg-xl-focused-animation.md).
