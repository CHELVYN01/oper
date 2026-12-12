//! Paste from the clipboard: an image becomes a `.png`, long text a `.txt`, both written to a
//! private temp folder and then sent like any file (`OfferKind::Clipboard`).
//!
//! The folder is emptied when Oper starts, so pasted files never pile up.

use std::path::{Path, PathBuf};

use base64::Engine;
use serde::Serialize;

use crate::net::transfer::sanitize_path;

/// Pasted text longer than this is refused (it would have to sit in memory twice).
pub const MAX_TEXT_FILE_BYTES: usize = 64 * 1024 * 1024;
/// A preview is only sent to the UI for images up to this size (it travels as base64).
const MAX_PREVIEW_BYTES: u64 = 4 * 1024 * 1024;
/// Width × height cap — a bogus clipboard entry must not make us allocate gigabytes.
const MAX_PIXELS: u64 = 100_000_000;

/// A pasted item ready to send.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Pasted {
    pub path: String,
    pub name: String,
    pub size: u64,
    /// `data:image/png;base64,…` for small images, else `None`.
    pub preview: Option<String>,
}

/// What the clipboard holds right now.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Clip {
    Text { text: String },
    Image(Pasted),
    Empty,
}

/// `<cache>/clipboard`, created if needed.
pub fn dir(cache: &Path) -> std::io::Result<PathBuf> {
    let d = cache.join("clipboard");
    std::fs::create_dir_all(&d)?;
    Ok(d)
}

/// Remove everything pasted in earlier runs.
pub fn clear(cache: &Path) {
    let _ = std::fs::remove_dir_all(cache.join("clipboard"));
}

/// Is `path` one of our pasted files (directly inside the clipboard folder)?
pub fn is_pasted(cache: &Path, path: &Path) -> bool {
    let (Ok(d), Ok(p)) = (cache.join("clipboard").canonicalize(), path.canonicalize()) else {
        return false;
    };
    p.parent() == Some(d.as_path()) && p.is_file()
}

/// `"Pasted image 2026-12-12 20.41.07"` + `ext` → a safe, unused file name in `dir`.
fn file_name(dir: &Path, label: &str, ext: &str) -> Result<PathBuf, String> {
    let label: String = label
        .chars()
        .map(|c| {
            if c == ':' || c == '/' || c == '\\' {
                '.'
            } else {
                c
            }
        })
        .take(80)
        .collect();
    // No leading dots: a pasted file must never become a hidden file.
    let label = label.trim().trim_start_matches('.').trim();
    let label = if label.is_empty() { "Pasted" } else { label };
    let mut name = format!("{label}.{ext}");
    if sanitize_path(&name).is_none() {
        name = format!("Pasted.{ext}");
    }
    let mut path = dir.join(&name);
    let mut i = 1;
    while path.exists() {
        path = dir.join(format!(
            "{} ({i}).{ext}",
            name.trim_end_matches(&format!(".{ext}"))
        ));
        i += 1;
    }
    Ok(path)
}

fn pasted(path: PathBuf, preview: bool) -> Result<Pasted, String> {
    let size = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
    let preview = (preview && size <= MAX_PREVIEW_BYTES)
        .then(|| std::fs::read(&path).ok())
        .flatten()
        .map(|b| {
            format!(
                "data:image/png;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(b)
            )
        });
    Ok(Pasted {
        name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        path: path.to_string_lossy().into_owned(),
        size,
        preview,
    })
}

/// RGBA pixels → `<dir>/<label>.png`.
pub fn save_png(
    dir: &Path,
    label: &str,
    rgba: &[u8],
    width: u32,
    height: u32,
) -> Result<Pasted, String> {
    let pixels = u64::from(width) * u64::from(height);
    if width == 0 || height == 0 || pixels > MAX_PIXELS {
        return Err("The image in the clipboard is too large".into());
    }
    if rgba.len() as u64 != pixels * 4 {
        return Err("The clipboard image is damaged".into());
    }
    let path = file_name(dir, label, "png")?;
    let file = std::fs::File::create(&path).map_err(|e| format!("Can't save image: {e}"))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc
        .write_header()
        .map_err(|e| format!("Can't save image: {e}"))?;
    w.write_image_data(rgba)
        .map_err(|e| format!("Can't save image: {e}"))?;
    w.finish().map_err(|e| format!("Can't save image: {e}"))?;
    pasted(path, true)
}

/// Text → `<dir>/<label>.txt`.
pub fn save_text(dir: &Path, label: &str, text: &str) -> Result<Pasted, String> {
    if text.is_empty() {
        return Err("Nothing to send".into());
    }
    if text.len() > MAX_TEXT_FILE_BYTES {
        return Err("The text is too large (max 64 MB)".into());
    }
    let path = file_name(dir, label, "txt")?;
    std::fs::write(&path, text).map_err(|e| format!("Can't save text: {e}"))?;
    pasted(path, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> PathBuf {
        std::env::temp_dir().join(format!("oper-clip-{}", uuid::Uuid::new_v4()))
    }

    #[test]
    fn png_round_trip_and_unique_names() {
        let cache = tmp();
        let d = dir(&cache).unwrap();
        let rgba: Vec<u8> = (0..4 * 3 * 2).map(|i| i as u8).collect();
        let a = save_png(&d, "Pasted image 20:41:07", &rgba, 3, 2).unwrap();
        assert_eq!(a.name, "Pasted image 20.41.07.png");
        assert!(
            a.preview
                .as_deref()
                .unwrap()
                .starts_with("data:image/png;base64,")
        );
        let b = save_png(&d, "Pasted image 20:41:07", &rgba, 3, 2).unwrap();
        assert_eq!(b.name, "Pasted image 20.41.07 (1).png");

        let dec = png::Decoder::new(std::io::BufReader::new(
            std::fs::File::open(&a.path).unwrap(),
        ));
        let mut r = dec.read_info().unwrap();
        let mut buf = vec![0; r.output_buffer_size().unwrap()];
        let info = r.next_frame(&mut buf).unwrap();
        assert_eq!((info.width, info.height), (3, 2));
        assert_eq!(&buf[..info.buffer_size()], &rgba[..]);

        assert!(is_pasted(&cache, Path::new(&a.path)));
        assert!(!is_pasted(&cache, &cache));
        assert!(!is_pasted(&cache, Path::new("/etc/hostname")));
        clear(&cache);
        assert!(!cache.join("clipboard").exists());
    }

    #[test]
    fn rejects_bad_images_and_names() {
        let cache = tmp();
        let d = dir(&cache).unwrap();
        assert!(save_png(&d, "x", &[0; 4], 2, 2).is_err());
        assert!(save_png(&d, "x", &[], 0, 0).is_err());
        assert!(save_png(&d, "x", &[], 20_000, 20_000).is_err());
        // Hostile / empty labels fall back to a safe name.
        let t = save_text(&d, "../../CON", "hi").unwrap();
        assert!(Path::new(&t.path).starts_with(&d));
        assert_eq!(t.name, "Pasted.txt"); // "CON" is a Windows device name
        assert_eq!(save_text(&d, ".bashrc", "hi").unwrap().name, "bashrc.txt");
        let t = save_text(&d, "   ", "hi").unwrap();
        assert_eq!(t.name, "Pasted (1).txt");
        assert!(save_text(&d, "x", "").is_err());
        assert_eq!(std::fs::read_to_string(&t.path).unwrap(), "hi");
        clear(&cache);
    }
}
