use crate::port::{MAX_JPEG_BYTES, Screen};
use automata::{AutomataError, AutomataResult, Size, VisionPattern};
use image::metadata::Orientation;
use scripts::{image_loader::TemplateAssets, support_image_kind::SupportImageKind};
use std::{
    cell::Cell,
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
};
use vision::{CvPattern, GrayImage, PixelLayout};
use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
use zune_jpeg::JpegDecoder;

fn invalid(message: &str) -> AutomataError {
    AutomataError::Platform(message.to_owned())
}

fn decode(bytes: &[u8], size: Size) -> AutomataResult<Vec<u8>> {
    if bytes.len() > MAX_JPEG_BYTES {
        return Err(invalid("JPEG size limit"));
    }
    if !bytes.starts_with(&[255, 216]) || !bytes.ends_with(&[255, 217]) {
        return Err(invalid("invalid JPEG frame"));
    }
    let width = size.width() as usize;
    let height = size.height() as usize;
    let options = DecoderOptions::default()
        .set_strict_mode(true)
        .set_max_width(width)
        .set_max_height(height)
        .jpeg_set_max_metadata_size(1024 * 1024)
        .jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    decoder
        .decode_headers()
        .map_err(|_| invalid("invalid JPEG header or dimensions"))?;
    if decoder.dimensions() != Some((width, height))
        || decoder.output_buffer_size() != Some(width * height * 3)
    {
        return Err(invalid("unexpected JPEG dimensions"));
    }
    if let Some(exif) = decoder.exif()
        && Orientation::from_exif_chunk(exif) != Some(Orientation::NoTransforms)
    {
        return Err(invalid("invalid JPEG orientation"));
    }
    let rgb = decoder.decode().map_err(|_| invalid("corrupt JPEG scan"))?;
    if !matches!(decoder.inner_reader().eof(), Ok(true)) {
        return Err(invalid("trailing JPEG frame data"));
    }
    Ok(rgb)
}

pub fn validate_jpeg(bytes: &[u8], screen: Screen) -> AutomataResult<()> {
    Screen::checked(screen.width, screen.height).map_err(AutomataError::Platform)?;
    decode(bytes, Size::new(screen.width, screen.height)?).map(drop)
}

pub fn frame(bytes: &[u8], size: Size, target: Size) -> AutomataResult<VisionPattern> {
    let rgb = decode(bytes, size)?;
    let width = size.width() as usize;
    let gray = GrayImage::from_pixels(
        PixelLayout::Rgb,
        width,
        size.height() as usize,
        width * 3,
        &rgb,
    )?;
    let image = if size == target {
        gray
    } else {
        gray.resize(target.width() as usize, target.height() as usize)?
    };
    Ok(VisionPattern::new(CvPattern::new(image), "screenshot"))
}

const MAX_TEMPLATE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_DIRECTORY_ENTRIES: usize = 4096;
const MAX_SUPPORT_PATTERNS: usize = 128;
const CACHE_BYTES: usize = 64 * 1024 * 1024;

fn component(name: &str) -> AutomataResult<()> {
    #[cfg(windows)]
    if let Some(stem) = name.split('.').next() {
        let stem = stem.trim_end().to_ascii_uppercase();
        let numbered = stem
            .strip_prefix("COM")
            .or_else(|| stem.strip_prefix("LPT"));
        if matches!(
            stem.as_str(),
            "CON" | "AUX" | "PRN" | "NUL" | "CONIN$" | "CONOUT$"
        ) || numbered.is_some_and(|n| {
            n.len() == 1 && n.as_bytes()[0].is_ascii_digit() || matches!(n, "¹" | "²" | "³")
        }) {
            return Err(invalid("reserved template name"));
        }
    }
    if name.is_empty()
        || name.len() > 255
        || name.contains(['/', '\\', ':', '\0'])
        || name.ends_with(['.', ' '])
    {
        return Err(invalid("invalid template name"));
    }
    Ok(())
}

fn checked_path(root: &Path, relative: &str) -> AutomataResult<Option<PathBuf>> {
    let mut path = root.to_owned();
    for part in relative.split('/') {
        component(part)?;
        path.push(part);
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_file() || meta.is_dir() => (),
            Ok(_) => return Err(invalid("unsupported template file type")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(invalid("template lookup failed")),
        }
    }
    let root = root
        .canonicalize()
        .map_err(|_| invalid("template root unavailable"))?;
    let file = path
        .canonicalize()
        .map_err(|_| invalid("template unavailable"))?;
    if !file.starts_with(root) {
        return Err(invalid("template outside root"));
    }
    Ok(Some(file))
}

fn filenames(dir: &Path, limit: usize) -> AutomataResult<Vec<String>> {
    let entries = fs::read_dir(dir).map_err(|_| invalid("cannot list templates"))?;
    let mut names = Vec::new();
    for (i, entry) in entries.enumerate() {
        if i >= MAX_DIRECTORY_ENTRIES {
            return Err(invalid("template directory limit"));
        }
        let entry = entry.map_err(|_| invalid("cannot read template entry"))?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| invalid("invalid template name"))?;
        if !name.to_ascii_lowercase().ends_with(".png") {
            continue;
        }
        let kind = entry
            .file_type()
            .map_err(|_| invalid("cannot inspect template"))?;
        if kind.is_symlink() {
            return Err(invalid("unsupported template file type"));
        }
        if kind.is_file() {
            if names.len() >= limit {
                return Err(invalid("template count limit"));
            }
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

fn gamma_table(power: f64) -> [u8; 256] {
    std::array::from_fn(|i| ((i as f64 / 255.0).powf(power) * 255.0).round() as u8)
}

// Host CvPattern.makeMat uses OpenCV IMREAD_GRAYSCALE. libpng applies
// PNG gamma tables before and after mixing, truncating when no gamma is set.
fn template_gray(pixels: &[u8], channels: usize, gamma: Option<f64>) -> Vec<u8> {
    let tables = gamma.map(|g| (gamma_table(1.0 / g), gamma_table(g)));
    pixels
        .chunks_exact(channels)
        .map(|p| {
            let [r, g, b, ..] = *p else {
                return p[0];
            };
            if r == g && g == b {
                return r;
            }
            let weighted = |[r, g, b]: [u32; 3]| 9797 * r + 19234 * g + 3737 * b;
            if let Some((linear, encoded)) = &tables {
                let intensity = weighted([r, g, b].map(|v| u32::from(linear[v as usize])));
                encoded[((intensity + 16384) >> 15) as usize]
            } else {
                (weighted([r, g, b].map(u32::from)) >> 15) as u8
            }
        })
        .collect()
}

pub struct Assets {
    root: PathBuf,
    data: PathBuf,
    remaining: Cell<usize>,
    list_error: Cell<Option<AutomataError>>,
}

impl Assets {
    pub fn new(assets: &Path, data: &Path) -> Self {
        Self {
            root: assets.to_owned(),
            data: data.to_owned(),
            remaining: Cell::new(CACHE_BYTES),
            list_error: Cell::new(None),
        }
    }
    fn png(
        &self,
        root: &Path,
        path: &str,
        color: bool,
        tag: &str,
        masked: bool,
    ) -> AutomataResult<VisionPattern> {
        if color {
            return Err(AutomataError::Unsupported("color template"));
        }
        let path = checked_path(root, path)?.ok_or_else(|| invalid("template missing"))?;
        if !path.is_file() {
            return Err(invalid("expected template file"));
        }
        let mut bytes = Vec::new();
        fs::File::open(path)
            .and_then(|f| f.take(MAX_TEMPLATE_BYTES + 1).read_to_end(&mut bytes))
            .map_err(|_| invalid("template read failed"))?;
        if bytes.len() as u64 > MAX_TEMPLATE_BYTES {
            return Err(invalid("template size limit"));
        }
        let mut decoder = png::Decoder::new_with_limits(
            Cursor::new(bytes),
            png::Limits {
                bytes: 32 * 1024 * 1024,
            },
        );
        decoder.set_ignore_iccp_chunk(true);
        decoder.set_ignore_text_chunk(true);
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let header = decoder
            .read_header_info()
            .map_err(|_| invalid("invalid PNG header"))?;
        if header.width > 2048 || header.height > 2048 {
            return Err(invalid("template dimension limit"));
        }
        let (w, h) = (header.width as usize, header.height as usize);
        let remaining = self
            .remaining
            .get()
            .checked_sub(w * h * if masked { 2 } else { 1 })
            .ok_or_else(|| invalid("template cache limit"))?;
        let mut reader = decoder
            .read_info()
            .map_err(|_| invalid("invalid PNG metadata"))?;
        if reader.info().animation_control.is_some() {
            return Err(invalid("animated template"));
        }
        let gamma = reader
            .info()
            .gamma()
            .map(|v| f64::from(v.into_scaled()) / 100_000.0);
        let mut pixels = vec![
            0;
            reader
                .output_buffer_size()
                .ok_or_else(|| invalid("template buffer limit"))?
        ];
        let info = reader
            .next_frame(&mut pixels)
            .map_err(|_| invalid("corrupt PNG template"))?;
        reader
            .finish()
            .map_err(|_| invalid("incomplete PNG template"))?;
        let pattern = if masked {
            if info.color_type != png::ColorType::Rgba {
                return Err(invalid("template requires alpha"));
            }
            let gray = GrayImage::from_pixels(PixelLayout::Rgba, w, h, w * 4, &pixels)?;
            let mask = GrayImage::new(
                w,
                h,
                pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|p| if p[3] == 0 { 0 } else { 255 })
                    .collect(),
            )?;
            if !mask.pixels().contains(&255) {
                return Err(invalid("empty template mask"));
            }
            CvPattern::with_mask(gray, mask)?
        } else {
            let gray = template_gray(&pixels, info.color_type.samples(), gamma);
            CvPattern::new(GrayImage::new(w, h, gray)?)
        };
        self.remaining.set(remaining);
        Ok(VisionPattern::new(pattern, tag))
    }
}

impl TemplateAssets for Assets {
    type Pattern = VisionPattern;
    fn list(&self, dir: &str) -> Option<Vec<String>> {
        // TemplateAssets::list has no error channel. Only a missing directory
        // should allow the loader to substitute English assets.
        let result = checked_path(&self.root, dir).and_then(|path| {
            path.map(|p| filenames(&p, MAX_DIRECTORY_ENTRIES))
                .transpose()
        });
        match result {
            Ok(files) => files,
            Err(error) => {
                self.list_error.set(Some(error));
                None
            }
        }
    }
    fn open(
        &self,
        path: &str,
        color: bool,
        tag: &str,
        masked: bool,
    ) -> AutomataResult<VisionPattern> {
        if let Some(error) = self.list_error.take() {
            return Err(error);
        }
        self.png(&self.root, path, color, tag, masked)
    }
    fn support_files(&self, kind: SupportImageKind, name: &str) -> AutomataResult<Vec<String>> {
        component(name)?;
        let kind = match kind {
            SupportImageKind::Servant => "servant",
            SupportImageKind::CE => "ce",
            SupportImageKind::Friend => "friend",
            SupportImageKind::NoblePhantasm => "np",
        };
        for (root, folder) in [(&self.data, "support"), (&self.root, "Support")] {
            let relative = format!("{folder}/{kind}/{name}");
            let Some(path) = checked_path(root, &relative)? else {
                continue;
            };
            if path.is_file() {
                return Ok(vec![relative]);
            }
            let names = filenames(&path, MAX_SUPPORT_PATTERNS)?;
            if names.is_empty() {
                break;
            }
            return Ok(names
                .into_iter()
                .map(|n| format!("{relative}/{n}"))
                .collect());
        }
        Err(invalid("support template missing"))
    }
    fn open_support(&self, path: &str, color: bool, _: &str) -> AutomataResult<VisionPattern> {
        let root = if path.starts_with("support/") {
            &self.data
        } else if path.starts_with("Support/") {
            &self.root
        } else {
            return Err(invalid("invalid support path"));
        };
        self.png(root, path, color, "support", false)
    }
}
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage, Rgba, RgbaImage};
    use scripts::{
        enums::game_server_enum::GameServers, i_image_loader::IImageLoader,
        image_loader::ImageLoader, images::Images,
    };
    fn jpeg() -> Vec<u8> {
        let mut bytes = vec![];
        image::codecs::jpeg::JpegEncoder::new(&mut bytes)
            .encode_image(&RgbImage::from_pixel(1280, 720, Rgb([255, 0, 0])))
            .unwrap();
        bytes
    }
    #[test]
    fn jpeg_requires_expected_landscape_dimensions_and_complete_scan() {
        let screen = Size::new(1280, 720).unwrap();
        let mut bytes = jpeg();
        let result = frame(&bytes, screen, Size::new(640, 360).unwrap()).unwrap();
        assert_eq!(
            (result.pattern().width(), result.pattern().height()),
            (640, 360)
        );
        assert!(result.pattern().image().pixels().iter().all(|v| *v == 76));
        assert!(frame(&bytes, Size::new(1281, 720).unwrap(), screen).is_err());
        assert!(frame(&bytes, Size::new(720, 1280).unwrap(), screen).is_err());
        assert!(frame(&bytes[..bytes.len() - 1], screen, screen).is_err());
        bytes.truncate(bytes.len() / 2);
        bytes.extend([255, 217]);
        assert!(frame(&bytes, screen, screen).is_err());
    }
    #[test]
    fn jpeg_rejects_oversize_and_non_jpeg() {
        let screen = Size::new(1280, 720).unwrap();
        assert!(frame(&vec![0; MAX_JPEG_BYTES + 1], screen, screen).is_err());
        assert!(frame(&[255, 216, 0, 0, 255, 217], screen, screen).is_err());
    }
    fn save(path: &Path, v: u8) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        RgbImage::from_pixel(2, 1, Rgb([v; 3])).save(path).unwrap();
    }
    #[test]
    fn templates_prefer_local_server_then_english_and_use_alpha_mask() {
        let dir = std::env::temp_dir().join(format!("pc-templates-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        save(&dir.join("En/battle_menu.png"), 31);
        save(&dir.join("Kr/battle_menu.png"), 80);
        RgbaImage::from_fn(2, 1, |x, _| Rgba([0, 255, 0, x as u8]))
            .save(dir.join("En/card_swap.png"))
            .unwrap();
        let assets = Assets::new(&dir, &dir);
        assert!(
            assets
                .open("En/battle_menu.png", false, "test", true)
                .is_err()
        );
        fs::write(dir.join("Tw"), b"broken directory").unwrap();
        let loader = ImageLoader::new(assets, || GameServers::DEFAULT, || false);
        assert!(
            loader
                .get(
                    Images::BattleMenu,
                    Some(scripts::enums::game_server_enum::GameServer::Tw)
                )
                .is_err()
        );
        fs::remove_file(dir.join("Tw")).unwrap();
        for server in GameServers::VALUES {
            let p = loader.get(Images::BattleMenu, Some(server)).unwrap();
            assert_eq!(
                p.pattern().image().pixels(),
                &[if server.simple() == "Kr" { 80 } else { 31 }; 2]
            );
            let masked = loader.get(Images::CardSwap, Some(server)).unwrap();
            assert_eq!(masked.pattern().mask().unwrap().pixels(), &[0, 255]);
            assert_eq!(masked.pattern().image().pixels(), &[150, 150]);
        }
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn support_override_is_sorted_and_cannot_escape_or_expose_names() {
        let dir = std::env::temp_dir().join(format!("pc-support-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let data = dir.join("data");
        save(&dir.join("Support/ce/sample.png"), 1);
        save(&dir.join("Support/servant/sample/old.png"), 2);
        save(&data.join("support/servant/sample/b.PNG"), 3);
        save(&data.join("support/servant/sample/a.png"), 4);
        let loader = ImageLoader::new(Assets::new(&dir, &data), || GameServers::DEFAULT, || false);
        let p = loader
            .load_support_pattern(SupportImageKind::Servant, "sample")
            .unwrap();
        assert_eq!(
            p.iter()
                .map(|p| p.pattern().image().pixels()[0])
                .collect::<Vec<_>>(),
            vec![4, 3]
        );
        assert_eq!(
            loader
                .load_support_pattern(SupportImageKind::CE, "sample.png")
                .unwrap()[0]
                .pattern()
                .image()
                .pixels(),
            &[1, 1]
        );
        for name in [
            "",
            "..",
            "../ce/sample.png",
            r"..\ce\sample.png",
            "/private",
            "C:private",
            "private",
        ] {
            let err = loader
                .load_support_pattern(SupportImageKind::Servant, name)
                .unwrap_err();
            assert!(!err.to_string().contains("private"));
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn freshness_check_rejects_rotated_exif_and_concatenated_frames() {
        let bytes = jpeg();
        let screen = Screen::checked(1280, 720).unwrap();
        validate_jpeg(&bytes, screen).unwrap();
        let mut rotated = bytes.clone();
        let exif=b"\xff\xe1\x00\x22Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
        rotated.splice(2..2, exif.iter().copied());
        assert!(
            validate_jpeg(&rotated, screen)
                .unwrap_err()
                .to_string()
                .contains("orientation")
        );
        assert!(validate_jpeg(&bytes.repeat(2), screen).is_err());
    }
    #[test]
    fn png_gamma_matches_host_and_truncated_or_oversized_files_fail() {
        let dir = std::env::temp_dir().join(format!("pc-gamma-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_source_gamma(png::ScaledFloat::from_scaled(45455));
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&[0, 127, 209, 0, 124, 206])
                .unwrap();
        }
        let file = dir.join("template.png");
        fs::write(&file, &bytes).unwrap();
        let assets = Assets::new(&dir, &dir);
        let load = || assets.open("template.png", false, "test", false);
        // First two pixels in the Kotlin En/battle.png grayscale fixture.
        assert_eq!(load().unwrap().pattern().image().pixels(), &[123, 120]);
        RgbaImage::new(2, 1).save(&file).unwrap();
        assert!(assets.open("template.png", false, "test", true).is_err());
        fs::write(&file, &bytes[..bytes.len() - 12]).unwrap();
        assert!(load().is_err());
        RgbImage::new(2049, 1).save(&file).unwrap();
        assert!(load().is_err());
        fs::File::create(&file)
            .unwrap()
            .set_len(MAX_TEMPLATE_BYTES + 1)
            .unwrap();
        assert!(load().is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
