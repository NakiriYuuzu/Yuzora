//! What a view draws again and what stands as it was drawn (yuzora(chat)): the rows of a virtual list that says what
//! version each is, and an element apart from the rest of its view (`isolate()`).
use super::*;

fn colors(quads: Vec<(f32, f32, f32, f32, gpui::Background)>) -> Vec<gpui::Background> {
    quads.into_iter().map(|q| q.4).collect()
}

fn rgb(all: &[u32]) -> Vec<gpui::Background> {
    all.iter().map(|c| gpui::rgb(*c).into()).collect()
}

#[gpui::test]
fn a_list_describes_only_the_rows_whose_version_changed(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let main = r##"
import { View, div } from "gpui-kit";
import { v_flex, v_virtual_list } from "gpui-base";
import { setShared } from "herdr";
export default class Rows extends View {
  init(_props, cx) {
    this.rows = [["a", "#ff0000"], ["b", "#00ff00"], ["c", "#0000ff"]];
    this.described = [];
    this.renders = 0;
    const at = (ms, act) => cx.timer.after(ms, (cx) => { this.described.length = 0; act(); cx.notify(); });
    at(1000, () => {});
    at(2000, () => { this.rows[1] = ["b", "#ffff00"]; });
    at(3000, () => { this.rows.shift(); });
    for (const ms of [900, 1900, 2900, 3900]) cx.timer.after(ms, () => setShared("described", this.described.join()));
  }
  render() {
    const n = ++this.renders;
    return v_flex().size_full().child(v_virtual_list("rows", this.rows.length, 20, (i) => this.rows[i][0],
      (range) => this.rows.slice(range.start, range.end).map(([key, color]) => {
        this.described.push(key);
        return div().w(100).h(20).bg(color);
      }), (i) => this.rows[i][1]).size_full()
      .on_item_click((key) => setShared("clicked", key + (n === this.renders))));
  }
}
"##;
    let mut rig = Rig::mount(cx, &staged, main, Opts::new((200.0, 200.0)));
    let described = |rig: &Rig| rig.calls.borrow().shared["described"].as_str().unwrap().to_owned();
    assert_eq!(colors(rig.sized(100.0, 20.0)), rgb(&[0xff0000, 0x00ff00, 0x0000ff]));
    rig.advance(900);
    assert_eq!(described(&rig), "a,b,c", "each once, however many frames were drawn");

    rig.advance(100);
    assert_eq!(colors(rig.sized(100.0, 20.0)), rgb(&[0xff0000, 0x00ff00, 0x0000ff]));
    rig.advance(900);
    assert_eq!(described(&rig), "", "the view rendered again, the rows are the same");
    rig.click(10.0, 30.0);
    assert_eq!(rig.calls.borrow().shared["clicked"], json!("btrue"), "a row that stands reports to the list's last description");

    rig.advance(100);
    assert_eq!(colors(rig.sized(100.0, 20.0)), rgb(&[0xff0000, 0xffff00, 0x0000ff]));
    rig.advance(900);
    assert_eq!(described(&rig), "b");

    rig.advance(100);
    let rows = rig.sized(100.0, 20.0);
    near(rows[0].1, 0.0, "the first row left is at the top");
    assert_eq!(colors(rows), rgb(&[0xffff00, 0x0000ff]));
    rig.advance(900);
    assert_eq!(described(&rig), "", "rows that only moved");
    rig.done();
}

#[gpui::test]
fn an_isolated_element_keeps_its_place_and_follows_its_contents(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let main = r##"
import { View, div } from "gpui-kit";
import { v_flex } from "gpui-base";
class Ticker extends View {
  init(_props, cx) {
    this.n = 0;
    const tick = (cx) => { this.n++; cx.notify(); cx.timer.after(100, tick); };
    cx.timer.after(100, tick);
  }
  render() { return div().w(30).h(10 + this.n % 5).bg("#111111"); }
}
export default class Demo extends View {
  init(_props, cx) { this.ticker = cx.new(Ticker, {}); this.lines = 1; }
  render() {
    return v_flex().size_full().child(div().flex_1().min_h(0).child(this.ticker))
      .child(v_flex().id("box").isolate().w_full().flex_none().p(10)
        .children(Array.from({ length: this.lines }, () => div().w_full().h(20).bg("#00ff00")))
        .child(div().id("more").w(50).h(20).bg("#0000ff").hover((s) => s.bg("#ff0000"))
          .on_click((_e, cx) => { this.lines++; cx.notify(); })));
  }
}
"##;
    let mut rig = Rig::mount(cx, &staged, main, Opts::new((200.0, 200.0)));
    let tops = |rig: &mut Rig, w: f32| rig.sized(w, 20.0).into_iter().map(|q| q.1).collect::<Vec<_>>();
    assert_eq!(tops(&mut rig, 180.0), [150.0]);
    for _ in 0..7 {
        rig.advance(100);
        assert_eq!((tops(&mut rig, 180.0), tops(&mut rig, 50.0)), (vec![150.0], vec![170.0]), "beside a view that moves");
    }
    rig.click(20.0, 180.0);
    rig.draw();
    assert_eq!((tops(&mut rig, 180.0), tops(&mut rig, 50.0)), (vec![130.0, 150.0], vec![170.0]), "one line higher at once");
    rig.advance(100);
    assert_eq!(tops(&mut rig, 180.0), [130.0, 150.0]);
    rig.hover(20.0, 180.0);
    rig.draw();
    assert_eq!(colors(rig.sized(50.0, 20.0)), rgb(&[0xff0000]), "its hover is drawn");
    rig.hover(150.0, 20.0);
    rig.draw();
    assert_eq!(colors(rig.sized(50.0, 20.0)), rgb(&[0x0000ff]));
    rig.visual.simulate_resize(gpui::size(gpui::px(300.0), gpui::px(200.0)));
    rig.settle();
    assert_eq!(tops(&mut rig, 280.0), [130.0, 150.0], "as wide as its parent");
    rig.done();
}
