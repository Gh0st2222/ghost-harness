use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

/// Keeps helper programs from flashing a console window.
#[cfg(windows)]
pub const NO_WINDOW: u32 = 0x0800_0000;

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Windows doesn't go to sleep by itself until the returned value is dropped. The screen may still turn off.
pub fn stay_awake() -> std::sync::mpsc::Sender<()> {
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    // The wish belongs to a thread and ends with it.
    std::thread::spawn(move || {
        #[cfg(windows)]
        unsafe {
            use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED};
            SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED);
        }
        let _ = rx.recv();
    });
    tx
}

/// Opening a path on another computer signs in there with the user's Windows account, so text from the model can't do it.
pub fn on_network(path: &str) -> bool {
    let p = path.trim().replace('/', "\\");
    // `\\?\C:\` is this computer. Everything else after `\\` can lead away from it.
    let own = p.strip_prefix(r"\\?\").is_some_and(|p| p.as_bytes().get(1) == Some(&b':'));
    p.starts_with(r"\\") && !own
}

/// Sortable by creation time, short enough to read in a log.
pub fn id(prefix: &str) -> String {
    const SET: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut t = now_ms() as u64;
    let mut head = Vec::new();
    while t > 0 {
        head.push(SET[(t % 36) as usize] as char);
        t /= 36;
    }
    head.reverse();
    let tail: String = (0..6).map(|_| SET[fastrand::usize(..SET.len())] as char).collect();
    format!("{prefix}_{}{tail}", head.into_iter().collect::<String>())
}

/// Where Ghost keeps its data. Not %APPDATA%, which some launchers virtualize.
pub fn home() -> PathBuf {
    std::env::var_os("GHOST_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join(".ghost"))
}

/// Resolves `..` and `.` without touching the disk, so it works for files that don't exist yet.
pub fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

pub fn resolve(base: &Path, given: &str) -> PathBuf {
    let given = given.trim().trim_matches('"');
    if let Some(rest) = given.strip_prefix("~/").or_else(|| given.strip_prefix("~\\")) {
        return normalize(&dirs::home_dir().unwrap_or_default().join(rest));
    }
    normalize(&base.join(given))
}

/// Case-insensitive containment, as Windows paths compare.
pub fn is_inside(path: &Path, dir: &Path) -> bool {
    let low = |p: &Path| p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    let (p, d) = (low(path), low(dir));
    p == d || p.starts_with(&format!("{d}\\"))
}

/// A path as the user would write it: relative to the project when inside it.
pub fn show(path: &Path, base: &Path) -> String {
    if is_inside(path, base) {
        let full = path.to_string_lossy().replace('\\', "/");
        let skip = base.to_string_lossy().trim_end_matches(['\\', '/']).len();
        let rest = full.get(skip..).unwrap_or("").trim_start_matches('/');
        return if rest.is_empty() { ".".into() } else { rest.into() };
    }
    path.to_string_lossy().replace('\\', "/")
}

pub fn floor_char(s: &str, mut i: usize) -> usize {
    i = i.min(s.len());
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// Keeps the start and the end, which is where commands and errors say what matters.
pub fn clip_middle(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let head = floor_char(s, max * 2 / 5);
    let tail = floor_char(s, s.len() - max * 3 / 5);
    let cut = s[head..tail].lines().count();
    format!("{}\n\n[... {cut} lines left out ...]\n\n{}", &s[..head], &s[tail..])
}

pub fn clip(s: &str, max: usize) -> String {
    if s.len() <= max { s.to_string() } else { format!("{}...", &s[..floor_char(s, max)]) }
}

/// Runs a helper program quietly and returns its output, whatever the exit code.
pub async fn run(program: &str, args: &[&str], cwd: &Path, limit: Duration) -> anyhow::Result<std::process::Output> {
    let mut cmd = tokio::process::Command::new(program);
    cmd.args(args).current_dir(cwd).stdin(Stdio::null()).kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(NO_WINDOW);
    Ok(tokio::time::timeout(limit, cmd.output()).await.map_err(|_| anyhow::anyhow!("{program} took longer than {}s", limit.as_secs()))??)
}

/// Models sometimes send JSON with raw newlines, trailing commas or a missing end. Fix those, and only those.
pub fn parse_args(raw: &str) -> Result<serde_json::Value, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(serde_json::json!({}));
    }
    let first = match serde_json::from_str::<serde_json::Value>(raw) {
        // Some models encode the object twice.
        Ok(serde_json::Value::String(inner)) => return parse_args(&inner),
        Ok(v) => return Ok(v),
        Err(e) => e,
    };
    let (mut out, mut stack, mut in_str, mut esc) = (String::with_capacity(raw.len() + 8), vec![], false, false);
    for c in raw.chars() {
        if in_str {
            match c {
                _ if esc => esc = false,
                '\\' => esc = true,
                '"' => in_str = false,
                '\n' => {
                    out.push_str("\\n");
                    continue;
                }
                '\r' => continue,
                '\t' => {
                    out.push_str("\\t");
                    continue;
                }
                _ => {}
            }
            out.push(c);
            continue;
        }
        match c {
            '"' => in_str = true,
            '{' => stack.push('}'),
            '[' => stack.push(']'),
            '}' | ']' => {
                while out.trim_end().ends_with(',') {
                    out.truncate(out.trim_end().len() - 1);
                }
                stack.pop();
            }
            _ => {}
        }
        out.push(c);
    }
    // An unfinished string means the text itself was cut off. Writing half a file would be worse than an error.
    if in_str {
        return Err(format!("the arguments were cut off before the end ({first})"));
    }
    while let Some(close) = stack.pop() {
        while out.trim_end().ends_with(',') {
            out.truncate(out.trim_end().len() - 1);
        }
        out.push(close);
    }
    serde_json::from_str(&out).map_err(|_| first.to_string())
}

/// Machine times in a sentence, such as 2026-12-28T17:00:00.000Z, as the clock on the wall says them.
pub fn local_times(text: &str) -> String {
    static TIME: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"\d{4}-\d\d-\d\dT\d\d:\d\d(:\d\d(\.\d+)?)?(Z|[+-]\d\d:\d\d)").unwrap());
    TIME.replace_all(text, |c: &regex::Captures| {
        let Ok(t) = chrono::DateTime::parse_from_rfc3339(&c[0]) else { return c[0].to_string() };
        let t = t.with_timezone(&chrono::Local);
        t.format(if t.date_naive() == chrono::Local::now().date_naive() { "%H:%M" } else { "%H:%M on %-d %B" }).to_string()
    }).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_on_other_computers() {
        for p in [r"\\host\a.png", "//host/a.png", r"\\?\UNC\host\a.png", r"\\?\GLOBALROOT\Device\Mup\host\a.png", r"\\.\UNC\host\a.png", r" \/host/a.png"] {
            assert!(on_network(p), "{p}");
        }
        for p in [r"C:\a.png", "c:/a.png", "a/b.png", r"\\?\C:\a.png", r"\a.png"] {
            assert!(!on_network(p), "{p}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn the_computer_stays_awake_only_while_wanted() {
        use windows::Win32::System::Power::{CallNtPowerInformation, SystemExecutionState};
        let awake = || {
            let mut s = 0u32;
            let r = unsafe { CallNtPowerInformation(SystemExecutionState, None, 0, Some(&mut s as *mut u32 as _), 4) };
            assert!(r.is_ok());
            s & 1 == 1
        };
        // Another program can want the same, so only the first half is certain.
        let before = awake();
        let wish = stay_awake();
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(awake());
        drop(wish);
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(before || !awake());
    }

    #[test]
    fn repairs_common_json_slips() {
        assert_eq!(parse_args("{\"a\": 1,}").unwrap()["a"], 1);
        assert_eq!(parse_args("{\"a\": \"x\ny\"}").unwrap()["a"], "x\ny");
        assert_eq!(parse_args("{\"a\": [1, 2").unwrap()["a"][1], 2);
        assert_eq!(parse_args("\"{\\\"a\\\":3}\"").unwrap()["a"], 3);
        assert_eq!(parse_args("").unwrap(), serde_json::json!({}));
        assert!(parse_args("{\"content\": \"half a fi").is_err());
    }

    #[test]
    fn containment_ignores_case_and_similar_names() {
        assert!(is_inside(Path::new("C:\\Work\\App\\src"), Path::new("c:/work/app")));
        assert!(!is_inside(Path::new("C:\\Work\\App2"), Path::new("C:\\Work\\App")));
        assert_eq!(normalize(Path::new("C:\\a\\b\\..\\..\\c")), PathBuf::from("C:\\c"));
        assert_eq!(show(Path::new("C:\\Work\\App\\src\\a.rs"), Path::new("C:\\Work\\App")), "src/a.rs");
    }

    #[test]
    fn clipping_respects_characters() {
        let s = "é".repeat(500);
        assert!(clip_middle(&s, 101).contains("left out"));
        assert!(clip(&s, 11).starts_with("ééééé"));
    }
}
