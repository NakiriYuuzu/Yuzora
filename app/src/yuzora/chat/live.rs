//! The chat's live marks, after KokonutUI (docs/beta2/motion.md, 〈例外：chat 的執行中標記〉).
//! A live one is painted once: GPUI poses its sprites again before each present,
//! so no view renders and no list row is asked for while it moves. A timed
//! pose repeats for good and is the same for every sprite of one period, which
//! is what the arithmetic here works around.

use gpui::{
    Animation, AnimationExt as _, AnyElement, App, Easing, ElementId, FontId, FontWeight, Global, Hsla, IntoElement, ParentElement as _, RenderOnce, Rgba, ShapedLine, SharedString, Styled as _,
    TimedTransformation, Transformation, Window, div, px, radians, size, svg,
};
use herdr_shell::{ComponentArgs, HostValue};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};
use std::fmt::Write as _;
use std::rc::Rc;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use crate::settings::z;

const SPARK: &[u8] = include_bytes!("../../../defaults/mods/yuzora-chat/icons/spark.svg");
const ORBIT: &[u8] = include_bytes!("../../../defaults/mods/yuzora-chat/icons/orbit.svg");
const CHEVRON: &[u8] = include_bytes!("../../../defaults/mods/yuzora-chat/icons/chevron-right.svg");

/// Presents a second while only these move. Each one draws the whole window again: a chat at work costs the machine no
/// more than one drawn by its script did (docs/beta2/motion.md). The light of a shimmer still goes less than a letter a step.
const FPS: f32 = 10.;
const DOT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><circle cx="4" cy="4" r="4"/></svg>"#;
/// The same, clear at the top left and solid at the bottom right.
const DOT_END: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><linearGradient id="g" x2="1" y2="1"><stop stop-opacity="0"/><stop offset="1"/></linearGradient><circle cx="4" cy="4" r="4" fill="url(#g)"/></svg>"##;
const SPARK_MS: u64 = 1150;
/// There and back.
const PULSE_MS: u64 = 1000;
const ORBIT_MS: f64 = 900.;
const SHIMMER_MS: u64 = 1600;

fn number(props: &HostValue, name: &str, or: f64) -> f32 {
    props.get(name).and_then(HostValue::as_number).unwrap_or(or) as f32
}

fn flag(props: &HostValue, name: &str) -> bool {
    props.get(name).and_then(HostValue::as_bool).unwrap_or(false)
}

fn color(props: &HostValue, name: &str) -> Option<Hsla> {
    Rgba::try_from(props.get(name)?.as_str()?).ok().map(Hsla::from)
}

fn paint(props: &HostValue) -> Hsla {
    color(props, "color").unwrap_or_else(|| gpui::rgb(0x808080).into())
}

fn period(ms: u64) -> TimedTransformation {
    TimedTransformation::new(Duration::from_millis(ms)).with_max_fps(FPS)
}

/// An alpha that is 0 at the share `off` of a period and 1 at the share `on`,
/// as its values at the start and the end. GPUI clamps an alpha when it paints,
/// so outside the two it stays put: that is how a sprite takes only its turn.
fn fade(off: f32, on: f32) -> (f32, f32) {
    (off / (off - on), (1. - off) / (on - off))
}

fn pose(turn: f32, scale: f32, alpha: f32) -> Transformation {
    Transformation::rotate(radians(turn)).with_scaling(size(scale, scale)).with_alpha(alpha)
}

/// A quarter turn that dips to 0.8 half way (0.35 s in), then settles and waits:
/// one sprite speeds up to the dip, one slows down from it.
fn turns() -> [TimedTransformation; 2] {
    const DIP: f32 = 350. / SPARK_MS as f32;
    const OVERLAP: f32 = 0.02;
    let sped = DIP * DIP;
    let slowed = 1. - (1. - DIP).powi(5);
    let up = fade(DIP + OVERLAP, DIP);
    let down = fade(DIP - OVERLAP, DIP);
    [
        period(SPARK_MS)
            .from(pose(0., 1., up.0))
            .to(pose(FRAC_PI_4 / sped, 1. - 0.2 / sped, up.1))
            .with_easing(Easing::Quadratic)
            .with_alpha_easing(Easing::Linear),
        period(SPARK_MS)
            .from(pose(FRAC_PI_2 - FRAC_PI_4 / (1. - slowed), 1. - 0.2 / (1. - slowed), down.0))
            .to(pose(FRAC_PI_2, 1., down.1))
            .with_easing(Easing::EaseOutQuint)
            .with_alpha_easing(Easing::Linear),
    ]
}

pub fn spark(args: ComponentArgs<'_>, _: &mut Window, cx: &mut App) -> AnyElement {
    let props = args.props();
    let (size, color_) = (number(props, "size", 15.), paint(props));
    let star = || svg().data(SPARK).absolute().inset_0().size(z(size)).text_color(color_);
    let mark = div().flex_none().relative().size(z(size));
    if !flag(props, "live") || cx.reduce_motion() {
        return mark.child(star()).into_any_element();
    }
    // The small one, in the corner of the 20 px box a 15 px spark is centered in.
    let out = z(-size / 6.);
    let wink = svg()
        .data(SPARK)
        .absolute()
        .top(out)
        .right(out)
        .size(z(size * 0.4))
        .text_color(color(props, "accent").unwrap_or(color_))
        .with_timed_transformation(
            period(SPARK_MS).from(pose(0., 0.4, 0.)).to(pose(0., 1., 1.)).with_easing(Easing::EaseInOut).alternate(),
        );
    mark.children(turns().map(|t| star().with_timed_transformation(t))).child(wink).into_any_element()
}

/// Part of a ring, clockwise from the top (in degrees): clear at `from`, solid from `to` on, till `end`.
fn arc(from: f32, to: f32, end: f32) -> String {
    const STEPS: u8 = 12;
    let at = |degrees: f32| {
        let (x, y) = degrees.to_radians().sin_cos();
        format!("{:.2} {:.2}", 7. + 6.2 * x, 7. - 6.2 * y)
    };
    // One arc over the other, each as much as the colour still lacks there.
    (0..STEPS).fold(String::new(), |mut arcs, i| {
        let start = from + (to - from) * f32::from(i) / f32::from(STEPS);
        let (large, clockwise) = (u8::from((end - start).abs() > 180.), u8::from(end > start));
        let _ = write!(arcs, r#"<path d="M{}A6.2 6.2 0 {large} {clockwise} {}" stroke-opacity="{:.4}"/>"#, at(start), at(end), 1. / f32::from(STEPS - i));
        arcs
    })
}

/// A ring of three colours, each running into the next and the last into the first: one layer a colour,
/// as a sprite has only one. The ends lie under, or over, a stretch where the layer on top is solid.
fn wheel() -> &'static [String; 3] {
    static LAYERS: LazyLock<[String; 3]> = LazyLock::new(|| {
        [r#"<circle cx="7" cy="7" r="6.2"/>"#.into(), arc(0., 120., 240.), arc(120., 240., 245.) + &arc(360., 240., 235.)]
            .map(|d| format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 14 14" fill="none" stroke="#000" stroke-width="1.6">{d}</svg>"##))
    });
    &LAYERS
}

pub fn orbit(args: ComponentArgs<'_>, _: &mut Window, _: &mut App) -> AnyElement {
    let props = args.props();
    let size = z(number(props, "size", 18.));
    let turn = TimedTransformation::rotation(Duration::from_millis(number(props, "period", ORBIT_MS) as u64), Transformation::default());
    let ring = |data: &[u8], color: Hsla| {
        let ring = svg().data(data).flex_none().size(size).text_color(color);
        if flag(props, "live") { ring.with_timed_transformation(turn.with_max_fps(FPS)) } else { ring }
    };
    let colors = props.get("colors").and_then(HostValue::as_array).unwrap_or_default();
    let colors: Vec<Hsla> = colors.iter().filter_map(|c| Rgba::try_from(c.as_str()?).ok()).map(Hsla::from).collect();
    if colors.len() != 3 {
        return ring(ORBIT, paint(props)).into_any_element();
    }
    let layers = wheel().iter().zip(colors).map(|(layer, color)| ring(layer.as_bytes(), color).absolute().inset_0());
    div().flex_none().relative().size(size).children(layers).into_any_element()
}

pub fn pulse(args: ComponentArgs<'_>, _: &mut Window, cx: &mut App) -> AnyElement {
    let props = args.props();
    let size = z(number(props, "size", 8.));
    let low = Transformation::alpha(number(props, "low", 0.45));
    let beat = period(PULSE_MS).from(Transformation::alpha(1.)).to(low).with_easing(Easing::EaseInOut).alternate();
    let dot = |data: &[u8], color: Hsla| {
        let dot = svg().data(data).flex_none().size(size).text_color(color);
        if cx.reduce_motion() { dot } else { dot.with_timed_transformation(beat) }
    };
    let Some(to) = color(props, "to") else { return dot(DOT, paint(props)).into_any_element() };
    let layers = [dot(DOT, paint(props)), dot(DOT_END, to)].map(|dot| dot.absolute().inset_0());
    div().flex_none().relative().size(size).children(layers).into_any_element()
}

pub fn shimmer(args: ComponentArgs<'_>, _: &mut Window, _: &mut App) -> AnyElement {
    let props = args.props();
    let base = color(props, "base").unwrap_or_else(|| paint(props));
    Shimmer {
        text: props.get("text").and_then(HostValue::as_str).unwrap_or_default().replace('\n', " ").into(),
        size: number(props, "size", 13.),
        weight: props.get("weight").and_then(HostValue::as_number).map(|w| FontWeight(w as f32)),
        base,
        highlight: color(props, "highlight").unwrap_or(base),
        live: flag(props, "live"),
    }
    .into_any_element()
}

/// Text a light passes over. It is made during layout, where the font of the
/// elements around it is known.
#[derive(IntoElement)]
struct Shimmer {
    text: SharedString,
    size: f32,
    weight: Option<FontWeight>,
    base: Hsla,
    highlight: Hsla,
    live: bool,
}

/// Strips the text is lit in, whatever its length.
const STRIPS: usize = 16;
/// More than this is not lit: each strip carries the outline of the whole text.
const LIT_CHARS: usize = 40;

/// The light over the point `x` (0 to 1 of the width): when its middle passes,
/// as a share of the period. It starts and ends a quarter of the width outside.
fn passes(x: f32) -> f32 {
    (x + 0.25) / 1.5
}

/// How long the light takes to come up, and to go, as a share of the period.
/// Kokonut's band is a little wider (0.2) and jumps when it starts over.
const GLOW: f32 = 0.25 / 1.5;

impl RenderOnce for Shimmer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut style = window.text_style();
        if let Some(weight) = self.weight {
            style.font_weight = weight;
        }
        let (font_size, height) = (z(self.size), z((self.size * 1.5).round()));
        let line = window.text_system().shape_line(self.text.clone(), font_size, &[style.to_run(self.text.len())], None);
        let (weight, width) = (style.font_weight, line.width.ceil());
        let frame = div().flex_none().relative().w(width).h(height);
        let outline = (self.live && !cx.reduce_motion() && self.text.chars().count() <= LIT_CHARS)
            .then(|| outline(&line, f32::from(width), f32::from(height), weight, heavier(self.base), window))
            .flatten();
        let Some(outline) = outline else {
            return frame
                .whitespace_nowrap()
                .text_size(font_size)
                .line_height(height)
                .font_weight(weight)
                .text_color(self.base)
                .child(self.text);
        };
        let text = |color| svg().data(&outline).absolute().top_0().w(width).h(height).text_color(color);
        let (scale, share) = (window.scale_factor(), 1. / STRIPS as f32);
        let edge = |i: usize| px((f32::from(width) * i as f32 * share * scale).round() / scale);
        // The lit text lies under two plain ones: the first fades out as the light
        // comes, the second fades in as it leaves. Both ends of the period look
        // the same, so it starts over unseen.
        frame.child(text(self.highlight).left_0()).children((0..STRIPS).map(|i| {
            let (left, at) = (edge(i), passes((i as f32 + 0.5) * share));
            let plain = |(from, to)| {
                text(self.base).left(-left).with_timed_transformation(
                    period(SHIMMER_MS).from(Transformation::alpha(from)).to(Transformation::alpha(to)),
                )
            };
            div()
                .absolute()
                .top_0()
                .left(left)
                .w(edge(i + 1) - left)
                .h(height)
                .overflow_hidden()
                .child(plain(fade(at, at - GLOW)))
                .child(plain(fade(at, at + GLOW)))
        }))
    }
}

struct Path {
    d: String,
    x: f32,
    y: f32,
    scale: f32,
}

impl Path {
    fn put(&mut self, op: char, points: &[(f32, f32)]) {
        self.d.push(op);
        for (x, y) in points {
            let _ = write!(self.d, "{:.2} {:.2} ", self.x + x * self.scale, self.y - y * self.scale);
        }
    }
}

impl ttf_parser::OutlineBuilder for Path {
    fn move_to(&mut self, x: f32, y: f32) {
        self.put('M', &[(x, y)]);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.put('L', &[(x, y)]);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.put('Q', &[(x1, y1), (x, y)]);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.put('C', &[(x1, y1), (x2, y2), (x, y)]);
    }
    fn close(&mut self) {
        self.d.push('Z');
    }
}

type OutlineKey = (FontId, SharedString, [u32; 4]);

/// GPUI keeps the picture of an outline for as long as the app runs, so only so many texts are ever lit
/// (some 90 KB each): room for the few words the chat lights, in every zoom and theme. Later ones are plain.
const LIT_TEXTS: usize = 64;

/// How much a glyph's strokes gain when GPUI draws it, as a share of the font size: macOS
/// draws light text heavier than its outlines, and dark text just so.
fn heavier(color: Hsla) -> f32 {
    let Rgba { r, g, b, .. } = color.into();
    if cfg!(target_os = "macos") { 0.02 * (0.2126 * r + 0.7152 * g + 0.0722 * b) } else { 0. }
}

thread_local! {
    static OUTLINES: RefCell<HashMap<OutlineKey, Option<Arc<[u8]>>>> = RefCell::default();
}

/// The line as an SVG of its glyphs, placed as GPUI places them: only an SVG can
/// be posed in time. None for a font without outlines (or an emoji), which is
/// then drawn plain.
fn outline(line: &ShapedLine, width: f32, height: f32, weight: FontWeight, heavier: f32, window: &Window) -> Option<Arc<[u8]>> {
    let key = (line.runs.first()?.font_id, line.text.clone(), [width, f32::from(line.font_size), weight.0, heavier].map(f32::to_bits));
    OUTLINES.with(|o| {
        let mut o = o.borrow_mut();
        if let Some(known) = o.get(&key) {
            return known.clone();
        }
        if o.len() >= LIT_TEXTS {
            return None;
        }
        let made = draw(line, width, height, weight, heavier, window);
        o.insert(key, made.clone());
        made
    })
}

fn draw(line: &ShapedLine, width: f32, height: f32, weight: FontWeight, heavier: f32, window: &Window) -> Option<Arc<[u8]>> {
    let (ascent, descent) = (f32::from(line.ascent), f32::from(line.descent));
    let baseline = (height - ascent - descent) / 2. + ascent;
    let mut path = Path { d: String::new(), x: 0., y: 0., scale: 1. };
    for run in &line.runs {
        let table = |tag: &[u8; 4]| window.text_system().font_table(run.font_id, *tag);
        let [head, hhea, maxp] = [table(b"head")?, table(b"hhea")?, table(b"maxp")?];
        let rest = [b"glyf", b"loca", b"CFF ", b"CFF2", b"fvar", b"avar", b"gvar"].map(table);
        let [glyf, loca, cff, cff2, fvar, avar, gvar] = rest.each_ref().map(|t| t.as_deref());
        let tables = ttf_parser::RawFaceTables {
            head: &head,
            hhea: &hhea,
            maxp: &maxp,
            glyf,
            loca,
            cff,
            cff2,
            fvar,
            avar,
            gvar,
            ..Default::default()
        };
        let mut face = ttf_parser::Face::from_raw_tables(tables).ok()?;
        face.set_variation(ttf_parser::Tag::from_bytes(b"wght"), weight.0);
        path.scale = f32::from(line.font_size) / f32::from(face.units_per_em());
        for glyph in &run.glyphs {
            if glyph.is_emoji {
                return None;
            }
            (path.x, path.y) = (f32::from(glyph.position.x), baseline + f32::from(glyph.position.y));
            let blank = line.text[glyph.index..].starts_with(char::is_whitespace);
            if face.outline_glyph(ttf_parser::GlyphId(glyph.id.0.try_into().ok()?), &mut path).is_none() && !blank {
                return None;
            }
        }
    }
    let stroke = heavier * f32::from(line.font_size);
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}"><path stroke="black" stroke-width="{stroke}" d="{}"/></svg>"#,
        path.d
    );
    (!path.d.is_empty()).then(|| svg.into_bytes().into())
}

/// A chevron turns once. A timed pose can't stop, so where the quarter ends the turning one gives way to
/// one at rest, and the redraw that drops both may come as late as it likes.
const TURN: Duration = Duration::from_millis(200);
/// A period long enough for that. It starts over at a moment of its own: a turn that meets it is left out.
const LAP: Duration = Duration::from_secs(60);

/// The turn and the alpha of the turning chevron and of the one at rest, at the start and the end of a
/// lap; the quarter starts at the share `starts` of it.
fn quarter(from: f32, rest: f32, starts: f32) -> Option<[[(f32, f32); 2]; 2]> {
    let turn = TURN.as_secs_f32() / LAP.as_secs_f32();
    let (ends, swap) = (starts + turn, turn / 50.);
    let at = |share: f32| from + (rest - from) * (share - starts) / turn;
    let (gone, here) = (fade(ends + swap, ends), fade(ends - swap, ends));
    (ends + swap < 1.).then_some([[(at(0.), gone.0), (at(1.), gone.1)], [(rest, here.0), (rest, here.1)]])
}

/// When GPUI's clock of timed poses read zero, give or take whole laps. It
/// only tells through an animation, so the first chevron drawn runs one frame.
#[derive(Default)]
struct LapStart(Rc<Cell<Option<Instant>>>);
impl Global for LapStart {}

fn rest(open: bool) -> f32 {
    if open { FRAC_PI_2 } else { 0. }
}

pub fn chevron(args: ComponentArgs<'_>, window: &mut Window, cx: &mut App) -> AnyElement {
    let props = args.props();
    let open = flag(props, "open");
    let (size, color) = (z(number(props, "size", 14.)), paint(props));
    let glyph = || svg().data(CHEVRON).flex_none().size(size).text_color(color);
    let still = || glyph().with_transformation(Transformation::rotate(radians(rest(open))));
    if cx.reduce_motion() {
        return still().into_any_element();
    }
    let id = SharedString::from(format!("chat-chevron-{}", args.id()));
    let clock = cx.default_global::<LapStart>().0.clone();
    let Some(start) = clock.get() else {
        let executor = cx.background_executor().clone();
        let read = Animation::new(LAP).repeat_synced();
        return still()
            .with_animation(ElementId::Name(id), read, move |glyph, share| {
                clock.set(executor.now().checked_sub(LAP.mul_f32(share)));
                glyph
            })
            .into_any_element();
    };
    // Whether it is open, and since when it turns there, from where.
    let state = window.use_keyed_state(ElementId::Name(id), cx, |_, _| (open, None::<(Instant, f32)>));
    let (was, mut turning) = *state.read(cx);
    if was != open {
        let now = cx.background_executor().now();
        let from = turning.map_or(rest(was), |(since, from)| {
            let gone = now.saturating_duration_since(since).as_secs_f32() / TURN.as_secs_f32();
            from + (rest(was) - from) * gone.min(1.)
        });
        turning = Some((now, from));
        state.update(cx, |state, cx| {
            *state = (open, turning);
            cx.spawn(async move |state, cx| {
                cx.background_executor().timer(TURN + Duration::from_millis(50)).await;
                let _ = state.update(cx, |state, cx| {
                    if state.1 == turning {
                        state.1 = None;
                        cx.notify();
                    }
                });
            })
            .detach();
        });
    }
    let poses = turning.and_then(|(since, from)| {
        let into = since.saturating_duration_since(start).as_secs_f64() / LAP.as_secs_f64();
        quarter(from, rest(open), into.fract() as f32)
    });
    let Some(poses) = poses else { return still().into_any_element() };
    let poses = poses.map(|ends| ends.map(|(turn, alpha)| pose(turn, 1., alpha)));
    let moving = |[from, to]: [Transformation; 2]| {
        glyph().absolute().inset_0().with_timed_transformation(TimedTransformation::new(LAP).from(from).to(to))
    };
    div().flex_none().relative().size(size).children(poses.map(moving)).into_any_element()
}

#[cfg(test)]
#[path = "live_tests.rs"]
mod tests;
