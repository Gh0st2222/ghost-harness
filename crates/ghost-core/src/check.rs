//! Finds code that an edit broke, right after the edit.
//!
//! Only what is new since the session first touched a file is reported. A mistake that was there before,
//! or a grammar that doesn't know the newest syntax, then never sends the model after the wrong thing.

use serde::Serialize;
use std::path::Path;
use oxc_allocator::Allocator;
use oxc_span::SourceType;
use tree_sitter::{Language, Node, Parser, Tree};

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Problem {
    pub line: usize,
    pub column: usize,
    pub text: String,
    /// The line it is on.
    pub code: String,
}

impl Problem {
    fn new(source: &str, line: usize, column: usize, text: impl Into<String>) -> Self {
        let code = source.lines().nth(line.saturating_sub(1)).unwrap_or("").trim();
        Self { line, column, text: text.into(), code: crate::util::clip(code, 160) }
    }
}

/// More than this is almost always one mistake seen many times.
const SHOWN: usize = 6;

fn language(ext: &str) -> Option<Language> {
    Some(match ext {
        "js" | "mjs" | "cjs" | "jsx" => tree_sitter_javascript::LANGUAGE.into(),
        "ts" | "mts" | "cts" => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        "tsx" => tree_sitter_typescript::LANGUAGE_TSX.into(),
        "py" | "pyi" => tree_sitter_python::LANGUAGE.into(),
        "rs" => tree_sitter_rust::LANGUAGE.into(),
        "go" => tree_sitter_go::LANGUAGE.into(),
        "java" => tree_sitter_java::LANGUAGE.into(),
        "cs" => tree_sitter_c_sharp::LANGUAGE.into(),
        _ => return None,
    })
}

fn place(text: &str, at: usize) -> (usize, usize) {
    let at = crate::util::floor_char(text, at);
    let line = text[..at].rfind('\n').map_or(0, |i| i + 1);
    (text[..at].matches('\n').count() + 1, text[line..at].chars().count() + 1)
}

/// JavaScript and TypeScript. A full parser decides, because the grammars for editors don't know everything that is valid.
fn script(path: &Path, text: &str) -> Vec<Problem> {
    let Ok(kind) = SourceType::from_path(path) else { return vec![] };
    let room = Allocator::default();
    let r = oxc_parser::Parser::new(&room, text, kind).parse();
    if r.is_flow_language || r.diagnostics.is_empty() {
        return vec![];
    }
    // A .js file doesn't say whether it is a module or an old script. Being right as either is enough.
    if kind.is_javascript() && [kind.with_script(true), kind.with_module(true)].into_iter().any(|k| oxc_parser::Parser::new(&room, text, k).parse().diagnostics.is_empty()) {
        return vec![];
    }
    let ext = path.extension().unwrap_or_default().to_string_lossy();
    if let Some(p) = language(&ext).and_then(|l| tree(l, text)).and_then(|t| brackets(t.root_node(), text)) {
        return vec![p];
    }
    r.diagnostics
        .iter()
        .map(|d| {
            let (line, column) = place(text, d.labels.first().map_or(0, |l| l.offset() as usize));
            let help = d.help.as_ref().map(|h| format!(" ({h})")).unwrap_or_default();
            Problem::new(text, line, column, format!("{}{help}", d.message))
        })
        .collect()
}

/// Rust, with the parser that macros use.
fn rust(text: &str) -> Vec<Problem> {
    let Err(e) = syn::parse_file(text) else { return vec![] };
    if let Some(p) = tree(tree_sitter_rust::LANGUAGE.into(), text).and_then(|t| brackets(t.root_node(), text)) {
        return vec![p];
    }
    e.into_iter().map(|e| Problem::new(text, e.span().start().line, e.span().start().column + 1, e.to_string())).collect()
}

/// Mistakes in the grammar of a file, as far as Ghost knows its language.
pub fn syntax(path: &Path, text: &str) -> Vec<Problem> {
    let ext = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    if text.trim().is_empty() || text.len() > 1_000_000 {
        return vec![];
    }
    match ext.as_str() {
        "json" => json(path, text),
        "toml" => toml(text),
        "css" => css(text),
        "html" | "htm" | "svelte" | "vue" => page(text),
        "js" | "mjs" | "cjs" | "jsx" | "ts" | "mts" | "cts" | "tsx" => script(path, text),
        "rs" => rust(text),
        "py" | "pyi" => python(text),
        e => language(e).map(|l| parse(l, text)).unwrap_or_default(),
    }
}

/// What is in `now` and wasn't in `before`, compared by message and code, because lines move.
pub fn new_ones(before: &[Problem], now: Vec<Problem>) -> Vec<Problem> {
    let mut old: Vec<&Problem> = before.iter().collect();
    now.into_iter()
        .filter(|p| match old.iter().position(|o| o.text == p.text && o.code == p.code) {
            Some(i) => {
                old.swap_remove(i);
                false
            }
            None => true,
        })
        .collect()
}

/// The list as the model reads it.
pub fn list(problems: &[Problem]) -> String {
    let mut out: Vec<String> = problems.iter().take(SHOWN).map(|p| format!("  line {}: {}\n    {}", p.line, p.text, p.code)).collect();
    if problems.len() > SHOWN {
        out.push(format!("  and {} more", problems.len() - SHOWN));
    }
    out.join("\n")
}

fn json(path: &Path, text: &str) -> Vec<Problem> {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    let p = path.to_string_lossy().replace('\\', "/").to_lowercase();
    // These are read by programs that allow comments and a comma at the end.
    if name.starts_with("tsconfig") || name.starts_with("jsconfig") || name.starts_with('.') || name.contains("code-workspace") || p.contains("/.vscode/") || p.contains("/.zed/") {
        return vec![];
    }
    match serde_json::from_str::<serde::de::IgnoredAny>(text) {
        Ok(_) => vec![],
        Err(e) => {
            let why = e.to_string();
            let line: usize = text.split_inclusive('\n').take(e.line().saturating_sub(1)).map(str::len).sum();
            let before = &text[..crate::util::floor_char(text, line + e.column().saturating_sub(1))];
            let why = if before.trim_end().ends_with(',') { "JSON allows no comma before a closing bracket" } else { why.split(" at line ").next().unwrap_or(&why) };
            vec![Problem::new(text, e.line(), e.column(), why)]
        }
    }
}

fn toml(text: &str) -> Vec<Problem> {
    let Err(e) = text.parse::<toml::Table>() else { return vec![] };
    let (line, column) = place(text, e.span().map_or(0, |s| s.start));
    vec![Problem::new(text, line, column, e.message().replace('\n', ", "))]
}

/// Browsers accept nearly anything in CSS, so only what swallows the rest of the file counts.
fn css(text: &str) -> Vec<Problem> {
    let b = text.as_bytes();
    let (mut i, mut line, mut open) = (0, 1, vec![]);
    while i < b.len() {
        match b[i] {
            b'\n' => line += 1,
            b'\\' => i += 1,
            b'/' if b.get(i + 1) == Some(&b'*') => {
                let Some(end) = text[i + 2..].find("*/") else { return vec![Problem::new(text, line, 1, "this comment is never closed")] };
                line += text[i..i + 2 + end].matches('\n').count();
                i += end + 3;
            }
            q @ (b'"' | b'\'') => {
                let mut k = i + 1;
                while k < b.len() && b[k] != q && b[k] != b'\n' {
                    k += if b[k] == b'\\' { 2 } else { 1 };
                }
                if b.get(k) != Some(&q) {
                    return vec![Problem::new(text, line, 1, "this text is never closed")];
                }
                i = k;
            }
            b'u' if text.get(i..i + 4).is_some_and(|s| s.eq_ignore_ascii_case("url(")) => {
                // An address without quotes may contain anything but a closing bracket.
                let quoted = text[i + 4..].trim_start().starts_with(['"', '\'']);
                if !quoted {
                    let Some(end) = text[i..].find(')') else { return vec![Problem::new(text, line, 1, "this url( is never closed")] };
                    line += text[i..i + end].matches('\n').count();
                    i += end;
                }  else {
                    open.push((b'(', line));
                    i += 3;
                }
            }
            c @ (b'{' | b'(' | b'[') => open.push((c, line)),
            c @ (b'}' | b')' | b']') => {
                let want = match c { b'}' => b'{', b')' => b'(', _ => b'[' };
                match open.pop() {
                    Some((o, _)) if o == want => {}
                    Some((o, at)) => return vec![Problem::new(text, at, 1, format!("`{}` is never closed", o as char))],
                    None => return vec![Problem::new(text, line, 1, format!("`{}` closes nothing", c as char))],
                }
            }
            _ => {}
        }
        i += 1;
    }
    open.first().map(|(c, at)| Problem::new(text, *at, 1, format!("`{}` is never closed", *c as char))).into_iter().collect()
}

/// The scripts and styles inside a page, reported with the line numbers of the page.
fn page(text: &str) -> Vec<Problem> {
    let low = text.to_ascii_lowercase();
    let (mut out, mut at) = (vec![], 0);
    while let Some(i) = [low[at..].find("<script"), low[at..].find("<style"), low[at..].find("<!--")].into_iter().flatten().min() {
        let tag = at + i;
        if low[tag..].starts_with("<!--") {
            let Some(end) = low[tag..].find("-->") else { break };
            at = tag + end + 3;
            continue;
        }
        let name = if low[tag..].starts_with("<script") { "script" } else { "style" };
        let Some(head) = low[tag..].find('>') else { break };
        let (from, attrs) = (tag + head + 1, &low[tag..tag + head]);
        let Some(end) = low[from..].find(&format!("</{name}")) else {
            out.push(Problem::new(text, low[..tag].matches('\n').count() + 1, 1, format!("this <{name}> is never closed")));
            break;
        };
        at = from + end;
        let attr = |k: &str| attrs.split(&format!("{k}=")).nth(1).map(|v| v.trim_start_matches(['"', '\'']).split(['"', '\'', ' ']).next().unwrap_or("").to_string());
        let body = &text[from..at];
        let found = match (name, attr("lang").as_deref(), attr("type").as_deref()) {
            ("style", None | Some("css"), _) => css(body),
            ("script", Some("ts" | "typescript"), _) => script(Path::new("x.ts"), body),
            ("script", Some("tsx"), _) => script(Path::new("x.tsx"), body),
            ("script", None | Some("js"), None | Some("module" | "text/javascript" | "application/javascript" | "text/babel")) => script(Path::new("x.js"), body),
            ("script", _, Some("application/json" | "importmap" | "application/ld+json")) if !body.trim().is_empty() && !body.contains("{{") => json(Path::new("x.json"), body),
            _ => vec![],
        };
        let skip = text[..from].matches('\n').count();
        out.extend(found.into_iter().map(|p| Problem { line: p.line + skip, ..p }));
    }
    out
}

fn tree(language: Language, text: &str) -> Option<Tree> {
    let mut p = Parser::new();
    p.set_language(&language).ok()?;
    p.parse(text, None)
}

fn parse(language: Language, text: &str) -> Vec<Problem> {
    let Some(tree) = tree(language, text) else { return vec![] };
    let root = tree.root_node();
    if !root.has_error() {
        return vec![];
    }
    // Brackets explain most broken files better than the parser can.
    if let Some(p) = brackets(root, text) {
        return vec![p];
    }
    let mut out = vec![];
    collect(root, text, &mut out);
    out
}

fn python(text: &str) -> Vec<Problem> {
    let found = parse(tree_sitter_python::LANGUAGE.into(), text);
    if !found.is_empty() {
        return found;
    }
    // The grammar accepts lines that are pushed in for no reason. Python doesn't.
    fn uneven(n: Node, text: &str) -> Option<Problem> {
        let mut c = n.walk();
        let mut depth = (n.kind() == "module").then_some(0);
        for s in n.named_children(&mut c) {
            if matches!(n.kind(), "module" | "block") && s.kind() != "comment" {
                let at = s.start_position();
                let leads = text[..s.start_byte()].rsplit('\n').next().is_some_and(|b| b.trim_matches(['\u{feff}', '\u{c}', ' ', '\t']).is_empty());
                if leads && *depth.get_or_insert(at.column) != at.column {
                    return Some(spot(s, text, "unexpected indentation".into()));
                }
            }
            if let Some(p) = uneven(s, text) {
                return Some(p);
            }
        }
        None
    }
    tree(tree_sitter_python::LANGUAGE.into(), text).and_then(|t| uneven(t.root_node(), text)).into_iter().collect()
}

fn spot(n: Node, text: &str, say: String) -> Problem {
    let at = n.start_position();
    Problem::new(text, at.row + 1, at.column + 1, say)
}

fn collect(n: Node, text: &str, out: &mut Vec<Problem>) {
    if out.len() >= SHOWN || !(n.has_error() || n.is_missing()) {
        return;
    }
    if n.is_missing() {
        out.push(spot(n, text, if n.is_named() { "something is missing here".into() } else { format!("`{}` is missing here", n.kind()) }));
        return;
    }
    if n.is_error() {
        let body = text[n.byte_range()].trim();
        let first = body.lines().next().unwrap_or("");
        out.push(spot(n, text, if body.is_empty() { "this doesn't parse".into() } else if body.len() <= 40 && !body.contains('\n') { format!("unexpected `{first}`") } else { "this doesn't parse from here on".into() }));
        return;
    }
    let mut c = n.walk();
    for child in n.children(&mut c) {
        collect(child, text, out);
    }
}

/// The bracket that is most likely the mistake. Works on tokens, so strings and comments don't count.
fn brackets(root: Node, text: &str) -> Option<Problem> {
    let indent = |row: usize| text.lines().nth(row).map_or(0, |l| l.len() - l.trim_start().len());
    let mut open: Vec<(Node, char)> = vec![];
    let mut odd: Option<(Node, char)> = None;
    let mut c = root.walk();
    loop {
        let n = c.node();
        if n.child_count() == 0 && !n.is_missing() && !n.is_named() {
            let k = n.kind();
            match k {
                "(" | "[" | "{" | "${" => open.push((n, k.chars().last()?)),
                ")" | "]" | "}" => {
                    let want = match k { ")" => '(', "]" => '[', _ => '{' };
                    match open.pop() {
                        None => return Some(spot(n, text, format!("`{k}` closes nothing"))),
                        Some((o, had)) if had != want => {
                            return Some(spot(o, text, format!("`{had}` is never closed, before the `{k}` in line {}", n.start_position().row + 1)));
                        }
                        // A closing bracket that starts its line belongs to an opening one at the same depth.
                        Some((o, had)) => {
                            let (a, b) = (o.start_position().row, n.start_position().row);
                            let leads = text.lines().nth(b).is_some_and(|l| l.trim_start().starts_with(k));
                            if odd.is_none() && a != b && leads && indent(a) > indent(b) {
                                odd = Some((o, had));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if c.goto_first_child() {
            continue;
        }
        while !c.goto_next_sibling() {
            if !c.goto_parent() {
                let (n, k) = open.pop().map(|last| odd.unwrap_or(last))?;
                return Some(spot(n, text, format!("`{k}` is never closed")));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(name: &str, text: &str) -> Vec<(usize, String)> {
        syntax(Path::new(name), text).into_iter().map(|p| (p.line, p.text)).collect()
    }

    #[test]
    fn good_code_is_left_alone() {
        for (n, t) in [
            ("a.ts", "export const a = <T,>(x: T): T => x satisfies T;\nenum E { A = `${1}` as any }\n"),
            ("b.ts", "const t = $derived<{ id: S; on: boolean }[]>([{ id: 'a', on: x.has('b') }]);\nexport type * as T from 't';\nexport { a as if };\n"),
            ("a.tsx", "export default () => <a href=\"}\">{[1].map((x) => <b key={x}>{'{'}</b>)}</a>;\n"),
            ("a.js", "#!/usr/bin/env node\nconst r = /[{(]/g, s = `a ${{ b: '}' }.b} {`; for await (const x of y) {}\n"),
            ("a.py", "def f(x: int | None = None) -> str:\n    match x:\n        case {'a': 1}:\n            return f\"{x!r:>{10}}\"\n    return '{'\n"),
            ("a.rs", "fn main() { let Some(x) = y else { return }; println!(\"{{{x}}}\"); async move || {}; }\n"),
            ("a.go", "package a\n\nfunc F[T any](x T) { go func() {}() }\n"),
            ("A.java", "record A(int x) { sealed interface B permits C {} final class C implements B {} }\n"),
            ("a.cs", "namespace A; class B(int x) { string C => $\"{x:0.0} {{\"; int[] d = [1, 2]; }\n"),
            ("a.json", "{\"a\": [1, 2, {\"b\": null}]}"),
            ("tsconfig.json", "{ // comment\n \"a\": 1, }"),
            ("a.toml", "[a]\nb = { c = 1 }\n[[d]]\n"),
            ("a.css", "@layer x { a::before { content: \"}\"; background: url(data:image/svg+xml;utf8,<svg/>) } &:is(b, c) { d: e } } /* { */"),
            ("a.html", "<!-- <script> { --><style>a { b: c }</style><script>const x = {};</script><script type=\"text/x-template\"><b>{{</b></script><script src=\"x\"></script>"),
            ("a.svelte", "<script lang=\"ts\">\n  let { a }: { a: number } = $props();\n  $: b = a;\n</script>\n{#if a}<b>{a}</b>{/if}\n<style>b { color: red }</style>"),
            ("a.txt", "}}}"),
            ("a.rs", "  \n"),
        ] {
            assert_eq!(of(n, t), [], "{n}");
        }
    }

    #[test]
    fn mistakes_are_found_where_they_are() {
        // The unclosed bracket is the inner one, although the parser only notices at the end of the file.
        assert_eq!(of("a.ts", "function a() {\n  if (b) {\n    c();\n}\n\nfunction d() {}\n"), [(2, "`{` is never closed".into())]);
        assert_eq!(of("a.js", "const a = [1, 2;\n"), [(1, "`[` is never closed".into())]);
        assert_eq!(of("a.js", "a();\n}\nb();\n"), [(2, "`}` closes nothing".into())]);
        assert_eq!(of("a.rs", "fn a() {\n    b(1, (2);\n}\n"), [(2, "`(` is never closed, before the `}` in line 3".into())]);
        let bad = |n: &str, t: &str| of(n, t).first().map(|p| p.0);
        assert_eq!(bad("a.ts", "const a = [\n  1,\n];\nlet b: = 3;\n"), Some(4));
        assert_eq!(bad("a.rs", "fn a() {}\nfn b() { let = 3; }\n"), Some(2));
        assert_eq!(bad("a.go", "package a\n\nfunc F( {\n}\n"), Some(3));
        assert_eq!(bad("A.java", "class A {\n  void f() { int = 3; }\n}\n"), Some(2));
        assert_eq!(bad("a.cs", "class A {\n  void F() { if (true { } }\n}\n"), Some(2));
        assert_eq!(bad("a.py", "x = 1\n    y = 2\n"), Some(2));
        assert_eq!(bad("a.py", "def f()\n    return 1\n"), Some(1));
        assert_eq!(bad("a.js", "const = 5;\n"), Some(1));
        assert_eq!(of("a.json", "{\n  \"a\": 1,\n}"), [(3, "JSON allows no comma before a closing bracket".into())]);
        assert_eq!(bad("a.toml", "a = 1\nb = \n"), Some(2));
        assert_eq!(of("a.css", "a { b: c }\nd { e: f\n\ng { h: i }"), [(2, "`{` is never closed".into())]);
        assert_eq!(bad("a.html", "<p>hi</p>\n<script>\n  const a = {\n  b();\n</script>"), Some(3));
    }

    #[test]
    fn only_new_mistakes_count() {
        let old = syntax(Path::new("a.js"), "const = 5;\n");
        let now = syntax(Path::new("a.js"), "// moved down\nconst = 5;\n");
        assert_eq!(now[0].line, 2);
        assert_eq!(new_ones(&old, now), []);
        assert_eq!(new_ones(&[], old.clone()).len(), old.len());
    }
}
