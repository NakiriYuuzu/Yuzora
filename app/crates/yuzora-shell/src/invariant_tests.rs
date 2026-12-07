//! Invariants of the workspace sidebar's model and the Space badges
//! (docs/beta2/research/invariants-models.md, "shell"): the declared shape of
//! what `workspace()` returns, the agent orders and counts, folding, scopes,
//! and the colors `spaceBadges()` keeps.

use crate::{DECLARATIONS, badges, workspace};
use proptest::prelude::*;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

/// A small deterministic generator: proptest picks the seed and counts the cases.
struct Gen(u64);

impl Gen {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn pick<T: Clone>(&mut self, xs: &[T]) -> T {
        xs[self.below(xs.len())].clone()
    }
    fn coin(&mut self) -> bool {
        self.next() & 1 == 1
    }
}

/// Herdr's lists as `workspace()` takes them, with what can go wrong in them:
/// agents of a Space that is gone or of a pane that isn't listed, empty
/// machine names and branches, Spaces with no tabs, machines away.
/// `empty_cwd`: panes may report an empty cwd too.
fn world(seed: u64, empty_cwd: bool) -> Value {
    let mut g = Gen(seed | 1);
    let statuses = [Value::Null, json!("working"), json!("blocked"), json!("done"), json!("idle"), json!("error")];
    let machines = [Value::Null, json!(""), json!("lab"), json!("box")];
    let mut cwds = vec![Value::Null, json!("/r/a"), json!("/r/b"), json!("/r/a/"), json!("C:\\w\\c")];
    if empty_cwd {
        cwds.push(json!(""));
    }
    let branches = [Value::Null, json!(""), json!("main"), json!("feat")];
    let (mut spaces, mut panes, mut pane_ids) = (Vec::new(), Vec::new(), vec!["ghost".to_owned()]);
    for i in 0..g.below(5) {
        let tabs: Vec<Value> = (0..g.below(3)).map(|k| json!({ "id": format!("s{i}t{k}") })).collect();
        for t in &tabs {
            for _ in 0..g.below(3) {
                let id = format!("p{}", pane_ids.len());
                pane_ids.push(id.clone());
                panes.push(json!({ "pane": id, "tab": t["id"], "terminal": null, "cwd": g.pick(&cwds), "branch": g.pick(&branches) }));
            }
        }
        let (name, machine, active, status, branch) = (g.pick(&["yuzora", "~", "", "2fa"]), g.pick(&machines), g.coin(), g.pick(&statuses), g.pick(&branches));
        spaces.push(json!({ "id": format!("s{i}"), "name": name, "machine": machine, "active": active, "status": status, "folder": format!("/r/s{i}"), "branch": branch, "tabs": tabs }));
    }
    let space_ids: Vec<String> = spaces.iter().map(|s| s["id"].as_str().unwrap().to_owned()).chain(["gone".to_owned()]).collect();
    let agents: Vec<Value> = (0..g.below(7))
        .map(|i| {
            let address = if g.coin() { format!("a{i}") } else { format!("lab/a{i}") };
            let (pane, space, status) = (g.pick(&pane_ids), g.pick(&space_ids), g.pick(&statuses));
            let app = g.pick(&[Value::Null, json!("claude-code"), json!("pi")]);
            let program = json!({ "key": g.pick(&["claude", "codex", "shell", "pi"]), "name": g.pick(&["Claude", "", "x"]), "icon": null, "tint": g.coin() });
            let (title, seq, focused, pinned) = (g.pick(&["", "t"]), g.below(4) as f64, g.coin(), g.coin());
            json!({ "address": address, "pane": pane, "space": space, "space_name": "x", "tab": "t", "status": status, "app": app, "program": program, "title": title, "seq": seq, "focused": focused, "pinned": pinned })
        })
        .collect();
    let layouts = [Value::Null, json!("ready"), json!("loading"), json!("unavailable")];
    let mut machine_docs = Vec::new();
    for name in [Value::Null, json!("lab")] {
        if g.coin() {
            machine_docs.push(json!({ "name": name, "layout": g.pick(&layouts) }));
        }
    }
    let states = [Value::Null, json!("connected"), json!("disconnected"), json!("connecting"), json!("online"), json!("starting")];
    let mut hosts = Vec::new();
    for name in ["lab", "box"] {
        if g.coin() {
            hosts.push(json!({ "name": name, "state": g.pick(&states), "temporary": g.below(4) == 0 }));
        }
    }
    let mut colors = Map::new();
    for id in &space_ids {
        if g.coin() {
            colors.insert(id.clone(), g.pick(&[json!("#a"), json!("#b"), json!("#c"), json!(5)]));
        }
    }
    let mut w = json!({ "spaces": spaces, "panes": panes, "agents": agents, "machines": machine_docs, "hosts": hosts, "colors": colors });
    match g.below(6) {
        0 => {}
        1 => w["scope"] = Value::Null,
        2 => w["scope"] = json!(""),
        3 => w["scope"] = json!("lab"),
        4 => w["scope"] = json!("box"),
        _ => w["scope"] = json!("gone"),
    }
    w
}

fn build(w: &Value) -> Value {
    workspace::build(&serde_json::from_value(w.clone()).unwrap(), &palette())
}

fn palette() -> Vec<String> {
    ["#a", "#b", "#c"].map(String::from).to_vec()
}

/// The members of the TypeScript object type whose `{` is the first at or after `at`.
fn declared_fields(anchor: &str) -> BTreeSet<String> {
    let mut text = DECLARATIONS.to_owned();
    while let Some(s) = text.find("/*") {
        let e = text[s..].find("*/").map_or(text.len(), |e| s + e + 2);
        text.replace_range(s..e, "");
    }
    let at = text.find(anchor).unwrap_or_else(|| panic!("{anchor} is declared"));
    let open = at + text[at..].find('{').unwrap();
    let (mut depth, mut expect, mut out) = (0, false, BTreeSet::new());
    let mut it = text[open..].char_indices().peekable();
    while let Some((_, c)) = it.next() {
        match c {
            '{' | '(' | '<' | '[' => {
                depth += 1;
                expect = depth == 1;
            }
            '}' | ')' | '>' | ']' => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            ';' if depth == 1 => expect = true,
            c if expect && depth == 1 && (c.is_ascii_alphabetic() || c == '_') => {
                let mut name = c.to_string();
                while let Some(&(_, d)) = it.peek().filter(|(_, d)| d.is_ascii_alphanumeric() || *d == '_') {
                    name.push(d);
                    it.next();
                }
                while it.peek().is_some_and(|(_, d)| d.is_whitespace()) {
                    it.next();
                }
                if it.peek().is_some_and(|(_, d)| *d == ':' || *d == '?') {
                    out.insert(name);
                }
                expect = false;
            }
            _ => {}
        }
    }
    out
}

fn keys(v: &Value) -> BTreeSet<String> {
    v.as_object().unwrap().keys().cloned().collect()
}

fn rank(status: &str) -> u8 {
    match status {
        "blocked" => 4,
        "done" => 3,
        "working" => 2,
        "idle" => 1,
        _ => 0,
    }
}

fn status_of(a: &Value) -> &'static str {
    workspace::status_word(a["status"].as_str())
}

/// Everything `build` promises about one world.
fn check_world(w: &Value, ids_unique: bool) {
    let tree = build(w);
    // The shape is the declared one: every row, agent, scope and count.
    assert_eq!(keys(&tree), declared_fields("export interface WorkspaceTree"));
    let agent_fields = declared_fields("export interface WorkspaceAgent");
    for row in tree["rows"].as_array().unwrap() {
        let kind = row["kind"].as_str().unwrap();
        let declared = if kind == "agent" { agent_fields.clone() } else { declared_fields(&format!("{{ kind: \"{kind}\"")) };
        assert_eq!(keys(row), declared, "{kind} row");
        if let Some(led) = row.get("led") {
            assert!(["on", "busy", "off"].contains(&led.as_str().unwrap()));
        }
    }
    for a in tree["agents"].as_array().unwrap().iter().chain(tree["attention"].as_array().unwrap()) {
        assert_eq!(keys(a), agent_fields);
        assert!(["working", "blocked", "done", "idle", "unknown"].contains(&a["status"].as_str().unwrap()));
        assert!(a["brand"].is_null() || ["claude", "codex", "pi", "gemini"].contains(&a["brand"].as_str().unwrap()));
        assert_eq!(a["machine"].as_str(), a["address"].as_str().unwrap().split_once('/').map(|(m, _)| m));
    }
    let scope_fields = declared_fields("scopes:");
    for s in tree["scopes"].as_array().unwrap() {
        assert_eq!(keys(s), scope_fields);
    }
    assert_eq!(keys(&tree["counts"]), declared_fields("counts:"));
    assert_eq!(keys(&tree["total"]), declared_fields("total:"));

    // The scope in effect: what was asked, or every machine when it names one gone or off.
    let asked = w.get("scope").and_then(Value::as_str);
    match (asked, tree["scope"].as_str()) {
        (None, got) => assert_eq!(got, None),
        (Some(""), got) => assert_eq!(got, Some("")),
        (Some(_), None) => {}
        (Some(m), Some(got)) => {
            assert_eq!(got, m);
            assert!(tree["scopes"].as_array().unwrap().iter().any(|s| s["machine"] == m && s["led"] != "off"));
        }
    }
    let effective: Option<Option<String>> = tree["scope"].as_str().map(|s| Some(s.to_owned()).filter(|s| !s.is_empty()));
    let machine_of = |space: &str| {
        w["spaces"].as_array().unwrap().iter().find(|s| s["id"] == space).map(|s| s["machine"].as_str().filter(|m| !m.is_empty()).map(str::to_owned))
    };
    let agents = w["agents"].as_array().unwrap();
    let known: Vec<&Value> = agents.iter().filter(|a| machine_of(a["space"].as_str().unwrap()).is_some()).collect();
    let scoped: Vec<&Value> = known.iter().copied().filter(|a| effective.as_ref().is_none_or(|m| machine_of(a["space"].as_str().unwrap()).as_ref() == Some(m))).collect();

    // The Agents tab: the scoped agents, most urgent first, otherwise in Herdr's order.
    let mut flat = scoped.clone();
    flat.sort_by_key(|a| std::cmp::Reverse(rank(status_of(a))));
    let flat: Vec<&Value> = flat.iter().map(|a| &a["address"]).collect();
    assert_eq!(tree["flat_order"].as_array().unwrap().iter().collect::<Vec<_>>(), flat);
    // The tree's order holds the same agents, each once.
    let order: Vec<&Value> = tree["order"].as_array().unwrap().iter().collect();
    assert_eq!(order.len(), flat.len());
    let set = |l: &[&Value]| l.iter().map(|v| v.to_string()).collect::<BTreeSet<_>>();
    assert_eq!(set(&order), set(&flat));
    // Attention: the blocked and the done among them, blocked first, the latest first.
    let attention = tree["attention"].as_array().unwrap();
    assert_eq!(attention.len(), scoped.iter().filter(|a| matches!(status_of(a), "blocked" | "done")).count());
    for pair in attention.windows(2) {
        let (x, y) = (rank(pair[0]["status"].as_str().unwrap()), rank(pair[1]["status"].as_str().unwrap()));
        let seq = |v: &Value| agents.iter().find(|a| a["address"] == v["address"]).unwrap()["seq"].as_f64().unwrap();
        assert!(x > y || (x == y && seq(&pair[0]) >= seq(&pair[1])), "{attention:?}");
    }
    // Counts: per machine they add up to the totals; in scope they count what's shown.
    let scopes = tree["scopes"].as_array().unwrap();
    let sum = |k: &str| scopes.iter().map(|s| s[k].as_u64().unwrap()).sum::<u64>();
    assert_eq!(sum("spaces"), tree["total"]["spaces"].as_u64().unwrap());
    assert_eq!(sum("agents"), known.len() as u64);
    assert_eq!(sum("blocked"), known.iter().filter(|a| status_of(a) == "blocked").count() as u64);
    assert_eq!(tree["total"]["agents"].as_u64().unwrap(), agents.len() as u64);
    assert_eq!(tree["counts"]["agents"].as_u64().unwrap(), scoped.len() as u64);
    assert_eq!(tree["scopes"][0]["machine"], Value::Null, "this computer comes first");
    // Rows: this computer first; every Space under its machine's row.
    let rows = tree["rows"].as_array().unwrap();
    assert!(effective.as_ref().is_some_and(|m| m.is_some()) || rows[0]["id"] == "m:");
    let mut machine = None;
    for row in rows {
        match row["kind"].as_str().unwrap() {
            "machine" => machine = Some(row["machine"].clone()),
            "space" => assert_eq!(Some(&row["machine"]), machine.as_ref()),
            "agent" => assert!(order.contains(&&row["address"])),
            _ => {}
        }
    }
    if ids_unique {
        let ids: Vec<&Value> = rows.iter().map(|r| &r["id"]).collect();
        assert_eq!(ids.iter().map(|v| v.to_string()).collect::<BTreeSet<_>>().len(), ids.len(), "row ids are unique: {ids:?}");
    }
}

/// What folding may change: which rows are drawn, never the orders, counts or scopes.
fn check_folding(w: &Value, seed: u64) {
    let open = build(w);
    let mut g = Gen(seed.rotate_left(17) | 1);
    let mut ids: Vec<Value> = open["rows"].as_array().unwrap().iter().map(|r| r["id"].clone()).collect();
    ids.extend([json!("m:"), json!("m:lab"), json!("m:box"), json!("s:gone")]);
    let folded: Vec<Value> = ids.into_iter().filter(|_| g.coin()).collect();
    let mut w = w.clone();
    w["folded"] = json!(folded);
    let shut = build(&w);
    for k in ["order", "flat_order", "attention", "agents", "counts", "total", "scopes", "scope"] {
        assert_eq!(open[k], shut[k], "{k} doesn't depend on folding");
    }
    let drawn = |t: &Value| t["rows"].as_array().unwrap().iter().map(|r| r["id"].to_string()).collect::<BTreeSet<_>>();
    assert!(drawn(&shut).is_subset(&drawn(&open)), "folding only hides");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    #[test]
    fn the_model_keeps_its_contract(seed in any::<u64>()) {
        let w = world(seed, false);
        check_world(&w, true);
        check_folding(&w, seed);
    }

    /// With empty cwds about, everything but unique row ids still holds.
    #[test]
    fn the_model_keeps_its_contract_with_empty_cwds(seed in any::<u64>()) {
        let w = world(seed, true);
        check_world(&w, false);
        check_folding(&w, seed);
    }

    /// The initial is the first letter or digit, upper case; marks only when there's nothing else.
    #[test]
    fn an_initial_is_the_first_letter_upper_case(name in "[ .~_a-zA-Z0-9中ßé]{0,6}") {
        let i = badges::initial(&name);
        prop_assert!(!i.is_empty());
        match name.chars().find(|c| c.is_alphanumeric()) {
            Some(c) => prop_assert_eq!(i, c.to_uppercase().collect::<String>()),
            None => prop_assert_eq!(i, name.chars().find(|c| !c.is_whitespace()).map_or("?".to_owned(), String::from)),
        }
    }
}

/// Counterexample: two worktree rows share an id when one agent's pane is
/// unknown (no cwd) and another's reports an empty cwd: both are
/// `w:<space>\u{1f}\u{1f}`, so folding one folds the other.
#[test]
#[ignore = "counterexample: worktree row ids collide for an unknown pane and a pane with an empty cwd"]
fn worktree_ids_stay_unique_when_a_cwd_is_empty() {
    let w = json!({
        "spaces": [{ "id": "s1", "name": "x", "tabs": [{ "id": "t1" }] }],
        "panes": [{ "pane": "p1", "tab": "t1", "cwd": "" }],
        "agents": [{ "address": "a1", "pane": "gone", "space": "s1" }, { "address": "a2", "pane": "p1", "space": "s1" }]
    });
    let tree = build(&w);
    let ids: Vec<String> = tree["rows"].as_array().unwrap().iter().map(|r| r["id"].to_string()).collect();
    assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), ids.len(), "{ids:?}");
}

/// Bounded proof of what `spaceBadges` keeps: every list of distinct Space
/// ids drawn from {a, b, c} (16 lists, every order) x every kept map over
/// {a, b, c, gone} whose entries are absent, one of three colors or not a
/// string (5^4 = 625) x three palettes (none, three colors, one repeated):
/// 30,000 cases.
#[test]
fn badges_keep_colors_exhaustively() {
    let lists: Vec<Vec<&str>> = {
        let mut out = vec![vec![]];
        for x in ["a", "b", "c"] {
            out.push(vec![x]);
            for y in ["a", "b", "c"].into_iter().filter(|y| *y != x) {
                out.push(vec![x, y]);
                for z in ["a", "b", "c"].into_iter().filter(|z| *z != x && *z != y) {
                    out.push(vec![x, y, z]);
                }
            }
        }
        out
    };
    assert_eq!(lists.len(), 16);
    let palettes: [Vec<String>; 3] = [vec![], palette(), ["#a", "#a", "#b"].map(String::from).to_vec()];
    let values = [None, Some(json!("#a")), Some(json!("#b")), Some(json!("#c")), Some(json!(7))];
    let mut cases = 0;
    for code in 0..625 {
        let mut kept = Map::new();
        for (i, id) in ["a", "b", "c", "gone"].into_iter().enumerate() {
            if let Some(v) = &values[code / 5usize.pow(i as u32) % 5] {
                kept.insert(id.to_owned(), v.clone());
            }
        }
        let kept = Value::Object(kept);
        for list in &lists {
            let spaces: Vec<(String, String)> = list.iter().map(|id| ((*id).to_owned(), format!("{id}-name"))).collect();
            for p in &palettes {
                let (out, new_kept, changed) = badges::badges(&spaces, &kept, p);
                // One badge per Space shown.
                assert_eq!(out.keys().cloned().collect::<BTreeSet<_>>(), list.iter().map(|s| (*s).to_owned()).collect());
                // A kept color is kept: for the Spaces shown and the ones away.
                for (id, v) in kept.as_object().unwrap() {
                    if v.is_string() {
                        assert_eq!(&new_kept[id], v);
                        if let Some(b) = out.get(id) {
                            assert_eq!(&b["color"], v);
                        }
                    }
                }
                // Changed exactly when a Space shown had no color and the palette has one to give.
                let missing = list.iter().any(|id| !kept.get(*id).is_some_and(Value::is_string));
                assert_eq!(changed, missing && !p.is_empty());
                // Written back, nothing changes any more.
                let (again, _, changed_again) = badges::badges(&spaces, &Value::Object(new_kept.clone()), p);
                assert_eq!(again, out);
                assert!(!changed_again);
                cases += 1;
            }
        }
    }
    assert_eq!(cases, 30_000);
}

/// From nothing kept, n Spaces over a palette of k distinct colors use each
/// color floor(n/k) or ceil(n/k) times (n <= 12, k <= 6: 72 cases).
#[test]
fn fresh_colors_are_spread_evenly() {
    for k in 1..=6 {
        let p: Vec<String> = (0..k).map(|i| format!("#{i}")).collect();
        for n in 1..=12 {
            let spaces: Vec<(String, String)> = (0..n).map(|i| (format!("s{i}"), "x".to_owned())).collect();
            let (out, _, _) = badges::badges(&spaces, &Value::Null, &p);
            let uses: Vec<usize> = p.iter().map(|c| out.values().filter(|b| b["color"] == c.as_str()).count()).collect();
            assert!(uses.iter().max().unwrap() - uses.iter().min().unwrap() <= 1, "{uses:?}");
        }
    }
}
