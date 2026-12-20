//! Transcript images stay in memory for the lifetime of their entries. The
//! wire carries opaque handles, never megabytes of JSON or paths to open.
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::Value;
use std::borrow::Cow;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};

const MAX_IMAGE: usize = 8 << 20;
const MAX_TOTAL: usize = 32 << 20;
const MAX_COUNT: usize = 256;

#[derive(Debug)]
pub(crate) struct Picture {
    pub id: String,
    source: Source,
}

#[derive(Debug)]
enum Source {
    Inline(Arc<[u8]>),
    Local { root: PathBuf, path: PathBuf },
}

impl Source {
    fn size(&self) -> usize {
        match self {
            Self::Inline(bytes) => bytes.len(),
            Self::Local { .. } => 0,
        }
    }
}

static PICTURES: Mutex<Vec<Weak<Picture>>> = Mutex::new(Vec::new());

/// Called on a worker. Never read an arbitrary path supplied by a model.
pub fn image_bytes(id: &str) -> Option<Arc<[u8]>> {
    let p = PICTURES.lock().ok()?.iter().filter_map(Weak::upgrade).find(|p| p.id == id)?;
    match &p.source {
        Source::Inline(bytes) => Some(bytes.clone()),
        Source::Local { root, path } => {
            if !root.symlink_metadata().ok()?.is_dir() || !path.symlink_metadata().ok()?.is_file() {
                return None;
            }
            let root = root.canonicalize().ok()?;
            let path = path.canonicalize().ok()?;
            let meta = path.symlink_metadata().ok()?;
            if !path.starts_with(&root) || !meta.is_file() || meta.len() > MAX_IMAGE as u64 {
                return None;
            }
            let mut data = Vec::new();
            std::fs::File::open(path).ok()?.take(MAX_IMAGE as u64 + 1).read_to_end(&mut data).ok()?;
            (data.len() <= MAX_IMAGE).then(|| data.into())
        }
    }
}

/// agy puts the original in the current conversation's .user_uploaded
/// folder. Other URI schemes, other conversations and nested paths are ignored.
pub(crate) fn uploaded(folder: &Path, part: &Value) -> Option<Arc<Picture>> {
    if !part["mime_type"].as_str()?.starts_with("image/") {
        return None;
    }
    let path = Path::new(part["uri"].as_str()?);
    let name = path.file_name()?.to_str()?;
    if path.parent()? != folder || !name.starts_with("uploaded_media_") || name.contains([':', '\\']) {
        return None;
    }
    register(Source::Local { root: folder.to_owned(), path: folder.join(name) })
}

// Only individual Markdown image lines, outside fences. Ordinary links, code,
// hidden files and URLs stay with the existing Markdown renderer and policy.
pub(crate) fn markdown<'a>(text: &'a str, root: Option<&Path>) -> (Cow<'a, str>, Vec<Arc<Picture>>) {
    let mut images = Vec::new();
    if root.is_none() || !text.contains("![") {
        return (Cow::Borrowed(text), images);
    }
    let mut fence = None;
    let mut keep = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(open) = fence {
            if trimmed.starts_with(open) {
                fence = None;
            }
        } else if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fence = Some(&trimmed[..3]);
        } else if images.len() < 8
            && !line.starts_with("    ")
            && !line.starts_with('\t')
            && let Some((_, url)) =
                trimmed.strip_prefix("![").and_then(|s| s.strip_suffix(')')).and_then(|s| s.split_once("]("))
            && let Some(image) = reference(url, root)
        {
            images.push(image);
            continue;
        }
        keep.push(line);
    }
    if images.is_empty() {
        return (Cow::Borrowed(text), images);
    }
    (Cow::Owned(keep.join("\n").trim().to_owned()), images)
}

fn reference(url: &str, root: Option<&Path>) -> Option<Arc<Picture>> {
    let root = root.filter(|p| p.is_absolute() && p.parent().is_some())?;
    let url = url.strip_prefix('<').and_then(|s| s.strip_suffix('>')).unwrap_or(url);
    if url.contains([':', '\\', '?', '#']) || url.starts_with('/') || url.chars().any(char::is_control) {
        return None;
    }
    let path = Path::new(url.strip_prefix("./").unwrap_or(url));
    if path.components().any(|c| c.as_os_str().to_string_lossy().starts_with('.'))
        || !matches!(path.extension()?.to_str()?.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp")
    {
        return None;
    }
    register(Source::Local { root: root.to_owned(), path: root.join(path) })
}

fn encoded(part: &Value) -> Option<&str> {
    match part["type"].as_str() {
        Some("input_image" | "output_image" | "image_url") => {
            let url = part["image_url"].as_str().or_else(|| part["image_url"]["url"].as_str())?;
            let (mime, data) = url.strip_prefix("data:image/")?.split_once(";base64,")?;
            matches!(mime, "png" | "jpeg" | "jpg" | "gif" | "webp").then_some(data)
        }
        Some("image_generation_call") => part["result"].as_str(),
        Some("image") => part["source"]["data"].as_str().or_else(|| part["data"].as_str()),
        _ => part["inlineData"]["data"].as_str().or_else(|| part["inline_data"]["data"].as_str()),
    }
}

pub(crate) fn picture(part: &Value) -> Option<Arc<Picture>> {
    let data = encoded(part)?;
    if data.len() > MAX_IMAGE.div_ceil(3) * 4 {
        return None;
    }
    let bytes = STANDARD.decode(data).ok()?;
    if bytes.len() > MAX_IMAGE
        || !(bytes.starts_with(b"\x89PNG\r\n\x1a\n")
            || bytes.starts_with(b"\xff\xd8\xff")
            || bytes.starts_with(b"GIF87a")
            || bytes.starts_with(b"GIF89a")
            || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP")))
    {
        return None;
    }
    register(Source::Inline(bytes.into()))
}

fn register(source: Source) -> Option<Arc<Picture>> {
    let mut pictures = PICTURES.lock().ok()?;
    pictures.retain(|p| p.strong_count() != 0);
    let used: usize = pictures.iter().filter_map(Weak::upgrade).map(|p| p.source.size()).sum();
    if pictures.len() >= MAX_COUNT || used + source.size() > MAX_TOTAL {
        return None;
    }
    let p = Arc::new(Picture { id: crate::random_hex(16), source });
    pictures.push(Arc::downgrade(&p));
    Some(p)
}

pub(crate) fn parts(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten().chain(v.as_object().map(|_| v))
}
