//! A live mark in a row of a virtual list, in a cached view nested in another:
//! where the chat draws them. The renderer of the test window hands the scene
//! over, so a test sees the sprites GPUI will move, and what each frame costs.
#![cfg(not(windows))]
use super::*;
use gpui::{AnyWindowHandle, Entity, HeadlessAppContext, PlatformHeadlessRenderer, Scene, SpriteAnimationId};
use herdr_shell::{HostModule, ShellRoot, ShellRuntime, policy::Policy};
use std::f32::consts::TAU;

struct Root(Entity<ShellRoot>);
impl gpui::Render for Root {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        self.0.clone()
    }
}

/// What the last captured scene holds: the turn each moving sprite was painted
/// at, and the time to encode the scene for the screen.
#[derive(Default)]
struct Seen {
    turns: Vec<f32>,
    encode: Duration,
}

struct Reader(Box<dyn PlatformHeadlessRenderer>, Rc<RefCell<Seen>>);
impl PlatformHeadlessRenderer for Reader {
    fn render_scene_to_image(&mut self, scene: &Scene, size: gpui::Size<gpui::DevicePixels>) -> anyhow::Result<image::RgbaImage> {
        let moving = scene.monochrome_sprites.iter().filter(|s| s.animation != SpriteAnimationId::NONE);
        let mut seen = self.1.borrow_mut();
        seen.turns = moving.map(|s| s.transformation.rotation_scale).map(|[[cos, _], [sin, _]]| sin.atan2(cos)).collect();
        let started = Instant::now();
        for _ in 0..200 {
            self.0.render_scene(scene, size)?;
        }
        seen.encode = started.elapsed() / 200;
        self.0.render_scene_to_image(scene, size)
    }
    fn render_scene(&mut self, scene: &Scene, size: gpui::Size<gpui::DevicePixels>) -> anyhow::Result<()> {
        self.0.render_scene(scene, size)
    }
    fn sprite_atlas(&self) -> Arc<dyn gpui::PlatformAtlas> {
        self.0.sprite_atlas()
    }
}

/// The bundled Geist, read here: a native text system wants the main thread. It
/// shapes and gives the outlines, and rasterizes nothing.
struct Geist(ttf_parser::Face<'static>, gpui::NoopTextSystem);

impl gpui::PlatformTextSystem for Geist {
    fn font_table(&self, _: FontId, tag: [u8; 4]) -> Option<Vec<u8>> {
        self.0.raw_face().table(ttf_parser::Tag::from_bytes(&tag)).map(<[u8]>::to_vec)
    }
    fn layout_line(&self, text: &str, font_size: gpui::Pixels, runs: &[gpui::FontRun]) -> gpui::LineLayout {
        let em = |units: f32| font_size * (units / f32::from(self.0.units_per_em()));
        let mut at = px(0.);
        let glyphs = text.char_indices().map(|(index, c)| {
            let id = self.0.glyph_index(c).unwrap_or_default();
            let position = gpui::point(at, px(0.));
            at += em(f32::from(self.0.glyph_hor_advance(id).unwrap_or(0)));
            gpui::ShapedGlyph { id: gpui::GlyphId(id.0.into()), position, index, is_emoji: false }
        });
        let runs = vec![gpui::ShapedRun { font_id: runs.first().map_or(FontId(0), |r| r.font_id), glyphs: glyphs.collect() }];
        let (ascent, descent) = (em(self.0.ascender().into()), em(f32::from(-self.0.descender())));
        gpui::LineLayout { font_size, width: at, ascent, descent, runs, len: text.len() }
    }
    fn add_fonts(&self, fonts: Vec<std::borrow::Cow<'static, [u8]>>) -> anyhow::Result<()> { self.1.add_fonts(fonts) }
    fn all_font_names(&self) -> Vec<String> { self.1.all_font_names() }
    fn font_id(&self, font: &gpui::Font) -> anyhow::Result<FontId> { self.1.font_id(font) }
    fn font_metrics(&self, id: FontId) -> gpui::FontMetrics { self.1.font_metrics(id) }
    fn typographic_bounds(&self, id: FontId, glyph: gpui::GlyphId) -> anyhow::Result<gpui::Bounds<f32>> { self.1.typographic_bounds(id, glyph) }
    fn advance(&self, id: FontId, glyph: gpui::GlyphId) -> anyhow::Result<gpui::Size<f32>> { self.1.advance(id, glyph) }
    fn glyph_for_char(&self, id: FontId, c: char) -> Option<gpui::GlyphId> { self.1.glyph_for_char(id, c) }
    fn glyph_raster_bounds(&self, params: &gpui::RenderGlyphParams) -> anyhow::Result<gpui::Bounds<gpui::DevicePixels>> { self.1.glyph_raster_bounds(params) }
    fn rasterize_glyph(&self, params: &gpui::RenderGlyphParams, bounds: gpui::Bounds<gpui::DevicePixels>) -> anyhow::Result<(gpui::Size<gpui::DevicePixels>, Vec<u8>)> { self.1.rasterize_glyph(params, bounds) }
    fn recommended_rendering_mode(&self, id: FontId, size: gpui::Pixels) -> gpui::TextRenderingMode { self.1.recommended_rendering_mode(id, size) }
}

/// The one icon the rows below draw by its path.
struct Icon;
impl gpui::AssetSource for Icon {
    fn load(&self, path: &str) -> anyhow::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        Ok((path == "icons/spin.svg").then(|| ORBIT.into()))
    }
    fn list(&self, _: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

struct Rig {
    cx: HeadlessAppContext,
    window: AnyWindowHandle,
    runtime: Rc<ShellRuntime>,
    seen: Rc<RefCell<Seen>>,
    open: Rc<Cell<bool>>,
    /// When the app, and so its clock of timed poses, started.
    started: Instant,
    dir: std::path::PathBuf,
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A mark that asks for each of its frames, as a native component usually would.
fn restless(_: ComponentArgs<'_>, _: &mut Window, _: &mut App) -> AnyElement {
    gpui::canvas(|_, _, _| {}, |_, _, window, _| window.request_animation_frame()).size(px(15.)).into_any_element()
}

const DARK: u32 = 0x18181b;

/// Forty rows with `row` in the third, in a cached view under one that renders
/// again a second in. `open()` is the test's to change; it is read each second.
fn rig(row: &str, less_motion: bool) -> Rig {
    let geist = ttf_parser::Face::parse(include_bytes!("../../../assets/fonts/Geist.ttf"), 0).unwrap();
    let text = Arc::new(Geist(geist, gpui::NoopTextSystem::new()));
    let seen = Rc::new(RefCell::new(Seen::default()));
    let given = seen.clone();
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(Icon), move || {
        Ok(gpui_platform::current_headless_renderer()?.map(|r| Box::new(Reader(r, given.clone())) as _))
    });
    let started = cx.background_executor().now();
    cx.update(herdr_shell::init);
    cx.update(|cx| cx.set_reduce_motion(less_motion));
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = crate::test_tmp().join(format!("yuzora-live-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let main = r##"
import { View, div, svg } from "gpui-kit";
import { v_flex, v_virtual_list } from "gpui-base";
import { Spark, Orbit, Pulse, Shimmer, Chevron } from "yuzora:chat";
import { Restless, open } from "fixture";
class Thread extends View {
  init(_props, cx) { this.open = open(); cx.timer.every(1000, (cx) => { if (open() !== this.open) { this.open = open(); cx.notify(); } }); }
  render() {
    const open = this.open;
    return v_virtual_list("rows", 40, 28, (i) => "r" + i, (range) => {
      const out = [];
      for (let i = range.start; i < range.end; i++) out.push(div().h(28).flex().child(i === 2 ? ROW : "row " + i));
      return out;
    }).size_full();
  }
}
export default class Demo extends View {
  init(_props, cx) { this.n = 0; this.thread = cx.new(Thread, {}); cx.timer.after(5000, (cx) => { this.n++; cx.notify(); }); }
  render() {
    return v_flex().size_full().bg("#18181b").font_family("Geist").child(div().h(20).child("key " + this.n)).child(div().flex_1().child(this.thread.cached()));
  }
}
"##;
    std::fs::write(dir.join("main.js"), main.replace("ROW", row)).unwrap();
    let open = Rc::new(Cell::new(false));
    let read = open.clone();
    let fixture = HostModule::new("fixture").component("Restless", restless).function("open", move |_| Ok(HostValue::Bool(read.get())));
    let policy = Policy::new().with_host_module(super::super::host_module()).unwrap().with_host_module(fixture).unwrap();
    herdr_shell::policy::set_default(policy);
    let runtime = ShellRuntime::new_isolated().unwrap();
    let window = cx
        .open_window(size(px(300.), px(400.)), |window, cx| {
            let root = runtime.try_load(&dir, window, cx).unwrap();
            gpui::AppContext::new(cx, |_| Root(root))
        })
        .unwrap()
        .into();
    let mut rig = Rig { cx, window, runtime, seen, open, started, dir };
    rig.play(10);
    rig
}

impl Rig {
    /// `frames` of 10 ms. A frame draws only what asked to be drawn, as on screen.
    fn play(&mut self, frames: usize) {
        for _ in 0..frames {
            self.cx.advance_clock(Duration::from_millis(10));
            self.cx.run_until_parked();
            self.cx.update_window(self.window, |_, window, cx| window.simulate_next_frame(cx)).unwrap();
            self.cx.run_until_parked();
        }
    }

    /// Renders of a script, rows asked of a script, views built.
    fn work(&self) -> (u64, u64, u64) {
        let m = self.runtime.read_metrics();
        (m.script_renders(), m.frame_script_calls(), m.materializations())
    }

    fn capture(&mut self) -> (image::RgbaImage, Vec<f32>) {
        let image = self.cx.capture_screenshot(self.window).unwrap();
        (image, self.seen.borrow().turns.clone())
    }

    /// The box around what isn't background in the third row, in device pixels.
    fn ink(&mut self) -> (u32, u32, u32, u32) {
        let image = self.capture().0;
        let ground = gpui::rgb(DARK);
        let ground = [ground.r, ground.g, ground.b].map(|v| (v * 255.) as i32);
        let row = 152..208;
        let mut found = (u32::MAX, u32::MAX, 0, 0);
        for (x, y, p) in image.enumerate_pixels().filter(|(_, y, _)| row.contains(y)) {
            if (0..3).any(|i| (i32::from(p[i]) - ground[i]).abs() > 24) {
                found = (found.0.min(x), found.1.min(y), found.2.max(x), found.3.max(y));
            }
        }
        found
    }
}

const SPARK_ROW: &str = r##"Spark.new("s", { size: 15, color: "#2dd4bf", accent: "#38bdf8", live: LIVE })"##;
const ORBIT_ROW: &str = r##"Orbit.new("o", { size: 18, color: "#2dd4bf", live: LIVE })"##;
const WHEEL_ROW: &str = r##"Orbit.new("w", { size: 14, colors: ["#818cf8", "#e879f9", "#38bdf8"], period: 1600, live: LIVE })"##;
const SPIN_ROW: &str = r##"svg("icons/spin.svg").size(12).text_color("#ff5500").spin(900)"##;
const PULSE_ROW: &str = r##"Pulse.new("p", { size: 8, color: "#c084fc", low: 0.45 })"##;
const PULSE_TO_ROW: &str = r##"Pulse.new("p", { size: 6, color: "#818cf8", to: "#d946ef", low: 0.3 })"##;
const SHIMMER_ROW: &str = r##"Shimmer.new("t", { text: "Thinking", size: 13, base: "#f4f4f5", highlight: "#2dd4bf", live: LIVE, weight: 500 })"##;

#[test]
fn a_live_mark_in_a_list_row_moves_without_a_script_or_a_redraw() {
    // Under an opacity that a hover changes, and beside an open popover, the shell keeps a spinner in its view.
    let shifting = format!("div().hover((s) => s.opacity(0.9)).child({SPIN_ROW})");
    let rows = [(SPARK_ROW, 3), (ORBIT_ROW, 1), (WHEEL_ROW, 3), (PULSE_ROW, 1), (PULSE_TO_ROW, 2), (SHIMMER_ROW, 2 * STRIPS), (SPIN_ROW, 1), (&shifting, 1)];
    for (row, sprites) in rows {
        let mut rig = rig(&row.replace("LIVE", "true"), false);
        assert_eq!(rig.capture().1.len(), sprites, "{row}: painted as sprites GPUI moves");
        let before = rig.work();
        rig.play(200);
        assert_eq!(rig.work(), before, "{row}: two seconds of it ask nothing of anyone");
        let asked = rig.cx.update_window(rig.window, |_, window, cx| window.simulate_next_frame(cx)).unwrap();
        assert_eq!(asked, 0, "{row}: no frame of its own");
        rig.play(300);
        let after = rig.work();
        assert_eq!((after.0 - before.0, after.1 - before.1), (1, 0), "{row}: the view around it rendered, its row did not");
        assert_eq!(rig.capture().1.len(), sprites, "{row}: and it moves on in the reused frame");
    }
    // What the counters say of a mark that asks for its frames.
    let mut rig = rig(r#"Restless.new("r", {})"#, false);
    let before = rig.work();
    rig.play(100);
    assert!(rig.work().1 - before.1 >= 100, "{:?} -> {:?}: every frame asks the script for the rows", before, rig.work());
}

#[test]
fn a_mark_is_still_when_it_is_done_or_less_motion_is_asked_for() {
    for (row, name) in [(SPARK_ROW, "spark"), (ORBIT_ROW, "orbit"), (WHEEL_ROW, "wheel")] {
        let mut boxes = Vec::new();
        for (live, less) in [("false", false), ("true", true)] {
            let mut rig = rig(&row.replace("LIVE", live), less);
            assert_eq!(rig.capture().1, [] as [f32; 0], "{name}, live {live}, less motion {less}");
            let ink = rig.ink();
            assert!(ink.2 > ink.0 + 20, "{name}, live {live}, less motion {less}: it is drawn: {ink:?}");
            boxes.push(ink);
        }
        assert_eq!(boxes[0], boxes[1], "{name}");
    }
    for (live, less) in [("false", false), ("true", true)] {
        let mut rig = rig(&SHIMMER_ROW.replace("LIVE", live), less);
        assert_eq!(rig.capture().1, [] as [f32; 0], "shimmer, live {live}, less motion {less}");
    }
}

// A live shimmer draws its text from outlines, a still one has GPUI draw it: what
// follows the text may not jump when the light goes out.
#[test]
fn a_shimmer_takes_the_same_room_live_and_still() {
    let row = |live: &str| format!("div().flex().child({}).child(div().w(4).h(18).bg('#ff0000'))", SHIMMER_ROW.replace("LIVE", live));
    let (lit, bar) = (rig(&row("true"), false).ink(), rig(&row("false"), false).ink());
    assert_eq!((lit.2, lit.3), (bar.2, bar.3));
    let text = rig(&SHIMMER_ROW.replace("LIVE", "true"), false).ink();
    assert!(text.0 <= 4 && bar.0 - text.2 <= 5, "the outlines fill the room of the text: {text:?} before {bar:?}");
}

// GPUI keeps the picture of every text that was ever lit.
#[test]
fn only_so_many_texts_are_ever_lit() {
    let row = r##"div().relative().size(100).children(Array.from({ length: COUNT }, (_, i) => div().absolute().top(0).left(0)
        .child(Shimmer.new("t" + i, { text: "t" + i, size: 13, base: "#f4f4f5", highlight: "#2dd4bf", live: true }))))"##;
    for (count, lit) in [(LIT_TEXTS - 1, LIT_TEXTS - 1), (LIT_TEXTS + 20, LIT_TEXTS)] {
        let mut rig = rig(&row.replace("COUNT", &count.to_string()), false);
        assert_eq!(rig.capture().1.len(), lit * 2 * STRIPS, "{count} texts");
    }
    assert_eq!(rig(&SHIMMER_ROW.replace("LIVE", "true"), false).capture().1.len(), 0, "a new one is drawn plain");
}

#[test]
fn dark_text_is_lit_with_its_own_weight() {
    assert_eq!(heavier(gpui::black()), 0.);
    if cfg!(target_os = "macos") {
        assert!((heavier(gpui::white()) - 0.02).abs() < 1e-4);
    }
}

#[test]
fn a_quarter_ends_at_rest_however_late_the_redraw() {
    let lap = LAP.as_secs_f32();
    let into = TURN.as_secs_f32() / lap;
    let at = |(from, to): (f32, f32), share: f32| from + (to - from) * share;
    for (from, rest) in [(0., FRAC_PI_2), (FRAC_PI_2, 0.), (0.4, 0.)] {
        for starts in [0., 0.3, 0.99] {
            let [turning, resting] = quarter(from, rest, starts).unwrap();
            let seen = |pose: [(f32, f32); 2], ms: f32| {
                let share = starts + ms / 1000. / lap;
                (at((pose[0].0, pose[1].0), share), at((pose[0].1, pose[1].1), share).clamp(0., 1.))
            };
            for (ms, turn) in [(0., from), (100., (from + rest) / 2.), (190., from + (rest - from) * 0.95)] {
                let (now, alpha) = seen(turning, ms);
                assert!((now - turn).abs() < 0.01 && alpha > 0.99, "{from} to {rest}, {ms} ms from {starts}: {now} at {alpha}");
                assert_eq!(seen(resting, ms).1, 0., "one at a time");
            }
            for late in [206., 300., 400.] {
                assert_eq!(seen(turning, late).1, 0., "{late} ms from {starts}: the turning one is gone");
                assert_eq!(seen(resting, late), (rest, 1.));
            }
        }
    }
    assert_eq!(quarter(0., FRAC_PI_2, 1. - into / 2.), None, "the lap starts over in it");
}

#[test]
fn a_chevron_turns_for_its_quarter_and_then_rests() {
    let mut rig = rig(r##"Chevron.new("c", { size: 14, color: "#ffffff", open })"##, false);
    let right = rig.capture();
    assert_eq!(right.1, [] as [f32; 0]);
    let before = rig.work();
    rig.play(300);
    assert_eq!(rig.work(), before, "at rest it asks for nothing");
    for (open, from, way) in [(true, 0., FRAC_PI_2), (false, FRAC_PI_2, -FRAC_PI_2)] {
        rig.open.set(open);
        let mut waited = 0;
        while rig.capture().1.is_empty() {
            rig.play(1);
            waited += 1;
            assert!(waited < 110, "it turns when open changes");
        }
        let before = rig.work();
        // Where GPUI poses it at this moment: the turn it was painted with is that of
        // the start of a lap, and every step of this clock was a whole 10 ms.
        let elapsed = rig.cx.background_executor().now() - rig.started;
        let turns = rig.capture().1;
        assert_eq!(turns.len(), 2, "the turning one, and the one at rest to come");
        let now = turns[0] + way * (elapsed.as_secs_f32() % LAP.as_secs_f32() / TURN.as_secs_f32());
        let apart = (now - from).rem_euclid(TAU);
        assert!(apart.min(TAU - apart) < 0.12, "open {open}: it starts from where it was, not {apart} away");
        rig.play(22);
        assert_eq!(rig.work(), before, "open {open}: the turn runs no script");
        rig.play(5);
        assert_eq!(rig.capture().1, [] as [f32; 0], "open {open}: at rest");
        assert_eq!(rig.work().1 - before.1, 2, "open {open}: one redraw, which asks for the rows to measure and to place them");
    }
    assert_eq!(rig.capture().0, right.0, "closed again it is what it was");
}

#[test]
fn a_fade_takes_only_its_turn() {
    let at = |(from, to): (f32, f32), share: f32| (from + (to - from) * share).clamp(0., 1.);
    let up = fade(0.4, 0.6);
    assert_eq!([0., 0.4, 0.6, 1.].map(|s| (at(up, s) * 1000.).round()), [0., 0., 1000., 1000.]);
    let down = fade(0.6, 0.4);
    assert_eq!([0., 0.4, 0.6, 1.].map(|s| (at(down, s) * 1000.).round()), [1000., 1000., 0., 0.]);
    for i in 0..STRIPS {
        let middle = passes((i as f32 + 0.5) / STRIPS as f32);
        let plain = |s| at(fade(middle, middle - GLOW), s).max(at(fade(middle, middle + GLOW), s));
        assert!(plain(middle) < 1e-3, "strip {i} is lit when the light is over it");
        assert!((plain(0.) - 1.).abs() < 1e-3 && (plain(1.) - 1.).abs() < 1e-3, "strip {i} starts over unseen");
    }
}

/// `scripts/yuzora/test-isolated -p herdr-app cost_of_a_live_mark -- --ignored --nocapture`
#[test]
#[ignore = "a measurement"]
fn cost_of_a_live_mark() {
    for (name, row) in [("none", r#""row""#.to_owned()), ("spark", SPARK_ROW.replace("LIVE", "true")), ("orbit", ORBIT_ROW.replace("LIVE", "true")), ("shimmer", SHIMMER_ROW.replace("LIVE", "true")), ("restless", r#"Restless.new("r", {})"#.into())] {
        let mut rig = rig(&row, false);
        rig.capture();
        let (encode, sprites) = (rig.seen.borrow().encode, rig.seen.borrow().turns.len());
        let before = rig.work();
        let started = Instant::now();
        rig.play(200);
        let frame = started.elapsed() / 200;
        let after = rig.work();
        println!("{name:9} {sprites:2} moving sprites, present {encode:?}, rows asked per frame {}, a frame's other work {frame:?}", (after.1 - before.1) as f32 / 200.);
    }
}
