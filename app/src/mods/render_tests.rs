//! Shipped JS descriptions and native rendering regressions.
use super::*;
use gpui::TestAppContext;
use herdr_shell::{ShellRuntime, plugin::DescriptionSession, policy::Policy};
use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
    time::Instant,
};

// yuzora(motion): the tests of Yuzora's mod animations, a child so they use these fixtures.
mod motion_tests;
mod settings_library_tests; // yuzora(L6): the Mods & Templates page's tests, a child so they use these fixtures.

// yuzora(git-perf): how every test here starts. The shipped yuzora mods call yuzora:* host functions
// (the status bar asks git about its folder in its first frame) that finish on threads of their own and wake
// a task of gpui's test scheduler from there. The scheduler calls a wake from another thread nondeterminism,
// and fails the test at its end, unless the test says it mixes real I/O in. Whether the thread is quicker
// than the first poll is a race, so no test here may start without this. forbid_parking right after keeps
// the rest as it was (gpui 0.3.8 remembers the first call for that check only): timers still jump the clock
// and a wait with nothing left to run still panics, instead of parking in real time.
fn shell_init(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    cx.executor().forbid_parking();
    cx.update(herdr_shell::init);
}

#[gpui::test]
fn mod_text_selection_stays_in_its_shell_root(cx: &mut TestAppContext) {
    use gpui::*;
    use gpui_base::{SelectableText, TextSelection, TextView, TextViewState};
    use herdr_shell::ShellRoot;

    struct Column {
        texts: Vec<Entity<TextViewState>>,
        label: &'static str,
    }
    impl Render for Column {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().flex().flex_col().size_full().gap(px(20.))
                .children(self.texts.iter().map(|text| TextView::new(text).scrollable(false).selectable(true)))
                .child(SelectableText::new("plain", format!("{} plain text", self.label)).document_order(u64::MAX))
        }
    }
    struct Columns {
        roots: Vec<Entity<ShellRoot>>,
    }
    impl Render for Columns {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().flex().size_full().children(self.roots.iter().map(|root| {
                div().w(px(240.)).h_full().child(root.clone())
            }))
        }
    }
    cx.update(herdr_shell::init);
    let mut texts = Vec::new();
    let (_, cx) = cx.add_window_view(|window, cx| {
        let roots = ["LEFT", "CENTER", "RIGHT"].into_iter().map(|label| {
            let blocks = ["first", "middle", "second"].into_iter().map(|block| {
                cx.new(|cx| TextViewState::markdown(&format!("{label} {block} block"), cx))
            }).collect::<Vec<_>>();
            texts.push(blocks.clone());
            let content = cx.new(|_| Column { texts: blocks, label }).into();
            cx.new(|cx| ShellRoot::new(content, window, cx))
        }).collect();
        Columns { roots }
    });
    cx.run_until_parked();
    let bounds = |column: usize, block: usize, cx: &mut VisualTestContext| {
        texts[column][block].read_with(cx, |text, _| text.bounds())
    };
    let start = bounds(1, 0, cx).origin + point(px(1.), px(10.));
    let inside = bounds(1, 2, cx);
    let neighbor = bounds(2, 2, cx);
    for end in [
        point(inside.right() - px(1.), inside.top() + px(10.)),
        point(neighbor.right() - px(1.), neighbor.top() + px(10.)),
        point(px(900.), px(400.)),
        point(px(-20.), px(400.)),
    ] {
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(end, Some(MouseButton::Left), Modifiers::default());
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        let copied = cx.update(|window, cx| TextSelection::selected_text(window, cx));
        assert!(copied.contains("CENTER first block"), "{copied:?}");
        assert!(copied.contains("CENTER middle block"), "end {end:?}: {copied:?}");
        assert!(copied.contains("CENTER second block"), "end {end:?}: {copied:?}");
        assert!(!copied.contains("LEFT") && !copied.contains("RIGHT"), "{copied:?}");
        if end.y == px(400.) {
            assert!(copied.contains("CENTER plain text"), "{copied:?}");
        }
        cx.simulate_mouse_move(neighbor.center(), None, Modifiers::default());
        assert_eq!(cx.update(|window, cx| TextSelection::selected_text(window, cx)), copied);
    }
}

struct Staged(PathBuf);
impl Staged {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = crate::test_tmp().join(format!(
            "herdr-render-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).unwrap();
        let staged = Self(path);
        for (folder, files) in [("mods", DEFAULT_MODS), ("frame", FRAME_MODS)] {
            for (name, bytes) in files {
                let path = staged.0.join(folder).join(name);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, bytes).unwrap();
            }
        }
        staged
    }
    fn entries(&self) -> Vec<String> {
        let mut entries = Vec::new();
        for folder in ["mods", "frame"] {
            for entry in std::fs::read_dir(self.0.join(folder)).unwrap() {
                let entry = entry.unwrap();
                assert!(entry.path().join("main.js").is_file(), "missing main.js: {:?}", entry.path());
                entries.push(format!("{folder}/{}", entry.file_name().to_str().unwrap()));
            }
        }
        entries.sort();
        entries
    }
    fn wrapper(&self, entry: &str, setup: &str) -> PathBuf {
        let dir = self.0.clone();
        std::fs::write(dir.join("main.js"), format!(
            "import Real from './{entry}/main.js'; export default class Scenario extends Real {{ init(props, cx) {{ super.init(props, cx); {setup} }} }}"
        )).unwrap();
        dir
    }
    // yuzora(dock): `setup` that reads and writes shared state, so it can play another copy's part.
    // A `setup` with `BEFORE_INIT` in it runs the text before it ahead of `super.init` (to swap what init starts, such
    // as a page's refresh that runs a listing on a thread of its own, which the test executor refuses).
    fn wrapper_with_shared(&self, entry: &str, setup: &str) -> PathBuf {
        let dir = self.0.clone();
        let (early, setup) = setup.split_once(BEFORE_INIT).unwrap_or(("", setup));
        std::fs::write(dir.join("main.js"), format!(
            "import Real from './{entry}/main.js'; import {{ shared, setShared }} from 'herdr'; \
             export default class Scenario extends Real {{ init(props, cx) {{ {early} super.init(props, cx); {setup} }} }}"
        )).unwrap();
        dir
    }
}
impl Drop for Staged {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

// yuzora(dock): the marker `wrapper_with_shared` splits a setup at.
const BEFORE_INIT: &str = "/*before-init*/";

#[derive(Default)]
struct Calls {
    unexpected: Vec<String>,
    effects: Vec<(String, Vec<Value>)>,
    shared: BTreeMap<String, Value>,
    // yuzora(L1): the commands nextCommand() hands out, in order; with none left it never returns.
    commands: Vec<String>,
}

fn updates(app: &str, core: &str) -> Value {
    json!({
        // yuzora(win-update): "stuck" is an update whose swap failed, and "failure" the reason Settings > Updates shows for it.
        "app": {
            "version": "0.1.0",
            "updates": app != "source",
            "ready": matches!(app, "ready" | "stuck").then_some("0.1.1"),
            "available": matches!(app, "available" | "downloading" | "failed").then_some("0.1.1"),
            "downloading": app == "downloading",
            "error": (app == "failed").then_some("offline"),
            "failure": (app == "stuck").then(|| crate::yuzora::release::update::swap_failure_text(true, "(os error 32)")),
        },
        "core": {"version":"0.1.5", "ready":(core == "ready").then_some("0.1.6"), "managed":(core == "managed").then_some("homebrew"), "error":(core == "error").then_some("offline"), "updating":core == "updating"},
        "mode": "auto", "off_because": null, "check_failed": false,
        "checked":1700000000, "checks":app != "source", "checking":false
    })
}

fn fixture(populated: bool, props: Value, update: Value) -> BTreeMap<String, Value> {
    let program =
        json!({"key":"pi", "name":"Pi", "icon":null, "tint":true, "tile":"#334455", "color":"#aabbcc", "shell":false, "agent":true});
    let mut values = BTreeMap::from([
        ("props".into(), props),
        ("checking".into(), json!(false)),
        ("machines".into(), json!([{ "name": null, "layout": "ready" }])),
        ("spaces".into(), json!([])), ("agents".into(), json!([])), ("terminals".into(), json!([])), ("terminalRows".into(), Value::Null), ("panes".into(), json!([])), ("focused".into(), Value::Null),
        ("layout".into(), serde_json::from_str(include_str!("../../defaults/layouts/main.json")).unwrap()),
        ("layoutOptions".into(), json!({})),
        ("layouts".into(), json!(crate::window::shipped_layouts())),
        ("theme".into(), serde_json::to_value(&*crate::settings::theme()).unwrap()),
        ("settings".into(), serde_json::to_value(crate::settings::Settings::default()).unwrap()),
        ("themes".into(), json!([{"name":"graphite", "colors": &*crate::settings::theme()}])),  ("fonts".into(), json!(["Monospace", "Sans"])),
        ("updates".into(), update),
        ("telemetry".into(), json!({"enabled":true,"setting":true,"sends":true,"off_because":null,"endpoint":"https://invalid.example", "draft":{},"queued":[],"last_sent":null})),
        ("window".into(), json!({"platform":"linux","titlebar":"none","buttons":true,"maximized":false,"fullscreen":false,"active":true,"visible":true})),
        ("placement".into(), Value::Null),
        ("home".into(), json!("/fixture")), ("appHome".into(), json!("/fixture/app")),
        ("keys".into(), Value::Array(serde_json::from_str::<BTreeMap<String, BTreeMap<String, String>>>(include_str!("../../defaults/keys.json")).unwrap().into_iter().flat_map(|(section, bindings)| bindings.into_iter().map(move |(keys, action)| json!({"section":section,"keys":keys,"action":action}))).collect())),
        ("commands".into(), Value::Array(crate::commands::COMMANDS.iter().map(|c| json!({"name":c.name,"about":c.about,"args":c.args.iter().map(|a| json!({"name":a.name,"required":a.required})).collect::<Vec<_>>()})).collect())),
    ]);
    if populated {
        values.insert("spaces".into(), json!([
            {"id":"s1","index":1,"name":"Local","folder":"/fixture/project","machine":null,"branch":"main","active":true,"status":"working","tabs":[{"id":"tab1","index":1,"name":"Build","active":true,"status":"working","panes":1,"zoomed":false,"settled":false,"settled_at":null,"changed_at":1700000000000i64,"working_since":1700000000000i64}]},
            {"id":"s2","index":2,"name":"Remote","folder":"/remote/project","machine":"remote","branch":null,"active":false,"status":"done","tabs":[{"id":"tab2","index":1,"name":"Done","active":true,"status":"done","panes":1,"zoomed":false,"settled":false,"settled_at":null,"changed_at":null,"working_since":null}]}
        ]));
        values.insert("panes".into(), json!([{"pane":"p1","terminal":"t1","tab":"tab1","title":"Build","cwd":"/fixture/project","branch":"main","status":"working","app":"pi","program":program,"focused":true,"zoomed":false}, {"pane":"p2","terminal":"t2","tab":"tab2","title":"Remote task","cwd":"/remote/project","branch":null,"status":"done","app":"pi","program":program,"focused":false,"zoomed":false}]));
        values.insert("terminals".into(), json!([{"address":"t1","name":"Build","title":"Build","argv":["pi"],"parent":null,"labels":{},"state":"running","status":"working","report":{"app":"pi"},"program":program,"cwd":"/fixture/project"}, {"address":"t2","name":"Remote task","title":"Remote task","argv":["pi"],"parent":null,"labels":{},"state":"running","status":"done","report":{"app":"pi"},"program":program,"cwd":"/remote/project"}]));
        values.insert("agents".into(), json!([{"address":"t1","pane":"p1","space":"s1","space_name":"Local","tab":"tab1","tab_index":1,"tab_name":"Build","status":"working","app":"pi","program":program,"title":"Build","seq":1,"focused":true}, {"address":"t2","pane":"p2","space":"s2","space_name":"Remote","tab":"tab2","tab_index":1,"tab_name":"Done","status":"done","app":"pi","program":program,"title":"Remote task","seq":2,"focused":false}]));
        values.insert(
            "focused".into(),
            json!({"space":"s1","tab":"tab1","pane":"p1","terminal":"t1","agent":"t1","shown":null,"cwd":"/fixture/project"}),
        );
    }
    values
}

// yuzora(dock): the `<mod>.<command>`s shipped mods run (they go to that mod's nextCommand()).
const SHIPPED_MOD_COMMANDS: [&str; 1] = ["yuzora-modebar.git"];

fn module(values: BTreeMap<String, Value>, calls: Rc<RefCell<Calls>>) -> HostModule {
    let settings_frame = values.contains_key("unavailableLayoutOptions");
    let mut module = HostModule::new("herdr");
    for (name, value) in values {
        module = module.function(name, move |_| Ok(to_host(&value)));
    }
    module = module.function("feedbackPreview", |a| {
        Ok(to_host(
            &json!({"available":true,"body":{"message":a.string(0)?,"email":a.string(1)?}}),
        ))
    });
    let shared = calls.clone();
    module = module.function("shared", move |a| {
        Ok(shared.borrow().shared.get(a.string(0)?).map(to_host).unwrap_or(HostValue::Null))
    });
    let shared = calls.clone();
    module = module.function("setShared", move |a| {
        shared.borrow_mut().shared.insert(a.string(0)?.into(), from_host(a.value(1)?));
        Ok(HostValue::Null)
    });
    for name in ["run", "playSound", "setAgentOrder", "setWindowTitle", "setBadge", "openOverlay", "closeOverlay", "notify", "presentUpdateNotes"] {
        let calls = calls.clone();
        module = module.function(name, move |a| {
            if name == "run" {
                let command = a.string(0)?;
                // yuzora(dock): `<mod>.<command>` goes to that shipped mod's nextCommand(), not to commands::;
                // only the ones a mod is known to run (a misspelled one must still fail here).
                if !SHIPPED_MOD_COMMANDS.contains(&command) {
                    let command = crate::commands::find(command).unwrap_or_else(|| panic!("unknown shipped mod command {command}"));
                    let args = a.get(1).map(from_host).unwrap_or(Value::Null);
                    crate::commands::validate_args(command, &args).unwrap();
                }
            }
            calls
                .borrow_mut()
                .effects
                .push((name.into(), (0..2).filter_map(|i| a.get(i).map(from_host)).collect()));
            Ok(if name == "openOverlay" || name == "notify" {
                "fixture-overlay".into()
            } else {
                HostValue::Null
            })
        });
    }
    for name in ["feedbackPasteImage", "feedbackClearImages", "feedbackAttachImages"] {
        module = module.function(name, |_| Ok(HostValue::Null));
    }
    module = module.async_function("feedbackPickImages", |_| Ok(async { Ok(HostValue::Array(vec![])) }));
    module = module.async_function("knownAgents", |_| Ok(async { Ok(HostValue::Array(vec![])) }));
    module = module.async_function("pickFolder", |_| Ok(async { Ok(HostValue::Null) }));
    module = module.async_function("pickFiles", |_| Ok(async { Ok(HostValue::Null) }));
    module = module.cancellable_async_function("watchFolder", HostValue::Array(vec![]), |_| Ok(std::future::pending::<herdr_shell::HostResult>()));
    // yuzora(L1): nextCommand() hands out Calls.commands (upstream: it never returned).
    let queued = calls.clone();
    module = module.async_function("nextCommand", move |_| {
        let next = {
            let mut calls = queued.borrow_mut();
            (!calls.commands.is_empty()).then(|| calls.commands.remove(0))
        };
        Ok(async move {
            match next {
                Some(command) => Ok(HostValue::from(command)),
                None => std::future::pending::<herdr_shell::HostResult>().await,
            }
        })
    });
    for name in ["exec", "hc", "readTextFile", "writeTextFile", "sendFeedback"] {
        let calls = calls.clone();
        module = module.async_function(name, move |a| {
            let first = a.get(0).map(from_host).unwrap_or(Value::Null);
            let reply = match name {
                "readTextFile" if first == "/fixture/app/settings.json" || first == "/fixture/.ssh/config" => Some(Value::Null),
                "writeTextFile" if first == "/fixture/app/settings.json" => Some(Value::Null),
                "readTextFile" => first
                    .as_str()
                    .and_then(|p| p.strip_prefix("/fixture/app/layouts/"))
                    .and_then(|p| p.strip_suffix(".json"))
                    .filter(|n| crate::window::shipped_layouts().contains(n))
                    .map(|_| json!("{}")),
                "hc" if first == json!(["machine", "ls", "--json"]) => {
                    Some(json!({"code":0,"stdout":"{\"machines\":[{\"name\":\"remote\",\"state\":\"online\"}]}","stderr":""}))
                }
                "hc" if first == json!(["machine", "add", "host", "--json"]) => {
                    Some(json!({"code":1,"stdout":"{\"error\":{\"kind\":\"host_key\",\"message\":\"unknown host key\"}}","stderr":""}))
                }
                // The files panel lists a folder with sh: kind and name pairs.
                "exec" if first == "sh" && a.get(1).map(from_host).and_then(|v| v.get(2).cloned()) == Some(json!("files")) => {
                    Some(json!({"code":0,"stdout":"d\u{0}src\u{0}f\u{0}README.md\u{0}","stderr":""}))
                }
                "exec" if first == "wsl.exe" && a.get(1).map(from_host) == Some(json!(["--list", "--quiet"])) => {
                    Some(json!({"code":0,"stdout":"Ubuntu\nDebian\ndocker-desktop\n","stderr":""}))
                }
                "exec"
                    if first == "git"
                        && [
                            json!(["rev-parse", "--show-toplevel"]),
                            json!(["rev-parse", "--path-format=absolute", "--show-toplevel"]),
                            json!(["rev-parse", "--path-format=absolute", "--git-common-dir"]),
                            json!(["status", "--porcelain=v2", "--branch"]),
                            json!(["--no-optional-locks", "-c", "core.fsmonitor=false", "status", "--porcelain=v2", "--branch"]),
                            json!(["--no-optional-locks", "-c", "core.fsmonitor=false", "status", "--porcelain"]),
                            json!(["rev-parse", "--abbrev-ref", "HEAD"]),
                        ]
                        .contains(&a.get(1).map(from_host).unwrap_or(Value::Null)) =>
                {
                    Some(json!({"code":128,"stdout":"","stderr":"fixture: not a git repository"}))
                }
                _ => None,
            };
            let result = if let Some(reply) = reply {
                Ok(to_host(&reply))
            } else {
                let message = format!("unexpected {name}: {first}, {:?}", a.get(1));
                calls.borrow_mut().unexpected.push(message.clone());
                Err(HostError::new(message))
            };
            Ok(std::future::ready(result))
        });
    }
    if settings_frame {
        module.declarations(super::settings_frame_declarations())
    } else {
        module.declarations(DECLARATIONS)
    }
}

#[gpui::test]
fn mod_copies_share_code_without_sharing_props_state_or_lifetime(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let root = staged.0.join("cache");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.js"), r#"
import { View, div } from 'gpui-kit';
import { props, mark, next } from 'copy';
const evaluation = mark();
const row = globalThis.__template(value => div().child(value));
export default class Panel extends View {
  init(_, cx) {
    if (props() === 'bad') throw Error('bad props');
    this.count = 0;
    this.count++;
    this.async = 'waiting';
    cx.spawn(async cx => { await next(); this.async = props(); cx.notify(); });
  }
  render() { return row(props() + ':' + this.count + ':' + evaluation + ':' + this.async); }
}
"#).unwrap();
    let marks = Rc::new(Cell::new(0));
    let policy = |name: &'static str| {
        let marks = marks.clone();
        Policy::new().with_host_module(HostModule::new("copy")
            .function("props", move |_| Ok(name.into()))
            .function("mark", move |_| { marks.set(marks.get() + 1); Ok((marks.get() as f64).into()) })
            .async_function("next", |_| Ok(std::future::ready(Ok(HostValue::Null))))
        ).unwrap()
    };
    let runtime = ShellRuntime::new_isolated().unwrap();
    let window = cx.add_window(|_, _| Empty);
    let (first, mut second) = window.update(cx, |_, window, cx| {
        let mut first = DescriptionSession::load(runtime.clone(), &root, policy("A"), window, cx).unwrap();
        let mut second = DescriptionSession::load(runtime.clone(), &root, policy("B"), window, cx).unwrap();
        assert!(first.describe(window, cx).unwrap().contains("A:1:1"));
        assert!(second.describe(window, cx).unwrap().contains("B:1:1"));
        assert!(DescriptionSession::load(runtime.clone(), &root, policy("bad"), window, cx).is_err());
        (first, second)
    }).unwrap();
    cx.run_until_parked();
    drop(first);
    cx.run_until_parked();
    window.update(cx, |_, window, cx| {
        let tree = second.describe(window, cx).unwrap();
        assert!(tree.contains("B:1:1:B"), "{tree}");
    }).unwrap();
    drop(second);
    cx.run_until_parked();
    window.update(cx, |_, window, cx| {
        let mut reopened = DescriptionSession::load(runtime.clone(), &root, policy("C"), window, cx).unwrap();
        assert!(reopened.describe(window, cx).unwrap().contains("C:1:1"));
    }).unwrap();
    assert_eq!(marks.get(), 1, "reopening and failed init must reuse evaluated code");
    window.update(cx, |_, window, _| window.remove_window()).unwrap();
    cx.run_until_parked();
}

#[gpui::test]
fn changes_retries_when_the_files_copy_owning_its_git_scan_closes_or_reloads(cx: &mut TestAppContext) {
    use std::time::Duration;

    cx.update(herdr_shell::init);
    for started in [false, true] {
        for reload in [false, true] {
            let staged = Staged::new();
            let runtime = ShellRuntime::new_isolated().unwrap();
            let files_entry = staged.0.join("mods/files/main.js");
            let files_source = std::fs::read_to_string(&files_entry).unwrap();
            // GPUI advances the timers, so use the same clock for scan timestamps.
            // Files loads first and sets Date.now() for both mods in this VM.
            std::fs::write(
                &files_entry,
                format!("import {{ now }} from 'test-clock'; Date.now = now;\n{files_source}"),
            ).unwrap();
            let revision = Rc::new(Cell::new(0));
            let source_revision = revision.clone();
            runtime.set_source_revision_provider(move |_| Some(source_revision.get()));
            let git_calls = Rc::new(Cell::new(0));
            let calls = git_calls.clone();
            let preview_reads = Rc::new(Cell::new(0));
            let reads = preview_reads.clone();
            let mut values = fixture(true, Value::Null, updates("current", "current"));
            values.insert("focused".into(), Value::Null);
            let herdr = module(values, Rc::new(RefCell::new(Calls::default())))
                .async_function("exec", move |a| {
                    let args = strings(a.get(1));
                    let (output, blocked) = if a.string(0)? == "sh" {
                        ("f\0recovered.txt\0", false)
                    } else if args.iter().any(|arg| arg == "--show-toplevel") {
                        ("/fixture/project\n", false)
                    } else {
                        assert!(args.iter().any(|arg| arg == "status"), "{args:?}");
                        calls.set(calls.get() + 1);
                        ("?? recovered.txt\0", started && calls.get() == 1)
                    };
                    Ok(async move {
                        if blocked {
                            std::future::pending().await
                        } else {
                            Ok(to_host(&json!({"code":0,"stdout":output,"stderr":""})))
                        }
                    })
                })
                .async_function("readTextFile", move |a| {
                    assert_eq!(a.string(0)?, "/fixture/project/recovered.txt");
                    reads.set(reads.get() + 1);
                    Ok(std::future::ready(Ok("recovered diff".into())))
                });
            let executor = cx.executor();
            let epoch = executor.now();
            let clock = HostModule::new("test-clock").function("now", move |_| {
                Ok((executor.now().duration_since(epoch).as_millis() as f64).into())
            });
            // yuzora(L2c): Files and Changes ask yuzora:git whether the folder waits for trust before git runs; this one doesn't.
            let git = HostModule::new("yuzora:git")
                .function("open", |_| Ok(to_host(&json!({"id": "repo"}))))
                .function("status", |_| Ok(to_host(&json!({}))));
            let core = HostModule::new("yuzora:core").function("t", |a| Ok(a.string(0)?.into()));
            let policy = Policy::new()
                .with_host_module(herdr).unwrap()
                .with_host_module(clock).unwrap()
                .with_host_module(git).unwrap() // yuzora(L2c)
                .with_host_module(core).unwrap(); // yuzora(L2c)
            herdr_shell::policy::set_default(policy);

            let window = cx.add_window(|_, _| Empty);
            let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
            let files = visual.update(|window, cx| {
                runtime.try_load(staged.0.join("mods/files"), window, cx).unwrap()
            });
            visual.run_until_parked();
            let changes = visual.update(|window, cx| {
                let root = runtime.try_load(staged.0.join("mods/changes"), window, cx).unwrap();
                let view: gpui::Entity<herdr_shell::ScriptView> = root.read(cx).content().clone().downcast().unwrap();
                window.replace_root(cx, |_, _| RootedView(root));
                view
            });
            visual.run_until_parked();
            if started {
                visual.executor().advance_clock(Duration::from_millis(25));
                visual.run_until_parked();
            }
            assert_eq!(git_calls.get(), usize::from(started));

            visual.update(|window, cx| {
                if reload {
                    std::fs::write(&files_entry, r#"
                        import { View, div } from "gpui-kit";
                        export default class extends View { render() { return div(); } }
                    "#).unwrap();
                    revision.set(1);
                    runtime.reload_now(&files, window, cx).unwrap();
                } else {
                    runtime.close_now(&files, Instant::now() + Duration::from_millis(250), window, cx);
                }
            });
            drop(files);
            visual.run_until_parked();
            for _ in 0..4 {
                visual.executor().advance_clock(Duration::from_millis(50));
                visual.run_until_parked();
            }
            assert_eq!(git_calls.get(), 1 + usize::from(started), "started={started}, reload={reload}");
            let tree = visual.update(|window, cx| {
                window.draw(cx).clear(cx);
                changes.read(cx).snapshot().unwrap().debug_tree()
            });
            assert!(tree.contains("recovered.txt"), "{tree}");
            assert_eq!(preview_reads.get(), 1, "started={started}, reload={reload}");
            visual.update(|window, _| window.remove_window());
        }
    }
}

#[gpui::test]
fn mod_code_revisions_share_successes_and_failures_without_poisoning_old_copies(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let root = staged.0.join("cache");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.js"), r#"
import { View, div } from 'gpui-kit';
import { version } from './part.js';
export default class Panel extends View { render() { return div().child('version:' + version); } }
"#).unwrap();
    std::fs::write(root.join("part.js"), "import { mark } from 'copy'; mark(); export const version = 1;").unwrap();
    let marks = Rc::new(Cell::new(0));
    let policy = || {
        let marks = marks.clone();
        Policy::new().with_host_module(HostModule::new("copy").function("mark", move |_| {
            marks.set(marks.get() + 1); Ok(HostValue::Null)
        })).unwrap()
    };
    let runtime = ShellRuntime::new_isolated().unwrap();
    let window = cx.add_window(|_, _| Empty);
    window.update(cx, |_, window, cx| {
        let mut old = DescriptionSession::load(runtime.clone(), &root, policy(), window, cx).unwrap();
        for version in [2, 3] {
            std::fs::write(root.join("part.js"), format!("import {{ mark }} from 'copy'; mark(); export const version = {version};{}", " ".repeat(version))).unwrap();
            for _ in 0..20 {
                let mut new = DescriptionSession::load(runtime.clone(), &root, policy(), window, cx).unwrap();
                assert!(new.describe(window, cx).unwrap().contains(&format!("version:{version}")));
            }
        }
        assert_eq!(marks.get(), 3);
        std::fs::write(root.join("part.js"), "import { mark } from 'copy'; mark(); throw Error('broken save'); export const version = 4;").unwrap();
        for _ in 0..20 {
            assert!(DescriptionSession::load(runtime.clone(), &root, policy(), window, cx).is_err());
        }
        assert_eq!(marks.get(), 4, "a failed revision evaluates once, not on every open");
        assert!(old.describe(window, cx).unwrap().contains("version:1"));
        std::fs::write(root.join("part.js"), "import { mark } from 'copy'; mark(); export const version = 5;").unwrap();
        let mut fixed = DescriptionSession::load(runtime.clone(), &root, policy(), window, cx).unwrap();
        assert!(fixed.describe(window, cx).unwrap().contains("version:5"));
        assert_eq!(marks.get(), 5);
        assert!(DescriptionSession::load(runtime.clone(), &root, Policy::new(), window, cx).is_err(),
            "an ungranted host module must not reuse another policy's linked class");
    }).unwrap();
    window.update(cx, |_, window, _| window.remove_window()).unwrap();
    cx.run_until_parked();
}

#[gpui::test]
fn mod_host_imports_keep_sync_async_and_missing_export_surfaces_distinct(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let root = staged.0.join("cache");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.js"), r#"
import { View, div } from 'gpui-kit';
import { value } from 'copy';
export default class Panel extends View {
  init() { this.kind = typeof value(); }
  render() { return div().child('kind:' + this.kind); }
}
"#).unwrap();
    let runtime = ShellRuntime::new_isolated().unwrap();
    let window = cx.add_window(|_, _| Empty);
    window.update(cx, |_, window, cx| {
        let sync = HostModule::new("copy").function("value", |_| Ok(HostValue::Number(1.0)));
        let mut a = DescriptionSession::load(runtime.clone(), &root, Policy::new().with_host_module(sync).unwrap(), window, cx).unwrap();
        assert!(a.describe(window, cx).unwrap().contains("kind:number"));
        let asynchronous = HostModule::new("copy").async_function("value", |_| Ok(std::future::ready(Ok(HostValue::Null))));
        let mut b = DescriptionSession::load(runtime.clone(), &root, Policy::new().with_host_module(asynchronous).unwrap(), window, cx).unwrap();
        assert!(b.describe(window, cx).unwrap().contains("kind:object"));
        let missing = HostModule::new("copy").function("other", |_| Ok(HostValue::Null));
        assert!(DescriptionSession::load(runtime.clone(), &root, Policy::new().with_host_module(missing).unwrap(), window, cx).is_err());
        assert!(a.describe(window, cx).unwrap().contains("kind:number"));
    }).unwrap();
    window.update(cx, |_, window, _| window.remove_window()).unwrap();
    cx.run_until_parked();
}

struct Empty;
impl gpui::Render for Empty {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        gpui::div()
    }
}

fn describe(
    cx: &mut TestAppContext,
    staged: &Staged,
    entry: &str,
    populated: bool,
    props: Value,
    update: Value,
    setup: Option<&str>,
) -> anyhow::Result<String> {
    describe_with_values(cx, staged, entry, fixture(populated, props, update), setup)
}

fn describe_with_values(
    cx: &mut TestAppContext,
    staged: &Staged,
    entry: &str,
    mut values: BTreeMap<String, Value>,
    setup: Option<&str>,
) -> anyhow::Result<String> {
    if entry == "frame/settings" {
        values.insert("unavailableLayoutOptions".into(), json!({}));
    }
    let calls = Rc::new(RefCell::new(Calls::default()));
    static NEXT_STORE: AtomicU64 = AtomicU64::new(0);
    let policy = Policy::new()
        .with_storage_path(staged.0.join(format!("store-{}.json", NEXT_STORE.fetch_add(1, Ordering::Relaxed))))
        .with_capabilities(Capabilities::new().storage(true).read_roots([staged.0.clone()]))
        .with_host_module(module(values, calls.clone()))?;
    let policy = crate::yuzora::with_modules(policy, ""); // yuzora: shipped yuzora-* mods import yuzora:*
    let runtime = ShellRuntime::new_isolated()?;
    let root = setup.map(|s| staged.wrapper(entry, s)).unwrap_or_else(|| staged.0.join(entry));
    let window = cx.add_window(|_, _| Empty);
    let result = window.update(cx, |_, window, cx| {
        let mut session = DescriptionSession::load(runtime, root, policy, window, cx)?;
        let first = session.describe(window, cx)?;
        let second = session.describe(window, cx)?;
        assert!(!first.is_empty() && !second.is_empty(), "empty description: {entry}");
        Ok(second)
    })?;
    window.update(cx, |_, window, _| window.remove_window())?;
    // localStorage writes land on the executor: let them finish while the
    // staged folder is still there, or they recreate it after its drop.
    cx.run_until_parked();
    assert!(calls.borrow().unexpected.is_empty(), "{entry}: {:?}", calls.borrow().unexpected);
    result
}

fn props() -> Value {
    json!({"overlay":"o1","pane":"p1","terminal":"t1","space":"s1","tab":"pane","target":{"pane":"p1","terminal":"t1","id":"s1","space":"s1"},"title":"Fixture","value":"Name","message":"A prefilled message","command":{"name":"space.rename","args":{"id":"s1"}},"notification":{"title":"Finished","body":"Build done","action":{"name":"app.help"}},"action":"new"})
}

#[gpui::test]
fn shipped_initial_descriptions(cx: &mut TestAppContext) {
    shell_init(cx);
    let start = Instant::now();
    let staged = Staged::new();
    let entries = staged.entries();
    let mut count = 0;
    for entry in &entries {
        for populated in [false, true] {
            let mut values = fixture(populated, props(), updates("current", "current"));
            if matches!(entry.as_str(), "mods/sheet-side" | "mods/sheet-tabs") {
                values.insert("checking".into(), json!(true));
            }
            describe_with_values(cx, &staged, entry, values, None)
                .unwrap_or_else(|e| panic!("{entry}/{}: {e:#}", if populated { "populated" } else { "empty" }));
            count += 1;
        }
    }
    eprintln!(
        "{count} initial-description cases ({} entries, each twice): {:?}",
        entries.len(),
        start.elapsed()
    );
}

#[gpui::test]
fn herdr_sidebar_renders_its_lists_and_menus(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    for (props, expected) in [
        (json!({"part":"spaces"}), "Spaces"),
        (json!({"part":"agents"}), "Agents"),
        (json!({"part":"top"}), "Search"),
        (json!({"part":"foot"}), "This computer"),
        (json!({"menu":"machines"}), "Manage machines"),
        (json!({"menu":"space","space":"s1"}), "Color"),
    ] {
        let mut values = fixture(true, props, updates("current", "current"));
        values.insert("checking".into(), json!(true));
        let tree = describe_with_values(cx, &staged, "mods/sheet-side", values, None).unwrap();
        assert!(tree.contains(expected), "{tree}");
    }
}

/// A mod's localStorage write lands on the executor; one that lands after the
/// staged folder's drop recreates it, and the folder outlives the test.
#[gpui::test]
fn a_described_mod_leaves_no_folder_behind(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let path = staged.0.clone();
    describe(cx, &staged, "mods/agents", true, props(), updates("current", "current"), None).unwrap();
    drop(staged);
    cx.run_until_parked();
    assert!(!path.exists(), "left behind: {:?}", std::fs::read_dir(&path).map(|d| d.flatten().map(|e| e.file_name()).collect::<Vec<_>>()));
}

#[gpui::test]
fn brand_leaves_room_for_macos_traffic_lights_only_outside_full_screen(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    for (fullscreen, inset) in [(false, true), (true, false)] {
        let mut values = fixture(true, props(), updates("current", "current"));
        values.insert("window".into(), json!({"platform":"macos","titlebar":"none","fullscreen":fullscreen,"buttons":false}));
        let tree = describe_with_values(cx, &staged, "mods/workspace-chrome", values, None).unwrap();
        let root = tree.lines().next().unwrap();
        assert_eq!(root.contains(".pl[Number(76.0)]"), inset, "fullscreen={fullscreen}: {tree}");
    }
}

#[gpui::test]
fn tabs_leave_room_for_macos_traffic_lights(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    for (platform, titlebar, fullscreen, width, lights, zoom, expected) in [
        ("macos", "none", false, 44, true, 1.0, 32),
        ("macos", "none", false, 44, true, 0.5, 108),
        ("macos", "none", false, 44, true, 2.0, 10),
        ("macos", "none", false, 60, true, 1.0, 16),
        ("macos", "none", false, 76, true, 1.0, 10),
        ("macos", "none", false, 268, true, 1.0, 10),
        ("macos", "none", true, 44, true, 1.0, 10),
        ("macos", "system", false, 44, true, 1.0, 10),
        ("macos", "none", false, 44, false, 1.0, 10),
        ("linux", "none", false, 44, true, 1.0, 10),
        ("windows", "none", false, 44, true, 1.0, 10),
    ] {
        let mut values = fixture(true, props(), updates("current", "current"));
        values.insert("window".into(), json!({"platform":platform,"titlebar":titlebar,"fullscreen":fullscreen,"buttons":false}));
        values.get_mut("settings").unwrap()["zoom"] = json!(zoom);
        let layout = values.get_mut("layout").unwrap();
        layout["children"][0]["size"]["px"] = json!(width);
        if !lights {
            layout.as_object_mut().unwrap().remove("traffic_lights");
        }
        let tree = describe_with_values(cx, &staged, "mods/tabs", values, None).unwrap();
        let root = tree.lines().next().unwrap();
        assert!(root.contains(&format!(".pl[Number({expected}.0)]")), "{platform}/{titlebar}/{fullscreen}/{width}/{lights}: {tree}");
        assert!(tree.contains("tab-tab1"), "first tab must remain visible: {tree}");
    }
}

#[gpui::test]
fn herdr_tabs_keep_window_controls_and_the_active_tab_in_narrow_windows(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    for platform in ["linux", "windows"] {
        for (width, sidebar, panels) in [(640, 268, true), (530, 268, false), (420, 268, false), (420, 44, true)] {
            let mut values = fixture(true, props(), updates("current", "current"));
            values.insert("checking".into(), json!(true));
            values.insert("window".into(), json!({"platform":platform,"buttons":true,"maximized":true}));
            values.get_mut("settings").unwrap()["zoom"] = json!(1.6);
            values.get_mut("layout").unwrap()["children"][0]["size"]["px"] = json!(sidebar);
            let setup = format!("this.rowWidth = {} * 1.6;", width - sidebar);
            let tree = describe_with_values(cx, &staged, "mods/sheet-tabs", values, Some(&setup)).unwrap();
            for visible in ["tab-tab1", "tab-new", "win-min.svg", "win-restore.svg", "win-close.svg"] {
                assert!(tree.contains(visible), "{platform}, {width}, {sidebar}: {tree}");
            }
            assert_eq!(tree.contains("mods/files/file.svg"), panels, "{tree}");
            assert_eq!(tree.contains("mods/changes/changes.svg"), panels, "{tree}");
        }
    }
}

#[gpui::test]
fn herdr_tabs_clear_the_native_traffic_lights_on_a_rail(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    for (fullscreen, sidebar, inset) in [(false, 44, 32), (false, 268, 11), (true, 44, 11)] {
        let mut values = fixture(true, props(), updates("current", "current"));
        values.insert("checking".into(), json!(true));
        values.insert("window".into(), json!({"platform":"macos","titlebar":"none","fullscreen":fullscreen,"buttons":false}));
        values.get_mut("layout").unwrap()["children"][0]["size"]["px"] = json!(sidebar);
        let tree = describe_with_values(cx, &staged, "mods/sheet-tabs", values, None).unwrap();
        assert!(tree.lines().next().unwrap().contains(&format!(".pl[Number({inset}.0)]")), "{tree}");
        assert!(!tree.contains("mods/tabs/win-"), "{tree}");
    }
}

#[gpui::test]
fn windows_tab_buttons_use_matching_vector_icons(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    for platform in ["windows", "linux"] {
        for maximized in [false, true] {
            let mut values = fixture(true, props(), updates("current", "current"));
            values.insert("window".into(), json!({"platform":platform,"buttons":true,"maximized":maximized}));
            let tree = describe_with_values(cx, &staged, "mods/tabs", values, None).unwrap();
            if platform == "windows" {
                for icon in ["win-min.svg", if maximized { "win-restore.svg" } else { "win-max.svg" }, "win-close.svg"] {
                    assert!(tree.contains(icon), "missing {icon}: {tree}");
                }
            } else {
                assert!(!tree.contains("mods/tabs/win-"), "{tree}");
                assert!(tree.contains("mods/pane/close.svg"), "{tree}");
            }
        }
    }
}

#[gpui::test]
fn font_pickers_contain_scroll_on_the_wrapper(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    for which in ["font", "ui_font"] {
        let mut p = props();
        p["section"] = json!("look");
        let tree = describe(
            cx, &staged, "frame/settings", true, p, updates("current", "current"),
            Some(&format!("this.picking = '{which}';")),
        ).unwrap();
        let scroll = tree.lines().find(|line| line.contains(&format!("st-fl-{which}"))).unwrap();
        assert!(scroll.contains("overflow_y_scrollbar"), "{tree}");
        assert!(!scroll.contains("on_scroll_wheel"), "the native scroller must receive the event: {tree}");
        assert_eq!(tree.matches("on_scroll_wheel").count(), 1, "the wrapper must stop scroll chaining: {tree}");
    }
}

struct RootedView(gpui::Entity<herdr_shell::ShellRoot>);
impl gpui::Render for RootedView {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        self.0.clone()
    }
}

#[gpui::test]
fn a_mod_hears_a_pinch_only_over_its_element(cx: &mut TestAppContext) {
    use gpui::{Modifiers, PinchEvent, TouchPhase, VisualTestContext, point, px};

    cx.update(herdr_shell::init);
    let staged = Staged::new();
    std::fs::write(staged.0.join("main.js"), r#"
import { View, div } from "gpui-kit";
import { v_flex } from "gpui-base";
export default class Demo extends View {
  init() { this.log = []; }
  render() {
    return v_flex().w(300).h(200)
      .child(div().w(100).h(50).on_pinch((event, cx) => {
        this.log.push(`${event.delta}:${event.touch_phase}:${event.local_position.x}:${event.modifiers.platform}`);
        cx.notify();
      }))
      .child(div().child(`log=${this.log.join(" ")}`));
  }
}
"#).unwrap();
    let runtime = ShellRuntime::new_isolated().unwrap();
    let window = cx.add_window(|window, cx| {
        RootedView(runtime.try_load(&staged.0, window, cx).unwrap())
    });
    let mut context = VisualTestContext::from_window(window.into(), cx);
    context.update(|window, cx| window.draw(cx).clear(cx));
    let view: gpui::Entity<herdr_shell::ScriptView> = window
        .root(&mut context)
        .unwrap()
        .read_with(&context, |root, cx| root.0.read(cx).content().clone().downcast().unwrap());

    let pinch = |x: f32, delta: f32, phase: TouchPhase, platform: bool| PinchEvent {
        position: point(px(x), px(20.)),
        delta,
        modifiers: Modifiers { platform, ..Modifiers::default() },
        phase,
    };
    // A hitbox counts as hovered only once the last input is the pointer.
    context.simulate_mouse_move(point(px(20.), px(20.)), None, Modifiers::default());
    context.simulate_event(pinch(20., 0.5, TouchPhase::Moved, true));
    // Outside the element: GPUI only calls the listener on its hitbox.
    context.simulate_event(pinch(250., 0.25, TouchPhase::Moved, false));
    context.simulate_event(pinch(30., -0.25, TouchPhase::Ended, false));
    context.run_until_parked();
    context.update(|window, cx| window.draw(cx).clear(cx));

    let tree = context.update(|_, cx| {
        view.read(cx).snapshot().map(herdr_shell::RenderSnapshot::debug_tree).unwrap_or_default()
    });
    assert!(tree.contains("log=0.5:moved:20:true -0.25:ended:30:false"), "{tree}");
}

#[gpui::test]
fn a_mod_hears_mouse_back_and_forward_buttons(cx: &mut TestAppContext) {
    use gpui::{Modifiers, MouseButton, NavigationDirection, VisualTestContext, point, px};

    cx.update(herdr_shell::init);
    let staged = Staged::new();
    std::fs::write(staged.0.join("main.js"), r#"
import { View, div } from "gpui-kit";
import { v_flex, h_flex, Popover } from "gpui-base";
export default class Demo extends View {
  init() { this.log = []; }
  render() {
    return v_flex().w(300).h(200)
      .child(
        h_flex()
          .child(
            div().id("target").w(100).h(50)
              .on_mouse_down("back", (event, cx) => {
                this.log.push(`down:${event.button}`);
                cx.notify();
              })
              .on_mouse_up("back", (event, cx) => {
                this.log.push(`up:${event.button}`);
                cx.notify();
              })
              .on_mouse_down("forward", (event, cx) => {
                this.log.push(`down:${event.button}`);
                cx.notify();
              })
              .on_mouse_up("forward", (event, cx) => {
                this.log.push(`up:${event.button}`);
                cx.notify();
              })
              .on_mouse_down_out((event, cx) => {
                this.log.push(`out:${event.button}`);
                cx.notify();
              }),
          )
          .child(
            Popover.new("nav-pop")
              .mouse_button("back")
              .on_open_change((open, cx) => {
                this.log.push(`pop:${open}`);
                cx.notify();
              })
              .trigger(div().id("pop-trigger").w(100).h(50).child("trigger"))
              .content(div().child("pop-opened")),
          ),
      )
      .child(div().child(`log=${this.log.join(" ")}`));
  }
}
"#).unwrap();
    let runtime = ShellRuntime::new_isolated().unwrap();
    let window = cx.add_window(|window, cx| {
        RootedView(runtime.try_load(&staged.0, window, cx).unwrap())
    });
    let mut context = VisualTestContext::from_window(window.into(), cx);
    context.update(|window, cx| window.draw(cx).clear(cx));
    let view: gpui::Entity<herdr_shell::ScriptView> = window
        .root(&mut context)
        .unwrap()
        .read_with(&context, |root, cx| root.0.read(cx).content().clone().downcast().unwrap());

    let inside = point(px(20.), px(20.));
    let pop_trigger = point(px(140.), px(20.));
    let outside = point(px(260.), px(20.));
    let back = MouseButton::Navigate(NavigationDirection::Back);
    let forward = MouseButton::Navigate(NavigationDirection::Forward);

    context.simulate_mouse_move(inside, None, Modifiers::default());
    context.simulate_mouse_down(inside, MouseButton::Left, Modifiers::default());
    context.simulate_mouse_up(inside, MouseButton::Left, Modifiers::default());
    context.simulate_mouse_down(inside, back, Modifiers::default());
    context.simulate_mouse_up(inside, back, Modifiers::default());
    context.simulate_mouse_down(inside, forward, Modifiers::default());
    context.simulate_mouse_up(inside, forward, Modifiers::default());
    context.simulate_mouse_down(outside, back, Modifiers::default());
    context.simulate_mouse_up(outside, back, Modifiers::default());
    context.simulate_mouse_down(outside, forward, Modifiers::default());
    context.simulate_mouse_up(outside, forward, Modifiers::default());
    // Left press on a back-button popover trigger must not open it; back press opens it.
    context.simulate_mouse_down(pop_trigger, MouseButton::Left, Modifiers::default());
    context.simulate_mouse_up(pop_trigger, MouseButton::Left, Modifiers::default());
    context.simulate_mouse_down(pop_trigger, back, Modifiers::default());
    context.simulate_mouse_up(pop_trigger, back, Modifiers::default());
    context.run_until_parked();
    context.update(|window, cx| window.draw(cx).clear(cx));

    let tree = context.update(|_, cx| {
        view.read(cx).snapshot().map(herdr_shell::RenderSnapshot::debug_tree).unwrap_or_default()
    });
    assert!(
        tree.contains(
            "log=down:back up:back down:forward up:forward out:back out:forward out:left out:back pop:true"
        ),
        "expected back/forward handlers, on_mouse_down_out buttons, and back-button popover: {tree}"
    );
}

#[gpui::test]
fn a_mod_reads_a_text_view_selection_once_it_settles(cx: &mut TestAppContext) {
    use gpui::{
        Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, VisualTestContext, point, px,
    };

    cx.update(herdr_shell::init);
    let staged = Staged::new();
    std::fs::write(staged.0.join("main.js"), r#"
import { View, div } from "gpui-kit";
import { TextView, v_flex } from "gpui-base";
export default class Demo extends View {
  init() { this.log = []; this.word = "**wörld**"; }
  render() {
    const view = (id, text) => div().h(40).child(TextView.markdown(id, text).selectable(true)
      .on_selection_change((s, cx) => {
        this.log.push(s ? `${s.text}:${text.slice(s.range.start, s.range.end)}:${s.position ? "at" : "-"}` : "null");
        if (s && id === "word") this.word = "replacement";
        cx.notify();
      }));
    return v_flex().w(300).h(200)
      .child(view("drag", "😀 héllo **wörld**"))
      .child(view("word", this.word))
      .child(div().child(`log=${this.log.join(" ")}`));
  }
}
"#).unwrap();
    let runtime = ShellRuntime::new_isolated().unwrap();
    let window = cx.add_window(|window, cx| {
        RootedView(runtime.try_load(&staged.0, window, cx).unwrap())
    });
    let mut context = VisualTestContext::from_window(window.into(), cx);
    context.update(|window, cx| window.draw(cx).clear(cx));
    let view: gpui::Entity<herdr_shell::ScriptView> = window
        .root(&mut context)
        .unwrap()
        .read_with(&context, |root, cx| root.0.read(cx).content().clone().downcast().unwrap());
    let settle = |context: &mut VisualTestContext| {
        context.run_until_parked();
        context.update(|window, cx| window.draw(cx).clear(cx));
        context.run_until_parked();
    };
    let press = |context: &mut VisualTestContext, x: f32, y: f32, click_count: usize| {
        let position = point(px(x), px(y));
        let modifiers = Modifiers::default();
        context.simulate_event(MouseDownEvent { button: MouseButton::Left, position, modifiers, click_count, first_mouse: false });
        context.simulate_event(MouseUpEvent { button: MouseButton::Left, position, modifiers, click_count });
        settle(context);
    };

    let snapshot = |context: &VisualTestContext| {
        view.read_with(context, |view, _| {
            view.snapshot().map(herdr_shell::RenderSnapshot::debug_tree).unwrap_or_default()
        })
    };

    // A drag reports on release, with offsets into the Markdown it came from.
    context.simulate_mouse_down(point(px(1.), px(8.)), MouseButton::Left, Modifiers::default());
    context.simulate_mouse_move(point(px(290.), px(8.)), MouseButton::Left, Modifiers::default());
    settle(&mut context);
    let tree = snapshot(&context);
    assert!(tree.contains("log=\""), "{tree}");
    context.simulate_mouse_up(point(px(290.), px(8.)), MouseButton::Left, Modifiers::default());
    settle(&mut context);
    let (copy, select_all) = if cfg!(target_os = "macos") {
        ("cmd-c", "cmd-a")
    } else {
        ("ctrl-c", "ctrl-a")
    };
    let copied_text = |context: &mut VisualTestContext| {
        context.simulate_keystrokes(copy);
        context.update(|_, cx| cx.read_from_clipboard().unwrap().text().unwrap())
    };
    assert_eq!(copied_text(&mut context), "😀 héllo wörld");
    context.simulate_keystrokes(select_all);
    settle(&mut context);
    assert_eq!(copied_text(&mut context), "😀 héllo wörld");
    // Clicking away clears the selection once.
    press(&mut context, 250., 150., 1);
    press(&mut context, 250., 150., 1);
    // The double-click reports a word. The handler replaces that TextView's
    // source, which also clears its selection without a pointer event.
    press(&mut context, 5., 48., 2);
    settle(&mut context);
    let tree = snapshot(&context);
    // The source range ends at the last selected character, before the `**`.
    assert!(
        tree.contains("log=😀 héllo wörld:😀 héllo **wörld:at 😀 héllo wörld:😀 héllo **wörld**:- null wörld:wörld:at null\""),
        "{tree}"
    );
}

#[gpui::test]
fn a_mod_can_show_literal_html_in_a_markdown_text_view(cx: &mut TestAppContext) {
    use gpui::{Modifiers, MouseButton, VisualTestContext, point, px};
    use gpui_base::TextSelection;

    cx.update(herdr_shell::init);
    let staged = Staged::new();
    std::fs::write(staged.0.join("main.js"), r#"
import { View, div } from "gpui-kit";
import { TextView, v_flex } from "gpui-base";
export default class Demo extends View {
  init() { this.mode = 0; }
  render() {
    const source = 'hello <b>bold</b> <span title="*a* &amp;">text</span>\n\n<div>\n*b* &amp;\n</div>';
    const text = TextView.markdown("text", source).selectable(true);
    if (this.mode !== 2) text.raw_html(this.mode === 1);
    return v_flex().w(600)
      .child(div().h(40).child("Next").on_click((_, cx) => {
        this.mode = (this.mode + 1) % 3;
        cx.notify();
      }))
      .child(text);
  }
}
"#).unwrap();
    let runtime = ShellRuntime::new_isolated().unwrap();
    let window = cx.add_window(|window, cx| {
        RootedView(runtime.try_load(&staged.0, window, cx).unwrap())
    });
    let mut context = VisualTestContext::from_window(window.into(), cx);
    let click = |context: &mut VisualTestContext, y| {
        let position = point(px(8.), px(y));
        context.simulate_mouse_down(position, MouseButton::Left, Modifiers::default());
        context.simulate_mouse_up(position, MouseButton::Left, Modifiers::default());
    };
    let select_all = if cfg!(target_os = "macos") { "cmd-a" } else { "ctrl-a" };

    for literal in [true, false, false, true] {
        context.run_until_parked();
        context.update(|window, cx| window.draw(cx).clear(cx));
        click(&mut context, 48.);
        context.simulate_keystrokes(select_all);
        let text = context.update(|window, cx| TextSelection::selected_text(window, cx));
        if literal {
            assert!(text.contains(r#"hello <b>bold</b> <span title="*a* &amp;">text</span>"#), "{text:?}");
            assert!(text.contains("<div>\n*b* &amp;\n</div>"), "{text:?}");
        } else {
            assert!(text.contains("hello bold text"), "{text:?}");
            assert!(!text.contains("<div>"), "{text:?}");
        }
        click(&mut context, 20.);
    }
}

/// A spinner in a list row turns as one in the view itself does: its ShellRoot
/// draws it, so a step does not build the view again (it did, ten times a
/// second, behind a chat's "working" row), even beside a button whose opacity
/// changes on hover. Under such an opacity it turns inline, a build a step.
#[gpui::test]
fn a_spinner_in_a_list_row_does_not_rebuild_its_view(cx: &mut TestAppContext) {
    use gpui::VisualTestContext;
    use std::time::Duration;
    cx.update(|cx| cx.set_reduce_motion(true)); // yuzora(chat): the only one that still steps

    let spinner = r#"svg("icons/spin.svg").size(12).spin(900)"#;
    let shifting = format!("div().opacity(0.9).hover((s) => s.opacity(1)).child({spinner})");
    for (row, hosted) in [(spinner.to_owned(), true), (shifting, false)] {
        cx.update(herdr_shell::init);
        let staged = Staged::new();
        std::fs::write(staged.0.join("main.js"), format!(r#"
import {{ View, div, svg }} from "gpui-kit";
import {{ v_flex, v_virtual_list }} from "gpui-base";
export default class Demo extends View {{
  render() {{
    return v_flex().w(300).h(200)
      .child(v_virtual_list("rows", 3, 28, (i) => "r" + i, (range) => {{
        const out = [];
        for (let i = range.start; i < range.end; i++) out.push(div().h(28).child(i === 1 ? {row} : "row " + i));
        return out;
      }}).flex_1())
      .child(div().id("send").h(20).opacity(0.9).hover((s) => s.opacity(1)).child("Send"));
  }}
}}
"#)).unwrap();
        let runtime = ShellRuntime::new_isolated().unwrap();
        let window = cx.add_window(|window, cx| RootedView(runtime.try_load(&staged.0, window, cx).unwrap()));
        let mut context = VisualTestContext::from_window(window.into(), cx);
        let step = |context: &mut VisualTestContext, ms| {
            context.executor().advance_clock(Duration::from_millis(ms));
            context.run_until_parked();
            context.update(|window, cx| window.draw(cx).clear(cx));
        };
        for _ in 0..3 {
            step(&mut context, 0);
        }
        let before = runtime.read_metrics().materializations();
        for _ in 0..5 {
            step(&mut context, 100);
        }
        let builds = runtime.read_metrics().materializations() - before;
        if hosted {
            assert_eq!(builds, 0, "hosted: steps draw the ShellRoot only");
        } else {
            assert!((1..=6).contains(&builds), "inline: a build a step, not two: {builds}");
        }
    }
}

/// A nested view mounted as `entity.cached()` is not drawn again when the view
/// it is in renders (a keystroke in a composer beside a long thread), only when
/// it is told to or host state changes; its spinner turns without drawing
/// either. Mounted plainly it is drawn again with its parent; under opacity its
/// spinner stays inline, with the opacity it is drawn at.
#[gpui::test]
fn a_cached_nested_view_is_drawn_only_when_it_changes(cx: &mut TestAppContext) {
    use gpui::VisualTestContext;
    use std::time::Duration;
    cx.update(|cx| cx.set_reduce_motion(true)); // yuzora(chat): the only one that still steps

    for (cached, faded) in [(true, false), (false, false), (true, true)] {
        cx.update(herdr_shell::init);
        let staged = Staged::new();
        let mount = if cached { "this.thread.cached()" } else { "this.thread" };
        let opacity = if faded { ".opacity(0.5)" } else { "" };
        // Not a click: a mouse press refreshes the window, which draws every view.
        std::fs::write(staged.0.join("main.js"), format!(r#"
import {{ View, div, svg }} from "gpui-kit";
import {{ v_flex }} from "gpui-base";
class Thread extends View {{
  init(props) {{ this.chat = props.chat; }}
  render() {{
    return v_flex().size_full().child("thread " + this.chat.n).child(svg("icons/spin.svg").size(12).spin(900));
  }}
}}
export default class Demo extends View {{
  init(_props, cx) {{
    this.n = 0;
    this.thread = cx.new(Thread, {{ chat: this }});
    cx.timer.after(1000, (cx) => {{ this.n++; cx.notify(); }});
    cx.timer.after(2000, (cx) => cx.notify(this.thread));
  }}
  render() {{
    return v_flex().w(300).h(200).child(div().h(20).child("key " + this.n)).child(div().flex_1(){opacity}.child({mount}));
  }}
}}
"#)).unwrap();
        let runtime = ShellRuntime::new_isolated().unwrap();
        let mut root = None;
        let window = cx.add_window(|window, cx| {
            let loaded = runtime.try_load(&staged.0, window, cx).unwrap();
            root = Some(loaded.clone());
            RootedView(loaded)
        });
        let root = root.unwrap();
        let mut context = VisualTestContext::from_window(window.into(), cx);
        let step = |context: &mut VisualTestContext, ms| {
            context.executor().advance_clock(Duration::from_millis(ms));
            context.run_until_parked();
            context.update(|window, cx| window.draw(cx).clear(cx));
        };
        let counts = |runtime: &ShellRuntime| {
            let m = runtime.read_metrics();
            (m.script_renders(), m.materializations())
        };
        step(&mut context, 0);
        step(&mut context, 0);

        let before = counts(&runtime);
        for _ in 0..9 {
            step(&mut context, 100);
        }
        if faded {
            let after = counts(&runtime);
            assert_eq!(after.0, before.0, "a spinner turns without a script");
            assert!(after.1 - before.1 >= 5, "under opacity it turns inline: {before:?} -> {after:?}");
            continue;
        }
        assert_eq!(counts(&runtime), before, "cached={cached}: the spinner turns in the ShellRoot");

        let before = counts(&runtime);
        step(&mut context, 100);
        let after = counts(&runtime);
        assert_eq!(after.0 - before.0, 1, "cached={cached}: the parent's script renders, the child's does not");
        assert_eq!(after.1 - before.1, if cached { 1 } else { 2 }, "cached={cached}: views drawn for a key");

        if cached {
            let before = counts(&runtime);
            step(&mut context, 1000);
            let after = counts(&runtime);
            // Its script alone runs; GPUI draws the views it is in again too, and the
            // parent's snapshot is materialized without running its script.
            assert_eq!((after.0 - before.0, after.1 - before.1), (1, 2), "told, the cached child renders");
        }

        // Host state (a theme, the panes) changed: both scripts run, in one frame.
        let before = counts(&runtime);
        context.update(|_, cx| runtime.refresh(&root, cx).unwrap());
        step(&mut context, 0);
        let after = counts(&runtime);
        assert_eq!((after.0 - before.0, after.1 - before.1), (2, 2), "cached={cached}: a host refresh");
    }
}

/// What a window draws ahead of a ShellRoot (a sidebar beside it) can change
/// while the view it shows is not drawn again: its last frame is reused, at
/// another place in the new one. A cached nested
/// view in it then reuses its own frame from there when that view renders
/// (it read where it had been, past the end of the last frame: a chat crashed
/// when its agent went idle and the sidebar beside it lost lines).
#[gpui::test]
fn a_cached_nested_view_moves_with_the_view_it_is_in(cx: &mut TestAppContext) {
    use gpui::{InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, VisualTestContext};
    use std::{cell::Cell, rc::Rc, time::Duration};

    struct Above {
        lines: Rc<Cell<usize>>,
        root: gpui::Entity<herdr_shell::ShellRoot>,
    }
    impl gpui::Render for Above {
        fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
            gpui::div()
                .size_full()
                .flex()
                .child(
                    gpui::div()
                        .w(gpui::px(100.))
                        .flex()
                        .flex_col()
                        .children((0..self.lines.get()).map(|i| {
                            gpui::div()
                                .id(("line", i))
                                .on_click(|_, _, _| {})
                                .child(format!("line {i}"))
                        })),
                )
                .child(gpui::div().w(gpui::px(300.)).h(gpui::px(200.)).child(self.root.clone()))
        }
    }

    cx.update(herdr_shell::init);
    let staged = Staged::new();
    std::fs::write(staged.0.join("main.js"), r#"
import { View, div } from "gpui-kit";
import { v_flex } from "gpui-base";
import { note } from "fixture";
class Thread extends View {
  render() {
    return v_flex().size_full().child(div().id("hit").h(20).on_click(() => note()).child("one")).child("two").child("three");
  }
}
export default class Demo extends View {
  init(_props, cx) {
    this.n = 0;
    this.thread = cx.new(Thread, {});
    cx.timer.after(1000, (cx) => { this.n++; cx.notify(); });
  }
  render() {
    return v_flex().w(300).h(200).child(div().h(20).child("key " + this.n)).child(div().flex_1().child(this.thread.cached()));
  }
}
"#).unwrap();
    let clicks = Rc::new(Cell::new(0));
    let clicked = clicks.clone();
    herdr_shell::policy::set_default(Policy::new().with_host_module(
        HostModule::new("fixture").function("note", move |_| {
            clicked.set(clicked.get() + 1);
            Ok(HostValue::Null)
        })
    ).unwrap());
    let runtime = ShellRuntime::new_isolated().unwrap();
    let lines = Rc::new(Cell::new(5));
    let window = cx.add_window(|window, cx| Above {
        lines: lines.clone(),
        root: runtime.try_load(&staged.0, window, cx).unwrap(),
    });
    let mut context = VisualTestContext::from_window(window.into(), cx);
    let step = |context: &mut VisualTestContext, ms| {
        context.executor().advance_clock(Duration::from_millis(ms));
        context.run_until_parked();
        context.update(|window, cx| window.draw(cx).clear(cx));
    };
    step(&mut context, 0);
    step(&mut context, 0);
    lines.set(0);
    step(&mut context, 0);
    let before = runtime.read_metrics().materializations();
    step(&mut context, 1000);
    assert_eq!(
        runtime.read_metrics().materializations() - before,
        1,
        "the parent is drawn again, the cached child reuses its frame"
    );
    // Reused from where it now is: what it handles is where it is drawn.
    context.simulate_click(gpui::point(gpui::px(150.), gpui::px(30.)), Default::default());
    context.run_until_parked();
    assert_eq!(clicks.get(), 1, "a click on the cached child reaches it");
}

#[gpui::test]
fn a_mod_highlights_a_markdown_source_range(cx: &mut TestAppContext) {
    use gpui::{Modifiers, MouseButton, VisualTestContext, point, px};

    cx.update(herdr_shell::init);
    let staged = Staged::new();
    std::fs::write(staged.0.join("main.js"), r##"
import { View, div } from "gpui-kit";
import { TextView, v_flex } from "gpui-base";
export default class Demo extends View {
  init() { this.step = 0; }
  render() {
    const match = "**café**";
    const source = `${this.step ? "😀 prefix" : "😀"} ${match} tail`;
    const start = source.indexOf(match);
    const text = TextView.markdown("text", source);
    if (this.step < 2) text.highlight_range(start, start + match.length, "#be3784");
    return v_flex().w(400)
      .child(div().h(40).child(text))
      .child(div().h(40).child("Next").on_click((_, cx) => {
        this.step++;
        cx.notify();
      }));
  }
}
"##).unwrap();
    let runtime = ShellRuntime::new_isolated().unwrap();
    let window = cx.add_window(|window, cx| {
        RootedView(runtime.try_load(&staged.0, window, cx).unwrap())
    });
    let mut context = VisualTestContext::from_window(window.into(), cx);
    let painted = |context: &mut VisualTestContext| {
        context.run_until_parked();
        context.update(|window, cx| {
            window.draw(cx).clear(cx);
            let color: gpui::Background = gpui::rgb(0xbe3784).into();
            window.painted_quads().into_iter()
                .filter_map(|quad| (quad.background == color).then_some(quad.bounds))
                .collect::<Vec<_>>()
        })
    };
    let next = |context: &mut VisualTestContext| {
        let pos = point(px(8.), px(55.));
        context.simulate_mouse_down(pos, MouseButton::Left, Modifiers::default());
        context.simulate_mouse_up(pos, MouseButton::Left, Modifiers::default());
    };

    let initial = painted(&mut context);
    let [initial] = initial.as_slice() else {
        panic!("expected a highlight for café: {initial:?}");
    };
    next(&mut context);
    let moved = painted(&mut context);
    let [moved] = moved.as_slice() else {
        panic!("expected the highlight to move with café: {moved:?}");
    };
    assert!(moved.left() > initial.left());
    let width_delta = (moved.size.width - initial.size.width).as_f32().abs();
    assert!(width_delta <= 1.0, "highlight width changed: {initial:?} → {moved:?}");
    next(&mut context);
    assert!(painted(&mut context).is_empty());
}

#[gpui::test]
fn theme_tiles_show_the_full_name_on_hover(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let long = "catppuccin-macchiato";
    let mut p = props();
    p["section"] = json!("look");
    let mut values = fixture(true, p, updates("current", "current"));
    let theme = values["theme"].clone();
    values.insert("themes".into(), json!([{ "name": long, "light": false, "colors": theme }]));
    let mut settings = values["settings"].clone();
    settings["theme_dark"] = json!(long);
    values.insert("settings".into(), settings);
    let tree = describe_with_values(cx, &staged, "frame/settings", values, None).unwrap();
    let tile = tree.lines().find(|l| l.contains(&format!("st-t-{long}"))).unwrap();
    assert!(tile.contains(":tooltip[Str(\"Catppuccin Macchiato\")]"), "the tooltip should show the full title-cased theme name: {tile}");
}

#[gpui::test]
fn confirm_dialog_background_follows_the_frame_corners(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let mut p = props();
    p["title"] = json!("Close space?");
    p["command"] = json!({"name": "space.close", "args": {"id": "s1"}});
    let tree = describe(cx, &staged, "mods/confirm", true, p, updates("current", "current"), None).unwrap();
    let root = tree.lines().find(|l| l.contains(":id[Str(\"confirm\")]")).unwrap();
    assert!(root.contains(".rounded[Number(8.0)]"), "the dialog background must follow the frame's corners: {root}");
}

#[gpui::test]
fn pane_header_divider_faces_the_terminal(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    for (position, reveal) in [("bottom", "always"), ("top", "always"), ("", "always"), ("bottom", "hover"), ("top", "hover")] {
        let mut values = fixture(true, props(), updates("current", "current"));
        values.insert("layout".into(), json!({
            "id": "root", "type": "column", "children": [
                {"id": "hidden", "type": "block", "hidden": true,
                 "content": {"tab": "active", "pane": {"header": {"position": "bottom"}}}},
                {"id": "stack", "type": "stack", "active": "shown", "children": [
                    {"id": "inactive", "type": "block",
                     "content": {"tab": "active", "pane": {"header": {"position": "bottom"}}}},
                    {"id": "shown", "type": "block",
                     "content": {"tab": "active", "pane": {"header": {"position": position, "reveal": reveal}}}}
                ]}
            ]
        }));
        if position.is_empty() {
            values.get_mut("layout").unwrap()["children"][1]["children"][1]["content"]["pane"]["header"].as_object_mut().unwrap().remove("position");
        }
        let tree = describe_with_values(cx, &staged, "mods/pane", values, None).unwrap();
        let head = tree.lines().find(|l| l.contains("pane-head-")).unwrap();
        let (edge, outside) = if position == "bottom" { ("t", "b") } else { ("b", "t") };
        assert!(head.contains(&format!(".border_{edge}[Number(1.0)]")), "{position}: {head}");
        assert!(!head.contains(&format!(".border_{outside}[")), "{position}: {head}");
    }
}

#[gpui::test]
fn check_materializes_retained_elements_in_a_rendered_view(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    for body in [
        "v_flex().h(400).child(v_virtual_list('rows', 0, 28, (i) => 'a', () => { throw new Error('deferred rows ran'); }))",
        "v_flex().h(400).child(v_virtual_list('rows', 1, 28, (i) => 'a', () => { throw new Error('deferred rows ran'); }))",
        "div().w(100).h(50).left(10).transition('left', 200)",
        "div().w(100).h(50).transition('width', 200)",
        "div().w(100).h(50).left(10).spring('left')",
        "div().opacity(0.5).transition('opacity', 200)",
    ] {
        std::fs::write(staged.0.join("main.js"), format!(
            "import {{ View, div }} from 'gpui-kit'; import {{ v_flex, v_virtual_list }} from 'gpui-base'; export default class Demo extends View {{ render() {{ return {body}; }} }}"
        )).unwrap();
        let runtime = ShellRuntime::new_isolated().unwrap();
        let window = cx.add_window(|_, _| Empty);
        let description = window.update(cx, |_, window, cx| runtime.check(&staged.0, window, cx)).unwrap().unwrap();
        assert!(!description.is_empty(), "{body}");
        gpui::AnyWindowHandle::from(window).update(cx, |_, window, _| window.remove_window()).unwrap();
    }
}

#[gpui::test]
fn long_space_names_use_the_sidebar_width(cx: &mut TestAppContext) {
    shell_init(cx); // yuzora(git-perf): it draws a shipped mod
    let staged = Staged::new();
    let name = "quarterly infrastructure cost review";
    let mut values = fixture(true, props(), updates("current", "current"));
    let spaces = values.get_mut("spaces").unwrap().as_array_mut().unwrap();
    spaces[0]["name"] = json!(name);
    // A worktree of the first space's repo, drawn nested under it.
    spaces.insert(1, json!({"id":"s3","index":2,"name":"portal rewrite","folder":"/fixture/portal","machine":null,"branch":null,"active":false,"status":"idle","tabs":[]}));
    // The remote space is on main in a repo named after it: its tail has nothing to show.
    let git = "this.git[JSON.stringify([null, '/fixture/project'])] = { name: 'herdr', branch: 'feature/rate-limiting', ahead: 0, behind: 0, repo: JSON.stringify([null, '/fixture/project/.git']), linked: false };
        this.git[JSON.stringify([null, '/fixture/portal'])] = { name: 'herdr', branch: 'portal-rewrite', ahead: 0, behind: 0, repo: JSON.stringify([null, '/fixture/project/.git']), linked: true };
        this.git[JSON.stringify(['remote', '/remote/project'])] = { name: 'remote', branch: 'main', ahead: 0, behind: 0, repo: JSON.stringify(['remote', '/remote/project/.git']), linked: false };";
    let tree = describe_with_values(cx, &staged, "mods/spaces", values, Some(git)).unwrap();
    let lines: Vec<&str> = tree.lines().collect();
    let text = lines.iter().position(|l| l.contains(&format!("text {name:?}"))).unwrap();
    let label = lines[text - 1];
    assert!(!label.contains(".max_w"), "a wider sidebar must show more of the name: {label}");
    assert!(!label.contains(".flex_shrink[Number(0.0)]"), "the name must give way when the row is full: {label}");
    assert!(label.contains(".min_w[Number(48.0)]"), "the name shrinks, but a short one stays readable: {label}");
    let tail = lines[text + 1..].iter().find(|l| l.contains(".justify_end")).unwrap();
    assert!(tail.contains(".flex_auto") && !tail.contains(".flex_1"), "the git tail must start from its text's width, so both sides give way in proportion: {tail}");
    assert!(tail.contains(".min_w[Number(48.0)]"), "the git tail shrinks, but a short one stays readable: {tail}");
    let remote = lines.iter().position(|l| l.contains("text \"Remote\"")).unwrap();
    let empty = lines[remote + 1..].iter().find(|l| l.contains(".justify_end")).unwrap();
    assert!(empty.contains(".min_w[Number(0.0)]"), "an empty git tail must not take room from the name: {empty}");
    let icon = lines.iter().find(|l| l.contains("branch.svg")).expect("the worktree space is nested");
    assert!(icon.contains(".flex_none"), "a worktree's icon keeps its size while the name gives way: {icon}");
}

#[gpui::test]
fn rebuilt_machine_offers_connect_only_for_identity_mismatch(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    for (state, why, offered) in [
        ("unreachable", "a different core answers there (\"new-id\")", true),
        ("unreachable", "connection refused", false),
        ("unreachable", "a different core answers there", false),
        ("connected", "a different core answers there (\"new-id\")", false),
    ] {
        let setup = format!(
            "this.machines = [{{name:'cloud', state:{}, why:{}, target:'host'}}]; this.folded.add('cloud');",
            json!(state), json!(why)
        );
        let tree = describe(cx, &staged, "mods/spaces", false, props(), updates("current", "current"), Some(&setup)).unwrap();
        assert_eq!(tree.contains("machine-connect-cloud"), offered, "{state}/{why}: {tree}");
        assert_eq!(tree.contains("rebuilt ·"), offered, "{tree}");
        assert_eq!(tree.contains("This machine was rebuilt or replaced. Click to connect to the new one."), offered, "{tree}");
        assert!(!tree.contains("machine-reconnect-"), "reconnect belongs in the machine row: {tree}");
    }
}

#[gpui::test]
fn machine_logout_warning_tracks_current_remote_state(cx: &mut TestAppContext) {
    shell_init(cx); // yuzora(git-perf): it draws a shipped mod
    let staged = Staged::new();
    for state in ["false", "true", "null", "undefined"] {
        let setup = format!("this.hosts = []; this.added = [{{name:'cloud', target:'host', keeps_running_after_logout:{state}, logout_linger_user:'-alice'}}];");
        let tree = describe(cx, &staged, "mods/machine-add", false, props(), updates("current", "current"), Some(&setup)).unwrap();
        assert_eq!(tree.contains("Agents on cloud stop when you disconnect"), state == "false", "{tree}");
        assert_eq!(tree.contains("ma-logout-copy-cloud"), state == "false", "{tree}");
        if state == "false" { assert!(tree.contains("sudo loginctl enable-linger -- -alice"), "{tree}"); }
        let setup = format!("this.machines = [{{name:'cloud', target:'host', state:'connected', keeps_running_after_logout:{state}}}];");
        let tree = describe(cx, &staged, "mods/spaces", false, props(), updates("current", "current"), Some(&setup)).unwrap();
        assert_eq!(tree.contains("machine-logout-cloud"), state == "false", "{tree}");
    }
}

#[gpui::test]
fn machine_picker_keeps_long_lists_scrollable(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let tree = describe(
        cx, &staged, "mods/machine-add", false, props(), updates("current", "current"),
        Some("this.hosts = Array.from({length: 30}, (_, i) => ({alias: `host-${i}`, aliases: []}));"),
    ).unwrap();
    let scroll = tree.lines().find(|line| line.contains("ma-hosts")).unwrap();
    assert!(scroll.contains("overflow_y_scroll") && !scroll.contains("overflow_y_scrollbar"), "{tree}");
    assert!(scroll.contains(".min_h[Number(0.0)]"), "{tree}");
    assert!(tree.contains("ma-row-host-29"), "{tree}");
    assert_eq!(tree.matches(".flex_none").count(), 60, "rows must not shrink into the viewport: {tree}");
}

#[gpui::test]
fn machine_add_needing_input_keeps_the_picker_and_shows_instructions(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let calls = Rc::new(RefCell::new(Calls::default()));
    let policy = Policy::new().with_host_module(module(fixture(false, props(), updates("current", "current")), calls.clone())).unwrap();
    let root = staged.wrapper("mods/machine-add", "this.typed = 'host'; this.add('host', cx);");
    let window = cx.add_window(|_, _| Empty);
    let mut session = window.update(cx, |_, window, cx| {
        DescriptionSession::load(ShellRuntime::new_isolated().unwrap(), root, policy, window, cx).unwrap()
    }).unwrap();
    cx.run_until_parked();
    window.update(cx, |_, window, cx| {
        let tree = session.describe(window, cx).unwrap();
        assert!(tree.contains("machine-add"), "{tree}");
        assert!(tree.contains("ma-message-host"), "{tree}");
        assert!(tree.contains("hc machine add host"), "{tree}");
        window.remove_window();
    }).unwrap();
    let calls = calls.borrow();
    assert!(calls.unexpected.is_empty(), "{:?}", calls.unexpected);
    assert!(!calls.effects.iter().any(|(name, _)| name == "openOverlay" || name == "closeOverlay"), "the picker stays open without a setup dialog");
}

#[gpui::test]
fn palette_lists_the_entries_mods_declare_in_their_mod_json(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    let probe = staged.0.join("mods/probe");
    std::fs::create_dir_all(&probe).unwrap();
    std::fs::write(probe.join("main.js"), "export default () => null;").unwrap();
    std::fs::write(probe.join("mod.json"), r#"{"place":"none","palette":[{"title":"Probe entry","command":"mod.open","args":{"name":"probe"},"words":"zebra"}]}"#).unwrap();
    let mut values = fixture(true, props(), updates("current", "current"));
    values.insert("appHome".into(), json!(staged.0.to_string_lossy()));
    let calls = Rc::new(RefCell::new(Calls::default()));
    let home = staged.0.join("login-home");
    std::fs::create_dir(&home).unwrap();
    let policy = Policy::new()
        .with_storage_path(staged.0.join("store-palette.json"))
        .with_capabilities(capabilities_at(home, staged.0.clone(), true))
        .with_host_module(module(values, calls.clone())).unwrap();
    let root = staged.wrapper("frame/palette", "this.query = 'zebra';");
    let window = cx.add_window(|_, _| Empty);
    let mut session = window.update(cx, |_, window, cx| {
        DescriptionSession::load(ShellRuntime::new_isolated().unwrap(), root, policy, window, cx).unwrap()
    }).unwrap();
    cx.run_until_parked();
    window.update(cx, |_, window, cx| {
        let tree = session.describe(window, cx).unwrap();
        assert!(tree.contains("Probe entry"), "{tree}");
        window.remove_window();
    }).unwrap();
    cx.run_until_parked();
    assert!(calls.borrow().unexpected.is_empty(), "{:?}", calls.borrow().unexpected);
}

#[gpui::test]
fn option_key_settings_are_only_shown_on_macos(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    for platform in ["linux", "windows", "macos"] {
        let mut p = props();
        p["section"] = json!("keyboard");
        let mut values = fixture(true, p, updates("current", "current"));
        values.insert("window".into(), json!({"platform":platform}));
        let tree = describe_with_values(cx, &staged, "frame/settings", values, None).unwrap();
        for value in ["auto", "on", "off", "left", "right"] {
            assert_eq!(tree.contains(&format!("st-option-{value}")), platform == "macos", "{platform}: {tree}");
        }
        assert_eq!(tree.contains("st-s-keyboard"), platform == "macos", "{platform}: {tree}");
    }
}

#[gpui::test]
fn settings_sections_and_updates(cx: &mut TestAppContext) {
    shell_init(cx);
    let start = Instant::now();
    let staged = Staged::new();
    for section in ["look", "alerts", "privacy", "updates"] {
        let mut p = props();
        p["section"] = json!(section);
        describe(cx, &staged, "frame/settings", true, p, updates("current", "current"), None).unwrap();
    }
    for app in ["source", "current", "ready"] {
        for core in ["current", "ready", "error", "managed", "updating"] {
            let mut p = props();
            p["section"] = json!("updates");
            let tree = describe(cx, &staged, "frame/settings", true, p, updates(app, core), None)
                .unwrap_or_else(|e| panic!("updates/{app}/{core}: {e:#}"));
            assert_eq!(tree.matches("st-check-updates").count(), usize::from(app != "source"), "{tree}");
        }
    }
    for (checking, checked, asked) in [
        (false, None, false), (false, None, true),
        (true, None, false), (true, None, true),
        (true, Some(1700000000u64), false), (true, Some(1700000000), true),
        (false, Some(1700000000), false), (false, Some(1700000000), true),
    ] {
        let mut p = props();
        p["section"] = json!("updates");
        let mut u = updates("current", "current");
        u["checked"] = json!(checked);
        u["checking"] = json!(checking);
        u["check_failed"] = json!(!checking && checked.is_none());
        let setup = asked.then_some("this.asked = Date.now();");
        let tree = describe(cx, &staged, "frame/settings", true, p, u, setup).unwrap();
        let succeeded = !checking && checked.is_some();
        assert_eq!(tree.contains("Up to date"), succeeded, "success requires a completed, successful check: {tree}");
        assert_eq!(tree.contains("st-check-updates"), !checking, "checks must be available whenever idle: {tree}");
        assert!(tree.contains(if checking { "Checking" } else if succeeded { "Up to date" } else { "Check your connection" }), "check status missing: {tree}");
    }
    for (mode, app, disabled, expected) in [
        ("off", "current", false, "Automatic checks are off."),
        ("notify", "available", false, "0.1.1 is available."),
        ("notify", "downloading", false, "Downloading 0.1.1…"),
        ("notify", "failed", false, "Try again"),
        ("notify", "ready", false, "Restart to update"),
        ("off", "source", true, "Updates are turned off by HERDR_APP_NO_UPDATE."),
    ] {
        let mut p = props();
        p["section"] = json!("updates");
        let mut u = updates(app, "current");
        u["mode"] = json!(mode);
        u["checked"] = Value::Null;
        u["off_because"] = json!(disabled.then_some("HERDR_APP_NO_UPDATE"));
        let tree = describe(cx, &staged, "frame/settings", true, p, u, None).unwrap();
        assert!(tree.contains(expected), "updates/{mode}/{app}: {tree}");
        assert_eq!(tree.contains("st-check-updates"), !disabled, "{tree}");
        assert!(!tree.contains("Check your connection"), "no metadata check failed: {tree}");
    }
    eprintln!("settings cases: {:?}", start.elapsed());
}

#[gpui::test]
fn settings_can_check_again_when_both_updates_are_available(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    let mut update = updates("available", "ready");
    update["mode"] = json!("off");
    let tree = describe(cx, &staged, "frame/settings", true, json!({"section":"updates"}), update, None).unwrap();
    for label in ["Download", "Update herdr-core", "Check now"] {
        assert!(tree.contains(label), "{label}: {tree}");
    }
    assert_eq!(tree.matches("st-check-updates").count(), 1, "{tree}");
}

#[gpui::test]
fn settings_keeps_restart_available_while_a_newer_update_is_offered(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    for (app, status, download) in [
        ("available", "0.1.2 is available.", Some("Download")),
        ("failed", "Download failed. offline", Some("Try again")),
        ("downloading", "Downloading 0.1.2…", None),
    ] {
        let mut u = updates(app, "current");
        u["mode"] = json!("notify");
        u["app"]["ready"] = json!("0.1.1");
        u["app"]["available"] = json!("0.1.2");
        let tree = describe(cx, &staged, "frame/settings", true, json!({"section":"updates"}), u, None).unwrap();
        assert!(tree.contains(status), "{app}: {tree}");
        assert!(tree.contains("0.1.1 is ready. Restart to install it."), "{app}: {tree}");
        assert!(tree.contains("Restart to update"), "{app}: {tree}");
        assert_eq!(tree.contains("st-app-download"), download.is_some(), "{app}: {tree}");
        if let Some(label) = download {
            assert!(tree.contains(label), "{app}: {tree}");
        }
    }
}

#[gpui::test]
fn update_dots_stay_quiet_during_an_automatic_download(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    for (mode, app, ready, dot) in [
        ("auto", "downloading", false, false),
        ("notify", "downloading", false, true),
        ("auto", "downloading", true, true),
        ("auto", "ready", false, true),
        ("auto", "failed", false, true),
    ] {
        let mut u = updates(app, "current");
        u["mode"] = json!(mode);
        if ready {
            u["app"]["ready"] = json!("0.1.1");
            u["app"]["available"] = json!("0.1.2");
        }
        for (entry, props, marker) in [
            ("frame/settings", json!({"section":"updates"}), ".w[Number(7.0)] .h[Number(7.0)]"),
            ("mods/sheet-side", json!({"part":"foot"}), ".size[Number(5.0)] .rounded_full"),
            ("mods/workspace-chrome", json!({"footer":true}), ".size[Number(6.0)] .rounded_full"),
        ] {
            let tree = describe(cx, &staged, entry, true, props, u.clone(), None).unwrap();
            assert_eq!(tree.contains(marker), dot, "{entry}/{mode}/{app}/{ready}: {tree}");
            if entry == "frame/settings" && app == "downloading" {
                let version = u["app"]["available"].as_str().unwrap();
                assert!(tree.contains(&format!("Downloading {version}…")), "{tree}");
            }
        }
    }
}

// yuzora(win-update): the whole reason a swap failed is a paragraph in Settings › Updates; the toast that points there holds a line.
/// The lines of `tree` above `at` that enclose it, nearest first.
fn enclosing(tree: &str, at: usize) -> Vec<&str> {
    let lines: Vec<&str> = tree.lines().collect();
    let depth = |l: &str| l.len() - l.trim_start().len();
    let mut out = Vec::new();
    let mut want = depth(lines[at]);
    for line in lines[..at].iter().rev() {
        if depth(line) < want {
            out.push(*line);
            want = depth(line);
        }
    }
    out
}

const CLIPS: [&str; 4] = [
    "truncate",
    "whitespace_nowrap",
    "text_ellipsis",
    "overflow_hidden",
];

#[gpui::test]
fn a_failed_swap_is_explained_in_full_under_settings_updates(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let mut p = props();
    p["section"] = json!("updates");
    let reason = crate::yuzora::release::update::swap_failure_text(true, "(os error 32)");
    assert!(
        reason.len() > 250,
        "the reason is a paragraph, far past one toast line: {reason}"
    );
    let tree = describe(
        cx,
        &staged,
        "frame/settings",
        true,
        p.clone(),
        updates("stuck", "current"),
        None,
    )
    .unwrap();
    assert!(
        tree.contains("st-app-update-failure") && tree.contains("st-app-update"),
        "Restart stays, and the reason sits with it: {tree}"
    );
    let at = tree
        .lines()
        .position(|l| l.trim() == format!("text {reason:?}"))
        .unwrap_or_else(|| panic!("the whole reason as one piece of text: {tree}"));
    let lines: Vec<&str> = tree.lines().collect();
    for line in std::iter::once(lines[at - 1]).chain(enclosing(&tree, at)) {
        assert!(
            CLIPS.iter().all(|clip| !line.contains(clip)),
            "the reason is cut off by {line}"
        );
    }
    // The harness has no catalog for the frame (it prints the key), so look the heading up where the app does.
    assert!(tree.contains("text \"updates.failed\""), "{tree}");
    let catalog: Value =
        serde_json::from_str(include_str!("../../defaults/frame/settings/i18n/en.json")).unwrap();
    assert!(
        catalog["updates"]["failed"]
            .as_str()
            .is_some_and(|heading| heading.contains("could not be installed"))
    );
    let none = describe(
        cx,
        &staged,
        "frame/settings",
        true,
        p,
        updates("ready", "current"),
        None,
    )
    .unwrap();
    assert!(
        !none.contains("st-app-update-failure") && !none.contains("another program"),
        "nothing failed: nothing to explain: {none}"
    );
}

#[gpui::test]
fn the_toast_for_a_failed_swap_shows_its_title_and_body_whole(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    for busy in [true, false] {
        let toast = crate::yuzora::release::update::toast_of(busy);
        let mut note = toast["notification"].clone();
        note["overlay"] = json!("o1");
        let (title, body) = (
            note["title"].as_str().unwrap().to_owned(),
            note["body"].as_str().unwrap().to_owned(),
        );
        let tree = describe(
            cx,
            &staged,
            "mods/toast",
            true,
            note,
            updates("stuck", "current"),
            None,
        )
        .unwrap();
        for text in [&title, &body] {
            assert!(tree.contains(&format!("text {text:?}")), "{text}: {tree}");
        }
        assert_eq!(
            tree.matches(".truncate").count(),
            2,
            "the toast truncates one line each, so each line has to fit it (update.rs checks their width): {tree}"
        );
    }
}

#[gpui::test]
fn animated_images_advance_with_explicit_and_implicit_ids(cx: &mut TestAppContext) {
    use gpui::{Styled as _, http_client::{AsyncBody, FakeHttpClient, Response}};
    use image::{Delay, Frame, Rgba, RgbaImage, codecs::gif::GifEncoder};
    use std::{sync::Arc, time::Duration};

    shell_init(cx);
    let mut bytes = Vec::new();
    {
        let mut encoder = GifEncoder::new(&mut bytes);
        for color in [[255, 0, 0, 255], [0, 255, 0, 255]] {
            encoder.encode_frame(Frame::from_parts(RgbaImage::from_pixel(2, 2, Rgba(color)), 0, 0, Delay::from_numer_denom_ms(20, 1))).unwrap();
        }
    }
    let (ready, waiting) = async_channel::unbounded::<()>();
    let client = FakeHttpClient::create(move |_| {
        let bytes = bytes.clone();
        let waiting = waiting.clone();
        async move {
            waiting.recv().await.unwrap();
            Ok(Response::builder().status(200).body(AsyncBody::from(bytes)).unwrap())
        }
    });
    cx.update(|cx| cx.set_http_client(client));
    let staged = Staged::new();
    for explicit in [false, true] {
        let runtime = ShellRuntime::new_isolated().unwrap();
        let url = format!("https://images.example/animation-{explicit}.gif");
        let source = format!("import {{ View, image }} from 'gpui-kit'; export default class Demo extends View {{ render() {{ return image('{url}'){}.size(20); }} }}", if explicit { ".id('clip')" } else { "" });
        std::fs::write(staged.0.join("main.js"), source).unwrap();
        let context = cx.add_empty_window();
        let view = context.update(|window, cx| {
            let root = runtime.try_load(&staged.0, window, cx).unwrap();
            root.read(cx).content().clone()
        });
        struct AnimationRoot(gpui::AnyView);
        impl gpui::Render for AnimationRoot {
            fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
                self.0.clone().cached(gpui::StyleRefinement::default().size_full())
            }
        }
        // Load while inactive, then tick frames explicitly so the executor can park.
        context.deactivate_window();
        let root = context.update(|window, cx| window.replace_root(cx, |_, _| AnimationRoot(view.clone())));
        context.run_until_parked();
        // A cached subtree must keep its pending load across an unrelated parent draw.
        context.update(|_, cx| root.update(cx, |_, cx| cx.notify()));
        context.run_until_parked();
        ready.try_send(()).unwrap();
        context.run_until_parked();
        let resource = gpui::Resource::Uri(url.into());
        let still: Arc<gpui::RenderImage> = context.update(|_, cx| cx.fetch_asset::<gpui::ImgResourceLoader>(&resource).unwrap().unwrap());
        assert_eq!(still.frame_count(), 1);
        let data = context.update(|window, _| window.displayed_images().into_iter().find(|image| image.frame_count() == 2)).unwrap();
        assert_eq!(data.as_bytes(0).unwrap().as_ptr(), still.as_bytes(0).unwrap().as_ptr());
        context.update(|window, cx| {
            window.replace_root(cx, |_, _| Empty);
            window.activate_window();
        });
        context.run_until_parked();
        context.update(|window, cx| { window.replace_root(cx, |_, _| AnimationRoot(view.clone())); });
        let draw = |context: &mut gpui::VisualTestContext| {
            context.update(|window, cx| {
                window.simulate_next_frame(cx);
                window.draw(cx).clear(cx);
            });
        };
        draw(context);
        assert!(context.update(|window, _| window.is_window_active()));
        assert_eq!(data.frame_count(), 2);
        assert!(context.update(|window, _| window.has_image_frame_atlas_entry(&data, 0)));
        assert!(!context.update(|window, _| window.has_image_frame_atlas_entry(&data, 1)));
        // GPUI's image clock is wall time, not the test executor's clock.
        std::thread::sleep(Duration::from_millis(25));
        draw(context);
        assert!(context.update(|window, _| window.has_image_frame_atlas_entry(&data, 1)), "the next animation frame must paint (explicit id: {explicit})");
        assert!(context.update(|window, _| window.has_image_frame_atlas_entry(&data, 0)));
        std::thread::sleep(Duration::from_millis(25));
        draw(context);
        assert!(context.update(|window, _| window.has_image_frame_atlas_entry(&data, 0)));
        assert!(context.update(|window, _| window.has_image_frame_atlas_entry(&data, 1)));
        context.update(|window, cx| { window.replace_root(cx, |_, _| Empty); });
        context.deactivate_window();
    }
}

#[gpui::test]
fn settings_keep_notes_in_the_whats_new_window(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let notes = json!([
        {"version":"1.8.0","date":"2026-10-26","items":[{"headline":"Newest headline","detail":"Newest details","fixed":false,"media":[]},{"headline":"","detail":"Newest fix","fixed":true,"media":[]}],"spotlight":true},
        {"version":"1.7.0","date":"2026-10-25","items":[{"headline":"Older headline","detail":"Older details","fixed":false,"media":[]},{"headline":"Another older headline","detail":"Hidden detail","fixed":false,"media":[]}],"spotlight":true}
    ]);
    let mut update = updates("ready", "current");
    update["notes"] = notes.clone();
    let mut p = props();
    p["section"] = json!("updates");
    let tree = describe(cx, &staged, "frame/settings", true, p, update.clone(), None).unwrap();
    assert!(tree.contains("st-whats-new") && tree.contains("st-app-update") && tree.contains("st-check-updates"));
    assert!(!tree.contains("Newest details") && !tree.contains("Older headline"));
    let mut p = props();
    p["notes"] = notes;
    let tree = describe(cx, &staged, "frame/whatsnew", true, p, update, None).unwrap();
    assert!(tree.contains("Newest details") && tree.contains("Older details"));
    assert!(tree.contains("Also fixed") && tree.contains("Newest fix"));
    assert!(tree.contains("Oct 26") && !tree.contains("2026-10-26"));
}

#[gpui::test]
fn local_state_and_overlay_initial_descriptions(cx: &mut TestAppContext) {
    shell_init(cx);
    let start = Instant::now();
    let staged = Staged::new();
    for page in 1..=4 {
        let tree = describe(
            cx,
            &staged,
            "frame/welcome",
            true,
            props(),
            updates("current", "current"),
            Some(&format!("this.page = {page};")),
        )
        .unwrap();
        // yuzora(L1): the welcome says Yuzora.
        let expected = ["Yuzora runs your terminals in the background", "Add your other machines", "Choose your panels", "Make it yours"][page - 1];
        assert!(tree.contains(expected), "welcome page {page}: {tree}");
    }
    for setup in ["", "this.sent = true;", "this.error = 'Fixture error';"] {
        let tree = describe(
            cx,
            &staged,
            "frame/feedback",
            true,
            props(),
            updates("current", "current"),
            Some(setup),
        )
        .unwrap();
        assert!(tree.contains("feedback"), "{tree}");
        if setup.is_empty() {
            assert!(
                tree.contains("Input #") && tree.contains("Textarea #") && tree.contains("A prefilled message"),
                "{tree}"
            );
        } else {
            assert!(
                tree.contains(if setup.contains("sent") { "Sent. Thanks" } else { "Fixture error" }),
                "{tree}"
            );
        }
    }
    for query in ["settings", "no-such-command"] {
        let tree = describe(
            cx,
            &staged,
            "frame/palette",
            true,
            props(),
            updates("current", "current"),
            Some(&format!("this.query = {query:?};")),
        )
        .unwrap();
        // The query sits in a native text field; what the list shows tells it apart.
        let expected = if query == "settings" { "Settings" } else { "Nothing matches" };
        assert!(tree.contains(expected), "palette query {query}: {tree}");
    }
    // yuzora(L1): the palette has no "Next layout" or any other entry for a bare layout.switch
    // (it lands in Herdr's own layout from the yuzora one); "Layout: <name>" for a named one stays.
    for (query, listed) in [("next layout", false), ("switch layout", false), ("layout: herdr", true)] {
        let tree = describe(cx, &staged, "frame/palette", true, props(), updates("current", "current"), Some(&format!("this.query = {query:?};"))).unwrap();
        assert_eq!(!tree.contains("Nothing matches"), listed, "palette query {query}: {tree}");
    }
    // Reviewed overlay contract table, not extracted from arbitrary JS call sites.
    let scenarios = [
        ("mods/menu", json!({"tab":"pane","target":{"pane":"p1","terminal":"t1"}})),
        ("mods/menu", json!({"tab":"tab","target":{"id":"tab1","space":"s1"}})),
        ("mods/menu", json!({"tab":"space","target":{"id":"s1"}})),
        ("mods/prompt", json!({"machines":true})),
        (
            "mods/confirm",
            json!({"title":"Close space?","command":{"name":"space.close","args":{"id":"s1"}}}),
        ),
        (
            "mods/toast",
            json!({"title":"Done","body":"Build complete","level":"success","action":{"name":"app.help"}}),
        ),
        ("mods/peek", json!({"terminal":"t1"})),
        ("mods/peek", json!({"terminal":"missing"})),
        ("mods/worktree", json!({"space":"s1","action":"new"})),
        ("mods/worktree", json!({"space":"s1","action":"remove"})),
    ];
    let entries = staged.entries();
    for (entry, patch) in scenarios {
        assert!(entries.iter().any(|e| e == entry), "orphan scenario: {entry}");
        let mut p = props();
        p.as_object_mut().unwrap().extend(patch.as_object().unwrap().clone());
        let tree = describe(cx, &staged, entry, true, p, updates("current", "current"), None).unwrap();
        if patch["tab"] == "pane" {
            let at = |label: &str| tree.find(label).unwrap_or_else(|| panic!("{label} missing: {tree}"));
            assert!(at("Rename") < at("Split right"), "Rename leads the pane menu: {tree}");
        }
    }
    eprintln!("18 local-state/overlay cases, each twice: {:?}", start.elapsed());
}

#[gpui::test]
fn duplicate_element_negative_control(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let dir = staged.0.join("negative");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("main.js"), "import { View, div } from 'gpui-kit'; export default class Bad extends View { render() { const child = div().child('reused'); return div().child(div().child(child)).child(div().child(child)); } }").unwrap();
    let error = describe(cx, &staged, "negative", false, props(), updates("current", "current"), None).unwrap_err();
    assert!(format!("{error:#}").contains("already added to a parent"), "{error:#}");
}

#[gpui::test]
fn shipped_layouts_and_keys(cx: &mut gpui::TestAppContext) {
    let staged = Staged::new();
    let mods: BTreeSet<_> = staged
        .entries()
        .into_iter()
        .filter_map(|p| p.strip_prefix("mods/").map(str::to_owned))
        .collect();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("defaults/layouts");
    let mut layouts = BTreeSet::new();
    fn references(v: &Value, mods: &BTreeSet<String>) {
        match v {
            Value::Object(o) => {
                if let Some(Value::String(name)) = o.get("mod") {
                    assert!(mods.contains(name), "unknown layout mod {name}");
                }
                for v in o.values() {
                    references(v, mods);
                }
            }
            Value::Array(a) => {
                for v in a {
                    references(v, mods);
                }
            }
            _ => {}
        }
    }
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        serde_json::from_str::<Node>(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        references(&serde_json::from_str::<Value>(&text).unwrap(), &mods);
        layouts.insert(path.file_stem().unwrap().to_str().unwrap().to_owned());
    }
    assert_eq!(layouts, crate::window::shipped_layouts().into_iter().map(str::to_owned).collect());
    let mod_commands = ["ribbon.next", "yuzora-modebar.toggle"];
    for text in [
        include_str!("../../defaults/keys.json"),
        include_str!("../../defaults/keys.macos.json"),
    ] {
        cx.read(|cx| crate::keys::parse(text, cx)).unwrap();
        let sections: BTreeMap<String, BTreeMap<String, String>> = serde_json::from_str(text).unwrap();
        for bindings in sections.values() {
            for action in bindings.values() {
                let name = action.split(':').next().unwrap();
                if let Some(command) = crate::commands::find(name) {
                    let args = match action.split_once(':') {
                        Some((_, value)) => {
                            assert!(!command.args.is_empty(), "unexpected shipped key argument {action}");
                            crate::commands::shorthand(command, value)
                        }
                        None => Value::Null,
                    };
                    crate::commands::validate_args(command, &args).unwrap();
                    assert!(crate::commands::missing(command, &args).is_none(), "missing shipped key argument {action}");
                }
                assert!(
                    action == "terminal"
                        || action.starts_with("send:")
                        || crate::commands::COMMANDS.iter().any(|c| c.name == name)
                        || (mod_commands.contains(&name) && mods.contains(name.split('.').next().unwrap())),
                    "unknown shipped key action {action}"
                );
            }
        }
    }
}

#[gpui::test]
fn picker_scrolls_the_selection_into_view(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let mut values = fixture(true, props(), updates("current", "current"));
    let tabs: Vec<Value> = (1..=12)
        .map(|i| json!({"id":format!("tab{i}"),"index":i,"name":format!("Task {i}"),"active":i==1,"status":"done","panes":1,"zoomed":false,"settled":false,"settled_at":null,"changed_at":null,"working_since":null}))
        .collect();
    values.insert("spaces".into(), json!([
        {"id":"s1","index":1,"name":"Local","folder":"/fixture/project","machine":null,"branch":"main","active":true,"status":"working","tabs":tabs}
    ]));
    // Selecting the last row (with the arrows) must scroll it into the visible 320px.
    let tree = describe_with_values(cx, &staged, "mods/picker", values, Some("this.at = 999; cx.notify();")).unwrap();
    let top = tree.lines()
        .find(|l| l.contains("pk-space-here"))
        .unwrap_or_else(|| panic!("selected row missing: {tree}"));
    let px: f64 = top.split(".top[Number(").nth(1).unwrap_or_else(|| panic!("selected row must be placed inside the scrolled list: {tree}")).split(")").next().unwrap().parse().unwrap();
    assert!(px <= 320.0 - 32.0, "selected row at {px}px is below the visible list: {tree}");
}

#[gpui::test]
fn status_bar_shows_the_real_palette_key(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let mut bound = fixture(true, props(), updates("current", "current"));
    bound.insert("keys".into(), json!([{"section":"global","keys":"ctrl-p","action":"app.palette"}]));
    let tree = describe_with_values(cx, &staged, "mods/workspace-status", bound, None).unwrap();
    assert!(tree.contains("Ctrl P  commands"), "hint must show the real binding: {tree}");
    assert!(!tree.contains("⇧ P"), "stale hardcoded hint: {tree}");

    let mut unbound = fixture(true, props(), updates("current", "current"));
    unbound.insert("keys".into(), json!([{"section":"global","keys":"ctrl-k","action":"app.help"}]));
    let tree = describe_with_values(cx, &staged, "mods/workspace-status", unbound, None).unwrap();
    assert!(tree.contains("text \"commands\""), "unbound hint still offers commands without inventing a key: {tree}");
}

#[gpui::test]
fn settings_machines_shows_wsl_distros_on_windows(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    let mut p = props();
    p["section"] = json!("machines");
    let mut values = fixture(true, p, updates("current", "current"));
    values.insert("unavailableLayoutOptions".into(), json!({}));
    values.get_mut("window").unwrap()["platform"] = json!("windows");
    let calls = Rc::new(RefCell::new(Calls::default()));
    let policy = Policy::new().with_host_module(module(values, calls.clone())).unwrap();
    let policy = crate::yuzora::with_modules(policy, ""); // yuzora: the settings frame imports yuzora:*
    let root = staged.wrapper(
        "frame/settings",
        "this.picking = 'wsl'; cx.spawn(async (cx) => { await this.loadMachines(); this.selectWsl('Debian', cx); });",
    );
    let window = cx.add_window(|_, _| Empty);
    let mut session = window
        .update(cx, |_, window, cx| {
            DescriptionSession::load(ShellRuntime::new_isolated().unwrap(), root, policy, window, cx).unwrap()
        })
        .unwrap();
    cx.run_until_parked();
    let tree = window
        .update(cx, |_, window, cx| {
            let tree = session.describe(window, cx).unwrap();
            window.remove_window();
            tree
        })
        .unwrap();
    assert!(calls.borrow().unexpected.is_empty(), "{:?}", calls.borrow().unexpected);
    assert!(tree.contains("st-wsl-button"), "WSL dropdown button must render on This computer: {tree}");
    // The hint only appears once settings.json accepted the choice (save sets person.wsl).
    assert!(tree.contains("Restart to switch to Debian"), "the chosen distro must be saved and offered a restart: {tree}");

    assert!(tree.contains("st-wsl-restart"), "the pending choice must offer Restart: {tree}");

    // Opening the dropdown lists Windows, Ubuntu, and Debian (excluding docker-desktop).
    let mut p3 = props();
    p3["section"] = json!("machines");
    let mut values3 = fixture(true, p3, updates("current", "current"));
    values3.insert("unavailableLayoutOptions".into(), json!({}));
    values3.get_mut("window").unwrap()["platform"] = json!("windows");
    let calls3 = Rc::new(RefCell::new(Calls::default()));
    let policy3 = Policy::new().with_host_module(module(values3, calls3.clone())).unwrap();
    let policy3 = crate::yuzora::with_modules(policy3, ""); // yuzora: the settings frame imports yuzora:*
    let root3 = staged.wrapper("frame/settings", "this.picking = 'wsl';");
    let window3 = cx.add_window(|_, _| Empty);
    let mut session3 = window3
        .update(cx, |_, window, cx| {
            DescriptionSession::load(ShellRuntime::new_isolated().unwrap(), root3, policy3, window, cx).unwrap()
        })
        .unwrap();
    cx.run_until_parked();
    let tree3 = window3
        .update(cx, |_, window, cx| {
            let tree = session3.describe(window, cx).unwrap();
            window.remove_window();
            tree
        })
        .unwrap();
    assert!(calls3.borrow().unexpected.is_empty(), "{:?}", calls3.borrow().unexpected);
    assert!(
        tree3.contains("Popup \"st-wsl-popover\"") && tree3.contains("@trigger") && tree3.contains("@content"),
        "dropdown must open in an anchored Popup attached to its trigger button: {tree3}"
    );
    assert!(tree3.contains("st-wsl-list"), "dropdown list must render when picking='wsl': {tree3}");
    let list_line = tree3.lines().find(|l| l.contains("st-wsl-list")).unwrap();
    assert!(!list_line.contains(".w_full"), "dropdown popover must not stretch w_full: {list_line}");
    assert!(tree3.contains("st-wsl-windows"), "Windows option must render: {tree3}");
    assert!(tree3.contains("st-wsl-Ubuntu") && tree3.contains("Ubuntu (WSL)"), "Ubuntu (WSL) option must render: {tree3}");
    assert!(tree3.contains("st-wsl-Debian") && tree3.contains("Debian (WSL)"), "Debian (WSL) option must render: {tree3}");
    assert!(!tree3.contains("docker-desktop"), "docker-desktop must be filtered out: {tree3}");

    // A saved but not yet applied choice keeps the picker and the active connection visible.
    let mut p4 = props();
    p4["section"] = json!("machines");
    let mut values4 = fixture(true, p4, updates("current", "current"));
    values4.get_mut("window").unwrap()["platform"] = json!("windows");
    let tree4 = describe_with_values(
        cx,
        &staged,
        "frame/settings",
        values4,
        Some("this.wslDistros = ['Ubuntu']; this.person.wsl = 'Ubuntu';"),
    )
    .unwrap();
    assert!(tree4.contains("Restart to switch to Ubuntu"), "pending distro must be explicit: {tree4}");
    assert!(tree4.contains("st-wsl-button") && tree4.contains("Ubuntu (WSL)"), "selector must show the saved choice: {tree4}");
    assert!(tree4.contains("Connected · hc"), "active connection must remain visible: {tree4}");
    let mut local_lines = tree4.lines().skip_while(|line| !line.contains("st-local-machine"));
    let local_row = local_lines.next().expect("This computer row");
    let indent = local_row.len() - local_row.trim_start().len();
    let local = local_lines.take_while(|line| line.len() - line.trim_start().len() > indent).collect::<Vec<_>>().join("\n");
    assert!(local.contains(".w[Number(7.0)] .h[Number(7.0)]"), "This computer's status dot must remain visible: {local}");
}

#[gpui::test]
fn settings_wsl_list_error_keeps_selected_or_active_picker(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    for active in [false, true] {
        let mut p = props();
        p["section"] = json!("machines");
        let mut values = fixture(true, p, updates("current", "current"));
        values.get_mut("window").unwrap()["platform"] = json!("windows");
        values.get_mut("settings").unwrap()["wsl"] = if active { json!("Ubuntu") } else { Value::Null };
        let setup = format!("this.wslDistros = []; this.person.wsl = {}; this.wslListError = \"Couldn't list WSL distros: unavailable\";", if active { "null" } else { "'Ubuntu'" });
        let tree = describe_with_values(cx, &staged, "frame/settings", values, Some(&setup)).unwrap();
        assert!(tree.contains("Couldn't list WSL distros: unavailable"), "list failure must be visible: {tree}");
        assert!(tree.contains("st-wsl-button"), "selected or active WSL must keep the picker: {tree}");
    }
}

#[gpui::test]
fn settings_wsl_distinguishes_active_and_pending_distros(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    let mut p = props();
    p["section"] = json!("machines");
    let mut values = fixture(true, p, updates("current", "current"));
    values.get_mut("window").unwrap()["platform"] = json!("windows");
    values.get_mut("settings").unwrap()["wsl"] = json!("Ubuntu");
    values.get_mut("updates").unwrap()["core"]["version"] = Value::Null;
    let tree = describe_with_values(
        cx,
        &staged,
        "frame/settings",
        values,
        Some("this.wslDistros = ['Ubuntu', 'Debian']; this.person.wsl = 'Debian';"),
    ).unwrap();
    assert!(tree.contains("WSL (Ubuntu)"), "active distro remains Ubuntu until restart: {tree}");
    assert!(tree.contains("Restart to switch to Debian"), "pending distro must be explicit even before core version arrives: {tree}");
    assert!(tree.contains("st-wsl-restart"), "restart must not depend on the core version check: {tree}");
}

// yuzora(L1): Yuzora's new-pane menu opens as an overlay without a height of its own (a dialog
// from the command), so it is as tall as its content. Its list must not wait for a height to fill: with flex_1 and overflow_y_scrollbar (a scroll area
// that fills its parent) it drew nothing under the place pills.
#[gpui::test]
fn yuzora_new_pane_menu_shows_its_list_in_an_overlay(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let menu = json!({"menu":"pane","overlay":"o1"});
    let line = |tree: &str, id: &str| tree.lines().find(|l| l.contains(&format!("\"{id}\""))).unwrap_or_else(|| panic!("{id} missing: {tree}")).to_owned();
    let agents = "this.agents = Array.from({length: 30}, (_, i) => ({key: `a${i}`, name: `Agent ${i}`, icon: null, tint: true, installed: true, run: [`a${i}`]})); this.listed = true;";
    let tree = describe(cx, &staged, "mods/yuzora-shell-tabs", true, menu.clone(), updates("current", "current"), Some(agents)).unwrap();
    let root = line(&tree, "pane-menu");
    assert!(!root.contains(".size_full") && !root.contains(".h_full"), "the menu takes its rows' height: {root}");
    assert!(root.contains(".max_h[Number(520.0)]") && root.contains(".min_h[Number(0.0)]"), "{root}");
    let list = line(&tree, "pane-menu-list");
    assert!(!list.contains(".flex_1") && !list.contains(".size_full") && !list.contains("overflow_y_scrollbar"), "a list that waits to fill is empty in a popup: {list}");
    assert!(list.contains(".min_h[Number(0.0)]") && list.contains("overflow_y_scroll"), "a long list scrolls: {list}");
    for id in ["terminal", "agent-a0", "agent-a29"] {
        assert!(line(&tree, id).contains(".flex_none"), "rows keep their height: {tree}");
    }
    // The chosen place is unmistakable: the accent, the other one plain.
    let theme = crate::settings::theme();
    let (accent, ink) = (theme["accent"].as_str(), theme["accent_foreground"].as_str());
    let (right, down) = (line(&tree, "dir-right"), line(&tree, "dir-down"));
    assert!(right.contains(&format!(".bg[Str(\"{accent}\")]")) && right.contains(&format!(".text_color[Str(\"{ink}\")]")), "{right}");
    assert!(!down.contains(&format!(".bg[Str(\"{accent}\")]")), "{down}");

    // Nothing to offer still says so.
    let tree = describe(cx, &staged, "mods/yuzora-shell-tabs", true, menu.clone(), updates("current", "current"),
        Some("this.tools = () => []; this.agents = []; this.listed = true;")).unwrap();
    assert!(tree.contains("menu.no_tools") && tree.contains("menu.no_agents") && !tree.contains("menu.checking"), "{tree}");
    let tree = describe(cx, &staged, "mods/yuzora-shell-tabs", true, menu, updates("current", "current"),
        Some("this.agents = []; this.failed = true; this.listed = true;")).unwrap();
    assert!(tree.contains("menu.failed") && !tree.contains("menu.no_agents"), "{tree}");
}

// yuzora(L1): the tab bar lists the tabs of the current Space only, as Herdr's own does (the
// sidebar is where Spaces are told apart); switching Space swaps the tabs, none active shows none.
#[gpui::test]
fn yuzora_tab_bar_lists_only_the_current_space(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let tab = |id: &str, active: bool, settled: bool| json!({"id":id,"index":1,"name":id,"active":active,"status":"idle","panes":1,"zoomed":false,"settled":settled,"settled_at":null,"changed_at":null,"working_since":null});
    let spaces = |active: Option<&str>| json!([
        {"id":"s1","index":1,"name":"Local","folder":"/a","machine":null,"branch":null,"active":active==Some("s1"),"status":"idle","tabs":[tab("a-one", true, false), tab("a-two", false, false), tab("a-old", false, true)]},
        {"id":"s2","index":2,"name":"Remote","folder":"/b","machine":"remote","branch":null,"active":active==Some("s2"),"status":"idle","tabs":[tab("b-one", true, true)]},
    ]);
    let shown = |cx: &mut TestAppContext, active: Option<&str>| {
        let mut values = fixture(true, json!({}), updates("current", "current"));
        values.insert("spaces".into(), spaces(active));
        let tree = describe_with_values(cx, &staged, "mods/yuzora-shell-tabs", values, None).unwrap();
        let ids = ["a-one", "a-two", "a-old", "b-one"].map(|id| tree.contains(&format!("\"tab-{id}\"")));
        (ids, tree)
    };
    let (ids, tree) = shown(cx, Some("s1"));
    assert_eq!(ids, [true, true, false, false], "{tree}");
    let (ids, tree) = shown(cx, Some("s2"));
    assert_eq!(ids, [false, false, false, true], "{tree}");
    let (ids, tree) = shown(cx, None);
    assert_eq!(ids, [false; 4], "{tree}");
}

// yuzora(L1): the sidebar's Herdr tools menu has no "next layout" row: pressed in the yuzora
// layout it lands in Herdr's own `main`, where none of Yuzora's features exist (2026-11-04).
#[gpui::test]
fn yuzora_tools_menu_has_no_next_layout_row(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let tree = describe(cx, &staged, "mods/yuzora-sidebar-workspace", true, json!({"menu":"tools","overlay":"o1"}), updates("current", "current"), None).unwrap();
    assert!(tree.contains("\"m-palette\"") && tree.contains("\"m-help\""), "the other rows stay: {tree}");
    assert!(!tree.contains("\"m-layout\""), "no row switches layout: {tree}");
}

// yuzora(L1): the tab bar has no new-pane or split buttons (the user asked for them gone,
// 2026-11-04), with or without a focused pane; "+" and the window's tabs stay.
#[gpui::test]
fn yuzora_tab_bar_has_no_new_pane_or_split_buttons(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    for populated in [true, false] {
        let tree = describe(cx, &staged, "mods/yuzora-shell-tabs", populated, json!({}), updates("current", "current"), None).unwrap();
        for id in ["pane-add", "split-right", "split-down"] {
            assert!(!tree.contains(&format!("\"{id}\"")), "{id} must not be in the tab bar: {tree}");
        }
        assert!(tree.contains("\"tab-new\""), "the + button stays: {tree}");
    }
}

// yuzora(L1): with the buttons gone the command is the only way to the new-pane menu: it opens
// the menu as a centered dialog of this mod.
#[gpui::test]
fn yuzora_new_pane_command_opens_the_menu(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let open = |cx: &mut TestAppContext, command: &str| {
        let calls = Rc::new(RefCell::new(Calls::default()));
        calls.borrow_mut().commands.push(command.into());
        let values = fixture(true, json!({}), updates("current", "current"));
        let policy = Policy::new()
            .with_storage_path(staged.0.join("store-command.json"))
            .with_capabilities(Capabilities::new().storage(true).read_roots([staged.0.clone()]))
            .with_host_module(module(values, calls.clone()))
            .unwrap();
        let policy = crate::yuzora::with_modules(policy, "");
        let root = staged.0.join("mods/yuzora-shell-tabs");
        let window = cx.add_window(|_, _| Empty);
        let session = window.update(cx, |_, window, cx| {
            let mut session = DescriptionSession::load(ShellRuntime::new_isolated().unwrap(), root, policy, window, cx).unwrap();
            session.describe(window, cx).unwrap();
            session
        }).unwrap();
        cx.run_until_parked();
        drop(session);
        window.update(cx, |_, window, _| window.remove_window()).unwrap();
        let calls = calls.borrow();
        assert!(calls.unexpected.is_empty(), "{:?}", calls.unexpected);
        calls.effects.iter().filter(|(n, _)| n == "openOverlay").map(|(_, a)| json!(a)).collect::<Vec<Value>>()
    };
    assert_eq!(
        open(cx, "new-pane"),
        [json!([{"mod": "yuzora-shell-tabs", "kind": "dialog", "width": 280, "props": {"menu": "pane"}}])]
    );
    assert!(open(cx, "something-else").is_empty(), "other commands open nothing");
}

// yuzora(L1): a picked row closes the menu and goes where the pills say: beside the focused
// pane, or a new tab when nothing is focused.
#[gpui::test]
fn yuzora_new_pane_menu_puts_a_pick_where_the_pills_say(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let mut picks = |populated: bool, setup: &str| {
        let calls = Rc::new(RefCell::new(Calls::default()));
        let values = fixture(populated, json!({"menu":"pane","overlay":"o1"}), updates("current", "current"));
        let policy = Policy::new()
            .with_storage_path(staged.0.join("store-pick.json"))
            .with_capabilities(Capabilities::new().storage(true).read_roots([staged.0.clone()]))
            .with_host_module(module(values, calls.clone()))
            .unwrap();
        let policy = crate::yuzora::with_modules(policy, "");
        let root = staged.wrapper("mods/yuzora-shell-tabs", setup);
        let window = cx.add_window(|_, _| Empty);
        window.update(cx, |_, window, cx| {
            let mut session = DescriptionSession::load(ShellRuntime::new_isolated().unwrap(), root, policy, window, cx).unwrap();
            session.describe(window, cx).unwrap();
            window.remove_window();
        }).unwrap();
        let calls = calls.borrow();
        assert!(calls.unexpected.is_empty(), "{:?}", calls.unexpected);
        let runs: Vec<Value> = calls.effects.iter().filter(|(n, _)| n == "run").map(|(_, a)| json!(a)).collect();
        assert!(calls.effects.iter().any(|(n, a)| n == "closeOverlay" && a == &[json!("o1")]), "the menu closes");
        (runs, calls.shared.get("yuzora.shell.split").cloned())
    };
    let (runs, _) = picks(true, "this.choose({kind: 'terminal'});");
    assert_eq!(runs, [json!(["pane.split", {"direction": "right", "pane": "p1"}])]);
    let (runs, split) = picks(true, "this.place('down', cx); this.choose({kind: 'agent', name: 'Pi', run: ['pi']});");
    assert_eq!(runs, [json!(["terminal.open", {"argv": ["pi"], "place": "down"}])]);
    assert_eq!(split, Some(json!("down")), "the next menu starts below too");
    let (runs, _) = picks(true, "this.choose({kind: 'tool', mod: 'yuzora-db-query'});");
    assert_eq!(runs, [json!(["pane.split", {"direction": "right", "pane": "p1", "mod": "yuzora-db-query", "props": {}}])]);
    let (runs, _) = picks(false, "this.choose({kind: 'terminal'});");
    assert_eq!(runs, [json!(["tab.new", {}])], "nothing focused: a new tab");
}

// yuzora(dock): the right dock's mode bar and drawer. `dock_copy` runs one copy of a mod the way the
// window does (the layout's tree as `layout()`, a drawer's `placement()`, shared values, queued
// `<mod>.<command>`s) and reports what it drew and did.
struct DockCopy {
    tree: String,
    runs: Vec<Value>,
    overlays: Vec<Value>,
    /// What closeOverlay was given.
    effects: Vec<Value>,
    shared: BTreeMap<String, Value>,
}

/// A shipped layout as the window shows it: the dock injected (on, as the app ships it).
fn dock_layout(text: &str) -> Value {
    let mut n: crate::layout::Node = serde_json::from_str(text).unwrap();
    crate::yuzora::dock::inject(&mut n, "test");
    serde_json::to_value(&n).unwrap()
}

/// `layout` with the panel open on `active` (a stack child).
fn dock_shows(mut layout: Value, active: &str) -> Value {
    fn go(node: &mut Value, active: &str) {
        match node["id"].as_str() {
            Some("panel") => node["hidden"] = json!(false),
            Some("panel-body") => node["active"] = json!(active),
            _ => {}
        }
        for child in node.get_mut("children").and_then(Value::as_array_mut).into_iter().flatten() {
            go(child, active);
        }
    }
    go(&mut layout, active);
    layout
}

#[allow(clippy::too_many_arguments)]
fn dock_copy(
    cx: &mut TestAppContext,
    staged: &Staged,
    entry: &str,
    props: Value,
    layout: &Value,
    placement: Value,
    shared: &[(&str, Value)],
    commands: &[&str],
    setup: Option<&str>,
) -> DockCopy {
    let calls = Rc::new(RefCell::new(Calls::default()));
    // "When Yuzora opens" is applied once per run, by the first bar or drawer: as if that was done, so what the
    // person set (settings.json of whoever runs the tests) never reaches these copies. A test of it clears this.
    let this_run = from_host(&yuzora_core::host_module().call("session", &herdr_shell::HostArguments::new(Vec::<HostValue>::new())).unwrap());
    calls.borrow_mut().shared.insert("yuzora.startup.applied".into(), this_run);
    for (key, value) in shared {
        calls.borrow_mut().shared.insert((*key).into(), value.clone());
    }
    calls.borrow_mut().commands = commands.iter().map(|c| (*c).into()).collect();
    let mut values = fixture(true, props, updates("current", "current"));
    values.insert("layout".into(), layout.clone());
    values.insert("placement".into(), placement);
    let policy = Policy::new()
        .with_storage_path(staged.0.join("store-dock.json"))
        .with_capabilities(Capabilities::new().storage(true).read_roots([staged.0.clone()]))
        .with_host_module(module(values, calls.clone()))
        .unwrap();
    let policy = crate::yuzora::with_modules(policy, "");
    let root = setup.map(|s| staged.wrapper_with_shared(entry, s)).unwrap_or_else(|| staged.0.join(entry));
    let window = cx.add_window(|_, _| Empty);
    let (tree, session) = window.update(cx, |_, window, cx| {
        let mut session = DescriptionSession::load(ShellRuntime::new_isolated().unwrap(), root, policy, window, cx).unwrap();
        session.describe(window, cx).unwrap();
        let tree = session.describe(window, cx).unwrap();
        (tree, session)
    }).unwrap();
    cx.run_until_parked();
    drop(session);
    window.update(cx, |_, window, _| window.remove_window()).unwrap();
    cx.run_until_parked();
    let calls = calls.borrow();
    assert!(calls.unexpected.is_empty(), "{entry}: {:?}", calls.unexpected);
    let of = |name: &str| calls.effects.iter().filter(|(n, _)| n == name).map(|(_, a)| json!(a)).collect::<Vec<Value>>();
    DockCopy { tree, runs: of("run"), overlays: of("openOverlay").into_iter().map(|a| a[0].clone()).collect(), effects: of("closeOverlay"), shared: calls.shared.clone() }
}

const DOCK_MODES: [&str; 4] = ["files", "git", "database", "ssh"];

fn select_and_show(mode: &str) -> Vec<Value> {
    vec![json!(["layout.select", {"stack": "panel-body", "child": format!("yuzora-dock-{mode}")}]), json!(["layout.show", {"id": "panel"}])]
}

// R1: the bar draws the four modes. A mode that isn't showing is selected in the panel's stack and the
// panel shown; the one showing closes the panel (a second show would leave it open).
#[gpui::test]
fn yuzora_dock_bar_switches_modes(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let bar = json!({"dock": "bar"});
    let closed = dock_layout(include_str!("../../defaults/layouts/main.json"));
    let on_git = dock_shows(closed.clone(), "yuzora-dock-git");
    let on_files = dock_shows(closed.clone(), "files");
    let copy = |cx: &mut TestAppContext, layout: &Value, shared: &[(&str, Value)], commands: &[&str], setup: Option<&str>| {
        dock_copy(cx, &staged, "mods/yuzora-modebar", bar.clone(), layout, Value::Null, shared, commands, setup)
    };

    let drawn = copy(cx, &closed, &[], &[], None);
    for mode in DOCK_MODES {
        assert!(drawn.tree.contains(&format!("\"dock-{mode}\"")), "{mode}: {}", drawn.tree);
    }
    assert!(!drawn.tree.contains("dock-workspace"), "no workspace mode: {}", drawn.tree);
    assert!(drawn.runs.is_empty(), "drawing does nothing: {:?}", drawn.runs);

    // The panel is closed (main's own default) or shows Files: the mode opens.
    assert_eq!(copy(cx, &closed, &[], &[], Some("this.pickBar('git');")).runs, select_and_show("git"));
    assert_eq!(copy(cx, &on_files, &[], &[], Some("this.pickBar('git');")).runs, select_and_show("git"));
    // Git is showing: Git closes the panel, another mode switches.
    assert_eq!(copy(cx, &on_git, &[], &[], Some("this.pickBar('git');")).runs, [json!(["layout.hide", {"id": "panel"}])]);
    assert_eq!(copy(cx, &on_git, &[], &[], Some("this.pickBar('ssh');")).runs, select_and_show("ssh"));
    // The mode that was open is the one the toggle command brings back.
    let opened = copy(cx, &closed, &[], &[], Some("this.pickBar('database');"));
    assert_eq!(opened.shared.get("yuzora.dock.last"), Some(&json!("database")));

    // Commands: a mode opens it; toggle shows the last mode, or closes what's showing.
    assert_eq!(copy(cx, &closed, &[], &["ssh"], None).runs, select_and_show("ssh"));
    assert_eq!(copy(cx, &on_git, &[], &["ssh"], None).runs, select_and_show("ssh"));
    assert_eq!(copy(cx, &closed, &[("yuzora.dock.last", json!("database"))], &["toggle"], None).runs, select_and_show("database"));
    assert_eq!(copy(cx, &closed, &[], &["toggle"], None).runs, select_and_show("files"), "nothing used yet: Files");
    assert_eq!(copy(cx, &on_git, &[], &["toggle"], None).runs, [json!(["layout.hide", {"id": "panel"}])]);
    assert!(copy(cx, &closed, &[], &["workspace"], None).runs.is_empty(), "the dock has no workspace mode");
}

// R2: a layout with no panel gets the drawer. Its modes open in a window beside it (one mod per float:
// it can't hold them), on the side away from its edge; vertical, the names sit inside the icons.
#[gpui::test]
fn yuzora_dock_drawer_opens_a_window(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let layout = dock_layout(include_str!("../../defaults/layouts/terminals.json"));
    let place = |edge: &str, vertical: bool| json!({"edge": edge, "align": "center", "vertical": vertical, "hovered": false, "dragging": false});
    let copy = |cx: &mut TestAppContext, placement: Value, shared: &[(&str, Value)], commands: &[&str], setup: Option<&str>| {
        dock_copy(cx, &staged, "mods/yuzora-modebar", json!({"dock": "drawer"}), &layout, placement, shared, commands, setup)
    };
    let click = "this.pickDrawer('git', {position: {x: 1000, y: 100}});";

    let right = copy(cx, place("right", true), &[], &[], Some(click));
    for mode in DOCK_MODES {
        assert!(right.tree.contains(&format!("\"dock-{mode}\"")), "{mode}: {}", right.tree);
    }
    assert!(right.tree.starts_with("v_flex") && right.tree.matches(".truncate").count() == 4, "vertical: a column, a name per mode: {}", right.tree);
    assert!(right.runs.is_empty(), "the drawer never changes the layout: {:?}", right.runs);
    let [window] = &right.overlays[..] else { panic!("one window: {:?}", right.overlays) };
    assert_eq!((&window["kind"], &window["key"], &window["keep"], &window["width"], &window["height"]), (&json!("window"), &json!("yuzora-dock"), &json!(true), &json!(380), &json!(0.85)));
    assert_eq!(window["at"], json!({"x": 1000 - 380 - 24, "y": 48}), "left of the drawer, which is on the right");
    let body = &window["layout"]["children"];
    assert_eq!(body[1]["content"]["mod"], "yuzora-sidebar-git");
    assert_eq!(body[0]["content"], json!({"mod": "yuzora-modebar", "props": {"dock": "head", "mode": "git"}}));
    assert_eq!(right.shared.get("yuzora.dock.last"), Some(&json!("git")));

    // On the left edge the window opens to its right; at the top or bottom the icons are a row without names.
    assert_eq!(copy(cx, place("left", true), &[], &[], Some(click)).overlays[0]["at"], json!({"x": 1024, "y": 48}));
    let top = copy(cx, place("top", false), &[], &[], Some(click));
    assert_eq!(top.overlays[0]["at"], json!({"x": 810, "y": 48}));
    assert!(top.tree.starts_with("h_flex") && !top.tree.contains(".truncate"), "horizontal: a row of icons without names: {}", top.tree);
    // No pointer position (a command): no `at`, the window opens where it was or centered.
    assert!(copy(cx, place("right", true), &[], &["ssh"], None).overlays[0].get("at").is_none());

    // The window's header: the four modes (the open one is named); it says which window is open, for this run.
    let head = dock_copy(cx, &staged, "mods/yuzora-modebar", json!({"dock": "head", "mode": "git", "overlay": "o7"}), &layout, Value::Null, &[], &[], None);
    for mode in DOCK_MODES {
        assert!(head.tree.contains(&format!("\"head-{mode}\"")), "{mode}: {}", head.tree);
    }
    assert!(head.tree.contains("\"close\"") && head.tree.contains("mode.git") && !head.tree.contains("mode.ssh"), "{}", head.tree);
    let open = head.shared.get("yuzora.dock.open").cloned().unwrap();
    assert_eq!((&open["id"], &open["mode"]), (&json!("o7"), &json!("git")), "the header says which window is open");
    assert!(open["session"].as_str().is_some_and(|s| !s.is_empty()), "and in which run: {open}");

    // Toggle closes the window the header reported, or opens the last mode.
    let gone = copy(cx, place("right", true), &[("yuzora.dock.open", open.clone())], &["toggle"], None);
    assert!(gone.overlays.is_empty() && gone.shared.get("yuzora.dock.open") == Some(&Value::Null), "{:?}", gone.overlays);
    assert!(gone.effects.contains(&json!(["o7"])), "closeOverlay o7: {:?}", gone.effects);
    assert_eq!(copy(cx, place("right", true), &[("yuzora.dock.last", json!("ssh"))], &["toggle"], None).overlays[0]["layout"]["children"][1]["content"]["mod"], "yuzora-sidebar-ssh");

    // An open window an earlier run left in shared state (overlay ids start over each run) is no window of
    // this one: the toggle opens the mode instead of closing whatever has that id now, and the drawer
    // doesn't show the mode as open.
    let stale = json!({"id": "o7", "mode": "git", "session": "an-earlier-run"});
    let after_restart = copy(cx, place("right", true), &[("yuzora.dock.open", stale.clone())], &["toggle"], None);
    assert_eq!(after_restart.overlays.len(), 1, "opens a window: {:?}", after_restart.overlays);
    assert!(!after_restart.effects.contains(&json!(["o7"])), "closes nothing: {:?}", after_restart.effects);
    let mut drawn = |shared: &[(&str, Value)]| copy(cx, place("right", true), shared, &[], None).tree;
    let none = drawn(&[]);
    assert_eq!(drawn(&[("yuzora.dock.open", stale)]), none, "not shown as open");
    assert_ne!(drawn(&[("yuzora.dock.open", open)]), none, "this run's is");
}

// R2b: the window's header. Its × and its tabs act on its own window, a closing window that is still the
// open one says so, and it takes no commands (the drawer does; a header copy would answer them too).
#[gpui::test]
fn yuzora_dock_head_acts_on_its_window(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let layout = dock_layout(include_str!("../../defaults/layouts/terminals.json"));
    let head = |cx: &mut TestAppContext, overlay: &str, shared: &[(&str, Value)], commands: &[&str], setup: Option<&str>| {
        dock_copy(cx, &staged, "mods/yuzora-modebar", json!({"dock": "head", "mode": "git", "overlay": overlay}), &layout, Value::Null, shared, commands, setup)
    };
    let body = |c: &DockCopy| c.overlays.iter().map(|o| o["layout"]["children"][1]["content"]["mod"].clone()).collect::<Vec<_>>();

    // ×: no longer open, and the window closes.
    let x = head(cx, "o7", &[], &[], Some("this.closeWindow();"));
    assert_eq!(x.shared.get("yuzora.dock.open"), Some(&Value::Null));
    assert_eq!(x.effects, [json!(["o7"])]);

    // A tab opens the mode it shows (not the one the window has); the window's own tab does nothing.
    assert_eq!(body(&head(cx, "o7", &[], &[], Some("this.pickTab('ssh');"))), [json!("yuzora-sidebar-ssh")]);
    assert!(head(cx, "o7", &[], &[], Some("this.pickTab('git');")).overlays.is_empty());

    // It takes no commands.
    let silent = head(cx, "o7", &[], &["files", "toggle"], None);
    assert!(silent.overlays.is_empty() && silent.runs.is_empty() && silent.effects.is_empty(), "{:?}", silent.overlays);

    // Closing (a layout switch, quitting) clears what it said, but not once another window has said it:
    // a tab's replacement replaces the old window (the old header closes first and clears it, then the new one's
    // init writes its id), so a close() that finds another window's id there must leave it.
    assert_eq!(head(cx, "o7", &[], &[], Some("this.close();")).shared.get("yuzora.dock.open"), Some(&Value::Null));
    let replaced = head(cx, "o7", &[], &[], Some(
        "setShared('yuzora.dock.open', { ...shared('yuzora.dock.open'), id: 'o8', mode: 'ssh' }); this.close();"));
    assert_eq!(replaced.shared["yuzora.dock.open"]["id"], "o8", "o8 said it, closing o7 leaves it: {:?}", replaced.shared);
}

// R6: settings > Mods > Layouts has a dock choice (Auto, Drawer, Off) on every layout. Picking one saves it in
// Yuzora's settings (shell.dock.layouts.<name>) and, for the layout on screen only, shows that layout again at once.
// The scenario swaps the page's data and its two settings accessors, so nothing of the person's is read or written.
#[gpui::test]
fn yuzora_settings_mods_sets_the_dock_per_layout(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let layouts = r#"[
        { name: 'win98', path: '/x/win98.json', valid: true, shipped: true, cloned_from: null, preview: null, dock: null, source: 'shipped' },
        { name: 'mine', path: '/x/mine.json', valid: true, shipped: false, cloned_from: null, preview: null, dock: 'off', source: 'personal' },
        { name: 'yuzora', path: '/x/yuzora.json', valid: true, shipped: true, cloned_from: null, preview: null, dock: null, source: 'shipped' } ]"#;
    let scenario = |pick: &str| format!(
        "this.refresh = () => {{}}; this.list = () => {{}}; /*before-init*/ const rows = {layouts}; \
         Object.defineProperty(this, 'data', {{ get: () => ({{ mods: [], layouts: rows }}), set: () => {{}} }}); \
         this.loaded = true; let store = {{ unrelated: 1 }}; \
         this.readShell = () => store; this.writeShell = (s) => {{ store = s; }}; \
         const choices = () => rows.map((l) => this.dockChoice(l)); \
         setShared('t.before', choices()); {pick} setShared('t.after', choices()); setShared('t.store', store);"
    );
    let go = |cx: &mut TestAppContext, pick: &str| {
        dock_copy(cx, &staged, "mods/yuzora-settings-mods", json!({"tab": "layouts"}), &Value::Null, Value::Null, &[("layout", json!("win98"))], &[], Some(&scenario(pick)))
    };

    // Every layout's row has the three choices, in English.
    let none = go(cx, "");
    for name in ["win98", "mine", "yuzora"] {
        for choice in ["auto", "drawer", "off"] {
            assert!(none.tree.contains(&format!("ly-dock-{name}-{choice}")), "{name} {choice}: {}", none.tree);
        }
    }
    // (A copy staged here has no strings folder, so the page draws string keys: they must be in en.json, the only language.)
    let strings: Value = serde_json::from_str(include_str!("../../defaults/mods/yuzora-settings-mods/i18n/en.json")).unwrap();
    for key in ["dock", "dock_auto", "dock_drawer", "dock_off"] {
        assert!(none.tree.contains(&format!("text \"{key}\"")), "{key}: {}", none.tree);
        assert!(strings[key].is_string(), "{key} is in en.json");
    }
    assert!(!std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/defaults/mods/yuzora-settings-mods/i18n/zh-TW.json")).exists());
    // Nothing chosen: the layout file's own field shows (mine: off), else auto.
    assert_eq!(none.shared["t.before"], json!(["auto", "off", "auto"]));
    assert!(none.runs.is_empty());

    // The layout on screen (win98): saved, and shown again at once.
    let now = go(cx, "this.setDock(rows[0], 'off', cx);");
    assert_eq!(now.shared["t.store"], json!({"unrelated": 1, "dock": {"layouts": {"win98": "off"}}}), "the other sections of the setting stay");
    assert_eq!(now.shared["t.after"], json!(["off", "off", "auto"]));
    assert_eq!(now.runs, [json!(["layout.switch", {"name": "win98"}])]);

    // Another layout: only saved. And the person's auto beats the layout file's own off.
    let other = go(cx, "this.setDock(rows[1], 'auto', cx);");
    assert_eq!(other.shared["t.store"]["dock"]["layouts"], json!({"mine": "auto"}));
    assert_eq!(other.shared["t.after"], json!(["auto", "auto", "auto"]));
    assert!(other.runs.is_empty(), "{:?}", other.runs);

    // A word that is no choice saves nothing.
    let bad = go(cx, "this.setDock(rows[0], 'sideways', cx);");
    assert_eq!(bad.shared["t.store"], json!({"unrelated": 1}));
    assert!(bad.runs.is_empty());
}

// R3: the dock never touches shared("workspace.panels"), which only decides the tab bar's Files and
// Changes buttons: the modes aren't registered there (an option the spec turned down).
#[gpui::test]
fn yuzora_dock_leaves_workspace_panels_alone(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let main = dock_layout(include_str!("../../defaults/layouts/main.json"));
    let terminals = dock_layout(include_str!("../../defaults/layouts/terminals.json"));
    let place = json!({"edge": "right", "align": "center", "vertical": true, "hovered": false, "dragging": false});
    for saved in [None, Some(json!(["files"])), Some(json!([]))] {
        let shared: Vec<(&str, Value)> = saved.iter().map(|v| ("workspace.panels", v.clone())).collect();
        for (dock, layout, placement, setup) in [
            ("bar", &main, Value::Null, "this.pickBar('git');"),
            ("drawer", &terminals, place.clone(), "this.pickDrawer('git', {position: {x: 900, y: 10}});"),
        ] {
            let copy = dock_copy(cx, &staged, "mods/yuzora-modebar", json!({"dock": dock}), layout, placement, &shared, &["files", "toggle"], Some(setup));
            assert_eq!(copy.shared.get("workspace.panels"), saved.as_ref(), "{dock} with {saved:?}");
        }
    }
}

// R4: the status bar's branch opens Git through the mode bar, whichever form it is: the dock's panel
// (the command, handled above), or an old clone's sidebar stack (the legacy bar takes it too).
#[gpui::test]
fn yuzora_status_branch_opens_git_in_the_dock(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let layout = dock_layout(include_str!("../../defaults/layouts/main.json"));
    let click = dock_copy(cx, &staged, "mods/yuzora-statusbar", json!({}), &layout, Value::Null, &[], &[], Some("this.openGit();"));
    assert!(click.tree.contains("\"branch\""), "the branch is drawn: {}", click.tree);
    assert_eq!(click.runs, [json!(["yuzora-modebar.git"])]);
    // The shipped yuzora layout, injected: its status bar opens Git the same way, and its bar picks the
    // dock's Git (the new layout has no sidebar stack at all).
    let yuzora = dock_layout(include_str!("../../defaults/layouts/yuzora.json"));
    assert!(yuzora.to_string().contains("yuzora-dock-git") && !yuzora.to_string().contains("yuzora-sidebar\""));
    let click = dock_copy(cx, &staged, "mods/yuzora-statusbar", json!({}), &yuzora, Value::Null, &[], &[], Some("this.openGit();"));
    assert_eq!(click.runs, [json!(["yuzora-modebar.git"])]);
    // The same layout asking for the drawer: the bar is a float, and the status bar still finds it.
    let mut drawer: Value = serde_json::from_str(include_str!("../../defaults/layouts/yuzora.json")).unwrap();
    drawer["yuzora"] = json!({"dock": "drawer"});
    let drawer = dock_layout(&drawer.to_string());
    assert!(drawer.to_string().contains("\"yuzora-dock\"") && !drawer.to_string().contains("yuzora-dock-bar"));
    let click = dock_copy(cx, &staged, "mods/yuzora-statusbar", json!({}), &drawer, Value::Null, &[], &[], Some("this.openGit();"));
    assert_eq!(click.runs, [json!(["yuzora-modebar.git"])], "a drawer's float counts as a mode bar on screen");
    let bar = dock_copy(cx, &staged, "mods/yuzora-modebar", json!({"dock": "bar"}), &yuzora, Value::Null, &[], &["git"], None);
    assert_eq!(bar.runs, select_and_show("git"), "{}", bar.tree);
    // An old clone (no dock props): the same command selects the sidebar stack's Git.
    let old = dock_copy(cx, &staged, "mods/yuzora-modebar", json!({}), &layout, Value::Null, &[], &["git", "workspace", "toggle"], None);
    assert_eq!(old.runs, [
        json!(["layout.select", {"stack": "yuzora-sidebar", "child": "yuzora-sidebar-git"}]),
        json!(["layout.select", {"stack": "yuzora-sidebar", "child": "yuzora-sidebar-workspace"}]),
    ]);
    for mode in ["workspace", "files", "git", "database", "ssh"] {
        assert!(old.tree.contains(&format!("\"mode-{mode}\"")), "legacy keeps its five modes: {}", old.tree);
    }
    assert!(old.tree.contains("\"settings\""), "and the gear: {}", old.tree);

    // With no mode bar on screen the command would fail with a toast ("unknown command"): a dock layout whose
    // bar was hidden has nothing to open, an old clone whose sidebar was hidden selects its stack's Git as before.
    fn hide(node: &mut Value, id: &str) {
        if node["id"] == id {
            node["hidden"] = json!(true);
        }
        for child in node.get_mut("children").and_then(Value::as_array_mut).into_iter().flatten() {
            hide(child, id);
        }
    }
    let click = |cx: &mut TestAppContext, layout: &Value| dock_copy(cx, &staged, "mods/yuzora-statusbar", json!({}), layout, Value::Null, &[], &[], Some("this.openGit();")).runs;
    let mut barless = layout.clone();
    hide(&mut barless, "yuzora-dock-bar");
    assert!(click(cx, &barless).is_empty(), "a dock layout without its bar: nothing to open");
    let legacy = dock_layout(include_str!("../yuzora/dock_fixtures/yuzora-beta3.json")); // the old clone's layout
    assert_eq!(click(cx, &legacy), [json!(["yuzora-modebar.git"])], "an old clone's bar shows");
    let mut sidebarless = legacy.clone();
    hide(&mut sidebarless, "yuzora-modebar");
    assert_eq!(click(cx, &sidebarless), [json!(["layout.select", {"stack": "yuzora-sidebar", "child": "yuzora-sidebar-git"}])]);
}

// R5: Yuzora's Space colors (yuzora.space.colors) are written into Herdr's (space.colors) for the Spaces
// that exist and have no hex there yet: Herdr's own `spaces` and `picker` mods give every colorless Space a
// theme color name ("ansi6") each time they render, before this does, so a name is replaced (the beta.3
// colors carry over); a hex Herdr has is a pick in its own UI and stays. Nothing is written when there's
// nothing to say, and Herdr's mods and this one agree after one pass (no ping-pong).
#[gpui::test]
fn yuzora_dock_keeps_space_colors_in_step(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let main = dock_layout(include_str!("../../defaults/layouts/main.json"));
    let terminals = dock_layout(include_str!("../../defaults/layouts/terminals.json"));
    let place = json!({"edge": "right", "align": "center", "vertical": true, "hovered": false, "dragging": false});
    let theirs = |copy: &DockCopy| copy.shared.get("space.colors").cloned();
    // The fixture's Spaces are s1 and s2.
    let yuzora = json!({"s1": "#2563eb", "s2": "#0f766e", "gone": "#c2410c", "s3": "#7c3aed", "bad": "ansi4"});
    for (dock, layout, placement) in [("bar", &main, Value::Null), ("drawer", &terminals, place.clone())] {
        let go = |cx: &mut TestAppContext, shared: &[(&str, Value)]| dock_copy(cx, &staged, "mods/yuzora-modebar", json!({"dock": dock}), layout, placement.clone(), shared, &[], None);
        let copy = go(cx, &[("yuzora.space.colors", yuzora.clone()), ("space.colors", json!({"s1": "ansi6", "s2": "#123456", "other": "ansi3"}))]);
        assert_eq!(theirs(&copy), Some(json!({"s1": "#2563eb", "s2": "#123456", "other": "ansi3"})), "{dock}: Yuzora's hex replaces a color name and fills a Space with none, only for one that exists; Herdr's hex stays");
        let copy = go(cx, &[("yuzora.space.colors", yuzora.clone())]);
        assert_eq!(theirs(&copy), Some(json!({"s1": "#2563eb", "s2": "#0f766e"})), "{dock}: Herdr had none");
        let same = json!({"s1": "#2563eb", "s2": "#0f766e"});
        assert_eq!(theirs(&go(cx, &[("yuzora.space.colors", same.clone()), ("space.colors", same.clone())])), Some(same), "{dock}");
        assert_eq!(theirs(&go(cx, &[])), None, "{dock}: Yuzora has no colors: nothing written");
        assert_eq!(theirs(&go(cx, &[("space.colors", json!({"s1": "ansi6"}))])), Some(json!({"s1": "ansi6"})), "{dock}: Herdr's own are kept");

        // The real order: Herdr's `spaces` mod renders first and names every colorless Space; this mod follows.
        let first = dock_copy(cx, &staged, "mods/spaces", json!({}), layout, placement.clone(), &[("yuzora.space.colors", yuzora.clone())], &[], None);
        assert_eq!(theirs(&first), Some(json!({"s1": "ansi6", "s2": "ansi3"})), "{dock}: Herdr's mod names the Spaces");
        let after: Vec<(&str, Value)> = first.shared.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
        let second = go(cx, &after);
        assert_eq!(theirs(&second), Some(json!({"s1": "#2563eb", "s2": "#0f766e"})), "{dock}: and Yuzora's colors win");
        // Both again with that state: nothing changes, so the two never trade writes.
        let settled: Vec<(&str, Value)> = second.shared.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
        let again = dock_copy(cx, &staged, "mods/spaces", json!({}), layout, placement.clone(), &settled, &[], None);
        assert_eq!(theirs(&again), theirs(&second), "{dock}: Herdr's mod leaves a hex alone");
    }
}

// R5b: with the dock off, the mode bar is not drawn, and the tab bar (always in the yuzora layout) does the same
// Space color write: Herdr's `spaces` mod must not stay on color names while the tabs are in Yuzora's hex.
#[gpui::test]
fn yuzora_tab_bar_keeps_space_colors_in_step(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let layout = dock_layout(include_str!("../../defaults/layouts/main.json"));
    let theirs = |copy: &DockCopy| copy.shared.get("space.colors").cloned();
    let go = |cx: &mut TestAppContext, shared: &[(&str, Value)]| dock_copy(cx, &staged, "mods/yuzora-shell-tabs", json!({}), &layout, Value::Null, shared, &[], None);
    let yuzora = json!({"s1": "#2563eb", "s2": "#0f766e", "gone": "#c2410c", "bad": "ansi4"});
    let copy = go(cx, &[("yuzora.space.colors", yuzora.clone()), ("space.colors", json!({"s1": "ansi6", "s2": "#123456", "other": "ansi3"}))]);
    assert_eq!(theirs(&copy), Some(json!({"s1": "#2563eb", "s2": "#123456", "other": "ansi3"})), "a name is replaced by Yuzora's hex, a Herdr hex and an unknown Space stay");
    let copy = go(cx, &[("yuzora.space.colors", yuzora)]);
    assert_eq!(theirs(&copy), Some(json!({"s1": "#2563eb", "s2": "#0f766e"})), "Herdr had none: only the Spaces that exist");
    // No Yuzora colors yet: the badges give the Spaces theirs first (the same hex the left side then shows); a Herdr hex still stays.
    let copy = go(cx, &[("space.colors", json!({"s1": "#123456"}))]);
    assert_eq!(theirs(&copy).unwrap()["s1"], json!("#123456"), "Herdr's own pick stays");
    assert_eq!(theirs(&copy).unwrap()["s2"], copy.shared["yuzora.space.colors"]["s2"], "the badge color is the one Herdr shows");
}

// yuzora(L1): Herdr's own Files and Changes panels start off in Yuzora (its sidebar has Files and
// Git): no saved choice means none, a saved one stays, and Settings > General turns them on and off.
#[gpui::test]
fn yuzora_herdr_panels_start_off(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let shown: Value = serde_json::from_str(include_str!("../../defaults/layouts/yuzora.json")).unwrap();
    let mut session = |entry: &str, layout: &Value, saved: Option<Value>, setup: Option<&str>| {
        let calls = Rc::new(RefCell::new(Calls::default()));
        if let Some(saved) = saved {
            calls.borrow_mut().shared.insert("workspace.panels".into(), saved);
        }
        let mut values = fixture(true, json!({}), updates("current", "current"));
        values.insert("layout".into(), layout.clone());
        let policy = Policy::new()
            .with_storage_path(staged.0.join("store-panels.json"))
            .with_capabilities(Capabilities::new().storage(true).read_roots([staged.0.clone()]))
            .with_host_module(module(values, calls.clone()))
            .unwrap();
        let policy = crate::yuzora::with_modules(policy, "");
        let root = setup.map(|s| staged.wrapper(entry, s)).unwrap_or_else(|| staged.0.join(entry));
        let window = cx.add_window(|_, _| Empty);
        let tree = window.update(cx, |_, window, cx| {
            let mut session = DescriptionSession::load(ShellRuntime::new_isolated().unwrap(), root, policy, window, cx).unwrap();
            session.describe(window, cx).unwrap();
            let tree = session.describe(window, cx).unwrap();
            window.remove_window();
            tree
        }).unwrap();
        let calls = calls.borrow();
        assert!(calls.unexpected.is_empty(), "{entry}: {:?}", calls.unexpected);
        let runs: Vec<Value> = calls.effects.iter().filter(|(n, _)| n == "run").map(|(_, a)| json!(a)).collect();
        (tree, calls.shared.get("workspace.panels").cloned(), runs)
    };

    // The default itself.
    std::fs::write(staged.0.join("main.js"), "import { View, div } from 'gpui-kit'; import { panelsOn } from './mods/yuzora-shell-tabs/main.js'; \
        export default class Check extends View { render() { return div().child(JSON.stringify([undefined, null, [], ['files'], 'files'].map((v) => panelsOn(v)))); } }").unwrap();
    let (tree, ..) = session("", &shown, None, None);
    assert!(tree.contains(r#"[[],[],[],[\"files\"],[]]"#), "{tree}");

    // The tab bar shows a button only for a panel that's on, and never writes the choice.
    let button = |tree: &str, id: &str| tree.contains(&format!("\"panel-{id}\""));
    for (saved, files, changes) in [
        (None, false, false),
        (Some(Value::Null), false, false),
        (Some(json!([])), false, false),
        (Some(json!(["files"])), true, false),
        (Some(json!(["files", "changes"])), true, true),
    ] {
        let (tree, kept, _) = session("mods/yuzora-shell-tabs", &shown, saved.clone(), None);
        assert_eq!((button(&tree, "files"), button(&tree, "changes")), (files, changes), "{saved:?}: {tree}");
        assert_eq!(kept, saved, "the tab bar keeps the saved choice");
    }

    // Settings > General shows a switch for each and turns them on and off.
    let accent = crate::settings::theme()["accent"].clone();
    let switch = |tree: &str, id: &str| tree.lines().find(|l| l.contains(&format!("\"gn-panel-{id}\""))).unwrap_or_else(|| panic!("{id}: {tree}")).contains(&format!(".bg[Str({accent:?})]"));
    let (tree, kept, _) = session("mods/yuzora-settings-general", &shown, Some(json!(["changes"])), None);
    assert_eq!((switch(&tree, "files"), switch(&tree, "changes")), (false, true), "{tree}");
    assert_eq!(kept, Some(json!(["changes"])), "showing the page changes nothing");
    let (_, kept, runs) = session("mods/yuzora-settings-general", &shown, None, Some("this.setPanel('files', true);"));
    assert_eq!((kept, runs), (Some(json!(["files"])), vec![]));
    // Turning off the panel that's showing closes it.
    let mut open = shown.clone();
    fn show(node: &mut Value) {
        if node["id"] == "panel" {
            node["hidden"] = json!(false);
        }
        for child in node.get_mut("children").and_then(Value::as_array_mut).into_iter().flatten() {
            show(child);
        }
    }
    show(&mut open);
    let (_, kept, runs) = session("mods/yuzora-settings-general", &open, Some(json!(["files", "changes"])), Some("this.setPanel('files', false);"));
    assert_eq!((kept, runs), (Some(json!(["changes"])), vec![json!(["layout.hide", {"id": "panel"}])]));
}

// yuzora(L2): Git UI layout. The description tree has no sizes, so these mount a scenario in a
// window, lay it out and send it real mouse events. A scenario lays out one of the L2 mods' own
// pieces (a row, the commit detail panel) in a box of a known size and reports through `probe`.
struct Mounted(gpui::Entity<herdr_shell::ShellRoot>);
impl gpui::Render for Mounted {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        self.0.clone()
    }
}

struct Scenario {
    visual: gpui::VisualTestContext,
    notes: Rc<RefCell<Vec<Vec<Value>>>>,
    calls: Rc<RefCell<Calls>>,
    runtime: Rc<ShellRuntime>,
    root: gpui::Entity<herdr_shell::ShellRoot>,
}

impl Scenario {
    /// `source` replaces the staged main.js; it may `import { note } from "probe"`.
    fn mount(cx: &mut TestAppContext, staged: &Staged, source: &str, width: f32, height: f32) -> Self {
        Self::mount_with_props(cx, staged, source, props(), width, height)
    }

    /// `mount` with the `props()` the mod reads being `props`.
    fn mount_with_props(
        cx: &mut TestAppContext,
        staged: &Staged,
        source: &str,
        props: Value,
        width: f32,
        height: f32,
    ) -> Self {
        use std::ops::Deref;
        let calls = Rc::new(RefCell::new(Calls::default()));
        let notes: Rc<RefCell<Vec<Vec<Value>>>> = Rc::default();
        let sink = notes.clone();
        let policy = Policy::new()
            .with_storage_path(staged.0.join("store-scenario.json"))
            .with_capabilities(
                Capabilities::new()
                    .storage(true)
                    .read_roots([staged.0.clone()]),
            )
            .with_host_module(module(
                fixture(false, props, updates("current", "current")),
                calls.clone(),
            ))
            .unwrap();
        let policy = crate::yuzora::with_modules(policy, "")
            .with_host_module(HostModule::new("probe").function("note", move |a| {
                sink.borrow_mut()
                    .push((0..8).map_while(|i| a.get(i)).map(from_host).collect());
                Ok(HostValue::Null)
            }))
            .unwrap();
        herdr_shell::policy::set_default(policy);
        std::fs::write(staged.0.join("main.js"), source).unwrap();
        let runtime = ShellRuntime::new_isolated().unwrap();
        let window =
            cx.add_window(|window, cx| Mounted(runtime.try_load(&staged.0, window, cx).unwrap()));
        let root = window
            .read_with(cx, |mounted, _| mounted.0.clone())
            .unwrap();
        let visual = gpui::VisualTestContext::from_window(*window.deref(), cx);
        visual.simulate_resize(gpui::size(gpui::px(width), gpui::px(height)));
        let mut scenario = Self {
            visual,
            notes,
            calls,
            runtime,
            root,
        };
        scenario.settle();
        scenario
    }

    /// What another mod copy does with `setShared`, then the window drawing every mod again, as it does for a change of shared state.
    fn share(&mut self, key: &str, value: Value) {
        self.put(key, value);
        self.frame();
        self.settle();
    }

    fn put(&self, key: &str, value: Value) {
        self.calls.borrow_mut().shared.insert(key.into(), value);
    }

    /// One frame of every mod, and nothing run that the frame left behind (a timer, a task).
    fn frame(&mut self) {
        let (runtime, root) = (self.runtime.clone(), self.root.clone());
        self.visual.update(|window, cx| {
            runtime.refresh(&root, cx).unwrap();
            window.draw(cx).clear(cx);
        });
    }

    /// The clock moving on: what a mod left for a timer (`cx.timer.after`) runs, then the frames it asked for are drawn.
    fn tick(&mut self, millis: u64) {
        self.visual
            .executor()
            .advance_clock(std::time::Duration::from_millis(millis));
        self.settle();
    }

    fn settle(&mut self) {
        for _ in 0..3 {
            self.visual.update(|window, cx| window.draw(cx).clear(cx));
            self.visual.run_until_parked();
        }
    }

    fn wheel(&mut self, x: f64, y: f64, dy: f64) {
        self.visual.simulate_event(gpui::MouseMoveEvent { position: gpui::point(gpui::px(x as f32), gpui::px(y as f32)), modifiers: gpui::Modifiers::default(), pressed_button: None });
        self.settle();
        self.visual.simulate_event(
            gpui::ScrollEvent {
                position: gpui::point(gpui::px(x as f32), gpui::px(y as f32)),
                delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.), gpui::px(dy as f32))),
                modifiers: gpui::Modifiers::default(),
                touch_phase: gpui::TouchPhase::Moved,
                ..Default::default()
            },
        );
        self.settle();
    }

    fn mouse(&mut self, kind: &str, x: f64, y: f64, clicks: usize) {
        let position = gpui::point(gpui::px(x as f32), gpui::px(y as f32));
        let modifiers = gpui::Modifiers::default();
        match kind {
            "down" => self.visual.simulate_event(gpui::MouseDownEvent { position, modifiers, button: gpui::MouseButton::Left, click_count: clicks, first_mouse: false }),
            "up" => self.visual.simulate_event(gpui::MouseUpEvent { position, modifiers, button: gpui::MouseButton::Left, click_count: clicks }),
            _ => self.visual.simulate_event(gpui::MouseMoveEvent { position, modifiers, pressed_button: Some(gpui::MouseButton::Left) }),
        }
        self.settle();
    }

    fn hover(&mut self, x: f64, y: f64) {
        self.visual.simulate_event(gpui::MouseMoveEvent { position: gpui::point(gpui::px(x as f32), gpui::px(y as f32)), modifiers: gpui::Modifiers::default(), pressed_button: None });
    }

    fn click(&mut self, x: f64, y: f64) {
        self.mouse("down", x, y, 1);
        self.mouse("up", x, y, 1);
    }

    /// The last `note(name, …)`.
    fn last(&self, name: &str) -> Option<Vec<Value>> {
        self.notes.borrow().iter().rev().find(|n| n.first() == Some(&json!(name))).cloned()
    }
}

/// The commit detail panel of the Git Log in a `width`×`height` box, dragged by its `dragging()`.
/// A press with three clicks swaps in another commit's details (the height must stay).
/// The message is `line N` lines with blank ones among them (`BLANKS`), so `detailPanel` lays out paragraphs
/// as well as lines.
const BLANKS: &str = "(i % 10 === 5 || i % 10 === 6) ? '' : i % 10 === 7 ? '   ' : 'line ' + i";

fn detail_scenario(lines: usize, side: bool, width: f32, height: f32, files: usize) -> String {
    detail_scenario_of(BLANKS, lines, side, width, height, files)
}

/// `detail_scenario` with the message line `i` being the JS expression `line`.
fn detail_scenario_of(line: &str, lines: usize, side: bool, width: f32, height: f32, files: usize) -> String {
    format!(
        r#"
import Real from "./mods/yuzora-git-log/main.js";
import {{ v_flex }} from "gpui-base";
import {{ theme }} from "herdr";
import {{ note }} from "probe";
const make = (hash, n) => ({{ hash, subject: "Subject " + hash, body: Array.from({{ length: n }}, (_, i) => {line}).join("\n"), author: "A", email: "a@x",
  authorTime: 1700000000, committer: "A", committerEmail: "a@x", commitTime: 1700000000, parents: [], signature: "N", signer: "",
  files: Array.from({{ length: {files} }}, (_, i) => ({{ path: "src/f" + i + ".rs", kind: "M" }})) }});
export default class Scenario extends Real {{
  init(p, cx) {{
    super.init(p, cx); this.w = 900; this.showDetail = true; this.sel = {{ hash: "a" }}; this.detail = {{ hash: "a", data: make("a", {lines}) }};
    this.probe = (slot) => (e) => note(slot, e.local_position.y);
  }}
  render(cx) {{
    note("state", this.infoH ?? null, this.infoNow ?? null, this.bodyH ?? null);
    return this.dragging(v_flex().id("scenario").w({width}).h({height})
      .on_mouse_down("left", (e, cx) => {{ if (e.click_count === 3) {{ this.detail = {{ hash: "b", data: make("b", 5) }}; cx.notify(); }} }})
      .child(this.detailPanel(theme(), {side}, "mono", {{}})));
  }}
}}
"#
    )
}

fn state(s: &Scenario) -> (Option<f64>, f64, f64) {
    let n = s.last("state").expect("a render");
    (n[1].as_f64(), n[2].as_f64().expect("info measured"), n[3].as_f64().expect("body measured"))
}

// yuzora(L2): the commit message scrolls. `overflow_y_scrollbar` with a `max_h` did not move.
#[gpui::test]
fn git_log_commit_message_scrolls_and_the_files_stay(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    for (side, width, height) in [(true, 340.0, 600.0), (false, 700.0, 260.0)] {
        let mut s = Scenario::mount(cx, &staged, &detail_scenario(300, side, width, height, 40), width, height);
        let (_, visible, body) = state(&s);
        assert!(visible <= if side { 300.0 } else { 110.0 } + 0.5, "side={side}: the info is as tall as its limit, not its 300 lines: {visible}");
        assert!(body - visible - 7.0 - 24.0 >= 72.0, "side={side}: the files keep room: body {body}, info {visible}");
        s.mouse("move", 100.0, 40.0, 0);
        let before = s.last("info").expect("content under the pointer")[1].as_f64().unwrap();
        s.wheel(100.0, 40.0, -30.0);
        s.mouse("move", 100.0, 40.0, 0);
        let after = s.last("info").unwrap()[1].as_f64().unwrap();
        assert!(after > before + 10.0, "side={side}: the wheel moves the message ({before} -> {after})");
    }
}

// yuzora(L2): drag the bar between the info and the files; the heights follow and stop at the minimums.
#[gpui::test]
fn git_log_detail_divider_drags_and_keeps_minimums(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    for (side, width, height) in [(true, 340.0, 600.0), (false, 700.0, 300.0)] {
        let mut s = Scenario::mount(cx, &staged, &detail_scenario(300, side, width, height, 40), width, height);
        let (set, visible, body) = state(&s);
        assert_eq!(set, None, "side={side}: untouched, the default");
        let bar = 28.0 + visible + 3.0; // the panel's header, the info, the middle of the bar
        let limit = body - 24.0 - 7.0 - 72.0;
        s.mouse("down", 100.0, bar, 1);
        s.mouse("move", 100.0, bar - 20.0, 0);
        assert_eq!(state(&s).1, visible - 20.0, "side={side}: the info follows the pointer up");
        s.mouse("move", 100.0, height as f64 - 1.0, 0);
        assert_eq!(state(&s).1, limit, "side={side}: the files keep 72px");
        s.mouse("move", 100.0, 1.0, 0);
        assert_eq!(state(&s).1, 48.0, "side={side}: the info keeps 48px");
        s.mouse("move", 100.0, bar - 40.0, 0);
        s.mouse("up", 5.0, 5.0, 1); // released away from the bar: the drag is over
        let dragged = state(&s).1;
        s.mouse("move", 100.0, bar + 100.0, 0);
        assert_eq!(state(&s).1, dragged, "side={side}: moves after the release change nothing");
        s.mouse("down", 100.0, 10.0, 3); // another commit
        assert_eq!(state(&s).1, dragged, "side={side}: the height stays on another commit");
        let bar = 28.0 + dragged + 3.0;
        s.mouse("down", 100.0, bar, 2);
        assert_eq!(state(&s).0, None, "side={side}: a double press puts the default back");
    }
}

// yuzora(L2): a pane too short for the default height still shows the divider and 72px of files.
#[gpui::test]
fn git_log_detail_default_height_leaves_room_for_the_files(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    for (side, width, height) in [(true, 340.0, 300.0), (true, 340.0, 200.0), (false, 700.0, 200.0)] {
        let s = Scenario::mount(cx, &staged, &detail_scenario(300, side, width, height, 40), width, height);
        let (set, visible, body) = state(&s);
        assert_eq!(set, None);
        assert!(visible + 7.0 + 24.0 + 72.0 <= body.max(48.0 + 7.0 + 24.0 + 72.0) + 0.5, "{side}/{height}: info {visible} in a body of {body}");
        assert!(28.0 + visible + 7.0 <= height as f64, "{side}/{height}: the divider is on screen");
    }
}

// yuzora(L2): leaving the pane with the button down ends the drag (its release would not be seen).
#[gpui::test]
fn git_log_detail_divider_drag_ends_when_the_pointer_leaves_the_pane(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let mut s = Scenario::mount(cx, &staged, &detail_scenario(300, true, 340.0, 600.0, 40), 700.0, 600.0);
    let (_, visible, _) = state(&s);
    let bar = 28.0 + visible + 3.0;
    s.mouse("down", 100.0, bar, 1);
    s.mouse("move", 100.0, bar - 30.0, 0);
    let dragged = state(&s).1;
    assert_eq!(dragged, visible - 30.0);
    s.mouse("move", 600.0, bar - 30.0, 0); // out of the pane, still in the window
    s.mouse("move", 100.0, bar - 80.0, 0); // back in, button no longer counted
    assert_eq!(state(&s).1, dragged, "the drag ended when the pointer left");
}

// yuzora(L2): a long message shows in full, up to 2000 lines and then says what is left out. yuzora(beta4): in
// one text per paragraph (a text per line cost 12ms of the 50ms JS render budget at 2000 lines).
#[gpui::test]
fn git_log_commit_message_is_shown_whole_up_to_a_cap(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    for (lines, cut) in [(100, false), (2500, true)] {
        let setup = format!(
            "this.repo = {{}}; this.showDetail = true; this.sel = {{hash:'a'}}; this.detail = {{hash:'a', data: {{hash:'a', subject:'S', body: Array.from({{length:{lines}}}, (_, i) => {BLANKS}).join('\\n'), \
             author:'A', email:'a@x', authorTime:1, committer:'A', committerEmail:'a@x', commitTime:1, parents:[], signature:'N', signer:'', files:[]}}}};"
        );
        let tree = describe(cx, &staged, "mods/yuzora-git-log", false, props(), updates("current", "current"), Some(&setup)).unwrap();
        assert!(tree.contains(&format!("line {}\"", lines.min(2000) - 1)), "{lines} lines: the last one shows");
        assert!(!tree.contains("line 2000\""), "{lines} lines: the cap");
        // A paragraph is one text, not a div per line (2000 of them cost a quarter of the 50ms render budget):
        // a text for each of the paragraphs (lines 8 to 4 of the next ten, then 3 blank; 0 to 4 at the start) the message has, through `detailPanel`.
        let paragraphs = lines.min(2000) / 10 + 1;
        assert_eq!(tree.matches("text \"line 0\\n").count(), 1, "{lines} lines: the first paragraph is one text");
        assert_eq!(tree.matches("text \"line ").count(), paragraphs, "{lines} lines: a text per paragraph, not per line");
        assert_eq!(tree.contains("text \"detail.truncated\""), cut, "{lines} lines: the notice");
    }
}

// yuzora(beta4): through `detailPanel` itself, a message of paragraphs and blank lines takes what its lines
// and 8px per blank line take, in a column (a row or a text for the whole message would not). The info
// area is as tall as its limit either way, so it is measured by how far the message scrolls.
#[gpui::test]
fn git_log_commit_message_paragraphs_in_the_panel_take_the_height_of_their_lines(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let scrolled = |cx: &mut TestAppContext, line: &str, lines: usize| {
        let mut s = Scenario::mount(cx, &staged, &detail_scenario_of(line, lines, true, 340.0, 600.0, 0), 340.0, 600.0);
        s.mouse("move", 100.0, 40.0, 0);
        let before = s.last("info").expect("content under the pointer")[1].as_f64().unwrap();
        s.wheel(100.0, 40.0, -100000.0);
        s.mouse("move", 100.0, 40.0, 0);
        s.last("info").unwrap()[1].as_f64().unwrap() - before
    };
    // 300 lines: 210 of text, and 30 runs of three blank ones (two blank, one whitespace-only) between them.
    let with_blanks = scrolled(cx, BLANKS, 300);
    let text_only = scrolled(cx, "'line ' + i", 210);
    assert!(text_only > 1000.0, "the message scrolls: {text_only}");
    assert!((with_blanks - text_only - 30.0 * 24.0).abs() < 0.5, "210 lines and 30 runs of 24px: {with_blanks} vs {text_only}");
}

/// The repo picker in the frame an overlay gives it (`render_overlays`): 340 wide, at most 360 high
/// (it is as tall as its rows: a popup, or a dialog without a height), a border, clipped, a row
/// holding `render_slot`'s `size_full` div and, in it, the shell root of a `fit` overlay. Reports the
/// frame's and the picker's size; a row picked says `pick`.
fn picker_in_overlay(n: usize, loaded: bool) -> String {
    format!(
        r#"
import Real from "./mods/yuzora-sidebar-git/main.js";
import {{ div }} from "gpui-kit";
import {{ note }} from "probe";
export default class Scenario extends Real {{
  init(p, cx) {{
    this.handle = cx.focus_handle(); this.handle.focus();
    this.picker = {{ space: "s1", folder: "/sp", on: null, cwds: [], current: "/sp/r0", pinned: false }};
    this.found = {loaded} ? {{ repos: Array.from({{ length: {n} }}, (_, i) => ({{ root: "/sp/r" + i, name: "r" + i, rel: "r" + i, trusted: false }})), truncated: false }} : null;
  }}
  pick(root) {{ note("pick", root); }}
  render(cx) {{
    const picker = this.renderPicker().on_size_change((s) => note("picker", s.width, s.height));
    return div().id("scenario").size_full().child(
      div().id("ov-frame").w(340).max_h(360).border_1().overflow_hidden().flex().on_size_change((s) => note("frame", s.width, s.height))
        .child(div().size_full().child(div().relative().flex().flex_col().min_h(0).child(picker))));
  }}
}}
"#
    )
}

// yuzora(L2): the repo picker opens as a popup (or a dialog) without a height of its own, so it is as
// tall as its rows, up to the frame's 360. With flex_1 and overflow_y_scrollbar (a scroll area that
// fills its parent) its list was 0 high and the frame 39: only "follow the focus" showed. Laid out in
// the overlay's frame: the rows show and can be clicked (the last one too, scrolled to), loading and an
// empty list leave room for their text, and a click anywhere in the frame leaves the keys working.
#[gpui::test]
fn yuzora_git_repo_picker_fills_its_overlay_frame(cx: &mut TestAppContext) {
    shell_init(cx);
    let size = |s: &Scenario, k: &str| s.last(k).map(|v| v[2].as_f64().unwrap()).unwrap_or_else(|| panic!("{k} not measured"));
    let picked = |s: &mut Scenario, y: f64| {
        let before = s.notes.borrow().len();
        s.click(100.0, y);
        s.notes.borrow()[before..].iter().rev().find(|n| n[0] == json!("pick")).map(|n| n[1].as_str().unwrap_or("follow").to_owned())
    };
    // Rows of 26 under 1 + 4 px: the follow row, 1 + 2 + 2 for the line, then the repos.
    let staged = Staged::new();
    let mut s = Scenario::mount(cx, &staged, &picker_in_overlay(2, true), 600.0, 800.0);
    assert_eq!(size(&s, "frame"), 3.0 * 26.0 + 5.0 + 8.0 + 2.0, "2 repos: the frame takes the rows' height");
    assert_eq!(picked(&mut s, 49.0).as_deref(), Some("/sp/r0"));
    assert_eq!(picked(&mut s, 75.0).as_deref(), Some("/sp/r1"));
    for (n, loaded) in [(0, false), (0, true)] {
        let s = Scenario::mount(cx, &staged, &picker_in_overlay(n, loaded), 600.0, 800.0);
        assert!(size(&s, "frame") > 39.0 + 20.0, "loaded {loaded}: room for the text under the follow row: {}", size(&s, "frame"));
    }
    let mut s = Scenario::mount(cx, &staged, &picker_in_overlay(50, true), 600.0, 800.0);
    assert_eq!(size(&s, "frame"), 360.0, "50 repos: the frame is at its limit");
    s.wheel(100.0, 200.0, -5000.0);
    assert_eq!(picked(&mut s, 345.0).as_deref(), Some("/sp/r49"), "scrolled to the end, the last one is there");
    // The keys: ↓ Enter picks the first repo; a click on the line or a row inside the frame keeps them.
    for y in [None, Some(33.0), Some(18.0)] {
        let mut s = Scenario::mount(cx, &staged, &picker_in_overlay(2, true), 600.0, 800.0);
        if let Some(y) = y {
            s.click(100.0, y);
        }
        let before = s.notes.borrow().len();
        s.visual.simulate_keystrokes("down enter");
        s.settle();
        let keyed = s.notes.borrow()[before..].iter().rev().find(|n| n[0] == json!("pick")).map(|n| n[1].as_str().unwrap_or("follow").to_owned());
        assert!(keyed.is_some(), "after a click at {y:?}, ↓ Enter picked nothing");
    }
}

/// The branches popup in the frame an overlay gives a popup (`render_overlays`): 340 wide, at most
/// 460 high, as tall as what is in it. `n` local branches, remote branches and tags each; without
/// `loaded` the refs are still being read. Reports the frame's size; a row picked says `pick`.
fn branches_in_overlay(n: usize, loaded: bool) -> String {
    format!(
        r#"
import Real from "./mods/yuzora-git-branches/main.js";
import {{ div }} from "gpui-kit";
import {{ InputState }} from "gpui-base";
import {{ note }} from "probe";
export default class Scenario extends Real {{
  init(p, cx) {{
    this.error = null; this.busy = null; this.note = null; this.picked = null; this.ask = null; this.hi = 0; this.query = "";
    this.search = InputState.new({{ placeholder: "" }});
    this.name = InputState.new({{ placeholder: "" }});
    this.handle = cx.focus_handle();
    const refs = (prefix, more) => Array.from({{ length: {n} }}, (_, i) => ({{ name: prefix + i, hash: "h", time: i, subject: "s", ...more }}));
    this.data = {loaded} ? {{ current: null, head: "h", recent: [], local: refs("b", {{ ahead: 0, behind: 0, current: false }}), remote: refs("origin/b", {{ remote: "origin", branch: "b" }}), tags: refs("v", {{}}) }} : null;
  }}
  pick(e) {{ note("pick", e.id ?? e.name); }}
  render(cx) {{
    return div().id("scenario").size_full().child(
      div().id("ov-frame").w(340).max_h(460).border_1().overflow_hidden().flex().on_size_change((s) => note("frame", s.width, s.height))
        .child(div().size_full().child(div().relative().flex().flex_col().min_h(0).child(super.render(cx)))));
  }}
}}
"#
    )
}

// yuzora(L2): the branches popup opens from the Git sidebar's branch button as a popup, so it is as
// tall as what is in it, up to the frame's 460. Filling its parent (size_full, flex_1 and a scroll
// area that fills) its list was 0 high and the frame 36: only the search box showed, so update, pull,
// fetch, push and every branch and tag were out of reach. Laid out in the overlay's frame: the
// actions and refs show and can be clicked, the last ref too once scrolled to, and the text shown
// while the refs are read has room.
#[gpui::test]
fn yuzora_git_branches_popup_fills_its_overlay_frame(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let size = |s: &Scenario, k: &str| s.last(k).map(|v| v[2].as_f64().unwrap()).unwrap_or_else(|| panic!("{k} not measured"));
    let picked = |s: &mut Scenario, y: f64| {
        let before = s.notes.borrow().len();
        s.click(100.0, y);
        s.notes.borrow()[before..].iter().rev().find(|n| n[0] == json!("pick")).map(|n| n[1].as_str().unwrap().to_owned())
    };
    // The search row is 34, the list pads 4 above and below its rows of 26, the frame's border is 1.
    let staged = Staged::new();
    let mut s = Scenario::mount(cx, &staged, &branches_in_overlay(0, true), 600.0, 800.0);
    assert_eq!(size(&s, "frame"), 34.0 + 8.0 + 8.0 * 26.0 + 2.0, "no refs: the frame takes the eight actions' height");
    for (i, action) in ["update", "pull", "fetch", "push"].into_iter().enumerate() {
        assert_eq!(picked(&mut s, 1.0 + 34.0 + 4.0 + 13.0 + 26.0 * i as f64).as_deref(), Some(action));
    }
    let mut s = Scenario::mount(cx, &staged, &branches_in_overlay(20, true), 600.0, 800.0);
    assert_eq!(size(&s, "frame"), 460.0, "60 refs: the frame is at its limit");
    for (i, action) in ["update", "pull", "fetch", "push"].into_iter().enumerate() {
        assert_eq!(picked(&mut s, 1.0 + 34.0 + 4.0 + 13.0 + 26.0 * i as f64).as_deref(), Some(action), "60 refs: the rows keep their height");
    }
    s.wheel(100.0, 200.0, -5000.0);
    assert_eq!(picked(&mut s, 460.0 - 1.0 - 4.0 - 13.0).as_deref(), Some("v19"), "scrolled to the end, the last tag is there");
    let s = Scenario::mount(cx, &staged, &branches_in_overlay(0, false), 600.0, 800.0);
    assert!(size(&s, "frame") > 36.0 + 20.0, "reading the refs: room for the text under the search row: {}", size(&s, "frame"));
}

/// A sidebar file row in a list of `width` (padded and measured like the real list): its parts report
/// their size (`name`, `dir`, `add`, `del`, `action:<label>`) and, under the pointer, where they sit
/// (`at:<part>`, x and width). A click goes through the real `clickRow` and says what it did (`result`).
fn row_scenario(section: &str, path: &str, add: u64, del: u64, width: f32) -> String {
    format!(
        r#"
import Real from "./mods/yuzora-sidebar-git/main.js";
import {{ div }} from "gpui-kit";
import {{ theme }} from "herdr";
import {{ note }} from "probe";
const file = {{ path: "{path}", kind: "M", add: {add}, del: {del} }};
export default class Scenario extends Real {{
  init(p, cx) {{
    super.init(p, cx);
    this.v.st = {{ conflicts: [], staged: [], unstaged: [], untracked: [], counts: {{ total: 1 }} }};
    this.v.st["{section}" === "unstaged" ? "unstaged" : "{section}"].push(file);
    this.v.confirmed = true; // yuzora(v0.1.0 E1 r1): a view made by hand counts as read, as a click on its buttons needs
  }}
  act() {{ this.acted = true; }}
  openDiff() {{ this.diffed = true; }}
  render(cx) {{
    const probe = (slot, kind) => (kind ? (e) => note("at:" + slot, e.bounds.x, e.bounds.width) : (size) => note(slot, size.width));
    const key = `${{this.v.key}}|{section}:{path}`;
    return div().id("list").w({width}).px(6)
      .on_size_change((size) => {{ this.listWidth = size.width; }})
      .on_mouse_down("left", (e) => {{ this.downX = e.local_position.x; }})
      .on_click((_e, cx) => {{
        this.acted = false; this.diffed = false; this.v.confirmDiscard = null;
        this.clickRow(key, cx);
        note("result", this.v.confirmDiscard ? "discard" : this.acted ? "act" : this.diffed ? "diff" : "none");
      }})
      .child(this.fileRow({{ section: "{section}", f: file }}, theme(), probe));
  }}
}}
"#
    )
}

fn number(n: &Value) -> f64 {
    n.as_f64().unwrap()
}

// yuzora(L2): in a narrow sidebar the name gives way before +N −M and the buttons, and +N −M before
// the buttons: they stay at the right edge, wherever clickRow counts from.
#[gpui::test]
fn sidebar_git_row_keeps_counts_and_buttons_clear_of_the_name(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let long = format!("deep/er/{}/{}.rs", "folder".repeat(10), "a-very-long-file-name".repeat(4));
    for (section, buttons) in [("unstaged", 2usize), ("staged", 1), ("conflicts", 1)] {
        for (add, del) in [(123, 45), (150000, 150000)] {
            for width in [100.0, 140.0, 180.0, 248.0] {
                let s = Scenario::mount(cx, &staged, &row_scenario(section, &long, add, del, width), width, 40.0);
                let w = |slot: &str| s.last(slot).unwrap_or_else(|| panic!("{slot}"))[1].as_f64().unwrap();
                let (row, text, name, dir) = (w("row"), w("text"), w("name"), w("dir"));
                let (a, d) = (w("add"), w("del"));
                let who = format!("{section}/{width}/{add}: row {row} text {text} name {name} dir {dir} +{a} -{d}");
                assert_eq!(row, width as f64 - 12.0, "{who}");
                assert!(name <= text + 0.5 && name + dir <= text + 0.5, "the name and folder stay in their box: {who}");
                let labels: Vec<String> = s.notes.borrow().iter().filter_map(|n| n[0].as_str().filter(|k| k.starts_with("action:")).map(String::from)).collect();
                assert_eq!(labels.len(), buttons, "{who}");
                // Left to right: 6 + 12 + 6 + text + 6 + +N + 6 + -M + 6 + buttons; no part sticks out of the row.
                let fixed = 6.0 + 12.0 + 6.0 + 6.0 + 6.0 + 6.0 + 22.0 * buttons as f64;
                assert!(fixed + text + a + d <= row + 0.5, "nothing sticks out of the row: {who}");
                if width >= 180.0 {
                    assert!(a > 0.0 && d > 0.0, "{who}");
                    if add == 123 {
                        assert!(a > 20.0 && d > 15.0, "short numbers are written out: {who}");
                    }
                }
            }
        }
    }
}

// yuzora(L2): what is drawn under the pointer is what a click does. The row is the real `fileRow` in a list padded
// and measured like the real one, clicks go through the real `clickRow` (the virtual list is not laid out in a test window).
#[gpui::test]
fn sidebar_git_row_buttons_are_where_clickrow_counts_them(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let long = format!("deep/{}.rs", "a-long-file-name".repeat(3));
    for (section, expect) in [("unstaged", vec![("action:↺", "discard"), ("action:+", "act")]), ("staged", vec![("action:−", "act")])] {
        for (add, del) in [(123, 45), (150000, 150000)] {
            for width in [140.0, 180.0, 248.0] {
                let mut s = Scenario::mount(cx, &staged, &row_scenario(section, &long, add, del, width), width, 40.0);
                // Hover along the row to learn where each part is drawn.
                for x in 0..width as i32 {
                    s.hover(x as f64 + 0.5, 12.0);
                }
                let pos: BTreeMap<String, (f64, f64)> = s.notes.borrow().iter()
                    .filter_map(|n| n[0].as_str()?.strip_prefix("at:").map(|k| (k.to_string(), (number(&n[1]), number(&n[2]))))).collect();
                let at = |_: &Scenario, part: &str| *pos.get(part).unwrap_or_else(|| panic!("{section}/{width}: {part} never under the pointer: {pos:?}"));
                let who = format!("{section}/{width}/{add}");
                // Left to right, in the order they are drawn.
                let labels: Vec<&str> = expect.iter().map(|e| e.0).collect();
                let xs: Vec<f64> = labels.iter().map(|l| at(&s, l).0).collect();
                assert!(xs.windows(2).all(|p| p[0] < p[1]), "{who}: the buttons are in the order {labels:?}: {xs:?}");
                let (row_x, row_w) = at(&s, "row");
                for (label, result) in &expect {
                    let (x, w) = at(&s, label);
                    for click in [x + w / 2.0, x + 2.0, x + w - 2.0] {
                        s.notes.borrow_mut().clear();
                        s.click(click, 12.0);
                        assert_eq!(s.last("result").map(|n| n[1].clone()), Some(json!(result)), "{who}: {label} at {click} (button {x}..{})", x + w);
                    }
                }
                // The buttons end at the row's right edge.
                let (lx, lw) = at(&s, expect.last().unwrap().0);
                assert!((lx + lw - (row_x + row_w)).abs() < 0.6, "{who}: the last button ends at the row's edge ({} vs {})", lx + lw, row_x + row_w);
                for part in ["add", "del", "name"] {
                    if part == "name" && width < 248.0 {
                        continue; // a name this narrow can be under no pointer at all
                    }
                    let (x, w) = at(&s, part);
                    s.notes.borrow_mut().clear();
                    s.click(x + w / 2.0, 12.0);
                    assert_eq!(s.last("result").map(|n| n[1].clone()), Some(json!("diff")), "{who}: {part} opens the diff");
                }
            }
        }
    }
}

/// A commit message laid out as one text per paragraph (`paragraphs`) and, for reference, as a div per
/// line (what #234 did), side by side in the same width: the heights they take and how many elements.
fn message_layout_scenario(body: &str, width: f32) -> String {
    format!(
        r#"
import Real from "./mods/yuzora-git-log/main.js";
import {{ div }} from "gpui-kit";
import {{ v_flex }} from "gpui-base";
import {{ note }} from "probe";
export default class Scenario extends Real {{
  init(p, cx) {{ super.init(p, cx); }}
  render(cx) {{
    const lines = {body:?}.split("\n"), blocks = this.paragraphs(lines);
    note("count", blocks.length);
    const column = (id, children) => v_flex().id(id).w({width}).text_size(11.5).on_size_change((s) => note(id, s.width, s.height)).children(children);
    return v_flex().id("scenario").size_full().child(column("new", blocks))
      .child(column("old", lines.map((l) => (l.trim() ? div().child(l) : div().h(8)))));
  }}
}}
"#
    )
}

// yuzora(beta4): a message in one text per paragraph takes exactly the space a div per line took: lines
// break at "\n", a long line still wraps, a blank line is 8px (several add up, before the first
// paragraph and after the last too, a whitespace-only line is blank).
#[gpui::test]
fn git_log_commit_message_paragraphs_lay_out_like_a_div_per_line(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let long = "word ".repeat(60);
    for (name, body, blocks) in [
        ("lines", "one\ntwo\nthree".to_owned(), 1),
        ("wrap", format!("short\n{long}\nend"), 1),
        ("paragraphs", "a\nb\n\nc\n\n\n\nd".to_owned(), 3),
        ("edges", "\n\nfirst\nsecond\n   \nthird\n\n".to_owned(), 3),
        ("indent", "  indented\n\tTabbed\nplain".to_owned(), 1),
    ] {
        let s = Scenario::mount(cx, &staged, &message_layout_scenario(&body, 300.0), 320.0, 2000.0);
        let height = |k: &str| s.last(k).unwrap_or_else(|| panic!("{name}: {k} not measured"))[2].as_f64().unwrap();
        assert!(height("old") > 14.0, "{name}: measured");
        assert_eq!(height("new"), height("old"), "{name}: same height as a div per line");
        assert_eq!(s.last("count").unwrap()[1].as_f64().unwrap() as usize, blocks, "{name}: elements");
    }
    // The long line wrapped: it is taller than the same message with each word of it on a line's worth.
    let s = Scenario::mount(cx, &staged, &message_layout_scenario(&format!("a\n{long}"), 300.0), 320.0, 2000.0);
    let one = Scenario::mount(cx, &staged, &message_layout_scenario("a\nb", 300.0), 320.0, 2000.0);
    let h = |s: &Scenario| s.last("new").unwrap()[2].as_f64().unwrap();
    assert!(h(&s) > h(&one) + 20.0, "the long line wraps: {} vs {}", h(&s), h(&one));
}

// yuzora(dock): PR-4 review r1 and acceptance fixes.
fn this_run() -> Value {
    from_host(&yuzora_core::host_module().call("session", &herdr_shell::HostArguments::new(Vec::<HostValue>::new())).unwrap())
}

// S1 (live half): the dock choice leaving the drawer closes the drawer's window at once (the one of this run only).
#[gpui::test]
fn yuzora_settings_mods_closes_the_drawers_window(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let scenario = |pick: &str| format!(
        "this.refresh = () => {{}}; this.list = () => {{}}; /*before-init*/ const rows = [ {{ name: 'win98', path: '/x/win98.json', valid: true, shipped: true, cloned_from: null, preview: null, dock: null, source: 'shipped' }}, \
           {{ name: 'mine', path: '/x/mine.json', valid: true, shipped: false, cloned_from: null, preview: null, dock: null, source: 'personal' }} ]; \
         Object.defineProperty(this, 'data', {{ get: () => ({{ mods: [], layouts: rows }}), set: () => {{}} }}); \
         this.loaded = true; let store = {{}}; this.readShell = () => store; this.writeShell = (s) => {{ store = s; }}; {pick}"
    );
    let go = |cx: &mut TestAppContext, pick: &str, session: Value| {
        let open = json!({"id": "o7", "mode": "git", "session": session});
        dock_copy(cx, &staged, "mods/yuzora-settings-mods", json!({"tab": "layouts"}), &Value::Null, Value::Null, &[("layout", json!("win98")), ("yuzora.dock.open", open)], &[], Some(&scenario(pick)))
    };
    let run = this_run();
    for choice in ["off", "auto"] {
        let r = go(cx, &format!("this.setDock(rows[0], '{choice}', cx);"), run.clone());
        assert!(r.effects.contains(&json!(["o7"])), "{choice}: closeOverlay o7: {:?}", r.effects);
        assert_eq!(r.shared.get("yuzora.dock.open"), Some(&Value::Null), "{choice}");
        assert_eq!(r.runs, [json!(["layout.switch", {"name": "win98"}])], "{choice}");
    }
    for (pick, session, why) in [
        ("this.setDock(rows[0], 'drawer', cx);", run.clone(), "still a drawer"),
        ("this.setDock(rows[1], 'off', cx);", run.clone(), "not the layout on screen"),
        ("this.setDock(rows[0], 'off', cx);", json!("an earlier run"), "an earlier run's window is none of this run's"),
    ] {
        let r = go(cx, pick, session);
        assert!(r.effects.is_empty(), "{why}: {:?}", r.effects);
    }
}

// N1: the page and the app name the same settings section (the page's own accessors are swapped in R6, so this is the only link).
#[test]
fn yuzora_settings_mods_and_the_dock_name_the_same_section() {
    let js = include_str!("../../defaults/mods/yuzora-settings-mods/main.js");
    let line = js.lines().find(|l| l.trim_start().starts_with("const SHELL = ")).expect("const SHELL in the page");
    let word = line.split('"').nth(1).expect("a string literal");
    assert_eq!(word, crate::yuzora::dock::SHELL);
}

// Bug (acceptance): the mode bar lights a mode only while the panel is open on it: on Changes, or with the panel closed, no mode is lit.
#[gpui::test]
fn yuzora_dock_bar_lights_only_the_mode_the_panel_shows(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let closed = dock_layout(include_str!("../../defaults/layouts/main.json"));
    let draw = |cx: &mut TestAppContext, layout: &Value| dock_copy(cx, &staged, "mods/yuzora-modebar", json!({"dock": "bar"}), layout, Value::Null, &[], &[], None).tree;
    let none = draw(cx, &closed);
    let on_changes = draw(cx, &dock_shows(closed.clone(), "changes"));
    let on_git = draw(cx, &dock_shows(closed.clone(), "yuzora-dock-git"));
    assert_eq!(on_changes, none, "Changes in the panel lights no mode");
    assert_ne!(on_git, none, "Git does");
    // The panel closed on Git's last choice: not lit.
    let mut hidden = dock_shows(closed.clone(), "yuzora-dock-git");
    fn hide(n: &mut Value) {
        if n["id"] == "panel" {
            n["hidden"] = json!(true);
        }
        for c in n.get_mut("children").and_then(Value::as_array_mut).into_iter().flatten() {
            hide(c);
        }
    }
    hide(&mut hidden);
    assert_eq!(draw(cx, &hidden), none);
}

// Bug (acceptance, win98): the open mode's name in the drawer and the window's tabs is the theme's foreground, which
// reads on the selected color of every theme (the token's strong white did not on win98's light gray).
#[gpui::test]
fn yuzora_dock_selected_mode_uses_the_theme_foreground(cx: &mut TestAppContext) {
    shell_init(cx);
    let staged = Staged::new();
    let layout = dock_layout(include_str!("../../defaults/layouts/terminals.json"));
    let place = json!({"edge": "right", "align": "center", "vertical": true, "hovered": false, "dragging": false});
    let open = json!({"id": "o7", "mode": "git", "session": this_run()});
    let drawer = dock_copy(cx, &staged, "mods/yuzora-modebar", json!({"dock": "drawer"}), &layout, place.clone(), &[("yuzora.dock.open", open.clone())], &[], None).tree;
    let closed = dock_copy(cx, &staged, "mods/yuzora-modebar", json!({"dock": "drawer"}), &layout, place, &[], &[], None).tree;
    let strong = tokens_text_strong();
    assert!(!drawer.contains(&strong) || closed.contains(&strong), "the selected item has no token strong text: {drawer}");
    let head = dock_copy(cx, &staged, "mods/yuzora-modebar", json!({"dock": "head", "mode": "git", "overlay": "o7"}), &layout, Value::Null, &[], &[], None).tree;
    assert!(!head.contains(&strong), "{head}");
}

fn tokens_text_strong() -> String {
    yuzora_core::tokens::for_theme(false)["text"]["strong"].as_str().unwrap().to_owned()
}

/// What the Files sidebar did with a request from its right-click popup.
struct FilesRequest {
    /// The first frame after the request was left in shared state, then the frame after the timers had run, then
    /// another one: each what was drawn, or the error that stopped the frame.
    frames: [Result<String, String>; 3],
    /// Every call made on the name input: `[method, args, made while a frame was being built]`.
    input: Vec<Value>,
}

/// One Files sidebar copy over a tree that is already listed (a listing runs on a thread of its own, which the
/// test executor refuses), with `request` left in shared state after the copy started, as the popup does.
fn files_request(cx: &mut TestAppContext, staged: &Staged, request: Value) -> FilesRequest {
    let calls = Rc::new(RefCell::new(Calls::default()));
    let policy = Policy::new()
        .with_storage_path(staged.0.join("store-files.json"))
        .with_capabilities(Capabilities::new().storage(true).read_roots([staged.0.clone()]))
        .with_host_module(module(fixture(true, json!({}), updates("current", "current")), calls.clone()))
        .unwrap();
    let policy = crate::yuzora::with_modules(policy, "");
    let setup = format!(
        "Real.prototype.reload = function () {{}};{BEFORE_INIT}
        setShared('yuzora.files.request', {request});
        const here = this.here;
        here.root = '/fixture/project';
        here.tree = {{ root: here.root, folders: new Map([['', {{ list: [{{ name: 'notes.txt', dir: false, link: false, hidden: false }}], truncated: false, skipped: false }}]]) }};
        const input = this.editInput;
        for (const name of ['set_value', 'set_selected_range', 'focus']) {{
          const real = input[name];
          input[name] = (...args) => {{
            setShared('test.input', [...(shared('test.input') ?? []), [name, args, Boolean(this.building)]]);
            return real.apply(input, args);
          }};
        }}
        const render = this.render;
        this.render = function (cx) {{ this.building = true; try {{ return render.call(this, cx); }} finally {{ this.building = false; }} }};"
    );
    let root = staged.wrapper_with_shared("mods/yuzora-sidebar-files", &setup);
    let window = cx.add_window(|_, _| Empty);
    let mut session = window.update(cx, |_, window, cx| {
        DescriptionSession::load(ShellRuntime::new_isolated().unwrap(), root, policy, window, cx).unwrap()
    }).unwrap();
    let mut draw = |cx: &mut TestAppContext| window.update(cx, |_, window, cx| session.describe(window, cx).map_err(|e| e.to_string())).unwrap();
    let first = draw(cx);
    cx.executor().advance_clock(std::time::Duration::from_millis(50));
    cx.run_until_parked();
    let settled = draw(cx);
    cx.run_until_parked();
    let again = draw(cx);
    drop(session);
    window.update(cx, |_, window, _| window.remove_window()).unwrap();
    cx.run_until_parked();
    let calls = calls.borrow();
    assert!(calls.unexpected.is_empty(), "{:?}", calls.unexpected);
    FilesRequest { frames: [first, settled, again], input: calls.shared.get("test.input").and_then(Value::as_array).cloned().unwrap_or_default() }
}

// Bug (acceptance): Rename in the right-click popup left the sidebar with "set_selected_range cannot run during render
// or layout". The popup leaves its request in shared state, which can only be seen from a frame; the name input
// is for the frame's follow-up to change. The toolbar buttons never hit it: they start the same edit from a click.
#[gpui::test]
fn files_popup_requests_start_their_edit_after_the_frame_that_saw_them(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    let request = |action: &str, extra: Value| {
        let mut r = json!({"action": action, "root": "/fixture/project", "on": null, "seq": 7});
        r.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        r
    };
    for (action, extra, label, calls) in [
        ("rename", json!({"path": "/fixture/project/notes.txt"}), "edit.rename",
            json!([["set_value", ["notes.txt"], false], ["set_selected_range", [{"start": 0, "end": 5}], false], ["focus", [], false]])),
        ("new-file", json!({"dir": "/fixture/project"}), "edit.new-file", json!([["set_value", [""], false], ["focus", [], false]])),
        ("new-folder", json!({"dir": "/fixture/project"}), "edit.new-folder", json!([["set_value", [""], false], ["focus", [], false]])),
    ] {
        let done = files_request(cx, &staged, request(action, extra));
        let [first, settled, again] = &done.frames;
        let first = first.as_ref().unwrap_or_else(|e| panic!("{action}: the frame that saw the request failed: {e}"));
        assert!(!first.contains(label), "{action}: the edit starts after that frame, not in it: {first}");
        let settled = settled.as_ref().unwrap_or_else(|e| panic!("{action}: {e}"));
        assert!(settled.contains(label), "{action}: the name input is drawn: {settled}");
        assert!(again.is_ok(), "{action}: {again:?}");
        assert_eq!(json!(done.input), calls, "{action}: set once, with the name before its extension selected, focused, never while drawing");
    }
}

// yuzora(v0.1.0 D1): from here to the end of the file, the Database table pane in a window: its toolbar in a
// narrow pane, and the bar that asks about edits not written. None of it is upstream's.
/// The Database table pane's toolbar with a job running (its Stop shows), whose clicks `note`.
const DB_TOOLBAR: &str = r#"
import Real from "./mods/yuzora-db-table/main.js";
import { note } from "probe";
export default class Scenario extends Real {
  init(p, cx) {
    super.init(p, cx);
    this.target = { connection: "c", database: null, schema: "public", name: "customers_with_a_long_name", kind: "table" };
    this.state = { id: 1, running: true, version: 1, elapsedMs: 0, error: null, cancelled: false, results: [] };
    this.stop = () => note("stop");
  }
}
"#;

/// Where a click lands on what `note`s `name` when clicked: the corners of the box of such points.
fn clickable(s: &mut Scenario, name: &str, width: f32, height: f32) -> Option<(f32, f32, f32, f32)> {
    let mut found: Option<(f32, f32, f32, f32)> = None;
    for y in (0..height as i32).step_by(3) {
        for x in (0..width as i32).step_by(3) {
            s.notes.borrow_mut().clear();
            let position = gpui::point(gpui::px(x as f32), gpui::px(y as f32));
            let modifiers = gpui::Modifiers::default();
            s.visual.simulate_event(gpui::MouseDownEvent { position, modifiers, button: gpui::MouseButton::Left, click_count: 1, first_mouse: false });
            s.visual.simulate_event(gpui::MouseUpEvent { position, modifiers, button: gpui::MouseButton::Left, click_count: 1 });
            if s.last(name).is_some() {
                let (x, y) = (x as f32, y as f32);
                found = Some(found.map_or((x, y, x, y), |(x0, y0, x1, y1)| (x0.min(x), y0.min(y), x1.max(x), y1.max(y))));
            }
        }
    }
    found
}

// The dock leaves a table pane 110 to 230 px: the toolbar's Stop was pushed out of it by the name and the tabs.
#[gpui::test]
fn the_database_toolbars_stop_stays_inside_a_narrow_pane(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    for width in [110.0_f32, 150.0, 240.0] {
        let mut s = Scenario::mount(cx, &staged, DB_TOOLBAR, width, 400.0);
        let (x0, _, x1, _) = clickable(&mut s, "stop", width, 100.0).unwrap_or_else(|| panic!("{width}px: Stop can't be clicked anywhere in the pane"));
        assert!(x1 < width - 6.0, "{width}px: Stop reaches the pane's edge ({x0}..{x1}), so it is cut off");
        assert!(x1 - x0 >= 30.0, "{width}px: only {x0}..{x1} of Stop can be pressed");
    }
}

/// A result of the Database table pane with one edited cell, and the confirm
/// bar asking about it, whose buttons `note`. The bar stays up however it is
/// answered, so the whole of it can be felt for.
fn db_confirm(writing: bool) -> (u64, String) {
    use yuzora_db::{model::{Cell, Column}, results::{self, WriteState, WriteStop}};
    let set = results::create("render-confirm", "select * from customers");
    let id = {
        let mut r = results::lock(&set);
        r.columns = vec![Column::new("id", "int4"), Column::new("name", "text")];
        r.rows = vec![vec![Cell::text("1"), Cell::text("a")]];
        r.complete = true;
        r.edits.insert((0, 1), Cell::text("x"));
        if writing {
            r.write = WriteState::Writing(WriteStop::new());
        }
        r.id
    };
    let source = format!(
        r#"
import Real from "./mods/yuzora-db-table/main.js";
import {{ note }} from "probe";
export default class Scenario extends Real {{
  init(p, cx) {{
    super.init(p, cx);
    this.target = {{ connection: "c", database: null, schema: "public", name: "customers", kind: "table" }};
    this.state = {{ id: 1, running: false, version: 1, elapsedMs: 0, error: null, cancelled: false,
      results: [{{ id: {id}, statement: "select * from customers", columns: 2, rows: 1, edits: 1 }}] }};
    let confirm = {{ count: 1, action: () => note("drop") }};
    Object.defineProperty(this, "confirm", {{
      get() {{ return confirm; }},
      set(v) {{ if (v === null) note("closed"); else confirm = v; }},
      configurable: true,
    }});
    this.stopSaving = () => note("stop");
    this.run = () => {{}};
  }}
}}
"#
    );
    (id, source)
}

/// Where clicks land on what `note`s each of `names`, in one pass over the pane's top `height` px: the corners of each box of such points.
fn clickables(s: &mut Scenario, names: &[&str], width: f32, height: f32) -> Vec<Option<(f32, f32, f32, f32)>> {
    let mut found: Vec<Option<(f32, f32, f32, f32)>> = vec![None; names.len()];
    for y in (0..height as i32).step_by(4) {
        for x in (0..width as i32).step_by(4) {
            s.notes.borrow_mut().clear();
            let position = gpui::point(gpui::px(x as f32), gpui::px(y as f32));
            let modifiers = gpui::Modifiers::default();
            s.visual.simulate_event(gpui::MouseDownEvent { position, modifiers, button: gpui::MouseButton::Left, click_count: 1, first_mouse: false });
            s.visual.simulate_event(gpui::MouseUpEvent { position, modifiers, button: gpui::MouseButton::Left, click_count: 1 });
            for (i, name) in names.iter().enumerate() {
                if s.last(name).is_some() {
                    let (x, y) = (x as f32, y as f32);
                    found[i] = Some(found[i].map_or((x, y, x, y), |(x0, y0, x1, y1)| (x0.min(x), y0.min(y), x1.max(x), y1.max(y))));
                }
            }
        }
    }
    found
}

/// The answers of the bar, each pressable in the pane (`None`: the answer is not there).
fn answers_inside(width: f32, boxes: &[Option<(f32, f32, f32, f32)>], names: &[&str]) {
    for (name, found) in names.iter().zip(boxes) {
        let (x0, _, x1, _) = found.unwrap_or_else(|| panic!("{width}px: {name} can't be clicked anywhere in the pane: {boxes:?}"));
        assert!(x1 < width - 2.0 && x1 - x0 >= 24.0, "{width}px: {name} is only {x0}..{x1} inside the pane: {boxes:?}");
    }
}

// The dock leaves a table pane 110 to 230 px: both answers stay in it, wherever the bar wraps them.
#[gpui::test]
fn the_database_table_pane_asks_about_unwritten_edits_in_a_narrow_pane(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    let (_, source) = db_confirm(false);
    for width in [110.0_f32, 150.0, 228.0, 320.0] {
        let mut s = Scenario::mount(cx, &staged, &source, width, 400.0);
        let names = ["drop", "closed"];
        answers_inside(width, &clickables(&mut s, &names, width, 260.0), &names);
    }
}

// A save in flight can't be told to forget the edits it carries: the bar offers to wait for it or to stop it, not to discard.
#[gpui::test]
fn the_database_table_pane_does_not_offer_to_discard_edits_that_are_being_written(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    let (_, source) = db_confirm(true);
    for width in [110.0_f32, 228.0, 420.0] {
        let mut s = Scenario::mount(cx, &staged, &source, width, 400.0);
        let boxes = clickables(&mut s, &["drop", "stop", "closed"], width, 260.0);
        assert!(boxes[0].is_none(), "{width}px: the bar offers to discard edits that are being written: {boxes:?}");
        answers_inside(width, &boxes[1..], &["stop", "closed"]);
    }
}

/// The Database table pane as a person drives it: Run with an edited cell in
/// the result, then an answer in the bar. `probe` mounts the same pane for
/// finding where the answers are: it keeps the bar up however it is answered
/// and only notes what Discard and Stop saving would do.
fn db_run_then_answer(owner: &str, writing: bool, probe: bool) -> (u64, Option<yuzora_db::results::WriteStop>, String) {
    use yuzora_db::{model::{Cell, Column}, results::{self, WriteState, WriteStop}};
    let set = results::create(owner, "select * from customers");
    let stop = writing.then(WriteStop::new);
    let id = {
        let mut r = results::lock(&set);
        r.columns = vec![Column::new("id", "int4"), Column::new("name", "text")];
        r.rows = vec![vec![Cell::text("1"), Cell::text("a")]];
        r.complete = true;
        r.edits.insert((0, 1), Cell::text("x"));
        if let Some(stop) = &stop {
            r.write = WriteState::Writing(stop.clone());
        }
        r.id
    };
    let source = format!(
        r#"
import Real from "./mods/yuzora-db-table/main.js";
import {{ note }} from "probe";
const PROBE = {probe};
export default class Scenario extends Real {{
  init(p, cx) {{
    super.init(p, cx);
    this.target = {{ connection: "none", database: null, schema: "public", name: "customers", kind: "table" }};
    this.state = {{ id: 1, running: false, version: 1, elapsedMs: 0, error: null, cancelled: false,
      results: [{{ id: {id}, statement: "select * from customers", columns: 2, rows: 1, edits: 1 }}] }};
    let confirm = null;
    Object.defineProperty(this, "confirm", {{
      get() {{ return confirm; }},
      set(v) {{ if (v === null) {{ note("closed"); if (!PROBE) confirm = null; }} else confirm = v; }},
      configurable: true,
    }});
    if (PROBE) this.run(cx);
  }}
  run(cx) {{ note("run"); super.run(cx); }}
  load(cx, order) {{ note("load"); if (!PROBE) super.load(cx, order); }}
  stopSaving(id) {{ note("stop"); if (!PROBE) super.stopSaving(id); }}
  render(cx) {{
    note("shown", this.state === null ? "loading" : "settled", this.state?.error ?? null, this.confirm !== null);
    return super.render(cx);
  }}
}}
"#
    );
    (id, stop, source)
}

/// Where a click lands on what `note`s `name` and not `except` (every answer of the bar also closes it).
fn clickable_only(s: &mut Scenario, name: &str, except: &str, width: f32, height: f32) -> Option<(f32, f32, f32, f32)> {
    let mut found: Option<(f32, f32, f32, f32)> = None;
    for y in (0..height as i32).step_by(4) {
        for x in (0..width as i32).step_by(4) {
            s.notes.borrow_mut().clear();
            let position = gpui::point(gpui::px(x as f32), gpui::px(y as f32));
            let modifiers = gpui::Modifiers::default();
            s.visual.simulate_event(gpui::MouseDownEvent { position, modifiers, button: gpui::MouseButton::Left, click_count: 1, first_mouse: false });
            s.visual.simulate_event(gpui::MouseUpEvent { position, modifiers, button: gpui::MouseButton::Left, click_count: 1 });
            if s.last(name).is_some() && s.last(except).is_none() {
                let (x, y) = (x as f32, y as f32);
                found = Some(found.map_or((x, y, x, y), |(x0, y0, x1, y1)| (x0.min(x), y0.min(y), x1.max(x), y1.max(y))));
            }
        }
    }
    found
}

/// What the pane has shown last: `[state, error, bar up]`.
fn shown(s: &Scenario) -> (String, Option<String>, bool) {
    let n = s.last("shown").expect("the pane rendered");
    (n[1].as_str().unwrap().to_owned(), n[2].as_str().map(str::to_owned), n[3].as_bool().unwrap())
}

fn press(s: &mut Scenario, (x0, y0, x1, y1): (f32, f32, f32, f32)) {
    s.click(f64::from(x0 + x1) / 2.0, f64::from(y0 + y1) / 2.0);
}

/// Runs the pane's table until it has been read again (here it is a connection that isn't there: the read ends with an error).
fn reloaded(s: &mut Scenario) -> bool {
    let started = Instant::now();
    while started.elapsed() < std::time::Duration::from_secs(5) {
        s.settle();
        if shown(s).1.is_some() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    false
}

// Bug (acceptance): "Discard and go on" left the table on "Loading…" for good. The bar's answer ran the refresh
// with the `cx` of the click that raised the bar, and a `cx` only works during the call it was handed to.
#[gpui::test]
fn the_database_table_pane_reloads_when_the_bar_is_answered_with_discard_and_go_on(cx: &mut TestAppContext) {
    // The read runs on the database runtime's threads and wakes the pane from there.
    cx.executor().allow_parking();
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    let width = 228.0_f32;
    let (_, _, probe) = db_run_then_answer("run-answer-probe", false, true);
    let mut p = Scenario::mount(cx, &staged, &probe, width, 400.0);
    let at = clickables(&mut p, &["run", "load"], width, 240.0);
    let keep = clickable_only(&mut p, "closed", "load", width, 240.0);
    let (Some(run), Some(discard), Some(keep)) = (at[0], at[1], keep) else { panic!("{width}px: Run and the bar's answers can't all be pressed: {at:?} {keep:?}") };
    drop(p);

    let (_, _, source) = db_run_then_answer("run-answer-discard", false, false);
    let mut s = Scenario::mount(cx, &staged, &source, width, 400.0);
    assert_eq!(shown(&s), ("settled".into(), None, false));
    press(&mut s, run);
    assert_eq!(shown(&s), ("settled".into(), None, true), "Run asks before it drops the edit");
    press(&mut s, discard);
    assert!(s.last("load").is_some(), "Discard and go on did not reload the table");
    assert!(reloaded(&mut s), "the table never came back from Loading: {:?}", shown(&s));
    assert!(!shown(&s).2, "the bar is still up");

    let (id, _, source) = db_run_then_answer("run-answer-keep", false, false);
    let mut s = Scenario::mount(cx, &staged, &source, width, 400.0);
    press(&mut s, run);
    press(&mut s, keep);
    s.settle();
    assert_eq!(shown(&s), ("settled".into(), None, false), "Keep editing leaves the table as it was");
    assert!(s.last("load").is_none(), "Keep editing reloaded the table");
    assert_eq!(yuzora_db::results::get(id).map(|set| yuzora_db::results::lock(&set).edits.len()), Some(1));
}

// Run while a save is on its way: the bar offers to wait or to stop, and both go through the same click path.
#[gpui::test]
fn the_database_table_pane_answers_a_save_in_flight_with_keep_waiting_or_stop_saving(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    let width = 228.0_f32;
    let (_, _, probe) = db_run_then_answer("run-writing-probe", true, true);
    let mut p = Scenario::mount(cx, &staged, &probe, width, 400.0);
    let at = clickables(&mut p, &["run", "stop"], width, 240.0);
    let wait = clickable_only(&mut p, "closed", "stop", width, 240.0);
    let (Some(run), Some(stop), Some(wait)) = (at[0], at[1], wait) else { panic!("{width}px: Run and the bar's answers can't all be pressed: {at:?} {wait:?}") };
    drop(p);

    let (_, saving, source) = db_run_then_answer("run-writing-wait", true, false);
    let mut s = Scenario::mount(cx, &staged, &source, width, 400.0);
    press(&mut s, run);
    assert!(shown(&s).2, "Run asks before it leaves a save");
    press(&mut s, wait);
    s.settle();
    assert!(!shown(&s).2, "Keep waiting leaves the bar up");
    assert!(s.last("stop").is_none() && s.last("load").is_none());
    assert!(!saving.unwrap().is_stopped(), "Keep waiting stopped the save");

    let (_, saving, source) = db_run_then_answer("run-writing-stop", true, false);
    let mut s = Scenario::mount(cx, &staged, &source, width, 400.0);
    press(&mut s, run);
    press(&mut s, stop);
    s.settle();
    assert!(s.last("stop").is_some(), "Stop saving did not stop the save");
    assert!(saving.unwrap().is_stopped(), "Stop saving did not reach the save");
    assert!(!shown(&s).2 && s.last("load").is_none(), "Stop saving reloads nothing and closes the bar");
}

// The sidebar reuses a table pane that is open in the tab: it leaves the pick in shared state ({key, target, seq}), which
// a pane can only see from a frame. The pane must not start the load in that frame: the engine refuses `cx.notify()`
// there, and a load that began before it threw never got its task, so the pane stayed on "Loading…".
const DB_OPEN: &str = "yuzora.db.open";

/// The Database table pane, `note`ing what is felt from outside: the error a frame ended in, what it showed (the
/// connection it is for, whether it is loading, its error, whether the bar asks about edits) and each load it made
/// (`probe` leaves the loads and the bar's answers out, to find where the answers are).
fn db_reuse_source(edited: Option<u64>, probe: bool) -> String {
    let start = edited.map_or_else(String::new, |id| {
        format!(
            r#"
    this.target = {{ connection: "gone-a", database: null, schema: "public", name: "first", kind: "table" }};
    this.state = {{ id: 1, running: false, version: 1, elapsedMs: 0, error: null, cancelled: false,
      results: [{{ id: {id}, statement: "select * from first", columns: 2, rows: 1, edits: 1 }}] }};"#
        )
    });
    format!(
        r#"
import Real from "./mods/yuzora-db-table/main.js";
import {{ note }} from "probe";
const PROBE = {probe};
export default class Scenario extends Real {{
  init(p, cx) {{
    super.init(p, cx);{start}
    if (PROBE) {{
      let confirm = null;
      Object.defineProperty(this, "confirm", {{
        get() {{ return confirm; }},
        set(v) {{ if (v === null) note("closed"); else confirm = v; }},
        configurable: true,
      }});
    }}
  }}
  load(cx, order) {{ note("load", this.target.connection); if (!PROBE) super.load(cx, order); }}
  render(cx) {{
    try {{
      const tree = super.render(cx);
      note("shown", this.target?.connection ?? null, this.state === null ? "loading" : "settled", this.state?.error ?? null, this.confirm !== null);
      return tree;
    }} catch (e) {{
      note("render-error", String(e?.message ?? e));
      throw e;
    }}
  }}
}}
"#
    )
}

fn db_table(connection: &str) -> Value {
    json!({"connection": connection, "database": null, "schema": "public", "name": "next", "kind": "table"})
}

fn db_pick(key: &str, connection: &str, seq: u64) -> Value {
    json!({"key": key, "target": db_table(connection), "seq": seq})
}

/// A pane's own key: the grid and the editors of a pane are kept by it, so no two panes of a test share one.
fn db_key() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!(
        "dbt-reuse-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

fn db_pane_props(key: &str) -> Value {
    json!({"key": key, "connection": "gone-a", "database": null, "schema": "public", "name": "first", "kind": "table"})
}

/// A result of the pane with one edited cell, the way `db_confirm` makes it.
fn db_edited_result(owner: &str) -> u64 {
    use yuzora_db::{
        model::{Cell, Column},
        results,
    };
    let set = results::create(owner, "select * from first");
    let mut r = results::lock(&set);
    r.columns = vec![Column::new("id", "int4"), Column::new("name", "text")];
    r.rows = vec![vec![Cell::text("1"), Cell::text("a")]];
    r.complete = true;
    r.edits.insert((0, 1), Cell::text("x"));
    r.id
}

/// What the pane showed last: `(connection, "loading" | "settled", error, bar up)`.
fn db_now(s: &Scenario) -> (String, String, Option<String>, bool) {
    let n = s.last("shown").expect("the pane drew a frame");
    (
        n[1].as_str().unwrap().to_owned(),
        n[2].as_str().unwrap().to_owned(),
        n[3].as_str().map(str::to_owned),
        n[4].as_bool().unwrap(),
    )
}

fn db_frame_errors(s: &Scenario) -> Vec<String> {
    s.notes
        .borrow()
        .iter()
        .filter(|n| n.first() == Some(&json!("render-error")))
        .map(|n| n[1].as_str().unwrap().to_owned())
        .collect()
}

/// The connection of each load the pane made, in order.
fn db_loads(s: &Scenario) -> Vec<String> {
    s.notes
        .borrow()
        .iter()
        .filter(|n| n.first() == Some(&json!("load")))
        .map(|n| n[1].as_str().unwrap().to_owned())
        .collect()
}

/// Waits for the pane to show what reading `connection` ended in: that connection does not exist, so the table is
/// an error naming it (the read runs on the database runtime's threads and wakes the pane from there).
fn db_settles_on(s: &mut Scenario, connection: &str) -> bool {
    let started = Instant::now();
    while started.elapsed() < std::time::Duration::from_secs(5) {
        s.settle();
        let (shown, state, error, _) = db_now(s);
        if shown == connection
            && state == "settled"
            && error.is_some_and(|e| e.contains(connection))
        {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    false
}

// Bug (acceptance, SQL Server): a table in the sidebar, picked while the tab's table pane shows another, ended in
// "cx.notify() is not allowed during the `render` phase" and left the pane on its old table; picked twice in a row it
// left the pane on "Loading…" for good.
#[gpui::test]
fn the_database_table_pane_follows_the_sidebar_to_another_table(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    let key = db_key();
    let mut s = Scenario::mount_with_props(
        cx,
        &staged,
        &db_reuse_source(None, false),
        db_pane_props(&key),
        320.0,
        400.0,
    );
    assert!(
        db_settles_on(&mut s, "gone-a"),
        "the pane never showed its own table: {:?}",
        db_now(&s)
    );
    for (seq, connection) in [(2, "gone-b"), (3, "gone-c")] {
        s.share(DB_OPEN, db_pick(&key, connection, seq));
        s.tick(50);
        assert_eq!(
            db_frame_errors(&s),
            Vec::<String>::new(),
            "a frame failed when the sidebar picked {connection}"
        );
        assert!(
            db_settles_on(&mut s, connection),
            "the pane never showed {connection}: {:?}",
            db_now(&s)
        );
    }
    s.tick(50);
    assert_eq!(
        db_loads(&s),
        ["gone-a", "gone-b", "gone-c"],
        "each pick loads once, and drawing again loads nothing"
    );
}

// The second click of a double click: the pane the first one opened is still reading its own table when the pick comes.
// The pane ends on the pick, and what the table it left was still reading does not reach it.
#[gpui::test]
fn the_database_table_pane_follows_a_pick_that_comes_while_it_is_still_loading(
    cx: &mut TestAppContext,
) {
    cx.executor().allow_parking();
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    let key = db_key();
    let mut s = Scenario::mount_with_props(
        cx,
        &staged,
        &db_reuse_source(None, false),
        db_pane_props(&key),
        320.0,
        400.0,
    );
    s.share(DB_OPEN, db_pick(&key, "gone-b", 2));
    s.tick(50);
    assert_eq!(
        db_frame_errors(&s),
        Vec::<String>::new(),
        "a frame failed when the pick came while the pane was loading"
    );
    assert!(
        db_settles_on(&mut s, "gone-b"),
        "the pane never showed the pick: {:?}",
        db_now(&s)
    );
    std::thread::sleep(std::time::Duration::from_millis(150));
    s.tick(50);
    let (shown, _, error, _) = db_now(&s);
    assert!(
        shown == "gone-b" && error.is_some_and(|e| e.contains("gone-b")),
        "the first table's read reached the pane after the pick"
    );
    assert_eq!(db_loads(&s), ["gone-a", "gone-b"]);
}

// Two picks, each seen by a frame, before the pane gets to the first: the pane goes to the second, and the first is
// never read.
#[gpui::test]
fn the_database_table_pane_follows_the_last_of_two_quick_picks(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    let key = db_key();
    let mut s = Scenario::mount_with_props(
        cx,
        &staged,
        &db_reuse_source(None, false),
        db_pane_props(&key),
        320.0,
        400.0,
    );
    assert!(db_settles_on(&mut s, "gone-a"), "{:?}", db_now(&s));
    s.put(DB_OPEN, db_pick(&key, "gone-b", 2));
    s.frame();
    s.put(DB_OPEN, db_pick(&key, "gone-c", 3));
    s.frame();
    s.tick(50);
    assert_eq!(db_frame_errors(&s), Vec::<String>::new());
    assert!(
        db_settles_on(&mut s, "gone-c"),
        "the pane did not end on the last pick: {:?}",
        db_now(&s)
    );
    assert_eq!(
        db_loads(&s),
        ["gone-a", "gone-c"],
        "the first pick was read though the second had come"
    );
}

// A pick over a result with an unwritten edit asks first, in the frame after the pick, and changes nothing until it is
// answered: Keep editing leaves the table as it was, Discard and go on reads the picked one.
#[gpui::test]
fn the_database_table_pane_asks_before_the_sidebar_replaces_unwritten_edits(
    cx: &mut TestAppContext,
) {
    cx.executor().allow_parking();
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    let width = 228.0_f32;
    let (probe, discard_key, keep_key) = (db_key(), db_key(), db_key());
    let mut p = Scenario::mount_with_props(
        cx,
        &staged,
        &db_reuse_source(Some(db_edited_result(&probe)), true),
        json!({"key": probe}),
        width,
        400.0,
    );
    p.share(DB_OPEN, db_pick(&probe, "gone-b", 2));
    p.tick(50);
    let at = clickables(&mut p, &["load"], width, 240.0);
    let keep = clickable_only(&mut p, "closed", "load", width, 240.0);
    let (Some(discard), Some(keep)) = (at[0], keep) else {
        panic!("{width}px: the bar's answers can't both be pressed: {at:?} {keep:?}")
    };
    drop(p);

    let id = db_edited_result(&discard_key);
    let mut s = Scenario::mount_with_props(
        cx,
        &staged,
        &db_reuse_source(Some(id), false),
        json!({"key": discard_key}),
        width,
        400.0,
    );
    assert_eq!(db_now(&s), ("gone-a".into(), "settled".into(), None, false));
    s.share(DB_OPEN, db_pick(&discard_key, "gone-b", 2));
    s.tick(50);
    assert_eq!(
        db_frame_errors(&s),
        Vec::<String>::new(),
        "a frame failed when the sidebar picked over an edit"
    );
    assert_eq!(
        db_now(&s),
        ("gone-a".into(), "settled".into(), None, true),
        "the bar asks and the table stays"
    );
    assert!(
        db_loads(&s).is_empty(),
        "the pick was read before it was answered"
    );
    press(&mut s, discard);
    assert!(
        db_settles_on(&mut s, "gone-b"),
        "Discard and go on did not read the picked table: {:?}",
        db_now(&s)
    );
    assert_eq!(db_loads(&s), ["gone-b"]);

    let id = db_edited_result(&keep_key);
    let mut s = Scenario::mount_with_props(
        cx,
        &staged,
        &db_reuse_source(Some(id), false),
        json!({"key": keep_key}),
        width,
        400.0,
    );
    s.share(DB_OPEN, db_pick(&keep_key, "gone-b", 2));
    s.tick(50);
    press(&mut s, keep);
    s.tick(50);
    assert_eq!(
        db_now(&s),
        ("gone-a".into(), "settled".into(), None, false),
        "Keep editing leaves the table as it was"
    );
    assert!(
        db_loads(&s).is_empty(),
        "Keep editing read the picked table"
    );
    assert_eq!(
        yuzora_db::results::get(id).map(|set| yuzora_db::results::lock(&set).edits.len()),
        Some(1)
    );
}

// Run in the SQL tab while the pane's job is still going. A read of the table can be stuck behind a transaction the
// SQL tab left open (BEGIN; UPDATE …): the Run that would end it did nothing, and nothing said why.

/// The Database table pane on its SQL tab with a job going that never reports (`running`: `"table"` is its read of
/// the table, `"sql"` a statement of the person's), `COMMIT` in the editor, noting what it shows (the tab, whether a
/// job goes, its error, whether the bar asks about edits), the SQL tab's hint, and every job it watches and Stop.
/// `finder`: Run only notes that it was pressed, so looking for it (a click on every spot) starts nothing.
fn db_busy_source(running: &str, edited: Option<u64>, finder: bool) -> String {
    let run_body = if finder { "" } else { "super.run(cx);" };
    let results = edited.map_or_else(
        || "[]".to_owned(),
        |id| {
            format!(
                r#"[{{ id: {id}, statement: "select * from first", columns: 2, rows: 1, edits: 1 }}]"#
            )
        },
    );
    format!(
        r#"
import Real from "./mods/yuzora-db-table/main.js";
import {{ note }} from "probe";
export default class Scenario extends Real {{
  init(p, cx) {{
    super.init(p, cx);
    this.target = {{ connection: "gone-a", database: null, schema: "public", name: "first", kind: "table" }};
    this.tab = "sql";
    this.sql = "COMMIT";
    this.jobId = 41;
    this.jobKind = "{running}";
    this.state = {{ id: 41, running: true, version: 1, elapsedMs: 0, error: null, cancelled: false, results: {results} }};
  }}
  watch(cx, id, kind) {{ note("watch", kind ?? null); super.watch(cx, id, kind); }}
  run(cx) {{ note("run"); {run_body} }}
  stop() {{ note("stop"); }}
  sqlHint() {{ const hint = super.sqlHint?.() ?? null; note("hint", hint); return hint; }}
  render(cx) {{
    try {{
      const tree = super.render(cx);
      const s = this.state;
      note("shown", this.tab, s === null ? "loading" : s.running ? "running" : "settled", s?.error ?? null, this.confirm !== null);
      return tree;
    }} catch (e) {{
      note("render-error", String(e?.message ?? e));
      throw e;
    }}
  }}
}}
"#
    )
}

/// What the pane showed last: `(tab, "loading" | "running" | "settled", error, bar up)`.
fn db_busy_now(s: &Scenario) -> (String, String, Option<String>, bool) {
    let n = s.last("shown").expect("the pane drew a frame");
    (
        n[1].as_str().unwrap().to_owned(),
        n[2].as_str().unwrap().to_owned(),
        n[3].as_str().map(str::to_owned),
        n[4].as_bool().unwrap(),
    )
}

/// The jobs the pane watched, by kind, in order.
fn db_watched(s: &Scenario) -> Vec<Value> {
    s.notes
        .borrow()
        .iter()
        .filter(|n| n.first() == Some(&json!("watch")))
        .map(|n| n[1].clone())
        .collect()
}

/// Where Run is, found on a pane of its own: finding a button means clicking everywhere, and Run starts the SQL.
fn db_find_run(
    cx: &mut TestAppContext,
    staged: &Staged,
    running: &str,
    edited: Option<u64>,
    width: f32,
) -> Option<(f32, f32, f32, f32)> {
    let mut finder = Scenario::mount_with_props(
        cx,
        staged,
        &db_busy_source(running, edited, true),
        json!({"key": db_key()}),
        width,
        400.0,
    );
    clickable(&mut finder, "run", width, 100.0)
}

fn db_hint(s: &Scenario) -> String {
    s.last("hint")
        .and_then(|n| n[1].as_str().map(str::to_owned))
        .unwrap_or_default()
}

// The way out of a stuck table: Run on the SQL tab ends the read that waits and runs the COMMIT.
#[gpui::test]
fn the_database_table_pane_runs_the_sql_tab_over_a_table_read_that_is_still_going(
    cx: &mut TestAppContext,
) {
    cx.executor().allow_parking();
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    let width = 320.0_f32;
    let mut s = Scenario::mount_with_props(
        cx,
        &staged,
        &db_busy_source("table", None, false),
        json!({"key": db_key()}),
        width,
        400.0,
    );
    assert_eq!(db_busy_now(&s).1, "running");
    let hint = db_hint(&s);
    let run = db_find_run(cx, &staged, "table", None, width)
        .expect("Run can't be pressed on the SQL tab while the table is being read");
    press(&mut s, run);
    let started = Instant::now();
    while started.elapsed() < std::time::Duration::from_secs(5) {
        s.settle();
        if db_busy_now(&s).1 == "settled" {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    let (tab, phase, error, _) = db_busy_now(&s);
    assert_eq!(
        (tab.as_str(), phase.as_str()),
        ("data", "settled"),
        "the SQL did not run"
    );
    assert!(
        error.is_some_and(|e| e.contains("gone-a")),
        "what showed is not the SQL's answer"
    );
    assert_eq!(db_watched(&s), [json!("sql")]);
    assert!(
        s.last("stop").is_none(),
        "Run asked the person to Stop first"
    );
    assert_eq!(
        hint, "sql_over_read",
        "the SQL tab does not say what Run does to the read"
    );
}

// A statement of the person's own is not stopped by another Run: the toolbar offers Stop, and the SQL tab says so.
#[gpui::test]
fn the_database_table_pane_says_why_run_waits_for_a_statement_that_is_still_going(
    cx: &mut TestAppContext,
) {
    cx.executor().allow_parking();
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    let width = 320.0_f32;
    let mut s = Scenario::mount_with_props(
        cx,
        &staged,
        &db_busy_source("sql", None, false),
        json!({"key": db_key()}),
        width,
        400.0,
    );
    assert!(
        db_hint(&s) == "sql_busy",
        "the SQL tab does not say why Run waits: {:?}",
        db_hint(&s)
    );
    assert!(
        clickable(&mut s, "run", width, 100.0).is_none(),
        "Run is offered while a statement goes"
    );
    let stop = clickable(&mut s, "stop", width, 100.0).expect("Stop can't be pressed");
    press(&mut s, stop);
    assert!(s.last("stop").is_some());
    assert!(db_watched(&s).is_empty());
}

// Edits being written when Run is pressed: the bar offers to wait or to stop saving, and Run neither stops the read
// nor the save, nor starts the SQL.
#[gpui::test]
fn the_database_table_pane_does_not_run_the_sql_tab_over_a_save_in_flight(cx: &mut TestAppContext) {
    use yuzora_db::{
        model::{Cell, Column},
        results::{self, WriteState, WriteStop},
    };
    cx.executor().allow_parking();
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    let width = 320.0_f32;
    let key = db_key();
    let set = results::create(&key, "select * from first");
    let saving = WriteStop::new();
    let id = {
        let mut r = results::lock(&set);
        r.columns = vec![Column::new("id", "int4"), Column::new("name", "text")];
        r.rows = vec![vec![Cell::text("1"), Cell::text("a")]];
        r.complete = true;
        r.edits.insert((0, 1), Cell::text("x"));
        r.write = WriteState::Writing(saving.clone());
        r.id
    };
    let mut s = Scenario::mount_with_props(
        cx,
        &staged,
        &db_busy_source("table", Some(id), false),
        json!({"key": key}),
        width,
        400.0,
    );
    let run = db_find_run(cx, &staged, "table", Some(id), width)
        .expect("Run can't be pressed on the SQL tab while the table is being read");
    press(&mut s, run);
    s.tick(50);
    assert_eq!(
        db_busy_now(&s),
        ("sql".into(), "running".into(), None, true),
        "Run asks about the save and leaves the read"
    );
    assert!(db_watched(&s).is_empty(), "the SQL was started");
    assert!(s.last("stop").is_none());
    assert!(!saving.is_stopped(), "Run stopped the save");
    assert_eq!(
        results::get(id).map(|set| results::lock(&set).edits.len()),
        Some(1)
    );
}

/// `db_busy_source` with nothing typed in the SQL editor.
fn db_empty_sql_source(running: &str, finder: bool) -> String {
    let source = db_busy_source(running, None, finder);
    let typed = r#"this.sql = "COMMIT";"#;
    assert!(source.contains(typed));
    source.replace(typed, r#"this.sql = "";"#)
}

// The editor is empty while the table is read: Run has nothing to run and does nothing, so Stop is what lets the
// person out of the read. The toolbar can't tell what is typed (typing does not redraw it), so Stop stays beside Run.
#[gpui::test]
fn the_database_table_pane_offers_stop_on_the_sql_tab_while_the_table_is_read(
    cx: &mut TestAppContext,
) {
    cx.executor().allow_parking();
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    let width = 320.0_f32;
    let mut finder = Scenario::mount_with_props(
        cx,
        &staged,
        &db_empty_sql_source("table", true),
        json!({"key": db_key()}),
        width,
        400.0,
    );
    let stop = clickable(&mut finder, "stop", width, 100.0)
        .expect("Stop can't be pressed on the SQL tab while the table is read");
    let run = clickable(&mut finder, "run", width, 100.0).expect("Run can't be pressed");
    let mut s = Scenario::mount_with_props(
        cx,
        &staged,
        &db_empty_sql_source("table", false),
        json!({"key": db_key()}),
        width,
        400.0,
    );
    press(&mut s, run);
    s.tick(50);
    assert!(s.last("run").is_some(), "Run was not pressed");
    assert!(db_watched(&s).is_empty(), "Run started something");
    assert!(s.last("stop").is_none());
    assert_eq!(db_busy_now(&s).1, "running", "Run ended the read");
    press(&mut s, stop);
    assert!(s.last("stop").is_some(), "Stop did not stop the read");
}

// Why the SQL tab keeps Stop beside Run instead of showing one for an empty editor and the other for a typed one:
// what is typed does not draw the pane's JS again, so a toolbar that waited for it would show what was true before.
// Run (⌘↵) is how the text typed is read back here: outside a script call nothing can ask the editor.
#[gpui::test]
fn the_database_table_pane_is_not_drawn_again_by_typing_in_its_sql_editor(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    let source = db_empty_sql_source("table", true)
        .replace(
            r#"import { note } from "probe";"#,
            r#"import { note } from "probe"; import { editorText } from "yuzora:db";"#,
        )
        .replace(
            r#"stop() { note("stop"); }"#,
            r#"stop() { note("stop"); } runSql(cx) { note("typed", editorText(this.key + ":sql")?.text ?? null); }"#,
        );
    assert!(source.contains("typed"));
    let mut s = Scenario::mount_with_props(cx, &staged, &source, json!({"key": db_key()}), 320.0, 400.0);
    let drawn = |s: &Scenario| {
        s.notes
            .borrow()
            .iter()
            .filter(|n| n.first() == Some(&json!("shown")))
            .count()
    };
    let idle = drawn(&s);
    s.settle();
    assert_eq!(drawn(&s), idle, "a window frame draws the pane's JS again");
    s.click(100.0, 200.0);
    let before = drawn(&s);
    s.visual.simulate_input("select 1");
    s.settle();
    assert_eq!(drawn(&s), before, "typing draws the pane's JS again");
    // The shortcut a person presses on this system: the hint says "⌘↵ / Ctrl+Enter".
    s.visual.simulate_keystrokes(if cfg!(target_os = "macos") { "cmd-enter" } else { "ctrl-enter" });
    s.settle();
    assert_eq!(
        s.last("typed").map(|n| n[1].clone()),
        Some(json!("select 1")),
        "nothing typed reached the editor"
    );
}

// The dock leaves a table pane 110 to 230 px: Stop and Run both stay in it on the SQL tab while the table is read.
#[gpui::test]
fn the_database_table_panes_stop_and_run_stay_inside_a_narrow_pane_while_the_table_is_read(
    cx: &mut TestAppContext,
) {
    cx.executor().allow_parking();
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    for width in [110.0_f32, 150.0, 240.0] {
        let mut s = Scenario::mount_with_props(
            cx,
            &staged,
            &db_empty_sql_source("table", true),
            json!({"key": db_key()}),
            width,
            400.0,
        );
        let boxes = clickables(&mut s, &["stop", "run"], width, 160.0);
        answers_inside(width, &boxes, &["stop", "run"]);
    }
}

#[gpui::test]
fn status_bar_counts_agents_in_the_singular_and_the_plural(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let staged = Staged::new();
    let agent = |n: u32| json!({"address":format!("t{n}"),"pane":format!("p{n}"),"space":"s1","space_name":"Local","tab":"tab1","tab_index":1,"tab_name":"Build","status":"blocked","app":"pi","program":null,"title":"Build","seq":n,"focused":n==1});

    let mut one = fixture(true, props(), updates("current", "current"));
    one.insert("agents".into(), json!([agent(1)]));
    let tree = describe_with_values(cx, &staged, "mods/workspace-status", one, None).unwrap();
    assert!(tree.contains("1 agent") && !tree.contains("1 agents"), "one agent is singular: {tree}");
    assert!(tree.contains("1 needs you"), "one blocked agent needs you: {tree}");

    let mut two = fixture(true, props(), updates("current", "current"));
    two.insert("agents".into(), json!([agent(1), agent(2)]));
    let tree = describe_with_values(cx, &staged, "mods/workspace-status", two, None).unwrap();
    assert!(tree.contains("2 agents"), "two agents are plural: {tree}");
    assert!(tree.contains("2 need you") && !tree.contains("2 needs you"), "two blocked agents need you: {tree}");
}
