[![crates.io](https://img.shields.io/crates/v/wml2)](https://crates.io/crates/wml2) ![license](https://img.shields.io/crates/l/wml2)
[英語](./README.md)

> [!NOTE]
> WML2Viewerはリポジトリごと移転しました [WML2Viwer](https://github.com/mith-mmk/wml2viewer)

# WML2 - Web graphic Multi format Library To Rust

`wml2` は callback ベースの画像 I/O ライブラリです。

- メモリ上で画像を decode / encode
- 組み込みの RGBA `ImageBuffer` と独自 callback の両方に対応
- 静止画に加えて、一部のアニメーション / マルチページ形式にも対応
- 非 WASM ターゲットではファイル I/O helper も利用可能

ファイル変換は同一ディレクトリの一時ファイルから出力を確定し、通常の符号化・書込み失敗時に既存出力を保持します。
デコード入口には変更可能な資源上限があります。大きい信頼済み画像には
`image_from_with_limits` / `image_decoder_with_limits` と `DecodeLimits` を使用できます。
`FrameTransform` はコンパイル済みICC変換を再利用し、有効精度・alpha・timingを保持します。
ネイティブAVIFの精度縮小は明示指定し、ImageBufferのWebPアニメーション符号化ではフレーム画素を借用します。
既定上限とAPIの適用範囲は[実装・互換性記録](docs/review-plan-progress.md)、
性能とトレードオフは[測定結果](docs/review-performance.md)を参照してください。

エラー文字列を照合する代わりに `ImgError::kind()` / `Error::source()` を利用できます。
`image_load_with_warnings` / `image_from_with_limits_and_warnings` は回復可能な警告を保持し、
`ImgWarnings::iter()` で個別に列挙できます。既存APIは変更しません。
共通上限エラーの型付き原因と、codecごとの分類・警告取得範囲は
[エラーと警告の契約](docs/diagnostics.md)を参照してください。

## 実装例

`wml2-test/examples` を参照してください。

### BMP へ変換する例

```console
$ cargo run -p wml2-test --example to_bmp --release -- <inputfile> <output_dir>
```

### メタデータ表示の例

```console
$ cargo run -p wml2-test --example metadata --release -- <inputfile>
```

### converter の例

```console
$ cargo run -p wml2-test --example converter -- <inputfiles...> -o <output_dir> [-f gif|png|jpeg|bmp|tiff|webp] [-q <quality>] [-z <0-9>] [-c <none|lzw|lzw_msb|lzw_lsb|deflate|jpeg|lossy|lossless>] [--bigtiff] [--predictor none|horizontal] [--exif copy] [--split]
```

## サポートフォーマット

| フォーマット | enc | dec | 備考                                                                                                                |
| ------------ | --- | --- | ------------------------------------------------------------------------------------------------------------------- |
| BMP          | O   | O   | encoder は無圧縮 BMP を出力                                                                                         |
| JPEG         | O   | O   | encoder は baseline のみ、decoder は baseline と Huffman progressive に対応                                         |
| GIF          | O   | O   | パレット/LZW encoder、animation 対応                                                                                |
| ICO          | x   | O   | BMP/PNG 内包の icon image を decode                                                                                 |
| PNG          | O   | O   | PNG/APNG 対応、encoder は RGBA truecolor を出力                                                                     |
| TIFF         | O   | O   | encode: none/LZW/Deflate/JPEG(new)、decode: none/LZW/PackBits/JPEG(new)/Adobe Deflate/CCITT Huffman RLE/CCITT Group 3/4 Fax |
| TGA | O | O | `tga`: raw/RLE true-color / grayscale / exact indexedのencode、旧2/4-way interleaveのdecode |
| PCX | O | O | `pcx`: RGB / exact indexedのencode、旧palette / multi-planeのdecode |
| DDS | O | O | `dds`: BGRA8のencode、非圧縮 / BC1–5 / BC7のdecode（単一2Dの先頭mip） |
| PIC2         | x   | O   | `pic2` feature。block-based形式をdecode                                                              |
| Q4 | x | O | `q4`: 保持色run修正済みのQ4/XLD4 raster decode |
| WEBP         | O   | O   | Pure Rust の静止画/アニメーション decoder と静止画/アニメーション encoder、lossless/lossy 出力に対応                |
| AVIF         | O   | O   | `avif` は decoder、`avifenc` は独立 `avifenc-rust` による encoder                                                     |
| JPEG XL | x | O | 任意 `jpeg-xl` (`jxl 0.8.0`)。整数 8/9/10/12/16bit 静止画（straight/associated/subsampled alpha、`DecodeLimits` ベースの画素上限）、`preview_from` 埋め込みプレビュー取得、制限付き RGB/Gray8/16 animation、EX 高精度出力。[対応範囲と制限](docs/jpeg-xl.md) |
| JPEG2000 | x | O | 非既定の `jpeg2000`。1–8bit Gray/RGB/alpha、5/3・9/7・HTJ2KのJ2K/JP2。[対応範囲と検証](docs/jpeg2000.md) |
| PSD          | x   | O   | 既定で無効の `psd` feature。Pure RustでPSD v1の統合画像と基本ラスターレイヤーをdecode                                |
| MAG          | x   | O   | 日本の旧画像形式。`retro`（または `mag`）で有効化                                                                   |
| MAKI         | x   | O   | 日本の旧画像形式。`retro`（または `maki`）で有効化                                                                  |
| PI           | x   | O   | 日本の旧画像形式。`retro`（または `pi`）で有効化                                                                    |
| PIC          | x   | O   | 日本の旧画像形式。`retro`（または `pic`）で有効化                                                                   |
| VSP/DAT      | x   | O   | 日本の旧画像形式/コンテナ。`retro`（または `vsp`）で有効化                                                          |
| PCD          | x   | O   | Photo CD base4 decode。`retro`（または `pcd`）で有効化                                                              |

retro decoderの画素互換は、可能な範囲でImageMagickに合わせています。単一planeの
1-bit PCXはbinaryの白黒へ変換し、bit 0を白、bit 1を黒とします。TGAの5-bit色値は
`floor(value * 255 / 31)`で8-bit化し、alphaが0のTGA画素はRGBも0へ正規化します。
一方、未使用color mapを持つtrue-color TGAは、ImageMagickが拒否する
`b5-unused-cmap.tga`を含め、WML2では引き続き受け入れます。

## TGA / PCX / DDS / Q4 の任意機能

これらの任意codecは既定では有効になりません。

```toml
[dependencies]
wml2 = { version = "0.1.0", features = ["tga", "pcx", "dds", "q4"] }
```

TGA encoder: `color_type = Ascii("truecolor"|"grayscale"|"indexed")` defaults to truecolor; `compression = Ascii("none"|"rle")` defaults to RLE. Truecolor `depth = UInt(24|32)` defaults to32; 24 explicitly discards alpha. Grayscale depth8/16 defaults to16, requires equal RGB channels, and depth8 rejects nonopaque pixels. Indexed depth8 uses at most256 exact colors, with `palette_depth = UInt(24|32)` default32; palette24 rejects nonopaque pixels. No implicit luminance conversion or quantization occurs. 16-bit index encoding is deferred because common external decoders disagree. Straight alpha and transparent RGB are retained on wire; existing zero-alpha decode normalization remains. Output is top-left with row-bounded packets. TGA 2.0 extension alpha types0/1 ignore stored alpha, type3 uses straight alpha, and type4 converts premultiplied samples to straight RGBA8 using nearest rounding and saturation. Type2 (undefined alpha that must be retained) and reserved types are explicitly unsupported because RGBA8 cannot preserve unused attribute bits independently of alpha. Explicit useful alpha must agree with the header/storage. Without an extension, legacy alpha behavior is retained. Pixel reads stop before the v2 footer and referenced ancillary areas; invalid offsets and truncated metadata are rejected. Other extension metadata and Huffman image types32/33 remain unsupported.

PCX encoding uses version-5 RGB (`color_type = Ascii("rgb")`, default) or exact indexed output (`color_type = Ascii("indexed")`, at most 256 RGB colors). Both use row-local RLE and even scanline padding. Indexed output never quantizes colors and rejects more than 256 colors. Nonopaque RGBA8 input is rejected by default; `alpha = DataMap::Ascii("discard")` explicitly discards alpha. Low-bit layouts requiring more than the header’s 16 palette colors are rejected. Encoded size, including the 128-byte header, RLE expansion and indexed palette footer, is checked incrementally against the active expanded-byte limit. The decoder uses the default EGA palette for version0/3 low-bit color images without palette information. For old version0/2/3 packed 2-bit single-plane images, it interprets the CGA background/P/I fields; the C=1 monochrome setting is explicitly unsupported because its RGB reconstruction is ambiguous. Version4/5 packed images use the RGB header palette. Existing single-plane 1-bit white/black behavior remains unchanged. Unknown versions are rejected. PCX header detection precedes broad TGA/VSP heuristics so old files reach the PCX decoder.

DDS encoding preserves straight RGBA8 in uncompressed BGRA8 storage (one 2D image, no mipmaps). Legacy cubemap/volume decoding is explicitly rejected. DX10 BC7 (DXGI 98/99) decoding supports all eight modes, including partitioned modes and fixup anchors. The sRGB variant retains encoded channel values without an implicit transfer conversion. DX10 alpha modes0/1 retain straight interpretation, mode2 is unpremultiplied, and mode3 forces opaque alpha. Custom/reserved alpha modes are rejected. BC6H, texture arrays and additional surface selection remain unsupported. Encoded DDS size is checked against the active expanded-byte limit.

TGA/PCX/DDS remaining decoder gaps and optional extensions: [codec status](docs/codec-status.md).

Q4/XLD4は`ifxld4.spi`の解析で確認した保持色runを使って復号し、従来の横帯を修正しました。
28画像でRECOIL 6.4.5とRGB全画素が一致しています。詳細は[Q4検証記録](docs/q4-status.md)を参照してください。

## Feature

- `default`: 標準の decoder/encoder、EXIF/C2PA対応、`idct_llm` を有効化。`psd`、`jpeg2000`、`jpeg-xl`、`avif`、`avifenc`、`retro` 群は含まない
- フォーマット feature: `bmp`, `gif`, `ico`, `jpeg`, `png`, `tiff`, `tga`, `pcx`, `dds`, `pic2`, `q4`, `webp`, `psd`, `jpeg2000`, `jpeg-xl`, `avif`, `avifenc`, `mag`, `maki`, `pcd`, `pi`, `pic`, `vsp`
- `psd`: Pure RustのPSD v1 decoder。8/16-bit RGB・Grayscale・CMYKと8-bit Indexedに対応し、統合画像とレイヤーチャンネルのRaw、PackBits RLE、ZIP、ZIP predictionをdecode
- `avif`: `avif-rust` による AVIF decoder、`avifenc`: 公開registry crate `avifenc-rust 0.1.2` による AVIF encoder
- `high-bit-depth`: 追加型のU8/U16/F32 bufferとnative metadata API。ICCには依存しない
- `image-buffer-ex`: 非既定のGray/RGBA8/12/16bit byte格納・明示的変換・callback受け口。`high-bit-depth`とは独立
- `color-management`: `high-bit-depth`に依存し、`icc-profile`によるGray/RGB明示ICC変換を追加
- metadata feature: `exif`
- JPEG IDCT feature: `idct_llm` (default), `idct_aan`, `idct_slower` のいずれか 1 つを選択
- JPEG encoder 用 toggle: `fdct_slower`
- その他の toggle: `multithread`, `sjis`, `retro`
- `retro`: `MAG`, `MAKI`, `PCD`, `PI`, `PIC`, `VSP/DAT`, `TGA`, `PCX`, `DDS`, `PIC2`, `Q4` の旧形式codecをまとめて有効化するオプトイン feature（既定は無効）
- `c2pa`: PNG と JPEG のメタデータ内の C2PA manifest store の解析を有効化

## ImageBufferEx

[Callback 実装仕様と動くサンプル](docs/image-buffer-ex-callbacks.md)に、入力宣言・
保存形式・エンコーダ出力要求の分離、ICC metadata の後処理、Exact／Round と
失敗時の契約をまとめています。

[AVIF/avifenc の EX adapter](docs/image-buffer-ex-avif.md)は、静止画の RGBA16LE
入力宣言と、callback が明示した8/12bit出力を接続します。RGBA16保存からの
減精度は Exact／Round を選択し、ICC と表示色変換は利用者側で処理します。
既存 RGBA8 API と native YUV／10bit API は維持します。

0.0.37では非既定の`image-buffer-ex`でGray/RGBA8・12・16bitを精度を保って格納します。
source・storage・picker outputを別々に宣言し、8bit化はExact／Roundを明示して実行します。
単一pixelの借用参照、静止画の旧ImageBufferからの検査付き所有権移譲、
高精度格納を維持した旧encoder用の借用adapterに対応します。
既存のPNG/TIFF EX経路とhighresのpixel-only連携を再利用し、
0.0.42では制限付きJPEG XL animationをEXで受け取れます。YUV・HDR・animation encodeは非対応です。JPEG2000の12/16bitは下記の明示EX経路で扱います。
[現行仕様と検証](docs/image-buffer-ex.md)を参照してください。AVIF依存は公開registryの各0.1.2で、共通bufferのsourceを統一しています。公開再エクスポート型を直接共有する利用側は、依存の版とsourceを揃えてください。**AVISは未保証**です。

## JPEG2000 のデコード

0.0.36から非既定の `jpeg2000` feature でPure Rust decoderを有効にできます。

```toml
wml2 = { version = "0.1.0", features = ["jpeg2000"] }
```

符号付き・符号なし1–8bitのGray/RGB、alpha、palette、sYCCをRGBA8へ変換します。
可逆5/3・非可逆9/7、複数品質レイヤー、Part 1の全5進行順、precinct、
subsampling、ROI、HTJ2KのHTONLYブロックに対応します。ICCは引き続き非対応です。
[対応範囲と検証記録](docs/jpeg2000.md)に寸法・符号化・資源上限と再現手順をまとめています。
有効時に `ImageFormat::Jpeg2000` を追加し、無効時の形式検出と既存enumは維持します。

0.0.37では`jpeg2000,image-buffer-ex`で、符号なし・同一精度のGray/RGB/明示straight
RGBA12/16をLEのnative sampleで復号できます。
[高ビット深度の対応範囲](docs/jpeg2000-ex-97.md)、
[所有権移譲とメモリ](docs/jpeg2000-ex-memory.md)、
[ネイティブ解像度縮小](docs/jpeg2000-reduced.md)を参照してください。
3つの明示的な`*_with_reduction` APIでDWT解像度を省略し、既存APIと縮小値0は
全解像度を維持します。捨てる高解像度entropyは完全検証せず、全入力とcanvasを
保持します。資源上限は論理的な見積もりでRSS上限ではありません。

## JPEG XL のデコード

非既定の `jpeg-xl` featureで整数の静止画と制限付きanimationを復号できます。
復号には公開 `jxl = 0.8.0` を単独で使い（`jxl = 0.7.4` 事前解析は廃止）、
静止画では straight alpha に加えて associated alpha（straight RGBA への unpremultiply）と
subsampled alpha（`dim_shift <= 3`）にも対応します。
埋め込みプレビューは `jpegxl::preview_from` / `preview_from_with_limits` で取得できます。
本画像の画素数上限は固定の 4M 制限を撤廃し、`DecodeLimits` で制御します。
`image-buffer-ex` で高精度出力、`color-management` で明示的なsRGB変換を有効にできます。

通常callbackとImageBufferExは合成済みの全canvas frameを返します。
callbackは整数ミリ秒で正確に表せる待ち時間だけを扱い、native RGBA16 APIは分数tickを保持します。
任意のGray reconstruction ICCのRGB展開、animationのpreview/timecode、HDR、
一般extra channel、JPEG XL encodeは対象外です。大画像を含む資源上限は維持します。
[現行ガイド](docs/jpeg-xl.md)、[animation契約](docs/jpeg-xl-focused-animation.md)、
[0.0.43リリースノート](docs/releases/0.0.43.md)を参照してください。

## PSD decode

`psd` featureはdefault featureに含まれないため、明示的に有効化します。

```toml
[dependencies]
wml2 = { version = "0.0.48", features = ["psd"] }
```

対応データはRGBA8へ変換します。16-bit値は丸めて8-bitへ縮小します。統合画像では
基底色チャンネルを超える最初のチャンネルをalphaとして使い、レイヤーではchannel
ID `-1`をalphaとして使った後、不透明度を乗算します。Indexedは8-bit・256色
paletteのみ対応します。CMYKはdevice CMYK近似で変換し、埋め込みICC profileは
変換には適用せずメタデータへ保持します。

統合画像は`ImageBuffer::buffer`へ格納します。必要な色チャンネルを持つ画素付き
ラスターレイヤーはPSDの記録順で`ImageBuffer::animation`へ格納します。各レイヤーは
符号付き矩形座標を保持し、delay 0・disposeなしです。非表示レイヤーも画素を保持し、
RGBAのalphaにはレイヤー不透明度が反映済みです。レイヤー名はPascal名よりUnicode
`luni`名を優先します。

PSDメタデータには`Format`、`width`、`height`、`channels`、
`bits per channel`、`color mode`、統合画像の`compression`を格納します。
Image Resourceから`ICC Profile`、`XMP`（UTF-8でなければ`XMP Raw`）、
`EXIF Raw`も抽出します。ラスターレイヤーを1件以上格納した場合、擬似レイヤー契約で
次のキーを使用します。

- `wml2.psd.layer_model = "animation"`
- `wml2.psd.layer_record_count`: PSD内の全レイヤーレコード数
- `wml2.psd.layer_count`: `animation`へ実際に格納したラスターレイヤー数
- `wml2.psd.layer.{i}.source_index|name|visible|opacity|blend_mode`

markerにより通常のanimationと区別するため、PSDを格納した`ImageBuffer`をGIF、
APNG、WebPなどへencodeするときは擬似レイヤーをanimation transportへ渡さず、
統合画像だけを書き出します。独自callbackの呼び出し順は
`set_metadata -> init -> composite draw -> layer next/draw... -> terminate`です。
`Abort`を返した場合は正常に早期終了し、以降のcallbackと`terminate`を呼びません。

PSB、1/32-bit、Lab、Multichannelは未対応として拒否します。マスク、clipping、
効果、調整内容、グループは境界を検証して読み飛ばし、描画しません。統合画像が
欠落または破損している場合はfail closedとし、レイヤーから近似合成しません。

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

## エンコードと変換オプション

`draw::image_to()` は `ImageBuffer` を直接 `Vec<u8>` に encode します。

`draw::convert()` は出力拡張子から encoder を選択します。
対応拡張子は `.gif`, `.png`, `.apng`, `.jpg`, `.jpeg`, `.bmp`, `.tif`, `.tiff`, `.webp`, `.avif` です。

`EncodeOptions::options` / `draw::convert(..., options)` で使える主なキー:

- JPEG: `quality`
- TIFF: `compression = none|lzw|lzw_msb|lzw_lsb|deflate|jpeg`
- TIFF で `compression=jpeg`: `quality`
- WebP: `optimize` (`0..=9`)
- WebP lossy: `quality`
- AVIF: `avifenc` feature 有効時に `quality` / `qcolor` / `qalpha` / `speed` / `lossless`
- WebP low-level encoder: `LossyEncodingConfig.method` (`0..=6`) と
  `LosslessEncodingConfig.z_level` (`0..=9`)
- PNG/JPEG/TIFF/WebP: `exif`
  - `DataMap::Raw` で生 EXIF バイト列
  - `DataMap::Exif` で TIFF 形式の EXIF
  - `DataMap::Ascii("copy".to_string())` で `convert()` 時に入力 EXIF をコピー

`wml2-test/examples/converter` の主なオプション:

- `-q`: JPEG quality、WebP lossy quality、または TIFF JPEG quality
- `-z`: WebP optimize level
- `-c`: TIFF compression または WebP `lossy|lossless`
- `--exif copy`: PNG/JPEG/TIFF/WebP 出力へ入力 EXIF をコピー
- `--split`: GIF/PNG/TIFF/WebP の animation / multi-frame を分割出力

## TIFF 圧縮

encode 対応:

- 無圧縮
- LZW
- Deflate
- JPEG (new-style TIFF JPEG, RGB のみ)

decode 対応:

- 無圧縮
- LZW
- PackBits
- JPEG (new-style TIFF JPEG)
- Deflate (8 / 32946)
- CCITT Huffman RLE
- CCITT Group 3 Fax
- CCITT Group 4 Fax

Classic TIFF / BigTIFF の両エンディアン、strip/tile、複数IFDに対応します。
`high-bit-depth` 有効時は `highres::tiff::decode_native()` で符号なし16-bitの
Gray/RGB/RGBAを元精度で取得できます。従来APIの出力はRGBA8のままです。
Device CMYKはKを含む基本近似で表示し、ICCとorientationはメタデータに保持します。

TIFF出力には `predictor = none|horizontal` と `bigtiff = DataMap::UInt(1)` を
明示指定できます。converterでは `--predictor` / `--bigtiff` を使います。
対応範囲と使用例は [TIFF拡張](docs/tiff-extend.md) を参照してください。

## 基本的な decode

メモリ上の画像をそのまま decode するなら `draw::image_load()`、
ネイティブ環境でファイルから読むなら `draw::image_from_file()` を使います。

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

独自の `DrawCallback` を使いたい場合は `draw::image_loader()` または
`draw::image_reader()` を使います。

`ImageBuffer` は `DrawCallback` を実装しており、decoder から次を受け取れます。

- `init`: canvas 初期化
- `draw`: RGBA 矩形の書き込み
- `next`: animation / multi-image の切り替え情報 (`NextOptions`)
- `terminate`: decode 終了処理
- `verbose`: decoder 固有の debug 出力
- `set_metadata`: decode 済み metadata

## 基本的な encode

`ImageBuffer` を encode するだけなら `draw::image_to()`、
独自の `PickCallback` を使うなら `draw::image_encoder()` /
`draw::image_writer()` を使います。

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

`ImageBuffer` は `PickCallback` も実装しており、encoder から次が呼ばれます。

- `encode_start`
- `encode_pick`
- `encode_end`
- `metadata`

WebP encoder を直接制御する場合は、0.3.0 形式の Config API を使います。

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

旧 `LossyEncodingOptions` / `LosslessEncodingOptions` と
`*_with_options` 関数も互換 wrapper として利用できます。

## Metadata

metadata は `HashMap<String, DataMap>` で表現されます。

- `metadata::exif` で TIFF 形式の EXIF/GPS タグを parse / serialize / edit できます。
- `c2pa` feature が有効な場合、PNG `caBX` と JPEG APP11 の C2PA manifest store は `"C2PA"` の `DataMap::JSON` と `"C2PA Raw"` の生バイト列として出力します。署名・証明書検証は上位の C2PA validator に任せます。`metadata::c2pa::c2pa_to_text()` は claim generator 名と actions だけを残し、bytes/base64/hash/signature を省いた簡易表示を返します。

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

## テストサンプル

- テストデータは権利上の問題が生じるため、リポジトリには含まれていません。適切なサンプルを用意してください
- 統合テストでは `sample.mki`, `sample.pi`, `sample.pic`, `sample.dat` などの汎用名を使います
- 元の sample 名は公開テストコードでは直接参照しません
- 外部 sample のパスは `wml2/tests/test_samples.txt` に設定できます
- `wml2/tests/test_samples.txt` は `.gitignore` 対象で、雛形は `wml2/tests/test_samples.example.txt` です
- `wm2/tests/error_samples.rs` はエラー処理テスト用のファイルを置いたフォルダを指定した環境変数 `WML2_ERROR_SAMPLES_DIR` を指定していることを前提としています .env ファイルなどで設定してください
- C2PA/EXIF のローカル sample は `WML2_C2PA_EXIF_SAMPLES_DIR` または `.test/c2pa+exif` が存在する場合に読みます。ディレクトリが無い場合、該当テストは skip します

## debug flag

### JPEG

- `0x01`: basic header
- `0x02`: Huffman table
- `0x04`: extracted Huffman table
- `0x08`: quantization table
- `0x10`: EXIF
- `0x20`: ICC profile header
- `0x40`: ICC profile detail
- `0x60`: ICC profile all

## 更新履歴

- `0.0.1`: baseline JPEG
- `0.0.2`: BMP OS/2 / Windows RGB/RLE4/RLE8/bit fields、baseline JPEG
- `0.0.3`: GIF decoder
- `0.0.4`: error message 更新
- `0.0.5`: reader と error propagation の変更
- `0.0.6`: RST marker read bug fix
- `0.0.7`: PNG decoder
- `0.0.8`: pipelined JPEG、BMP saver、animation GIF 周辺
- `0.0.9`: PNG saver
- `0.0.10`: progressive JPEG fix
- `0.0.11`: TIFF Group 3/4 Fax と multipage TIFF decode 改善
- `0.0.12`: encode option 変更
- `0.0.13`: MAG decoder
- `0.0.14`: MAKI/PI/PIC/VSP(DAT)/PCD decoder と `noretoro`
- `0.0.15`: baseline JPEG encoder
- `0.0.16`: Pure Rust WebP decoder と APNG encoder
- `0.0.17`: Pure Rust WebP encoder と animated WebP encode
- `0.0.18`: GIF encoder、TIFF encoder、EXIF writer
- `0.0.19`: ICO decoder、features の整理、JPEG decoder の IDCT アルゴリズムは LL&M が default に変更
- `0.0.20`: boudary checkの強化、パレット付きpngのデコードバグfix
- `0.0.21`: gif decoderのバグフィックス
- `0.0.22`: png decoderのエンバグフィックス
- `0.0.23`: c2pa manifest store の decode を追加
- `0.0.24`: avif decoder
- `0.0.26`: WebP 0.3.0対応、Config API互換、WebPオプション計測を追加
- `0.0.27`: 独立 `avifenc-rust` を `avifenc` feature で統合
- `0.0.28`: 任意featureのPure Rust PSD v1 decoderを追加（統合画像と基本ラスターレイヤーpreview）
- `0.0.29`: 追加型の高色深度buffer、明示的Gray/RGB ICC変換、AVIF native 8/10/12-bit静止画integration
- `0.0.30`: 資源上限の強化、callback abort時の安全性、高解像度ICC/AVIF回帰検証、WebP core互換整理
- `0.0.31`: TIFF/BigTIFFのデコード・エンコード拡張、ブロック単位の展開上限、Predictor対応、高色深度TIFF native frame
- `0.0.32`: PCX、TGA、DDS、PIC2、Q4 decoder対応、ImageMagick互換のPCX/TGA画素正規化、converter/metadata回帰検証
- [0.1.0 リリースノート](docs/releases/0.1.0.md)
- [0.0.48 リリースノート](docs/releases/0.0.48.md)
- [0.0.47 リリースノート](docs/releases/0.0.47.md)
- [0.0.46 リリースノート](docs/releases/0.0.46.md)
- [0.0.45 リリースノート](docs/releases/0.0.45.md)
- [0.0.44 リリースノート](docs/releases/0.0.44.md)
- [0.0.43 リリースノート](docs/releases/0.0.43.md)
- [0.0.42 リリースノート](docs/releases/0.0.42.md)
- [0.0.41 リリースノート](docs/releases/0.0.41.md)
- [0.0.40 リリースノート](docs/releases/0.0.40.md)
- [0.0.39 リリースノート](docs/releases/0.0.39.md)
- [0.0.38 リリースノート](docs/releases/0.0.38.md)
- [0.0.37 リリースノート](docs/releases/0.0.37.md)
- [0.0.36 リリースノート](docs/releases/0.0.36.md)
- [0.0.35 リリースノート](docs/releases/0.0.35.md)
- [0.0.34 リリースノート](docs/releases/0.0.34.md)
- [0.0.33 リリースノート](docs/releases/0.0.33.md)

今後の変更履歴は版別ノートを正本として、[リリース保守手順](docs/RELEASING.md)に沿って更新します。

## License

MIT License (C) 2022-2026

## Author

MITH@mmk https://mith-mmk.github.io/
