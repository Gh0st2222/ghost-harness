//! Runs PowerShell commands, in front or in the background, and always takes the whole process tree down with them.

use crate::util::{clip_middle, home, id};
use std::collections::HashMap;
use std::ffi::OsStr;
use std::io::Read;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

/// What the model sees of one command. The full text goes to a file.
const SHOWN: usize = 24_000;
/// What is remembered of one command. A server that runs for days drops its oldest output.
const KEPT: usize = 8_000_000;
/// Ended background commands that stay in the list.
const LISTED: usize = 20;
/// What the wrapper returns when only the last statement failed, without an exit code of its own.
const UNSURE: i32 = 71077;
/// Keeps consoles and web pages off the user's screen. See the file.
const QUIET_START: &str = include_str!("start-process.ps1");
/// Programs that build tools leave behind to be faster next time. Nobody needs to hear of them.
const HELPERS: [&str; 7] = ["conhost.exe", "openconsole.exe", "mspdbsrv.exe", "vctip.exe", "vbcscompiler.exe", "msbuild.exe", "git.exe"];

#[cfg(windows)]
pub(crate) mod job {
    use std::collections::{HashMap, HashSet};
    use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    use windows::Win32::System::JobObjects::*;
    use windows::Win32::System::Threading::*;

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
            self.take(HANDLE(process));
        }
        fn take(&self, process: HANDLE) {
            unsafe {
                let _ = AssignProcessToJobObject(self.0, process);
            }
        }
        pub fn kill(&self) {
            unsafe {
                let _ = TerminateJobObject(self.0, 1);
            }
        }
        /// Number and file name of every program that still runs in the job.
        pub fn alive(&self) -> Vec<(u32, String)> {
            // Two counts, which fill the first field together, and then the numbers.
            let mut found = [0usize; 129];
            unsafe {
                if QueryInformationJobObject(Some(self.0), JobObjectBasicProcessIdList, found.as_mut_ptr() as _, std::mem::size_of_val(&found) as u32, None).is_err() {
                    return vec![];
                }
                let listed = (found[0] >> 32).min(128);
                found[1..=listed].iter().filter_map(|&pid| Some((pid as u32, name(pid as u32)?))).collect()
            }
        }
    }

    /// A process that is open, so its number can't go to another one.
    struct Held(HANDLE);
    unsafe impl Send for Held {}
    unsafe impl Sync for Held {}
    impl Held {
        fn open(pid: u32) -> Option<Self> {
            unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA | PROCESS_TERMINATE, false, pid).ok().map(Self) }
        }
        fn born(&self) -> Option<u64> {
            let (mut born, mut a, mut b, mut c) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
            unsafe { GetProcessTimes(self.0, &mut born, &mut a, &mut b, &mut c).ok()? };
            Some((born.dwHighDateTime as u64) << 32 | born.dwLowDateTime as u64)
        }
    }
    impl Drop for Held {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    /// A shell with everything it starts.
    ///
    /// Windows takes the programs that an app from the Microsoft Store starts out of the job, and PowerShell 7 often is one.
    /// Those are found by their parents and put into a job of their own.
    pub struct Tree {
        job: Job,
        strays: Option<(Job, Held, u32, u64)>,
    }

    impl Tree {
        pub fn new(shell: std::os::windows::io::RawHandle, pid: u32, from_store: bool) -> Option<Self> {
            let job = Job::new()?;
            job.add(shell);
            let strays = from_store.then(|| Held::open(pid).and_then(|h| Some((Job::new()?, h.born()?, h))).map(|(j, born, h)| (j, h, pid, born))).flatten();
            Some(Self { job, strays })
        }
        pub fn loses_some(&self) -> bool {
            self.strays.is_some()
        }
        /// Looks for programs that left the job.
        pub fn catch(&self) {
            let Some((job, _, shell, born)) = &self.strays else { return };
            let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
            unsafe {
                let Ok(all) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return };
                let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
                let mut more = Process32FirstW(all, &mut e).is_ok();
                while more {
                    children.entry(e.th32ParentProcessID).or_default().push(e.th32ProcessID);
                    more = Process32NextW(all, &mut e).is_ok();
                }
                let _ = CloseHandle(all);
            }
            let known: HashSet<u32> = job.alive().into_iter().map(|(pid, _)| pid).collect();
            let mut look = vec![(*shell, *born)];
            while let Some((parent, since)) = look.pop() {
                for pid in children.remove(&parent).unwrap_or_default() {
                    let Some(h) = Held::open(pid) else { continue };
                    // An older one only has a parent whose number was given out again.
                    let Some(born) = h.born().filter(|b| *b >= since) else { continue };
                    if !known.contains(&pid) {
                        job.take(h.0);
                    }
                    look.push((pid, born));
                }
            }
        }
        pub fn alive(&self) -> Vec<(u32, String)> {
            let mut all = self.job.alive();
            all.extend(self.strays.iter().flat_map(|s| s.0.alive()));
            all
        }
        pub fn kill(&self) {
            // The shell first, so it can't start anything new.
            self.job.kill();
            self.catch();
            if let Some(s) = &self.strays {
                s.0.kill();
            }
        }
    }

    /// None when the program just ended.
    unsafe fn name(pid: u32) -> Option<String> {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut path, mut len) = ([0u16; 1024], 1024u32);
        let got = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, windows::core::PWSTR(path.as_mut_ptr()), &mut len);
        let _ = CloseHandle(process);
        got.ok()?;
        Some(String::from_utf16_lossy(&path[..len as usize]).rsplit('\\').next()?.to_string())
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
    /// It wrote something to the error output.
    complained: AtomicBool,
    #[cfg(windows)]
    tree: Option<job::Tree>,
}

impl Proc {
    pub fn kill(&self) {
        self.killed.store(true, SeqCst);
        self.sweep();
        self.ended.cancel();
    }
    /// Ends every program the command started.
    fn sweep(&self) {
        #[cfg(windows)]
        if let Some(j) = &self.tree {
            j.kill();
        }
    }
    fn catch(&self) {
        #[cfg(windows)]
        if let Some(t) = &self.tree {
            t.catch();
        }
    }
    /// Programs that go on although the command itself has ended, such as one started with Start-Process.
    pub fn left(&self) -> Vec<(u32, String)> {
        #[cfg(windows)]
        if let (false, Some(j)) = (self.running(), &self.tree) {
            return j.alive().into_iter().filter(|(_, n)| !HELPERS.contains(&n.to_lowercase().as_str())).collect();
        }
        vec![]
    }
    /// The same in words: "qemu.exe (7528)".
    pub fn left_names(&self) -> String {
        self.left().iter().take(6).map(|(pid, n)| format!("{n} ({pid})")).collect::<Vec<_>>().join(", ")
    }
    /// Whether it still uses the computer, itself or through what it left running.
    pub fn busy(&self) -> bool {
        self.running() || !self.left().is_empty()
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
        let end = *self.ended_at.lock().unwrap();
        end.filter(|_| self.left().is_empty()).unwrap_or_else(Instant::now) - self.started
    }
    /// "ended with exit code 1", for the model.
    pub fn state(&self) -> String {
        let left = self.left_names();
        if self.running() {
            "still running".into()
        } else if self.killed() {
            "stopped".into()
        } else if !left.is_empty() {
            format!("ended, but left programs running: {left}")
        } else {
            format!("ended with exit code {}", self.exit.lock().unwrap().unwrap_or(-1))
        }
    }
}

#[derive(Default)]
pub struct Shells {
    procs: Mutex<HashMap<String, Arc<Proc>>>,
    /// The folder the user chose. Commands find it as GHOST_PROJECT, because they may run in a copy of it.
    home: String,
}

pub struct Ran {
    pub text: String,
    pub exit: Option<i32>,
    pub timed_out: bool,
    pub stopped: bool,
    /// Set when the command goes on in the background, under this id.
    pub moved: Option<String>,
    /// The id and the names of programs that go on after the command ended.
    pub left: Option<(String, String)>,
}

pub fn powershell() -> &'static Path {
    static FOUND: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    FOUND.get_or_init(|| match modern() {
        Some(d) => d.join("pwsh.exe"),
        None => std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32\\WindowsPowerShell\\v1.0\\powershell.exe"),
    })
}

/// The folder of PowerShell 7.
fn modern() -> Option<std::path::PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).find(|d| d.join("pwsh.exe").is_file())
}

/// Whether the shell is an app from the Microsoft Store.
#[cfg(windows)]
fn from_store() -> bool {
    static STORE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *STORE.get_or_init(|| modern().is_some_and(|d| d.to_string_lossy().to_lowercase().contains("windowsapps")))
}

impl Shells {
    pub fn new(home: &str) -> Self {
        Self { home: home.into(), procs: Default::default() }
    }

    /// Starts a command in the background. `hidden` keeps its windows, and those of everything it starts, off the user's screen.
    pub fn spawn(&self, command: &str, about: &str, cwd: &Path, hidden: bool, on: Arc<dyn Fn(&str) + Send + Sync>) -> anyhow::Result<Arc<Proc>> {
        let pid = id("sh");
        // A script file avoids every quoting problem a command line would have.
        let dir = home().join("run");
        std::fs::create_dir_all(&dir)?;
        let file = dir.join(format!("{pid}.ps1"));
        let desk = if hidden { ghost_screen::desk::own() } else { None };
        let before = if desk.is_some() { QUIET_START.replace('\n', "\r\n") } else { String::new() };
        let script = format!(
            "\u{feff}[Console]::OutputEncoding = $OutputEncoding = [Text.UTF8Encoding]::new($false)\r\n$ProgressPreference = 'SilentlyContinue'\r\nif ($PSStyle) {{ $PSStyle.OutputRendering = 'PlainText' }}\r\n$global:LASTEXITCODE = 0\r\n$global:GhostOk = $true\r\n{before}& {{\r\n{command}\r\n$global:GhostOk = $?\r\n}}\r\nif ($LASTEXITCODE) {{ exit $LASTEXITCODE }}\r\nif (-not $GhostOk) {{ exit {UNSURE} }}\r\n"
        );
        std::fs::write(&file, script)?;

        let args = ["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"].map(OsStr::new).into_iter().chain([file.as_os_str()]).collect::<Vec<_>>();
        let env = [
            ("GIT_PAGER", Some("cat")),
            ("PAGER", Some("cat")),
            ("GIT_TERMINAL_PROMPT", Some("0")),
            ("NO_COLOR", Some("1")),
            ("PYTHONIOENCODING", Some("utf-8")),
            ("PYTHONUNBUFFERED", Some("1")),
            // Build servers would outlive the command.
            ("MSBUILDDISABLENODEREUSE", Some("1")),
            ("DOTNET_CLI_USE_MSBUILD_SERVER", Some("0")),
            ("UseSharedCompilation", Some("false")),
            ("GHOST_API_KEY", None),
            ("GHOST_PROJECT", Some(self.home.as_str()).filter(|h| !h.is_empty())),
        ];
        let child = ghost_screen::desk::start(powershell(), &args, cwd, &env, desk)?;
        let tree = job::Tree::new(child.process.as_raw_handle(), child.pid, from_store());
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
            complained: AtomicBool::new(false),
            #[cfg(windows)]
            tree,
        });
        #[cfg(windows)]
        if proc.tree.as_ref().is_some_and(|t| t.loses_some()) {
            let p = proc.clone();
            tokio::spawn(async move {
                let mut pause = 50;
                while p.running() {
                    tokio::time::sleep(Duration::from_millis(pause)).await;
                    pause = (pause * 2).min(1000);
                    let q = p.clone();
                    let _ = tokio::task::spawn_blocking(move || q.catch()).await;
                }
            });
        }
        {
            let mut all = self.procs.lock().unwrap();
            let mut old: Vec<(Instant, String)> = all.values().filter(|p| !p.busy()).map(|p| (p.started, p.id.clone())).collect();
            old.sort();
            for (_, id) in old.iter().rev().skip(LISTED) {
                if let Some(p) = all.remove(id) {
                    p.sweep();
                }
            }
            all.insert(pid, proc.clone());
        }

        // Pipes and processes are waited for on threads of their own. They end with the command and what it left running.
        let pump = |mut from: std::fs::File, p: Arc<Proc>, on: Arc<dyn Fn(&str) + Send + Sync>, errors: bool| {
            let (done, end) = tokio::sync::oneshot::channel::<()>();
            std::thread::spawn(move || {
                let _done = done;
                let (mut buf, mut held) = ([0u8; 8192], Vec::new());
                while let Ok(n) = from.read(&mut buf) {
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
                    if errors && !text.trim().is_empty() {
                        p.complained.store(true, SeqCst);
                    }
                    on(&text);
                }
            });
            end
        };
        let a = pump(child.out, proc.clone(), on.clone(), false);
        let b = pump(child.err, proc.clone(), on, true);
        let (over, end) = tokio::sync::oneshot::channel();
        let process = child.process;
        std::thread::spawn(move || over.send(ghost_screen::desk::Started::wait(&process)));
        let p = proc.clone();
        tokio::spawn(async move {
            let status = tokio::select! {
                s = end => s.ok().flatten(),
                _ = p.ended.cancelled() => None,
            };
            // A server left running by the command keeps the pipe open. Don't wait for it forever.
            let _ = tokio::time::timeout(Duration::from_millis(700), async { let _ = tokio::join!(a, b); }).await;
            // While the output was still open, there was time to find what it left behind.
            p.catch();
            *p.ended_at.lock().unwrap() = Some(Instant::now());
            let code = status.unwrap_or(-1);
            // Looking for something that isn't there, with the error silenced on purpose, is an answer and no failure.
            let meant = !p.complained.load(SeqCst) && !p.command.contains("2>&1") && !p.command.contains("*>");
            *p.exit.lock().unwrap() = Some(if code == UNSURE { i32::from(!meant) } else { code });
            p.ended.cancel();
            let _ = std::fs::remove_file(file);
        });
        Ok(proc)
    }

    /// `aside` moves the command to the background instead of waiting for its end.
    #[allow(clippy::too_many_arguments)]
    pub async fn run(&self, command: &str, about: &str, cwd: &Path, hidden: bool, limit: Duration, cancel: &CancellationToken, aside: &CancellationToken, on: Arc<dyn Fn(&str) + Send + Sync>) -> anyhow::Result<Ran> {
        let p = self.spawn(command, about, cwd, hidden, on)?;
        p.front.store(true, SeqCst);
        let (mut timed_out, mut stopped) = (false, false);
        tokio::select! {
            _ = p.ended.cancelled() => {}
            _ = tokio::time::sleep(limit) => timed_out = true,
            _ = cancel.cancelled() => stopped = true,
            _ = aside.cancelled() => {
                p.front.store(false, SeqCst);
                return Ok(Ran { text: p.fresh(), exit: None, timed_out, stopped, moved: Some(p.id.clone()), left: None });
            }
        }
        if timed_out || stopped {
            p.kill();
            tokio::time::sleep(Duration::from_millis(60)).await;
        } else if !p.left().is_empty() {
            // A program may just be on its way out.
            tokio::time::sleep(Duration::from_millis(400)).await;
        }
        let names = if timed_out || stopped { String::new() } else { p.left_names() };
        let left = (!names.is_empty()).then(|| (p.id.clone(), names));
        if left.is_some() {
            // It stays in the list, so the user and the agent can see it and end it.
            p.front.store(false, SeqCst);
        } else {
            self.procs.lock().unwrap().remove(&p.id);
            p.sweep();
        }
        let exit = *p.exit.lock().unwrap();
        Ok(Ran { text: p.text(), exit: if timed_out || stopped { None } else { exit }, timed_out, stopped, moved: None, left })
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
    /// Every program that runs because of a command.
    pub fn pids(&self) -> Vec<u32> {
        self.procs.lock().unwrap().values().filter_map(|p| p.tree.as_ref()).flat_map(|t| t.alive()).map(|(pid, _)| pid).collect()
    }
    pub fn forget(&self, id: &str) {
        let mut all = self.procs.lock().unwrap();
        if all.get(id).is_some_and(|p| !p.busy()) {
            if let Some(p) = all.remove(id) {
                p.sweep();
            }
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

/// Stands before each new output of a command that is repeated.
const AGAIN: char = '\u{1e}';

/// A script that repeats the command until its output matches. It only prints what changed.
pub fn until(command: &str, until: &str, every: u64) -> String {
    format!(
        "try {{ $ghostUntil = [regex]::new('{}', 'IgnoreCase, Multiline') }} catch {{ 'until isn''t a regular expression: ' + $_.Exception.InnerException.Message; exit 1 }}\r\n$ghostLast = $null\r\nwhile ($true) {{\r\n$ghostNow = (& {{\r\n{command}\r\n}} 2>&1 | Out-String).TrimEnd()\r\nif ($ghostNow -cne $ghostLast) {{ \"$([char]0x1e)$ghostNow\"; $ghostLast = $ghostNow }}\r\nif ($ghostUntil.IsMatch($ghostNow)) {{ exit 0 }}\r\nStart-Sleep -Seconds {every}\r\n}}",
        until.replace('\'', "''")
    )
}

/// The last output of such a command. All of it for any other.
pub fn newest(text: &str) -> &str {
    text.rsplit(AGAIN).next().unwrap_or(text)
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
            } else if c != '\r' && c != AGAIN {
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
            s.run("Write-Output 'é \"quoted\" $x'", "", &here, true, long, &c, &never, quiet()),
            s.run("cmd /c 'echo bad 1>&2 & exit 3'", "", &here, true, long, &c, &never, quiet()),
            s.run("Get-Item C:\\does-not-exist", "", &here, false, long, &c, &never, quiet()),
            s.run("Start-Sleep 60", "", &here, true, Duration::from_secs(2), &c, &never, quiet()),
        );
        assert_eq!(a.as_ref().unwrap().text.trim(), "é \"quoted\" $x");
        assert_eq!(a.unwrap().exit, Some(0));
        let b = b.unwrap();
        assert_eq!((b.exit, b.text.trim()), (Some(3), "bad"));
        assert_eq!(d.unwrap().exit, Some(1));
        assert!(slow.unwrap().timed_out);
    }

    #[tokio::test]
    async fn repeats_until_it_is_there() {
        let (s, c, never, d) = (Shells::default(), CancellationToken::new(), CancellationToken::new(), tempfile::tempdir().unwrap());
        let count = "$n = 1 + [int](Get-Content n.txt -ErrorAction SilentlyContinue); $n | Set-Content n.txt; \"try $n it's\"";
        let run = |cmd: String, secs| { let (s, c, never, d) = (&s, &c, &never, d.path()); async move { s.run(&cmd, "", d, true, Duration::from_secs(secs), c, never, quiet()).await.unwrap() } };
        let r = run(until(count, "^TRY [3-9] it's$", 1), 40).await;
        assert_eq!((r.exit, newest(&r.text).trim()), (Some(0), "try 3 it's"));
        assert!(strip_ansi(&r.text).starts_with("try 1 it's\ntry 2"));
        let (never_there, wrong) = tokio::join!(run(until("'still building'", "done", 1), 4), run(until("1", "(", 1), 40));
        assert!(never_there.timed_out && newest(&never_there.text).trim() == "still building");
        assert!(wrong.exit == Some(1) && wrong.text.contains("isn't a regular expression"), "{}", wrong.text);
    }

    #[tokio::test]
    async fn a_command_can_move_to_the_background() {
        let (s, c, aside) = (Shells::default(), CancellationToken::new(), CancellationToken::new());
        let later = aside.clone();
        let here = std::env::temp_dir();
        let (r, _) = tokio::join!(s.run("'first'; Start-Sleep 5; 'second'", "", &here, true, Duration::from_secs(60), &c, &aside, quiet()), async move {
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

    #[tokio::test]
    async fn looking_in_vain_is_no_failure() {
        let (s, c, here, long) = (Shells::default(), CancellationToken::new(), std::env::temp_dir(), Duration::from_secs(40));
        let never = CancellationToken::new();
        let (a, b, d) = tokio::join!(
            s.run("Get-Item C:\\does-not-exist -ErrorAction SilentlyContinue", "", &here, true, long, &c, &never, quiet()),
            s.run("Get-Item C:\\does-not-exist 2>&1", "", &here, true, long, &c, &never, quiet()),
            s.run("Get-Item C:\\does-not-exist -ErrorAction SilentlyContinue; cmd /c exit 4", "", &here, true, long, &c, &never, quiet()),
        );
        assert_eq!([a, b, d].map(|r| r.unwrap().exit), [Some(0), Some(1), Some(4)]);
    }

    #[tokio::test]
    async fn programs_left_running_are_listed_and_can_be_ended() {
        let (s, c, here) = (Shells::default(), CancellationToken::new(), std::env::temp_dir());
        let never = CancellationToken::new();
        let run = |how: &str| format!("Start-Process ping -ArgumentList '-n','60','127.0.0.1' {how}; 'started'");
        let (held, hidden) = (run("-NoNewWindow"), run("-WindowStyle Hidden"));
        let (a, b) = tokio::join!(
            s.run(&held, "", &here, true, Duration::from_secs(40), &c, &never, quiet()),
            s.run(&hidden, "", &here, true, Duration::from_secs(40), &c, &never, quiet()),
        );
        for r in [a.unwrap(), b.unwrap()] {
            assert_eq!(r.exit, Some(0));
            let (id, names) = r.left.expect("ping should still run");
            assert!(names.to_lowercase().contains("ping.exe ("), "{names}");
            let p = s.get(&id).unwrap();
            assert!(p.busy() && !p.running() && p.state().contains("left programs running"));
            s.forget(&id);
            assert!(s.get(&id).is_some(), "what still runs can't be forgotten");
            p.kill();
            tokio::time::sleep(Duration::from_millis(500)).await;
            assert!(!p.busy());
            s.forget(&id);
            assert!(s.get(&id).is_none());
        }
        assert!(s.all().is_empty());
    }

    #[tokio::test]
    async fn on_the_hidden_screen_consoles_and_pages_stay_away_from_the_user() {
        let (s, c, here, never) = (Shells::default(), CancellationToken::new(), std::env::temp_dir(), CancellationToken::new());
        let script = "$a = 'x'; Start-Process ping '-n 40 127.0.0.1'; $p = start cmd -ArgumentList '/c', 'exit 5' -PassThru -Wait; \"code $($p.ExitCode)\"; Start-Process -FilePath findstr.exe -ArgumentList '/?' -Wait -RedirectStandardOutput $env:TEMP\\ghost-redirect-test.txt; (Get-Item $env:TEMP\\ghost-redirect-test.txt).Length -gt 100; Remove-Item $env:TEMP\\ghost-redirect-test.txt; (Get-CimInstance Win32_Process -Filter \"ParentProcessId=$PID and Name='ping.exe'\").Name";
        let (r, page) = tokio::join!(
            s.run(script, "", &here, true, Duration::from_secs(40), &c, &never, quiet()),
            s.run("Start-Process https://example.com", "", &here, true, Duration::from_secs(40), &c, &never, quiet()),
        );
        let (r, page) = (r.unwrap(), page.unwrap());
        assert!(r.text.contains("code 5") && r.text.contains("True") && r.text.contains("PING.EXE") || r.text.contains("ping.exe"), "{}", r.text);
        // Its console is Ghost's own, so what it writes arrives here instead of in a window.
        assert!(r.text.contains("127.0.0.1"), "{}", r.text);
        assert!(page.exit != Some(0) && page.text.contains("on_screen: true"), "{}", page.text);
        s.get(&r.left.unwrap().0).unwrap().kill();
    }

    #[tokio::test]
    async fn stopping_takes_every_program_down() {
        let (s, c, here) = (Shells::default(), CancellationToken::new(), std::env::temp_dir());
        // One started directly and one by a program in between.
        let r = s.run("cmd /c 'ping -n 61 127.0.0.1 >nul & ping -n 61 127.0.0.1'", "", &here, true, Duration::from_secs(5), &c, &CancellationToken::new(), quiet()).await.unwrap();
        assert!(r.timed_out);
        let p = s.spawn("ping -n 62 127.0.0.1", "", &here, true, quiet()).unwrap();
        tokio::time::sleep(Duration::from_secs(4)).await;
        p.kill();
        tokio::time::sleep(Duration::from_millis(500)).await;
        let q = s.run("(Get-CimInstance Win32_Process -Filter \"Name='ping.exe'\").CommandLine", "", &here, true, Duration::from_secs(40), &c, &CancellationToken::new(), quiet()).await.unwrap();
        assert!(!q.text.contains("-n 61") && !q.text.contains("-n 62"), "{}", q.text);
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
