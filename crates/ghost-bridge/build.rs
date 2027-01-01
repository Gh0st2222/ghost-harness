//! Takes the functions of today's window as they are and makes them answer by name, so both windows always do the same.

use std::fmt::Write;
use std::path::Path;

fn camel(s: &str) -> String {
    let mut up = false;
    s.chars().filter_map(|c| if c == '_' { up = true; None } else if std::mem::take(&mut up) { Some(c.to_ascii_uppercase()) } else { Some(c) }).collect()
}

/// Cuts "a: X<Y, Z>, b: C" at the commas between the arguments.
fn args(s: &str) -> Vec<(String, String)> {
    let (mut out, mut depth, mut from) = (vec![], 0, 0);
    for (i, c) in s.char_indices().chain([(s.len(), ',')]) {
        match c {
            '<' | '(' | '[' => depth += 1,
            '>' | ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                if let Some((n, t)) = s[from..i].split_once(':') {
                    out.push((n.trim().to_string(), t.trim().to_string()));
                }
                from = i + 1;
            }
            _ => {}
        }
    }
    out
}

fn main() {
    let src = Path::new("../../app/src-tauri/src");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=build.rs");
    for name in ["commands", "notice", "terminal", "update"] {
        let file = src.join(format!("{name}.rs"));
        println!("cargo:rerun-if-changed={}", file.display());
        let text = std::fs::read_to_string(&file).unwrap().replace("\r\n", "\n");
        // The tests belong to the other window, which runs them.
        let text = text.split("\n#[cfg(test)]\nmod tests").next().unwrap();
        let (mut code, mut by_name, mut n) = (String::from("use crate::{tauri, tauri_plugin_opener};\n"), String::new(), 0);
        let mut lines = text.lines().filter(|l| !l.starts_with("//!")).peekable();
        while let Some(l) = lines.next() {
            if l != "#[tauri::command]" {
                writeln!(code, "{l}").unwrap();
                continue;
            }
            let sig = lines.next().unwrap();
            writeln!(code, "{sig}").unwrap();
            let rest = sig.strip_prefix("async fn ").unwrap_or_else(|| panic!("not understood: {sig}"));
            let (f, rest) = rest.split_once('(').unwrap();
            let (list, result) = match rest.rsplit_once(") -> ") { Some((a, _)) => (a, true), None => (rest.rsplit_once(')').unwrap().0, false) };
            let given: Vec<String> = args(list).iter().map(|(a, t)| match t.as_str() {
                t if t.starts_with("State<") => "h.state::<App>()".into(),
                "AppHandle" => "h.clone()".into(),
                "WebviewWindow" => "h.get_webview_window(\"main\").ok_or(\"There is no window.\")?".into(),
                _ => format!("crate::arg(&a, \"{}\")?", camel(a)),
            }).collect();
            let call = format!("{f}({}).await", given.join(", "));
            writeln!(by_name, "        \"{f}\" => {},", if result { format!("crate::out({call})") } else { format!("{{ {call}; Ok(Value::Null) }}") }).unwrap();
            n += 1;
        }
        if name == "commands" {
            assert!(n > 100, "only {n} functions were found");
            write!(code, "\npub async fn call(h: AppHandle, name: &str, a: Value) -> Res<Value> {{\n    match name {{\n{by_name}        _ => Err(format!(\"Ghost doesn't know \\\"{{name}}\\\".\")),\n    }}\n}}\n").unwrap();
        }
        std::fs::write(out.join(format!("{name}.rs")), code).unwrap();
    }
}
