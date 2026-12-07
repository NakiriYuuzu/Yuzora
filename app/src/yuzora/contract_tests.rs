//! Cross-layer contracts of the yuzora:* modules
//! (docs/beta2/research/invariants-models.md, "contracts"): what a module
//! declares to the mods is what it registers, and every name a mod imports
//! from a yuzora:* module is one the module exports. validate() checks names
//! only; these check the rest.

use super::host_modules;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

fn strip_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        let block = rest.find("/*");
        let line = rest.find("//");
        match (block, line) {
            (Some(b), l) if l.is_none_or(|l| b < l) => {
                out.push_str(&rest[..b]);
                rest = rest[b..].find("*/").map_or("", |e| &rest[b + e + 2..]);
            }
            (_, Some(l)) => {
                out.push_str(&rest[..l]);
                rest = rest[l..].find('\n').map_or("", |e| &rest[l + e..]);
            }
            _ => {
                out.push_str(rest);
                return out;
            }
        }
    }
}

/// Each \`export function name(…): Ret;\` of a declaration: name to the return types it is declared with.
fn declared_functions(declarations: &str) -> BTreeMap<String, BTreeSet<String>> {
    let text = strip_comments(declarations);
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (at, _) in text.match_indices("export function ") {
        let rest = &text[at + "export function ".len()..];
        let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '$').collect();
        let mut depth = 0i32;
        let mut ret = None;
        let mut seen_params = false;
        for (i, c) in rest.char_indices() {
            match c {
                '(' | '<' | '{' | '[' => depth += 1,
                ')' | '>' | '}' | ']' if !(c == '>' && rest[..i].ends_with('=')) => {
                    depth -= 1;
                    if depth == 0 && c == ')' {
                        seen_params = true;
                    }
                }
                ':' if depth == 0 && seen_params => {
                    let tail = &rest[i + 1..];
                    let (mut d, mut end) = (0i32, tail.len());
                    for (j, ch) in tail.char_indices() {
                        match ch {
                            '(' | '<' | '{' | '[' => d += 1,
                            ')' | '}' | ']' => d -= 1,
                            '>' if !tail[..j].ends_with('=') => d -= 1,
                            ';' | '\n' if d == 0 => {
                                end = j;
                                break;
                            }
                            _ => {}
                        }
                    }
                    ret = Some(tail[..end].trim().to_owned());
                    break;
                }
                _ => {}
            }
        }
        out.entry(name).or_default().insert(ret.unwrap_or_else(|| "?".into()));
    }
    out
}

/// A function the module runs asynchronously is declared to return a
/// Promise, and one it runs synchronously is not: a mod that awaits a plain
/// value works, but one that reads a Promise as a value gets an object.
#[test]
fn async_functions_and_only_those_are_declared_as_promises() {
    let mut wrong = Vec::new();
    let mut checked = 0;
    for m in host_modules("") {
        let declared = declared_functions(m.declared().unwrap_or_default());
        for f in m.function_names() {
            let Some(rets) = declared.get(f) else {
                wrong.push(format!("{}: {f} is registered but not declared", m.name()));
                continue;
            };
            for ret in rets {
                if ret.starts_with("Promise<") != m.is_async(f) {
                    wrong.push(format!("{}: {f} is {} but declared to return {ret}", m.name(), if m.is_async(f) { "async" } else { "sync" }));
                }
            }
            checked += 1;
        }
    }
    assert!(checked > 100, "only {checked} functions found");
    println!("{checked} functions");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn js_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            js_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "js") {
            out.push(path);
        }
    }
}

/// The names a declaration exports (functions, consts, classes).
fn exports(declarations: &str) -> BTreeSet<String> {
    let text = strip_comments(declarations);
    let mut out = BTreeSet::new();
    for kw in ["export function ", "export const ", "export let ", "export class ", "export declare const ", "export declare function "] {
        for (at, _) in text.match_indices(kw) {
            out.insert(text[at + kw.len()..].chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '$').collect());
        }
    }
    out
}

/// Every \`import { … } from "yuzora:x"\` in the shipped mods and frame names
/// a module that exists and only what it exports.
#[test]
fn mods_import_only_what_the_modules_export() {
    let modules: BTreeMap<String, BTreeSet<String>> = host_modules("").iter().map(|m| (m.name().to_owned(), exports(m.declared().unwrap_or_default()))).collect();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("defaults");
    let mut files = Vec::new();
    js_files(&root.join("mods"), &mut files);
    js_files(&root.join("frame"), &mut files);
    let (mut wrong, mut imports) = (Vec::new(), 0);
    for file in files {
        let text = strip_comments(&std::fs::read_to_string(&file).unwrap());
        for quote in ['"', '\''] {
            let needle = format!("from {quote}yuzora:");
            for (at, _) in text.match_indices(&needle) {
                let module: String = format!("yuzora:{}", text[at + needle.len()..].chars().take_while(|c| *c != quote).collect::<String>());
                let head = &text[..at];
                let Some(start) = head.rfind("import") else { continue };
                let clause = &head[start..];
                let Some(names) = modules.get(&module) else {
                    wrong.push(format!("{}: imports {module}, which no module is", file.display()));
                    continue;
                };
                let (Some(open), Some(close)) = (clause.find('{'), clause.rfind('}')) else { continue };
                for item in clause[open + 1..close].split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    let name = item.split_whitespace().next().unwrap();
                    imports += 1;
                    if !names.contains(name) {
                        wrong.push(format!("{}: imports {name} from {module}, which doesn't export it", file.display()));
                    }
                }
            }
        }
    }
    assert!(imports > 100, "only {imports} imports found");
    println!("{imports} imported names");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_declaration_reader_reads_what_it_should() {
    let d = "/** a */ export function a(x: { y: number }): Promise<void>;\nexport function b(f: (x: number) => void,\n  y?: string): string[];\nexport const C: Thing;\n// export function hidden(): void;";
    let f = declared_functions(d);
    assert_eq!(f.keys().cloned().collect::<Vec<_>>(), ["a", "b"]);
    assert_eq!(f["a"].iter().next().unwrap(), "Promise<void>");
    assert_eq!(f["b"].iter().next().unwrap(), "string[]");
    assert_eq!(exports(d), ["C", "a", "b"].map(String::from).into());
}
