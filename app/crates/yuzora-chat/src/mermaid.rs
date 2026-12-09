//! Mermaid blocks in agent replies, drawn to PNG files for the chat view.
//!
//! The chat view shows images only from files, so each diagram is drawn once into
//! <state>/mmd/<hash>.png at 2x (sharp text on Retina) and named by its source and
//! colors: the same block is never drawn twice.

use mermaid_rs_renderer::{RenderOptions, Theme, render_with_options};
use resvg::{tiny_skia, usvg};
use serde_json::Value;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

const MAX_SOURCE: usize = 20_000;
const SCALE: f32 = 2.0;
/// The longest side, in points, a diagram is drawn at; bigger ones are scaled down.
const MAX_SIDE: f32 = 2400.0;
const KEEP: Duration = Duration::from_secs(14 * 24 * 3600);
/// The diagram's text: macOS', Windows', then Linux's usual sans (the first this computer has is drawn).
const FONT: &str = "'Helvetica Neue', 'Segoe UI', 'Noto Sans', 'Liberation Sans', 'DejaVu Sans', Arial, sans-serif";
/// What sans-serif stands for, the first of these this computer has.
const SANS: [&str; 8] =
    ["Helvetica Neue", "Segoe UI", "Arial", "DejaVu Sans", "Liberation Sans", "Noto Sans", "Ubuntu", "Cantarell"];
/// What monospace stands for, likewise.
const MONO: [&str; 9] = [
    "Menlo",
    "SF Mono",
    "Consolas",
    "Cascadia Mono",
    "DejaVu Sans Mono",
    "Liberation Mono",
    "Noto Sans Mono",
    "Ubuntu Mono",
    "Courier New",
];

/// The chat theme's colors a diagram takes ("#rrggbb").
#[derive(Hash)]
pub struct Colors {
    pub bg: String,
    pub fill: String,
    pub text: String,
    pub line: String,
    pub border: String,
}

impl Colors {
    pub fn from_json(v: &Value) -> Colors {
        let c = |k: &str, d: &str| v[k].as_str().filter(|s| s.starts_with('#')).unwrap_or(d).to_string();
        Colors {
            bg: c("bg", "#1c1c1f"),
            fill: c("fill", "#2a2a2e"),
            text: c("text", "#e6e6e6"),
            line: c("line", "#9a9aa0"),
            border: c("border", "#5a5a60"),
        }
    }

    fn light(&self) -> bool {
        let hex = |i: usize| u8::from_str_radix(self.bg.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0) as f32;
        0.2126 * hex(1) + 0.7152 * hex(3) + 0.0722 * hex(5) > 140.0
    }
}

fn theme(c: &Colors) -> Theme {
    let mut t = if c.light() { Theme::modern() } else { Theme::dark() };
    let set = |s: &str| s.to_string();
    t.font_family = set(FONT);
    t.font_size = 14.0;
    t.background = set(&c.bg);
    t.primary_color = set(&c.fill);
    t.secondary_color = set(&c.fill);
    t.tertiary_color = set(&c.bg);
    t.primary_text_color = set(&c.text);
    t.text_color = set(&c.text);
    t.primary_border_color = set(&c.border);
    t.line_color = set(&c.line);
    t.edge_label_background = set(&c.bg);
    t.cluster_background = set(&c.bg);
    t.cluster_border = set(&c.border);
    t.sequence_actor_fill = set(&c.fill);
    t.sequence_actor_border = set(&c.border);
    t.sequence_actor_line = set(&c.line);
    t.sequence_note_fill = set(&c.fill);
    t.sequence_note_border = set(&c.border);
    t.sequence_activation_fill = set(&c.fill);
    t.sequence_activation_border = set(&c.border);
    t.pie_title_text_color = set(&c.text);
    t.pie_section_text_color = set(&c.text);
    t.pie_legend_text_color = set(&c.text);
    t.pie_stroke_color = set(&c.bg);
    t.pie_outer_stroke_color = set(&c.border);
    t
}

/// This computer's fonts, and the family text without one of its own is drawn in. fontdb's
/// sans-serif and monospace are macOS' and Windows' fonts by default: elsewhere (Linux) they
/// are found among what is there, or text isn't drawn.
fn fonts() -> (Arc<usvg::fontdb::Database>, String) {
    static DB: OnceLock<(Arc<usvg::fontdb::Database>, String)> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_system_fonts();
        let have: Vec<String> = db.faces().flat_map(|f| f.families.iter().map(|(n, _)| n.clone())).collect();
        let sans = pick(&have, &SANS).unwrap_or_else(|| "Helvetica Neue".into());
        db.set_sans_serif_family(sans.clone());
        if let Some(mono) = pick(&have, &MONO) {
            db.set_monospace_family(mono);
        }
        (Arc::new(db), sans)
    })
    .clone()
}

/// The first of wants that is among the families there are, else the first there is.
fn pick(have: &[String], wants: &[&str]) -> Option<String> {
    wants.iter().find(|w| have.iter().any(|h| h == *w)).map(|w| w.to_string()).or_else(|| have.first().cloned())
}

/// A drawn diagram: its file under the state directory and its size in points.
#[derive(Debug, PartialEq)]
pub struct Drawn {
    pub file: String,
    pub w: f32,
    pub h: f32,
}

/// How long a diagram drawn in a child may take.
const APART_TIMEOUT: Duration = Duration::from_secs(20);

/// Draws in a child (command: the app's own executable as this sidecar), so a diagram
/// that crashes or hangs the renderer takes only the child down: where the sidecar runs
/// inside the app (Windows).
pub fn draw_apart(mut command: Command, src: &str, colors: &Value, state: &Path) -> Result<Drawn, String> {
    let mut child = command
        .arg("--mermaid")
        .arg(state)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("couldn't start the drawing: {e}"))?;
    let input = serde_json::json!({"src": src, "colors": colors}).to_string();
    if let Some(mut w) = child.stdin.take() {
        std::thread::spawn(move || {
            let _ = w.write_all(input.as_bytes());
        });
    }
    let mut out = child.stdout.take().ok_or("no output")?;
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = out.read_to_string(&mut s);
        s
    });
    let deadline = Instant::now() + APART_TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("the diagram took too long to draw".into());
            }
        }
    }
    let v: Value = serde_json::from_str(reader.join().unwrap_or_default().trim())
        .map_err(|_| "the diagram couldn't be drawn".to_string())?;
    if let Some(e) = v["error"].as_str() {
        return Err(e.to_string());
    }
    Ok(Drawn {
        file: v["file"].as_str().ok_or("the diagram couldn't be drawn")?.to_string(),
        w: v["w"].as_f64().unwrap_or(0.0) as f32,
        h: v["h"].as_f64().unwrap_or(0.0) as f32,
    })
}

/// The child's side of draw_apart: {"src","colors"} on stdin, the drawing (or its error) on stdout.
pub fn child(state: &Path) {
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    let v: Value = serde_json::from_str(&input).unwrap_or_default();
    let out = match draw(v["src"].as_str().unwrap_or(""), &Colors::from_json(&v["colors"]), state) {
        Ok(d) => serde_json::json!({"file": d.file, "w": d.w, "h": d.h}),
        Err(e) => serde_json::json!({"error": e}),
    };
    println!("{out}");
}

/// Draws `src` into `<state>/mmd/`, or finds it there from an earlier time.
pub fn draw(src: &str, colors: &Colors, state: &Path) -> Result<Drawn, String> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let src = src.trim();
    if src.is_empty() {
        return Err("empty diagram".into());
    }
    if src.len() > MAX_SOURCE {
        return Err(format!("diagram longer than {MAX_SOURCE} bytes"));
    }
    let mut h = DefaultHasher::new();
    (src, colors, env!("CARGO_PKG_VERSION")).hash(&mut h);
    let name = format!("{:016x}", h.finish());
    let dir = state.join("mmd");
    let png = dir.join(format!("{name}.png"));
    let file = format!("mmd/{name}.png");
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((w, h)) = png_size(&png) {
        return Ok(Drawn { file, w: w as f32 / SCALE, h: h as f32 / SCALE });
    }
    let svg = std::panic::catch_unwind(|| {
        render_with_options(src, RenderOptions { theme: theme(colors), ..Default::default() })
    })
    .map_err(|_| "the diagram couldn't be laid out".to_string())?
    .map_err(|e| e.to_string().lines().next().unwrap_or("").to_string())?;
    let (fontdb, font_family) = fonts();
    let opt = usvg::Options {
        font_family,
        fontdb,
        // A diagram never loads anything: no files, no data URIs.
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..Default::default()
    };
    let tree = usvg::Tree::from_str(&svg, &opt).map_err(|e| e.to_string())?;
    let size = tree.size();
    let fit = (MAX_SIDE / size.width().max(size.height())).min(1.0);
    let (pw, ph) = ((size.width() * fit * SCALE).ceil() as u32, (size.height() * fit * SCALE).ceil() as u32);
    let mut pixmap = tiny_skia::Pixmap::new(pw.max(1), ph.max(1)).ok_or("diagram too large")?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(fit * SCALE, fit * SCALE), &mut pixmap.as_mut());
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // Its own name: on Windows each diagram is drawn in a process of its own, beside others.
    let tmp = dir.join(format!("{name}.{}.tmp", std::process::id()));
    pixmap.save_png(&tmp).map_err(|e| e.to_string())?;
    if let Err(e) = std::fs::rename(&tmp, &png) {
        let _ = std::fs::remove_file(&tmp);
        // Another drawing of it got there first: Windows doesn't replace a file that is open (shown).
        if png_size(&png).is_none() {
            return Err(e.to_string());
        }
    }
    Ok(Drawn { file, w: pw as f32 / SCALE, h: ph as f32 / SCALE })
}

/// Width and height from a PNG's header.
fn png_size(path: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut head = [0u8; 24];
    std::fs::File::open(path).ok()?.read_exact(&mut head).ok()?;
    if &head[1..4] != b"PNG" {
        return None;
    }
    let be = |i: usize| u32::from_be_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]);
    Some((be(16), be(20)))
}

/// Removes diagrams nobody has drawn for two weeks.
pub fn prune(state: &Path) {
    let Ok(rd) = std::fs::read_dir(state.join("mmd")) else { return };
    let now = SystemTime::now();
    for e in rd.flatten() {
        let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| now.duration_since(t).ok());
        if old.is_some_and(|d| d > KEEP) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colors() -> Colors {
        Colors::from_json(&serde_json::json!({"bg": "#202024"}))
    }

    #[test]
    fn a_flowchart_is_drawn_once_and_found_the_second_time() {
        let dir = std::env::temp_dir().join(format!("yzc-mmd-{}", std::process::id()));
        let src = "flowchart LR\n  A[User] --> B[Agent]\n  B --> C[Shell]";
        let a = draw(src, &colors(), &dir).unwrap();
        assert!(a.file.starts_with("mmd/") && a.file.ends_with(".png"));
        assert!(a.w > 100.0 && a.h > 20.0, "{a:?}");
        let modified = std::fs::metadata(dir.join(&a.file)).unwrap().modified().unwrap();
        let b = draw(src, &colors(), &dir).unwrap();
        assert_eq!(a, b);
        assert_eq!(std::fs::metadata(dir.join(&b.file)).unwrap().modified().unwrap(), modified);
        let other = draw(src, &Colors::from_json(&serde_json::json!({"bg": "#ffffff"})), &dir).unwrap();
        assert_ne!(other.file, a.file);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_isnt_a_diagram_is_an_error_not_a_panic() {
        let dir = std::env::temp_dir().join(format!("yzc-mmd-bad-{}", std::process::id()));
        assert!(draw("", &colors(), &dir).is_err());
        assert!(draw(&"x".repeat(MAX_SOURCE + 1), &colors(), &dir).is_err());
        let _ = draw("flowchart LR\n  A[[[ --> ", &colors(), &dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_diagram_cannot_read_files() {
        let dir = std::env::temp_dir().join(format!("yzc-mmd-img-{}", std::process::id()));
        let src = "flowchart LR\n  A[\"<img src='/etc/hosts'>\"] --> B";
        let _ = draw(src, &colors(), &dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_same_diagram_drawn_at_once_from_many_threads_is_one_file() {
        let dir = std::env::temp_dir().join(format!("yzc-mmd-many-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let src = "flowchart TD\n  A[全形] --> B[🙂]";
        let drawn: Vec<Drawn> = std::thread::scope(|s| {
            let all: Vec<_> = (0..8).map(|_| s.spawn(|| draw(src, &colors(), &dir).unwrap())).collect();
            all.into_iter().map(|t| t.join().unwrap()).collect()
        });
        assert!(drawn.iter().all(|d| *d == drawn[0]), "{drawn:?}");
        let files: Vec<String> = std::fs::read_dir(dir.join("mmd"))
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into())
            .collect();
        assert_eq!(files, [drawn[0].file.trim_start_matches("mmd/")]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sans_and_monospace_are_the_first_of_ours_this_computer_has() {
        let have = |f: &[&str]| f.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(pick(&have(&["Arial", "Segoe UI", "Consolas"]), &SANS).as_deref(), Some("Segoe UI"));
        assert_eq!(pick(&have(&["Noto Sans", "DejaVu Sans"]), &SANS).as_deref(), Some("DejaVu Sans"));
        assert_eq!(pick(&have(&["Noto Sans Mono", "DejaVu Sans Mono"]), &MONO).as_deref(), Some("DejaVu Sans Mono"));
        assert_eq!(pick(&have(&["Some Font"]), &SANS).as_deref(), Some("Some Font"), "else the first there is");
        assert_eq!(pick(&[], &SANS), None);
    }
}
