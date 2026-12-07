//! Invariants of yuzora-core's models (docs/beta2/research/invariants-models.md,
//! "core"): the strings' substitution, the beta.1 import's run-once record,
//! and beta.1's DB password accounts.

use crate::i18n::Catalog;
use crate::migrate::{Beta1, Imported, Importer, MemoryLegacy, STATE_FILE, Section, Status, db_account, run};
use crate::secrets::MemoryStore;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

/// Catalog::t as it was first written: each variable replaced in turn over
/// the whole text. The reference for values that hold no braces.
fn sequential(text: &str, vars: &[(&str, String)]) -> String {
    let mut text = text.to_owned();
    for (name, value) in vars {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}

fn catalog(text: &str) -> Catalog {
    Catalog::from_json(&json!({ "k": text }).to_string())
}

/// Counterexample: a value is filled in, then read again as a placeholder.
/// A branch may be named \`{name}\` (git check-ref-format allows braces), and
/// yuzora-git-branches labels its rebase with t("b.rebase", { cur, name }).
#[test]
#[ignore = "counterexample: Catalog::t expands placeholders inside the values it fills in"]
fn a_value_is_never_read_as_a_placeholder() {
    let c = Catalog::from_json(r#"{ "b": { "rebase": "Rebase '{cur}' onto '{name}'" } }"#);
    assert_eq!(c.t("b.rebase", &[("cur", "{name}".into()), ("name", "main".into())]), "Rebase '{name}' onto 'main'");
    assert_eq!(catalog("{a} {b}").t("k", &[("a", "{b}".into()), ("b", "X".into())]), "{b} X");
}

/// Bounded proof: for values without braces, t fills a text exactly as the
/// sequential replacement does. Every text of up to 6 characters over
/// { \{ \} a b x } (19,531 texts) x 7 variable lists (none, a, b, a b, b a,
/// a twice, a empty): 136,717 cases.
#[test]
fn values_without_braces_fill_in_as_before_exhaustively() {
    let alphabet = ['{', '}', 'a', 'b', 'x'];
    let mut texts = vec![String::new()];
    let mut layer = vec![String::new()];
    for _ in 0..6 {
        layer = layer.iter().flat_map(|t| alphabet.iter().map(move |c| format!("{t}{c}"))).collect();
        texts.extend(layer.iter().cloned());
    }
    assert_eq!(texts.len(), 19_531);
    let var_lists: [Vec<(&str, String)>; 7] = [
        vec![],
        vec![("a", "A".into())],
        vec![("b", "B b".into())],
        vec![("a", "A".into()), ("b", "B".into())],
        vec![("b", "B".into()), ("a", "aa".into())],
        vec![("a", "1".into()), ("a", "2".into())],
        vec![("a", String::new())],
    ];
    let mut cases = 0;
    for text in &texts {
        let c = catalog(text);
        for vars in &var_lists {
            assert_eq!(c.t("k", vars), sequential(text, vars), "{text:?} {vars:?}");
            cases += 1;
        }
    }
    assert_eq!(cases, 136_717);
}

/// Bounded proof that beta.1's DB password accounts never collide: every
/// descriptor and generation of up to 3 characters over { : 1 a é } (85
/// each, 7,225 pairs) gives a different account.
#[test]
fn db_accounts_are_distinct_exhaustively() {
    let alphabet = [":", "1", "a", "é"];
    let mut words = vec![String::new()];
    let mut layer = vec![String::new()];
    for _ in 0..3 {
        layer = layer.iter().flat_map(|w| alphabet.iter().map(move |c| format!("{w}{c}"))).collect();
        words.extend(layer.iter().cloned());
    }
    assert_eq!(words.len(), 85);
    let mut seen = HashSet::new();
    for d in &words {
        for g in &words {
            assert!(seen.insert(db_account(d, g)), "{d:?} {g:?}");
        }
    }
    assert_eq!(seen.len(), 7_225);
}

#[derive(Clone, Copy, Debug)]
enum Outcome {
    /// Imports and changes its section.
    Changes,
    /// Imports and leaves its section as it was.
    Same,
    Fails,
}

struct Fake {
    name: &'static str,
    version: u32,
    outcome: Outcome,
    mark: u32,
}

impl Importer for Fake {
    fn section(&self) -> &str {
        self.name
    }
    fn version(&self) -> u32 {
        self.version
    }
    fn import(&self, _: &Beta1, into: &mut Section<'_>) -> Result<Imported, String> {
        match self.outcome {
            Outcome::Changes => into.set(json!({ "mark": self.mark })),
            Outcome::Same => into.set(into.value().clone()),
            Outcome::Fails => return Err("can't".into()),
        }
        Ok(Imported { items: self.mark as usize, left: vec![] })
    }
}

/// One run: no beta.1 here, or both importers ("a", "b") at a version with an outcome.
type Step = Option<[(u32, Outcome); 2]>;

fn steps() -> Vec<Step> {
    let one: Vec<(u32, Outcome)> = [1, 2].into_iter().flat_map(|v| [Outcome::Changes, Outcome::Same, Outcome::Fails].map(|o| (v, o))).collect();
    let mut out = vec![None];
    for a in &one {
        for b in &one {
            out.push(Some([*a, *b]));
        }
    }
    out
}

/// What the import should have left: the version each section was recorded
/// at, and each section's value.
#[derive(Clone, Default)]
struct Model {
    recorded: BTreeMap<&'static str, u32>,
    sections: BTreeMap<&'static str, Value>,
}

struct Files {
    home: PathBuf,
}

impl Files {
    fn read(&self) -> [Option<Vec<u8>>; 2] {
        ["settings.json", STATE_FILE].map(|f| std::fs::read(self.home.join(f)).ok())
    }
    fn restore(&self, snap: &[Option<Vec<u8>>; 2]) {
        for (f, bytes) in ["settings.json", STATE_FILE].iter().zip(snap) {
            match bytes {
                Some(b) => std::fs::write(self.home.join(f), b).unwrap(),
                None => {
                    let _ = std::fs::remove_file(self.home.join(f));
                }
            }
        }
    }
}

fn check_step(files: &Files, beta1: &Beta1, store: &MemoryStore, step: &Step, n: u32, model: &mut Model) {
    let before = files.read();
    let names = ["a", "b"];
    let report = match step {
        None => {
            let fakes = names.map(|name| Fake { name, version: 1, outcome: Outcome::Changes, mark: n });
            let r = run(&[&fakes[0], &fakes[1]], None, &files.home, store);
            assert_eq!(r, names.map(|n| (n.to_owned(), Status::NoBeta1)).to_vec());
            assert_eq!(files.read(), before, "with no beta.1 nothing is written");
            return;
        }
        Some(config) => {
            let fakes: Vec<Fake> = names.iter().zip(config).enumerate().map(|(i, (name, (version, outcome)))| Fake { name, version: *version, outcome: *outcome, mark: n * 10 + i as u32 }).collect();
            run(&[&fakes[0], &fakes[1]], Some(beta1), &files.home, store)
        }
    };
    let config = step.unwrap();
    let mut wrote_settings = false;
    for (i, ((name, (version, outcome)), (got_name, got))) in names.iter().zip(config).zip(&report).enumerate() {
        assert_eq!(got_name, name);
        let mark = n * 10 + i as u32;
        let want = if model.recorded.get(name).is_some_and(|v| *v >= version) {
            Status::Done
        } else {
            match outcome {
                Outcome::Fails => Status::Failed("can't".into()),
                Outcome::Same | Outcome::Changes => {
                    model.recorded.insert(name, version);
                    if matches!(outcome, Outcome::Changes) {
                        model.sections.insert(name, json!({ "mark": mark }));
                        wrote_settings = true;
                    }
                    Status::Imported(Imported { items: mark as usize, left: vec![] })
                }
            }
        };
        assert_eq!(*got, want, "{name} at step {n}");
    }
    assert_eq!(report.len(), 2, "no failure to write the record");
    let settings = crate::settings::load_from(&files.home.join("settings.json"));
    for name in names {
        assert_eq!(settings.get(name), model.sections.get(name), "section {name}");
    }
    assert_eq!(settings["general"], json!({ "kept": true }), "other sections stay");
    if !wrote_settings {
        assert_eq!(files.read()[0], before[0], "settings.json untouched when no section changed");
    }
    let state = crate::settings::load_from(&files.home.join(STATE_FILE));
    assert_eq!(state["other"], json!(1), "other records stay");
    let recorded: BTreeMap<&str, u32> = state["beta1"].as_object().unwrap().iter().map(|(k, v)| (names.into_iter().find(|n| n == k).unwrap(), v["version"].as_u64().unwrap() as u32)).collect();
    assert_eq!(recorded, model.recorded);
}

fn explore(files: &Files, beta1: &Beta1, store: &MemoryStore, all: &[Step], depth: u32, model: &Model, runs: &mut usize) {
    if depth == 0 {
        return;
    }
    let snap = files.read();
    for step in all {
        files.restore(&snap);
        let mut next = model.clone();
        check_step(files, beta1, store, step, depth, &mut next);
        *runs += 1;
        explore(files, beta1, store, all, depth - 1, &next, runs);
    }
    files.restore(&snap);
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("yuzora-core-inv-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Bounded proof of the import's run-once record: every sequence of 3 runs,
/// each with no beta.1 or with two importers each at version 1 or 2 that
/// change their section, leave it, or fail (37 runs to choose from:
/// 37 + 37^2 + 37^3 = 52,059 runs). An importer runs until it succeeds at a
/// version at least its own, then is Done; a failure records nothing and
/// changes nothing; settings.json changes only in the sections imported
/// and is not written when none changed; with no beta.1 nothing is written.
#[test]
fn the_import_runs_once_per_version_exhaustively() {
    let root = temp("migrate");
    let home = root.join("yuzora");
    std::fs::create_dir_all(&home).unwrap();
    crate::settings::set_section_at(&home.join("settings.json"), "general", json!({ "kept": true })).unwrap();
    std::fs::write(home.join(STATE_FILE), r#"{ "other": 1 }"#).unwrap();
    let beta1 = Beta1::at(root.join("data"), root.join("dot"), None, Box::new(MemoryLegacy::with(&[])));
    let store = MemoryStore::default();
    let files = Files { home };
    let mut runs = 0;
    explore(&files, &beta1, &store, &steps(), 3, &Model::default(), &mut runs);
    assert_eq!(runs, 52_059);
    std::fs::remove_dir_all(root).unwrap();
}

