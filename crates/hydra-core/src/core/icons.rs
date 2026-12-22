use std::fs;
use std::path::{Component, Path, PathBuf};

use image::{ImageBuffer, Rgba};
use sha2::{Digest, Sha256};

use crate::core::types::IconSource;

pub struct IconCache {
    icons_dir: PathBuf,
    clipboard_dir: PathBuf,
}

impl IconCache {
    pub fn new(icons_dir: PathBuf, clipboard_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&icons_dir);
        let _ = fs::create_dir_all(&clipboard_dir);
        Self {
            icons_dir,
            clipboard_dir,
        }
    }

    pub fn icons_dir(&self) -> &Path {
        &self.icons_dir
    }

    pub fn clipboard_dir(&self) -> &Path {
        &self.clipboard_dir
    }

    /// Deterministic filename `<sha256_prefix_16>.png` for any cache key (e.g. AUMID or exe path).
    pub fn cache_key_filename(key: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(key.as_bytes());
        let digest = hasher.finalize();
        format!("{}.png", &hex::encode(digest)[..16])
    }

    /// Returns the WebView2-compatible custom protocol URL for a cached icon filename.
    pub fn icon_url(filename: &str) -> String {
        format!("http://hydra-icon.localhost/{}", urlencoding::encode(filename))
    }

    /// Returns the WebView2-compatible custom protocol URL for a local image/clipboard PNG file.
    pub fn file_url(path: &Path) -> String {
        let raw = path.to_string_lossy();
        format!("http://hydra-file.localhost/{}", urlencoding::encode(&raw))
    }

    pub fn icon_source_for_filename(filename: &str) -> IconSource {
        IconSource::CachedIcon(Self::icon_url(filename))
    }

    /// Checks if an icon PNG for `key` already exists on disk and returns its `IconSource`.
    pub fn get_cached_icon(&self, key: &str) -> Option<IconSource> {
        let filename = Self::cache_key_filename(key);
        let path = self.icons_dir.join(&filename);
        if path.is_file() {
            Some(Self::icon_source_for_filename(&filename))
        } else {
            None
        }
    }

    /// Encodes an RGBA8 buffer to PNG under `%LOCALAPPDATA%\Hydra\icons\<hash>.png`.
    pub fn save_rgba_png(
        &self,
        key: &str,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    ) -> Result<IconSource, String> {
        let filename = Self::cache_key_filename(key);
        let target = self.icons_dir.join(&filename);
        Self::write_png_file(&target, width, height, rgba)?;
        Ok(Self::icon_source_for_filename(&filename))
    }

    /// Encodes a clipboard image RGBA8 buffer to PNG under `%LOCALAPPDATA%\Hydra\clipboard\<hash>.png`.
    pub fn save_clipboard_png(
        &self,
        content_hash: &str,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    ) -> Result<PathBuf, String> {
        let safe_hash: String = content_hash
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .take(64)
            .collect();
        let filename = format!("{safe_hash}.png");
        let target = self.clipboard_dir.join(filename);
        Self::write_png_file(&target, width, height, rgba)?;
        Ok(target)
    }

    fn write_png_file(
        target: &Path,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    ) -> Result<(), String> {
        if width == 0 || height == 0 {
            return Err("Image dimensions must be non-zero".to_string());
        }
        let img: ImageBuffer<Rgba<u8>, Vec<u8>> = ImageBuffer::from_raw(width, height, rgba)
            .ok_or_else(|| "Invalid RGBA buffer length".to_string())?;
        if let Some(parent) = target.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let tmp = target.with_extension("png.tmp");
        img.save_with_format(&tmp, image::ImageFormat::Png)
            .map_err(|e| format!("Failed to encode PNG: {e}"))?;
        if let Err(e) = fs::rename(&tmp, target) {
            let _ = fs::copy(&tmp, target).map_err(|copy_err| {
                let _ = fs::remove_file(&tmp);
                format!("Failed to move PNG into cache: {e} / {copy_err}")
            })?;
            let _ = fs::remove_file(&tmp);
        }
        Ok(())
    }

    /// Resolves a requested filename inside `icons_dir` safely (prevents directory traversal).
    pub fn resolve_icon_file(&self, raw_filename: &str) -> Option<PathBuf> {
        let decoded = urlencoding::decode(raw_filename).ok()?;
        let trimmed = decoded.trim_start_matches('/');
        if trimmed.is_empty() {
            return None;
        }
        let rel = Path::new(trimmed);
        let mut components = rel.components();
        match (components.next(), components.next()) {
            (Some(Component::Normal(name)), None) => {
                let candidate = self.icons_dir.join(name);
                if candidate.is_file() {
                    Some(candidate)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// Resolves a local image file safely for `hydra-file` protocol (restricted to image extensions).
    pub fn resolve_safe_image_file(&self, raw_path: &str) -> Option<(PathBuf, &'static str)> {
        let decoded = urlencoding::decode(raw_path).ok()?;
        let trimmed = decoded.trim_start_matches('/');
        if trimmed.is_empty() {
            return None;
        }
        let path = PathBuf::from(trimmed);
        if !path.is_file() {
            return None;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())?;
        let mime = match ext.as_str() {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "gif" => "image/gif",
            "webp" => "image/webp",
            "bmp" => "image/bmp",
            "ico" => "image/x-icon",
            "svg" => "image/svg+xml",
            _ => return None,
        };
        Some((path, mime))
    }

    /// Resolves an `IconSource::CachedIcon` value directly to a local file path on disk.
    /// Supports plain filenames, `http://hydra-icon.localhost/<file>`, and direct file paths.
    pub fn resolve_cached_icon_path(&self, icon_value: &str) -> Option<PathBuf> {
        let trimmed = icon_value.trim();
        if trimmed.is_empty() {
            return None;
        }
        if let Some(rest) = trimmed
            .strip_prefix("http://hydra-icon.localhost/")
            .or_else(|| trimmed.strip_prefix("https://hydra-icon.localhost/"))
            .or_else(|| trimmed.strip_prefix("hydra-icon://localhost/"))
        {
            return self.resolve_icon_file(rest);
        }
        if let Some(found) = self.resolve_icon_file(trimmed) {
            return Some(found);
        }
        let direct = PathBuf::from(trimmed);
        if direct.is_file() {
            Some(direct)
        } else {
            None
        }
    }

    /// Resolves a `hydra-file` URL or direct filesystem path to a local image `PathBuf`.
    pub fn resolve_file_url_to_path(&self, url_or_path: &str) -> Option<PathBuf> {
        let trimmed = url_or_path.trim();
        if trimmed.is_empty() {
            return None;
        }
        if let Some(rest) = trimmed
            .strip_prefix("http://hydra-file.localhost/")
            .or_else(|| trimmed.strip_prefix("https://hydra-file.localhost/"))
            .or_else(|| trimmed.strip_prefix("hydra-file://localhost/"))
        {
            let raw = if let Some(q) = rest.strip_prefix('?') {
                q.split('&')
                    .find_map(|pair| pair.strip_prefix("path="))
                    .unwrap_or(rest)
            } else {
                rest
            };
            return self.resolve_safe_image_file(raw).map(|(p, _)| p);
        }
        let direct = PathBuf::from(trimmed);
        if direct.is_file() {
            return Some(direct);
        }
        self.resolve_safe_image_file(trimmed).map(|(p, _)| p)
    }

    #[cfg(windows)]
    pub fn hbitmap_to_rgba(
        hbitmap: windows::Win32::Graphics::Gdi::HBITMAP,
    ) -> Result<(u32, u32, Vec<u8>), String> {
        use std::ffi::c_void;
        use std::mem::size_of;
        use windows::Win32::Foundation::HWND;
        use windows::Win32::Graphics::Gdi::{
            GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
            DIB_RGB_COLORS, HGDIOBJ,
        };

        unsafe {
            let mut bm = BITMAP::default();
            let got = GetObjectW(
                HGDIOBJ(hbitmap.0),
                size_of::<BITMAP>() as i32,
                Some(&mut bm as *mut BITMAP as *mut c_void),
            );
            if got == 0 || bm.bmWidth <= 0 || bm.bmHeight <= 0 {
                return Err("GetObjectW failed on HBITMAP".to_string());
            }

            let width = bm.bmWidth as u32;
            let height = bm.bmHeight as u32;

            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width as i32,
                    biHeight: -(height as i32), // top-down scanlines
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };

            let byte_len = (width as usize)
                .checked_mul(height as usize)
                .and_then(|px| px.checked_mul(4))
                .ok_or_else(|| "Bitmap size overflow".to_string())?;
            let mut bgra = vec![0u8; byte_len];

            let hdc = GetDC(HWND::default());
            if hdc.is_invalid() {
                return Err("GetDC returned null".to_string());
            }

            let lines = GetDIBits(
                hdc,
                hbitmap,
                0,
                height,
                Some(bgra.as_mut_ptr() as *mut c_void),
                &mut bmi,
                DIB_RGB_COLORS,
            );
            let _ = ReleaseDC(HWND::default(), hdc);

            if lines == 0 {
                return Err("GetDIBits returned 0 scanlines".to_string());
            }

            let mut any_alpha = false;
            for chunk in bgra.as_chunks_mut::<4>().0 {
                chunk.swap(0, 2); // BGRA -> RGBA
                if chunk[3] != 0 {
                    any_alpha = true;
                }
            }
            if !any_alpha {
                for chunk in bgra.as_chunks_mut::<4>().0 {
                    chunk[3] = 255;
                }
            }

            Ok((width, height, bgra))
        }
    }

    #[cfg(windows)]
    pub fn save_hbitmap_as_icon(
        &self,
        key: &str,
        hbitmap: windows::Win32::Graphics::Gdi::HBITMAP,
    ) -> Result<IconSource, String> {
        let (w, h, rgba) = Self::hbitmap_to_rgba(hbitmap)?;
        self.save_rgba_png(key, w, h, rgba)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn icon_cache_saves_png_and_blocks_traversal() {
        let dir = tempdir().unwrap();
        let cache = IconCache::new(dir.path().join("icons"), dir.path().join("clipboard"));

        // 2x2 solid cyan RGBA pixel buffer
        let rgba = vec![
            34, 211, 238, 255, 34, 211, 238, 255,
            99, 102, 241, 255, 99, 102, 241, 255,
        ];
        let src = cache.save_rgba_png("Microsoft.WindowsTerminal", 2, 2, rgba).unwrap();
        let filename = IconCache::cache_key_filename("Microsoft.WindowsTerminal");
        assert_eq!(src, IconSource::CachedIcon(IconCache::icon_url(&filename)));
        assert_eq!(cache.get_cached_icon("Microsoft.WindowsTerminal"), Some(src));

        // Valid filename resolves inside icons_dir
        assert!(cache.resolve_icon_file(&filename).is_some());
        // Path traversal is rejected
        assert!(cache.resolve_icon_file("../hydra.db").is_none());
        assert!(cache.resolve_icon_file("..\\secret.txt").is_none());
        assert!(cache.resolve_icon_file("sub/icon.png").is_none());

        // Safe image protocol blocks non-image extensions
        let txt = dir.path().join("notes.txt");
        fs::write(&txt, b"secret").unwrap();
        assert!(cache
            .resolve_safe_image_file(&txt.to_string_lossy())
            .is_none());

        let img_path = cache
            .save_clipboard_png("clip123", 1, 1, vec![255, 0, 0, 255])
            .unwrap();
        let resolved = cache.resolve_safe_image_file(&img_path.to_string_lossy());
        assert!(resolved.is_some());
        assert_eq!(resolved.unwrap().1, "image/png");

        for (ext, expected_mime) in [
            ("gif", "image/gif"),
            ("webp", "image/webp"),
            ("jpg", "image/jpeg"),
            ("jpeg", "image/jpeg"),
            ("bmp", "image/bmp"),
        ] {
            let p = dir.path().join(format!("bg.{ext}"));
            fs::write(&p, b"img").unwrap();
            let encoded = urlencoding::encode(&p.to_string_lossy()).to_string();
            let res = cache.resolve_safe_image_file(&encoded);
            assert!(res.is_some(), "should resolve .{ext}");
            assert_eq!(res.unwrap().1, expected_mime);
        }

        // Direct disk resolution helpers for native GUI
        let url = IconCache::icon_url(&filename);
        assert_eq!(
            cache.resolve_cached_icon_path(&url),
            Some(cache.icons_dir().join(&filename))
        );
        assert_eq!(
            cache.resolve_cached_icon_path(&filename),
            Some(cache.icons_dir().join(&filename))
        );

        let file_url = IconCache::file_url(&img_path);
        assert_eq!(cache.resolve_file_url_to_path(&file_url), Some(img_path.clone()));
        let query_url = format!(
            "http://hydra-file.localhost/?path={}",
            urlencoding::encode(&img_path.to_string_lossy())
        );
        assert_eq!(cache.resolve_file_url_to_path(&query_url), Some(img_path.clone()));
        assert_eq!(
            cache.resolve_file_url_to_path(&img_path.to_string_lossy()),
            Some(img_path)
        );
    }
}
