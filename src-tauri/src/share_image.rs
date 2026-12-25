//! Files the user makes: images for the clipboard, images and profiles for Downloads.

use std::path::{Path, PathBuf};

use base64::Engine;

use crate::error::CommandError;

/// The page sends PNG files as base64 text.
pub fn decode(png: &str) -> Result<Vec<u8>, CommandError> {
    base64::engine::general_purpose::STANDARD
        .decode(png)
        .map_err(|e| CommandError::Internal(format!("not an image: {e}")))
}

pub fn pixels(png: &[u8]) -> Result<tauri::image::Image<'static>, CommandError> {
    let image = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map_err(|e| CommandError::Internal(format!("not an image: {e}")))?
        .into_rgba8();
    let (width, height) = image.dimensions();
    Ok(tauri::image::Image::new_owned(
        image.into_raw(),
        width,
        height,
    ))
}

/// Writes into `folder` and never over an existing file.
pub fn save(
    folder: &Path,
    name: &str,
    ending: &str,
    content: &[u8],
) -> Result<PathBuf, CommandError> {
    use std::io::Write;
    let name: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .take(80)
        .collect();
    let name = Some(name.trim())
        .filter(|n| !n.is_empty())
        .unwrap_or("Zeytun");
    let failed = |e: std::io::Error| CommandError::Internal(format!("couldn't save: {e}"));
    std::fs::create_dir_all(folder).map_err(failed)?;
    for n in 1..1000 {
        let file = if n == 1 {
            format!("{name}.{ending}")
        } else {
            format!("{name} {n}.{ending}")
        };
        let path = folder.join(file);
        match std::fs::File::create_new(&path) {
            Ok(mut out) => {
                out.write_all(content).map_err(failed)?;
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(failed(e)),
        }
    }
    Err(CommandError::Internal("couldn't find a free name".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_next_to_older_files_and_stays_in_the_folder() {
        let dir = std::env::temp_dir().join(format!("zeytun-share-{}", uuid::Uuid::new_v4()));
        let first = save(&dir, "../My 2026", "png", b"a").unwrap();
        let second = save(&dir, "../My 2026", "png", b"b").unwrap();
        assert_eq!(first, dir.join("My 2026.png"));
        assert_eq!(second, dir.join("My 2026 2.png"));
        assert_eq!(
            save(&dir, "/..", "zeytun.json", b"c").unwrap(),
            dir.join("Zeytun.zeytun.json")
        );
        assert_eq!(std::fs::read(first).unwrap(), b"a");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reads_the_pixels_back() {
        let mut png = Vec::new();
        image::RgbaImage::from_pixel(2, 1, image::Rgba([1, 2, 3, 255]))
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let text = base64::engine::general_purpose::STANDARD.encode(&png);
        let image = pixels(&decode(&text).unwrap()).unwrap();
        assert_eq!((image.width(), image.height()), (2, 1));
        assert_eq!(&image.rgba()[..4], [1, 2, 3, 255]);
        assert!(pixels(b"no").is_err());
    }
}
