//! Runs PowerShell commands, in front or in the background, and always takes the whole process tree down with them.

use crate::util::{clip_middle, home, id};
use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::AsyncReadExt;
use tokio_util::sync::CancellationToken;

/// What the model sees of one command. The full text goes to a file.
const SHOWN: usize = 24_000;
/// What is remembered of one command. A server that runs for days drops its oldest output.
const KEPT: usize = 8_000_000;
/// Ended background commands that stay in the list.
const LISTED: usize = 20;

#[cfg(windows)]
pub(crate) mod job {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::JobObjects::*;

    /// Closing the last handle ends every process in the job, including grandchildren.
    pub struct Job(HANDLE);
    unsafe impl Send for Job {}
    unsafe impl Sync for Job {}

    impl Job {
        pub fn new() -> Option<Self> {
            unsafe {
                let job = CreateJobObjectW(None, None).ok()?;
                let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                SetInformationJobObject(job, JobObjectExtendedLimitInformation, &info as *const _ as _, std::mem::size_of_val(&info) as u32).ok()?;
                Some(Self(job))
            }
        }
        pub fn add(&self, process: std::os::windows::io::RawHandle) {
            unsafe {
                let _ = AssignProcessToJobObject(self.0, HANDLE(process));
            }
        }
        pub fn kill(&self) {
            unsafe {
                let _ = TerminateJobObject(self.0, 1);
            }
        }
    }
    impl Drop for Job {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

#[derive(Default)]
struct Out {
    text: String,
    /// Bytes that were dropped from the start.
    dropped: usize,
    /// How far the model has read, counted from the very start.
    read_to: usize,
}

impl Out {
    fn push(&mut self, s: &str) {
        self.text.push_str(s);
        if self.text.len() > KEPT {
            let at = crate::util::floor_char(&self.text, KEPT / 2);
            self.text.drain(..at);
            self.dropped += at;
        }
    }
}

pub struct Proc {
    pub id: String,
    pub command: String,
    /// What it does, in the model's words.
    pub about: String,
    pub started: Instant,
    ended_at: Mutex<Option<Instant>>,
    out: Mutex<Out>,
    pub exit: Mutex<Option<i32>>,
    ended: CancellationToken,
    /// Something waits for its end, so it isn't in the list of background commands.
    front: AtomicBool,
    /// Ghost or the user ended it.
    killed: AtomicBool,
    /// The model knows that it ended.
    told: AtomicBool,
    #[cfg(windows)]
    job: Option<job::Job>,
}

impl Proc {
    pub fn kill(&self) {
        self.killed.store(true, SeqCst);
        #[cfg(windows)]
        if let Some(j) = &self.job {
            j.kill();
        }
        self.ended.cancel();
    }
    pub fn killed(&self) -> bool {
        self.killed.load(SeqCst)
    }
    pub fn tell(&self) {
        self.told.store(true, SeqCst);
    }
    pub fn told(&self) -> bool {
        self.told.load(SeqCst)
    }
    pub fn text(&self) -> String {
        self.out.lock().unwrap().text.clone()
    }
    /// The newest output for the interface, or None when nothing came since `known`.
    pub fn tail(&self, known: Option<usize>, most: usize) -> Option<(String, usize)> {
        let out = self.out.lock().unwrap();
        let end = out.dropped + out.text.len();
        if known == Some(end) {
            return None;
        }
        let from = crate::util::floor_char(&out.text, out.text.len().saturating_sub(most));
        Some((strip_ansi(&out.text[from..]), end))
    }
    /// Only what arrived since the last look.
    pub fn fresh(&self) -> String {
        let mut out = self.out.lock().unwrap();
        let new = out.text.get(out.read_to.saturating_sub(out.dropped)..).unwrap_or("").to_string();
        out.read_to = out.dropped + out.text.len();
        new
    }
    pub async fn ended(&self) {
        self.ended.cancelled().await;
    }
    pub fn running(&self) -> bool {
        self.exit.lock().unwrap().is_none() && !self.ended.is_cancelled()
    }
    pub fn lasted(&self) -> Duration {
        self.ended_at.lock().unwrap().unwrap_or_else(Instant::now) - self.started
    }
    /// "ended with exit code 1", for the model.
    pub fn state(&self) -> String {
        if self.running() {
            "still running".into()
        } else if self.killed() {
            "stopped".into()
        } else {
            format!("ended with exit code {}", self.exit.lock().unwrap().unwrap_or(-1))
        }
    }
}

#[derive(Default)]
pub struct Shells {
    procs: Mutex<HashMap<String, Arc<Proc>>>,
}

pub struct Ran {
    pub text: String,
    pub exit: Option<i32>,
    pub timed_out: bool,
    pub stopped: bool,
    /// Set when the command goes on in the background, under this id.
    pub moved: Option<String>,
}

pub fn powershell() -> &'static str {
    static FOUND: std::sync::OnceLock<&str> = std::sync::OnceLock::new();
    FOUND.get_or_init(|| {
        let modern = std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join("pwsh.exe").is_file()));
        if modern { "pwsh" } else { "powershell" }
    })
}

impl Shells {
    /// Starts a command in the background.
    pub fn spawn(&self, command: &str, about: &str, cwd: &Path, on: Arc<dyn Fn(&str) + Send + Sync>) -> anyhow::Result<Arc<Proc>> {
        let pid = id("sh");
        // A script file avoids every quoting problem a command line would have.
        let dir = home().join("run");
        std::fs::create_dir_all(&dir)?;
        let file = dir.join(format!("{pid}.ps1"));
        let script = format!(
            "\u{feff}[Console]::OutputEncoding = $OutputEncoding = [Text.UTF8Encoding]::new($false)\r\n$ProgressPreference = 'SilentlyContinue'\r\nif ($PSStyle) {{ $PSStyle.OutputRendering = 'PlainText' }}\r\n$global:LASTEXITCODE = 0\r\n$global:GhostOk = $true\r\n& {{\r\n{command}\r\n$global:GhostOk = $?\r\n}}\r\nif ($LASTEXITCODE) {{ exit $LASTEXITCODE }}\r\nif (-not $GhostOk) {{ exit 1 }}\r\n"
        );
        std::fs::write(&file, script)?;

        let mut cmd = tokio::process::Command::new(powershell());
        cmd.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&file)
            .current_dir(cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .env("GIT_PAGER", "cat")
            .env("PAGER", "cat")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("NO_COLOR", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .env("PYTHONUNBUFFERED", "1")
            .env_remove("GHOST_API_KEY")
            .kill_on_drop(true);
        #[cfg(windows)]
        cmd.creation_flags(crate::util::NO_WINDOW);
        let mut child = cmd.spawn()?;

        #[cfg(windows)]
        let job = job::Job::new().inspect(|j| {
            if let Some(h) = child.raw_handle() {
                j.add(h);
            }
        });
        let proc = Arc::new(Proc {
            id: pid.clone(),
            command: command.into(),
            about: about.into(),
            started: Instant::now(),
            ended_at: Mutex::default(),
            out: Mutex::default(),
            exit: Mutex::new(None),
            ended: CancellationToken::new(),
            front: AtomicBool::new(false),
            killed: AtomicBool::new(false),
            told: AtomicBool::new(false),
            #[cfg(windows)]
            job,
        });
        {
            let mut all = self.procs.lock().unwrap();
            let mut old: Vec<(Instant, String)> = all.values().filter(|p| !p.running()).map(|p| (p.started, p.id.clone())).collect();
            old.sort();
            for (_, id) in old.iter().rev().skip(LISTED) {
                all.remove(id);
            }
            all.insert(pid, proc.clone());
        }

        let pump = |mut from: Box<dyn tokio::io::AsyncRead + Send + Unpin>, p: Arc<Proc>, on: Arc<dyn Fn(&str) + Send + Sync>| {
            tokio::spawn(async move {
                let (mut buf, mut held) = ([0u8; 8192], Vec::new());
                while let Ok(n) = from.read(&mut buf).await {
                    if n == 0 {
                        break;
                    }
                    held.extend_from_slice(&buf[..n]);
                    // Hold back a character that was split between two reads.
                    let good = match std::str::from_utf8(&held) {
                        Ok(_) => held.len(),
                        Err(e) if e.error_len().is_none() => e.valid_up_to(),
                        Err(_) => held.len(),
                    };
                    let text = String::from_utf8_lossy(&held[..good]).replace("\r\n", "\n");
                    held.drain(..good);
                    p.out.lock().unwrap().push(&text);
                    on(&text);
                }
            })
        };
        let a = pump(Box::new(child.stdout.take().unwrap()), proc.clone(), on.clone());
        let b = pump(Box::new(child.stderr.take().unwrap()), proc.clone(), on);
        let p = proc.clone();
        tokio::spawn(async move {
            let status = tokio::select! {
                s = child.wait() => s.ok(),
                _ = p.ended.cancelled() => { let _ = child.kill().await; None }
            };
            // A server left running by the command keeps the pipe open. Don't wait for it forever.
            let _ = tokio::time::timeout(Duration::from_millis(700), async { let _ = tokio::join!(a, b); }).await;
            *p.ended_at.lock().unwrap() = Some(Instant::now());
            *p.exit.lock().unwrap() = Some(status.and_then(|s| s.code()).unwrap_or(-1));
            p.ended.cancel();
            let _ = std::fs::remove_file(file);
        });
        Ok(proc)
    }

    /// `aside` moves the command to the background instead of waiting for its end.
    pub async fn run(&self, command: &str, about: &str, cwd: &Path, limit: Duration, cancel: &CancellationToken, aside: &CancellationToken, on: Arc<dyn Fn(&str) + Send + Sync>) -> anyhow::Result<Ran> {
        let p = self.spawn(command, about, cwd, on)?;
        p.front.store(true, SeqCst);
        let (mut timed_out, mut stopped) = (false, false);
        tokio::select! {
            _ = p.ended.cancelled() => {}
            _ = tokio::time::sleep(limit) => timed_out = true,
            _ = cancel.cancelled() => stopped = true,
            _ = aside.cancelled() => {
                p.front.store(false, SeqCst);
                return Ok(Ran { text: p.fresh(), exit: None, timed_out, stopped, moved: Some(p.id.clone()) });
            }
        }
        if timed_out || stopped {
            p.kill();
            tokio::time::sleep(Duration::from_millis(60)).await;
        }
        self.procs.lock().unwrap().remove(&p.id);
        let exit = *p.exit.lock().unwrap();
        Ok(Ran { text: p.text(), exit: if timed_out || stopped { None } else { exit }, timed_out, stopped, moved: None })
    }

    pub fn get(&self, id: &str) -> Option<Arc<Proc>> {
        self.procs.lock().unwrap().get(id).cloned()
    }
    /// Background commands, oldest first. The ended ones too.
    pub fn all(&self) -> Vec<Arc<Proc>> {
        let mut all: Vec<_> = self.procs.lock().unwrap().values().filter(|p| !p.front.load(SeqCst)).cloned().collect();
        all.sort_by_key(|p| p.started);
        all
    }
    pub fn forget(&self, id: &str) {
        let mut all = self.procs.lock().unwrap();
        if all.get(id).is_some_and(|p| !p.running()) {
            all.remove(id);
        }
    }
    pub fn kill_all(&self) {
        for (_, p) in self.procs.lock().unwrap().drain() {
            p.kill();
        }
    }
}

impl Drop for Shells {
    fn drop(&mut self) {
        self.kill_all();
    }
}

pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\u{1b}' {
            // Progress bars redraw a line with a bare carriage return. Keep the last version.
            if c == '\r' && it.peek() != Some(&'\n') {
                let line = out.rfind('\n').map_or(0, |i| i + 1);
                out.truncate(line);
            } else if c != '\r' {
                out.push(c);
            }
            continue;
        }
        match it.next() {
            Some('[') => while it.next().is_some_and(|c| !('@'..='~').contains(&c)) {},
            Some(']') => while it.next().is_some_and(|c| c != '\u{7}' && c != '\u{1b}') {},
            _ => {}
        }
    }
    out
}

/// Shortens long output for the model and says where the rest is.
pub fn for_model(text: &str, dir: &Path) -> String {
    for_model_within(text, dir, SHOWN)
}

pub fn for_model_within(text: &str, dir: &Path, most: usize) -> String {
    let text = strip_ansi(text);
    let text = text.trim_end();
    if text.len() <= most {
        return text.to_string();
    }
    let file = dir.join(format!("{}.txt", id("out")));
    let _ = std::fs::create_dir_all(dir);
    let note = match std::fs::write(&file, text) {
        Ok(_) => format!("\n\n[Full output, {} lines: {}]", text.lines().count(), file.display()),
        Err(_) => String::new(),
    };
    clip_middle(text, most) + &note
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    fn quiet() -> Arc<dyn Fn(&str) + Send + Sync> {
        Arc::new(|_| {})
    }

    #[tokio::test]
    async fn output_exit_codes_quotes_and_timeouts() {
        let (s, c, here) = (Shells::default(), CancellationToken::new(), std::env::temp_dir());
        let long = Duration::from_secs(40);
        let never = CancellationToken::new();
        let (a, b, d, slow) = tokio::join!(
            s.run("Write-Output 'é \"quoted\" $x'", "", &here, long, &c, &never, quiet()),
            s.run("cmd /c 'echo bad 1>&2 & exit 3'", "", &here, long, &c, &never, quiet()),
            s.run("Get-Item C:\\does-not-exist", "", &here, long, &c, &never, quiet()),
            s.run("Start-Sleep 60", "", &here, Duration::from_secs(2), &c, &never, quiet()),
        );
        assert_eq!(a.as_ref().unwrap().text.trim(), "é \"quoted\" $x");
        assert_eq!(a.unwrap().exit, Some(0));
        let b = b.unwrap();
        assert_eq!((b.exit, b.text.trim()), (Some(3), "bad"));
        assert_eq!(d.unwrap().exit, Some(1));
        assert!(slow.unwrap().timed_out);
    }

    #[tokio::test]
    async fn a_command_can_move_to_the_background() {
        let (s, c, aside) = (Shells::default(), CancellationToken::new(), CancellationToken::new());
        let later = aside.clone();
        let here = std::env::temp_dir();
        let (r, _) = tokio::join!(s.run("'first'; Start-Sleep 5; 'second'", "", &here, Duration::from_secs(60), &c, &aside, quiet()), async move {
            tokio::time::sleep(Duration::from_millis(3500)).await;
            later.cancel();
        });
        let r = r.unwrap();
        assert!(!r.stopped && !r.timed_out && r.text.trim() == "first", "{:?}", r.text);
        let p = s.get(&r.moved.unwrap()).unwrap();
        assert!(p.running());
        tokio::time::timeout(Duration::from_secs(20), p.ended.cancelled()).await.unwrap();
        assert_eq!((p.fresh().trim(), *p.exit.lock().unwrap()), ("second", Some(0)));
    }

    #[test]
    fn long_output_drops_its_start_and_keeps_the_place() {
        let mut o = Out::default();
        o.push(&"a".repeat(KEPT - 1));
        o.read_to = o.dropped + o.text.len();
        o.push("bcd");
        assert!(o.text.len() < KEPT && o.text.ends_with("abcd") && o.dropped > 0);
        assert_eq!(&o.text[o.read_to - o.dropped..], "bcd");
    }

    #[test]
    fn ansi_and_progress_bars_are_cleaned() {
        assert_eq!(strip_ansi("\u{1b}[31mred\u{1b}[0m\r\n10%\r100%\n"), "red\n100%\n");
    }
}
