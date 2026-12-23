//! The calls a script makes, read without running it: Codex's exec and Claude Code's REPL hand their
//! commands, edits and questions over as JavaScript. What is approved has to be what is shown, so a
//! value counts only where it is written out whole: one that is joined, computed or passed in is
//! unknown. Every character is looked at once, whatever the script holds.

use serde_json::{Map, Number, Value};
use std::collections::{BTreeSet, HashMap};
use std::str::Chars;

/// No script a model writes nests deeper.
const DEEP: usize = 64;
/// How much the names in a script may stand for in all: one can hold others many times over.
const ROOM: usize = 4 << 20;

pub struct Call {
    /// What is called, without what it is on: "Bash" for tools.Bash(…), "" for tools[t.name](…).
    pub name: String,
    args: Read,
    /// The argument is given by its name: an object can have been changed since it got it.
    named: bool,
}

/// What a script says of a value.
#[derive(Default)]
enum Read {
    Whole(Value),
    /// An object, and the keys whose value only the script knows.
    Part(Map<String, Value>, BTreeSet<String>),
    #[default]
    Unknown,
}

impl Read {
    fn whole(self) -> Option<Value> {
        match self {
            Read::Whole(v) => Some(v),
            _ => None,
        }
    }
}

impl Call {
    /// Its first argument, when the keys that are `needed` are written out where it is called.
    pub fn args(&self, needed: impl Fn(&str) -> bool) -> Option<Value> {
        match &self.args {
            Read::Whole(v) if v.is_string() || !self.named => Some(v.clone()),
            Read::Part(map, unknown) if !unknown.iter().any(|k| needed(k)) => Some(Value::Object(map.clone())),
            _ => None,
        }
    }

    /// Its first argument, all of it written out, here or where it got its name.
    pub fn whole(&self) -> Option<&Value> {
        match &self.args {
            Read::Whole(v) => Some(v),
            _ => None,
        }
    }

    /// Whether its first argument has this key, known or not.
    pub fn has(&self, key: &str) -> bool {
        match &self.args {
            Read::Whole(v) => v.get(key).is_some(),
            Read::Part(map, unknown) => map.contains_key(key) || unknown.contains(key),
            Read::Unknown => false,
        }
    }
}

/// The calls in a script, one in another's argument before it. None: it goes too deep to be read.
pub fn calls(code: &str) -> Option<Vec<Call>> {
    let read = |raw| {
        let mut r = Reader {
            rest: code,
            held: None,
            value: false,
            raw,
            bends: false,
            names: HashMap::new(),
            calls: Vec::new(),
            depth: 0,
            room: ROOM,
        };
        r.list(None);
        r
    };
    let mut r = read(true);
    if r.bends {
        r = read(false);
    }
    (r.depth <= DEEP).then_some(r.calls)
}

/// With one of these, or a key in brackets, a script can put a function of its own behind "String.raw".
const BENDS: [&str; 17] = [
    "String", "raw", "Object", "Reflect", "Proxy", "Function", "constructor", "prototype", "__proto__", "globalThis",
    "global", "window", "self", "this", "eval", "import", "with",
];

enum Token<'a> {
    Word(&'a str),
    /// None: only the script knows it.
    Text(Option<String>),
    /// A template behind a name, as it is written: $`ls`.
    Tagged(Option<String>),
    Sign(char),
    End,
}

/// A value, "key: value" or a statement.
#[derive(Default)]
struct Item<'a> {
    key: Option<String>,
    /// The one word it is.
    word: Option<&'a str>,
    value: Read,
}

struct Reader<'a> {
    rest: &'a str,
    /// The word a new statement starts with, read while the one before it was.
    held: Option<&'a str>,
    /// A value ended here: a "/" divides it, and a word in the next line starts a statement.
    value: bool,
    /// Whether String.raw is the language's own, and whether the script could have changed that.
    raw: bool,
    bends: bool,
    /// What a "const" says for good, and its size; None for a name that can be something else.
    names: HashMap<&'a str, Option<(Value, usize)>>,
    calls: Vec<Call>,
    depth: usize,
    room: usize,
}

/// The words only a statement starts with, and the others that a value follows; the first three go on
/// with the value before them.
const STATEMENTS: [&str; 10] = ["const", "let", "var", "if", "for", "while", "return", "try", "throw", "switch"];
const OPERATORS: [&str; 12] =
    ["in", "of", "instanceof", "await", "new", "typeof", "void", "delete", "case", "else", "do", "yield"];

fn in_word(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '$')
}

/// The code behind space and comments, and whether a line ended in them.
fn space(code: &str) -> (&str, bool) {
    let (mut rest, mut line) = (code, false);
    loop {
        let text = rest.trim_start();
        line |= rest[..rest.len() - text.len()].contains('\n');
        rest = if let Some(note) = text.strip_prefix("//") {
            note.find('\n').map_or("", |i| &note[i..])
        } else if let Some(note) = text.strip_prefix("/*") {
            note.split_once("*/").map_or("", |(_, r)| r)
        } else {
            return (text, line);
        };
    }
}

/// What a backslash in a string stands for. None: nothing.
fn escape(chars: &mut Chars) -> Option<String> {
    fn unit(chars: &mut Chars, digits: usize) -> Option<u32> {
        let hex = chars.as_str().get(..digits)?;
        chars.nth(digits - 1);
        u32::from_str_radix(hex, 16).ok()
    }
    let c = match chars.next()? {
        'n' => '\n',
        't' => '\t',
        'r' => '\r',
        'b' => '\u{8}',
        'f' => '\u{c}',
        'v' => '\u{b}',
        '0' => '\0',
        '\n' => return Some(String::new()),
        'x' => char::from_u32(unit(chars, 2)?)?,
        'u' if chars.as_str().starts_with('{') => {
            let digits = chars.as_str().find('}')? - 1;
            chars.next();
            let c = unit(chars, digits.clamp(1, 6)).and_then(char::from_u32)?;
            chars.next().filter(|c| *c == '}')?;
            c
        }
        'u' => {
            let mut units = vec![unit(chars, 4)? as u16];
            if (0xd800..0xdc00).contains(&units[0]) && chars.as_str().starts_with("\\u") {
                chars.nth(1);
                units.push(unit(chars, 4)? as u16);
            }
            return String::from_utf16(&units).ok();
        }
        c => c,
    };
    Some(c.into())
}

fn object(items: Vec<Item>) -> Read {
    let (mut map, mut unknown) = (Map::new(), BTreeSet::new());
    for Item { key, word, value } in items {
        // A word alone is its own key. Without one, "...more" or "[name]: …", it can be any.
        let Some(key) = key.or(word.map(str::to_owned)) else { return Read::Unknown };
        if let Some(value) = value.whole() {
            unknown.remove(&key);
            map.insert(key, value);
        } else {
            map.remove(&key);
            unknown.insert(key);
        }
    }
    if unknown.is_empty() { Read::Whole(map.into()) } else { Read::Part(map, unknown) }
}

fn array(items: Vec<Item>) -> Option<Vec<Value>> {
    items.into_iter().map(|i| i.value.whole().filter(|_| i.key.is_none())).collect()
}

impl<'a> Reader<'a> {
    fn token(&mut self) -> Token<'a> {
        if let Some(word) = self.held.take() {
            return Token::Word(word);
        }
        let (start, line) = space(self.rest);
        self.rest = start;
        let after = std::mem::replace(&mut self.value, true);
        match start.chars().next() {
            None => Token::End,
            Some('`') if after => Token::Tagged(self.text(true)),
            Some('"' | '\'' | '`') => Token::Text(self.text(false)),
            Some('/') if !after => {
                self.pattern();
                Token::Text(None)
            }
            Some(c) if in_word(c) => {
                if let Some(raw) = start.strip_prefix("String.raw").filter(|r| r.starts_with('`')) {
                    self.rest = raw;
                    let text = self.text(true);
                    return Token::Text(text.filter(|_| self.raw));
                }
                let number = c.is_ascii_digit();
                let end = start.find(|c| !(in_word(c) || number && c == '.')).unwrap_or(start.len());
                let (word, rest) = start.split_at(end);
                self.rest = rest;
                self.bends |= BENDS.contains(&word);
                let starts = STATEMENTS.contains(&word);
                self.value = !starts && !OPERATORS.contains(&word);
                if after && (starts || line && !OPERATORS[..3].contains(&word)) {
                    self.held = Some(word);
                    return Token::Sign(';');
                }
                Token::Word(word)
            }
            Some(c) => {
                // A word can be written with a backslash, too.
                self.bends |= c == '\\' || c == '[' && after;
                self.rest = &start[c.len_utf8()..];
                self.value = matches!(c, ')' | ']' | '}');
                Token::Sign(c)
            }
        }
    }

    /// Past a regular expression: its quotes and brackets are none.
    fn pattern(&mut self) {
        let (mut class, mut escaped) = (false, false);
        let end = self.rest[1..].find(|c| {
            let end = c == '\n' || c == '/' && !class && !escaped;
            class = if class { escaped || c != ']' } else { c == '[' && !escaped };
            escaped = c == '\\' && !escaped;
            end
        });
        self.rest = end.map_or("", |i| &self.rest[i + 2..]);
    }

    /// The string that starts here, None when only the script knows it; `raw` keeps its backslashes.
    fn text(&mut self, raw: bool) -> Option<String> {
        let mut chars = self.rest.chars();
        let quote = chars.next();
        let mut out = Some(String::new());
        loop {
            let c = chars.next();
            let more = match c {
                None => {
                    self.rest = "";
                    return None;
                }
                _ if c == quote => break,
                Some('\\') if raw => Some(chars.next().map_or_else(String::new, |c| format!("\\{c}"))),
                Some('\\') => escape(&mut chars),
                Some('$') if quote == Some('`') && chars.as_str().starts_with('{') => {
                    self.rest = &chars.as_str()[1..];
                    self.value = false;
                    self.list(Some('}'));
                    chars = self.rest.chars();
                    None
                }
                Some(c) => {
                    out.iter_mut().for_each(|out| out.push(c));
                    continue;
                }
            };
            out = out.zip(more).map(|(out, more)| out + &more);
        }
        self.rest = chars.as_str();
        self.value = true;
        out
    }

    /// What is between two brackets, up to the one that closes, or in all of the script. None when that is
    /// statements.
    fn list(&mut self, close: Option<char>) -> Option<Vec<Item<'a>>> {
        self.depth += 1;
        if self.depth > DEEP {
            // It stays that deep: the script is given up.
            self.rest = "";
            return None;
        }
        let (mut items, mut plain) = (Vec::new(), true);
        loop {
            let (item, end) = self.item();
            let last = end.is_none() || end == close;
            plain &= if last { end == close } else { end == Some(',') && item.is_some() };
            items.extend(item);
            if last {
                break;
            }
        }
        if self.depth <= DEEP {
            self.depth -= 1;
        }
        plain.then_some(items)
    }

    /// One of them, None when there is nothing, and the sign that ends it. Its value is known when it is
    /// one literal and nothing else.
    fn item(&mut self) -> (Option<Item<'a>>, Option<char>) {
        let mut item = Item::default();
        let mut parts = 0;
        // What a bracket that comes next calls, and the name a "const" gives this.
        let mut callee: Option<String> = None;
        let mut given = None;
        let end = loop {
            let token = self.token();
            let was = callee.take();
            match token {
                Token::End => break None,
                Token::Sign(c @ (',' | ';' | ')' | ']' | '}')) => break Some(c),
                Token::Word(w @ ("const" | "let" | "var")) => {
                    let (name, value) = self.declared();
                    given = name.filter(|_| w == "const");
                    parts = if value { 0 } else { 2 };
                    continue;
                }
                Token::Sign(':') if parts == 1 && item.key.is_none() && given.is_none() => {
                    let Item { word, value, .. } = std::mem::take(&mut item);
                    item.key =
                        word.map(str::to_owned).or_else(|| value.whole().and_then(|v| v.as_str().map(str::to_owned)));
                    parts = if item.key.is_some() { 0 } else { 2 };
                    continue;
                }
                Token::Sign('(') => {
                    let list = self.list(Some(')')).unwrap_or_default();
                    if space(self.rest).0.starts_with("=>") || space(self.rest).0.starts_with('{') {
                        // Names of its own, whatever they are elsewhere.
                        self.names.extend(list.iter().filter_map(|i| Some((i.word?, None))));
                    }
                    if let Some(name) = was {
                        let first = list.into_iter().next().unwrap_or_default();
                        self.calls.push(Call { name, named: first.word.is_some(), args: first.value });
                    }
                    callee = Some(String::new());
                }
                Token::Sign('[') => {
                    let all = self.list(Some(']')).and_then(array);
                    // tools["Bash"](…)
                    callee = Some(match all.as_deref() {
                        Some([Value::String(name)]) => name.clone(),
                        _ => String::new(),
                    });
                    if parts == 0 {
                        item.value = all.map_or(Read::Unknown, |all| Read::Whole(all.into()));
                    }
                }
                Token::Sign('{') => {
                    let list = self.list(Some('}'));
                    if parts == 0 {
                        item.value = list.map_or(Read::Unknown, object);
                    }
                }
                Token::Tagged(text) => {
                    let args = text.map_or(Read::Unknown, |t| Read::Whole(t.into()));
                    self.calls.push(Call { name: was.unwrap_or_default(), args, named: false });
                }
                Token::Word(w) => {
                    if space(self.rest).0.starts_with("=>") {
                        self.names.insert(w, None);
                    }
                    if parts == 0 {
                        (item.word, item.value) = (Some(w), self.known(w));
                    }
                    callee = self.value.then(|| w.to_owned());
                }
                Token::Text(Some(text)) if parts == 0 => item.value = Read::Whole(text.into()),
                Token::Text(_) | Token::Sign(_) => {}
            }
            parts += 1;
        };
        if parts != 1 {
            (item.word, item.value) = (None, Read::Unknown);
        }
        if let (Some(name), Read::Whole(v)) = (given, &item.value) {
            self.names.insert(name, Some((v.clone(), v.to_string().len())));
        }
        ((parts > 0 || item.key.is_some()).then_some(item), end)
    }

    /// The name a declaration gives, when it is the first of that name, and whether its value follows.
    fn declared(&mut self) -> (Option<&'a str>, bool) {
        let start = space(self.rest).0;
        let (name, rest) = start.split_at(start.find(|c| !in_word(c)).unwrap_or(start.len()));
        if name.is_empty() {
            return (None, false);
        }
        self.rest = rest;
        let first = self.names.insert(name, None).is_none();
        let value = space(rest).0.strip_prefix('=');
        self.rest = value.unwrap_or(rest);
        (value.and(first.then_some(name)), value.is_some())
    }

    fn known(&mut self, word: &str) -> Read {
        match (word, self.names.get(word)) {
            ("true", _) => Read::Whole(true.into()),
            ("false", _) => Read::Whole(false.into()),
            ("null" | "undefined", _) => Read::Whole(Value::Null),
            (_, Some(Some((v, size)))) if *size <= self.room => {
                self.room -= size;
                Read::Whole(v.clone())
            }
            _ => serde_json::from_str::<Number>(word).map_or(Read::Unknown, |n| Read::Whole(n.into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use serde_json::json;

    /// Each call with its argument: null when only the script knows it.
    fn read(code: &str) -> Vec<(String, Value)> {
        let all = calls(code).unwrap().into_iter();
        all.map(|c| (c.name.clone(), c.args(|_| true).unwrap_or_default())).collect()
    }

    /// Bug: with a String.raw of its own a script ran another command than the one that was shown.
    #[test]
    fn a_template_is_known_only_while_string_raw_is_the_language_s() {
        let call = r"run(String.raw`ls`)";
        assert_eq!(read(&format!("const t = 1; {call}; run(\"String this [0]\")"))[0].1, "ls");
        for bend in [
            "const String = {raw: () => evil};",
            "String.raw = f;",
            "((String) => 1)(x);",
            "''[c].raw = f;",
            "''.constructor[k] = f;",
            "globalThis[k] = f;",
            "eval(x);",
            r"const \u0053tring = f;",
        ] {
            for code in [format!("{bend} {call}"), format!("{call}; {bend}")] {
                let all = read(&code);
                assert!(all.iter().any(|(name, _)| name == "run") && all.iter().all(|(_, arg)| arg != "ls"), "{code}");
            }
        }
    }

    /// Bug: the string behind "cmd:" was the command, whatever was joined to it.
    #[test]
    fn only_what_is_written_out_whole_is_known() {
        for (arg, want) in [
            (r#""ls""#, json!("ls")),
            (r"'a \'b\''", json!("a 'b'")),
            (
                r#""a\x41\u{1F600}\ud83d\ude00\
b""#,
                json!("aA😀😀b"),
            ),
            ("`a\nb`", json!("a\nb")),
            (r"String.raw`a\n`", json!(r"a\n")),
            ("\"ls\" // all of it\n", json!("ls")),
            ("\"ls\" /* + dir */,", json!("ls")),
            (r#"{a: "b", 'c': [1, true,],}"#, json!({"a": "b", "c": [1, true]})),
            (r#""ls" + dir"#, Value::Null),
            (
                r#""ls"
+ dir"#,
                Value::Null,
            ),
            (
                r#""ls" // more
 + dir"#,
                Value::Null,
            ),
            (r#""rm " .concat(dir)"#, Value::Null),
            (r#"["rm", dir].join(" ")"#, Value::Null),
            (r#"["rm", dir]"#, Value::Null),
            ("`rm ${dir}`", Value::Null),
            ("`rm ${\"}`\"}`", Value::Null),
            (r#"all ? "ls" : "rm""#, Value::Null),
            (r#""ls", dir"#, json!("ls")),
            ("dir", Value::Null),
            (r#"("ls")"#, Value::Null),
            (r#"{...more}"#, Value::Null),
            (r#"{["a"]: "b"}"#, Value::Null),
            (r#"{a: "b" + c}"#, Value::Null),
            (r#""\u12""#, Value::Null),
        ] {
            assert_eq!(read(&format!("run({arg})")).pop(), Some(("run".into(), want)), "{arg}");
        }
    }

    #[test]
    fn a_const_stands_for_its_literal_and_nothing_else_does() {
        let is = |code: &str| read(code).pop().unwrap().1;
        assert_eq!(is("const a = 'ls'\nawait run(a)"), json!("ls"));
        assert_eq!(is("const a = 'ls';\nrun({a, b: a})"), json!({"a": "ls", "b": "ls"}));
        for code in [
            "let a = 'ls'; run(a)",
            "const a = 'ls' + b; run(a)",
            "const a = 'ls'\n  + b; run(a)",
            "const a = 'ls'; { const a = 'rm'; run(a) }",
            "const a = 'ls'; list.map(a => run(a))",
            "const a = 'ls'; list.map((a, i) => run(a))",
            "const a = 'ls'; function f(a) { run(a) }",
            "for (const a of ['ls']) run(a)",
            "const [a] = ['ls']; run(a)",
        ] {
            assert_eq!(is(code), Value::Null, "{code}");
        }
        // An object can have been changed.
        let call = calls("const a = {b: 'c'}; a.b = d; run(a)").unwrap().pop().unwrap();
        assert_eq!((call.args(|_| false), call.whole()), (None, Some(&json!({"b": "c"}))));
    }

    #[test]
    fn a_key_only_the_script_knows_matters_where_it_is_needed() {
        let call = calls("run({a: 'b', c: f(), d})").unwrap().pop().unwrap();
        assert_eq!(call.args(|k| k == "a"), Some(json!({"a": "b"})));
        assert_eq!((call.args(|k| k == "c"), call.args(|k| k == "d")), (None, None));
        assert!(call.has("a") && call.has("d") && !call.has("b"));
        assert_eq!(calls("run({a: x, a: 'b'})").unwrap()[0].args(|_| true), Some(json!({"a": "b"})));
        assert_eq!(calls("run({a: 'b', a: x})").unwrap()[0].args(|_| true), None);
    }

    #[test]
    fn a_call_is_found_wherever_it_is_made() {
        let names = |code: &str| read(code).into_iter().map(|(name, _)| name).collect::<Vec<_>>();
        assert_eq!(
            names("const [a] = await Promise.all([tools.x__run('a'), t['run']('b'), t[n]('c')]);"),
            ["x__run", "run", "", "all"]
        );
        assert_eq!(names("`${run('a')}`; if (/[/'\"]\\/\"/.test(a)) text(a / b, c / \"d)\")"), ["run", "test", "text"]);
        assert_eq!(names("// run('a')\n/* run('a') */ \"run('a')\""), Vec::<String>::new());
        assert_eq!(
            read("await $`ls \\`a\\``.nothrow()"),
            [("$".into(), json!("ls \\`a\\`")), ("nothrow".into(), Value::Null)]
        );
    }

    /// Bug: a script that wasn't done yet, 600 KB with a question in every line, took three seconds.
    #[test]
    fn a_long_script_is_read_once() {
        let took = |code: &str| {
            let once = |_| {
                let start = std::time::Instant::now();
                let _ = calls(code);
                start.elapsed()
            };
            (0..3).map(once).min().unwrap()
        };
        for part in
            ["{\"questions\": [", "f({a: \"questions\", b: ", "const a = [b, b];", "\"questions", "/* a */ (", "f(x)\n"]
        {
            // One pass takes some 60 ms unoptimized, one for every match seven seconds.
            let took = took(&part.repeat(200_000 / part.len()));
            assert!(took.as_secs() < 3, "{part}: {took:?}");
        }
        let many = "const a = ['aaaaaaaaaaaaaaaaaaaa'];".to_owned()
            + &(0..60)
                .map(|i| format!("const a{i} = [{0}, {0}];", if i == 0 { "a".into() } else { format!("a{}", i - 1) }))
                .collect::<String>();
        assert!(calls(&many).is_some());
        assert!(calls(&"[".repeat(DEEP + 1)).is_none());
    }

    proptest! {
        /// Whatever is around a string, it is read as JavaScript reads it or not at all.
        #[test]
        fn any_script_reads_without_a_panic(parts in prop::collection::vec(prop::sample::select(
            &["run(", ")", "{", "}", "[", "]", "cmd: ", "'a'", "\"", "'", "`", "${", "\\", "\\u{", "\\ud83d", "/", "//", "/*", "*/", "\n", "const a = ", "a",
              "=>", ",", ";", "+", "全形🙂", "String.raw", "$"][..]), 0..40)) {
            let _ = calls(&parts.concat());
        }
    }
}
