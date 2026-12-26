//! A second Windows desktop that nobody sees. Programs that start there can't take the user's mouse, keyboard or focus,
//! and nothing of them appears on the screen. Ghost still gets pictures of them and can use them.

use anyhow::Context;
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::JobObjects::*;
use windows::Win32::System::StationsAndDesktops::*;
use windows::Win32::System::Threading::*;

pub struct Desk {
    handle: HDESK,
    name: Vec<u16>,
    /// Ends what was opened here when Ghost ends, even if it crashes.
    job: Option<HANDLE>,
}
unsafe impl Send for Desk {}
unsafe impl Sync for Desk {}

/// The hidden desktop of this app. It's there until the app ends. None if Windows doesn't give one.
pub fn own() -> Option<&'static Desk> {
    static OWN: OnceLock<Option<Desk>> = OnceLock::new();
    OWN.get_or_init(|| Desk::new(&format!("Ghost-{}", std::process::id())).ok()).as_ref()
}

fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}

impl Desk {
    fn new(name: &str) -> anyhow::Result<Self> {
        let plain = wide(name);
        const ALL: u32 = 0x01FF | 0x000F_0000; // Every right on a desktop, and on the object itself.
        let handle = unsafe { CreateDesktopW(PCWSTR(plain.as_ptr()), PCWSTR::null(), None, DESKTOP_CONTROL_FLAGS(0), ALL, None) }?;
        let job = unsafe {
            let info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION { BasicLimitInformation: JOBOBJECT_BASIC_LIMIT_INFORMATION { LimitFlags: JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, ..Default::default() }, ..Default::default() };
            CreateJobObjectW(None, None).ok().filter(|j| SetInformationJobObject(*j, JobObjectExtendedLimitInformation, &info as *const _ as _, std::mem::size_of_val(&info) as u32).is_ok())
        };
        Ok(Self { handle, name: wide(format!("WinSta0\\{name}")), job })
    }

    /// Moves the calling thread here. Works only before the thread has made a window.
    pub fn enter(&self) -> bool {
        unsafe { SetThreadDesktop(self.handle).is_ok() }
    }

    /// Does something on a thread of its own that sees this desktop.
    pub fn with<T: Send>(&self, f: impl FnOnce() -> T + Send) -> Option<T> {
        std::thread::scope(|s| s.spawn(|| self.enter().then(f)).join().ok().flatten())
    }
}

impl Desk {
    /// Opens a program or a file the way a double click would, on this desktop. Returns the number of the program, or of the one that opens it.
    /// It ends together with Ghost, because nobody could see or close it afterwards.
    pub fn open(&self, target: &str, args: &str) -> anyhow::Result<u32> {
        let exe = find_program(target);
        // Everything that isn't a program goes through Windows' own list of what opens what.
        let line = match &exe {
            Some(p) => format!("\"{}\" {args}", p.display()),
            None => {
                let special = ['"', '%', '&', '|', '<', '>', '^'];
                anyhow::ensure!(!target.contains(special) && !args.contains(&special[1..]), "\"{target}\" isn't a program. Give the path of the program that opens it, and the file in `args`.");
                format!("cmd.exe /d /c start \"\" \"{target}\" {args}")
            }
        };
        // A console would open in the user's terminal, so it gets no window.
        let flags = if exe.as_ref().is_none_or(|p| console_program(p)) { CREATE_NO_WINDOW } else { PROCESS_CREATION_FLAGS(0) };
        let (mut line, mut name) = (wide(&line), self.name.clone());
        let dir = exe.as_ref().and_then(|p| p.parent()).map(wide);
        unsafe {
            let info = STARTUPINFOW { cb: std::mem::size_of::<STARTUPINFOW>() as u32, lpDesktop: PWSTR(name.as_mut_ptr()), ..Default::default() };
            let mut made = PROCESS_INFORMATION::default();
            CreateProcessW(None, Some(PWSTR(line.as_mut_ptr())), None, None, false, flags | CREATE_SUSPENDED, None, dir.as_ref().map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr())), &info, &mut made).map_err(|e| anyhow::anyhow!("Windows couldn't start \"{target}\": {}", e.message()))?;
            if let Some(job) = &self.job {
                let _ = AssignProcessToJobObject(*job, made.hProcess);
            }
            ResumeThread(made.hThread);
            let _ = CloseHandle(made.hThread);
            let _ = CloseHandle(made.hProcess);
            Ok(made.dwProcessId)
        }
    }
}

/// The program that a name stands for: a path, something in PATH, or what an installer has registered, such as "msedge".
fn find_program(target: &str) -> Option<PathBuf> {
    let is_exe = |p: &Path| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) && p.is_file();
    let named = if Path::new(target).extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) { PathBuf::from(target) } else { PathBuf::from(format!("{target}.exe")) };
    if named.is_absolute() {
        return Some(named).filter(|p| is_exe(p));
    }
    if named.components().count() > 1 {
        return None;
    }
    let found = std::env::var_os("PATH").and_then(|all| std::env::split_paths(&all).map(|d| d.join(&named)).find(|p| is_exe(p)));
    found.or_else(|| {
        use windows::Win32::System::Registry::*;
        let key = wide(format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{}", named.display()));
        [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|root| unsafe {
            let (mut buf, mut size) = ([0u16; 1024], 2048u32);
            RegGetValueW(root, PCWSTR(key.as_ptr()), PCWSTR::null(), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as _), Some(&mut size)).ok().ok()?;
            let text = String::from_utf16_lossy(&buf[..(size as usize / 2).saturating_sub(1)]);
            Some(PathBuf::from(text.trim_matches('"'))).filter(|p| is_exe(p))
        })
    })
}

/// Whether Windows gives a program a console, which its file says.
fn console_program(path: &Path) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    let read = || -> std::io::Result<u16> {
        let (mut f, mut at, mut kind) = (File::open(path)?, [0u8; 4], [0u8; 2]);
        f.seek(SeekFrom::Start(0x3C))?;
        f.read_exact(&mut at)?;
        f.seek(SeekFrom::Start(u32::from_le_bytes(at) as u64 + 0x5C))?;
        f.read_exact(&mut kind)?;
        Ok(u16::from_le_bytes(kind))
    };
    read().is_ok_and(|k| k == 3)
}

/// A program that was started with its output connected to Ghost.
pub struct Started {
    pub process: OwnedHandle,
    pub pid: u32,
    pub out: File,
    pub err: File,
}

impl Started {
    /// Waits for the end and returns the exit code.
    pub fn wait(process: &OwnedHandle) -> Option<i32> {
        unsafe {
            let h = HANDLE(process.as_raw_handle());
            WaitForSingleObject(h, INFINITE);
            let mut code = 0u32;
            GetExitCodeProcess(h, &mut code).ok()?;
            Some(code as i32)
        }
    }
}

/// One argument the way C programs take a command line apart.
fn quoted(arg: &OsStr) -> Vec<u16> {
    let (mut out, mut slashes) = (vec![b'"' as u16], 0);
    for c in arg.encode_wide() {
        if c == b'\\' as u16 {
            slashes += 1;
        } else {
            if c == b'"' as u16 {
                out.extend(std::iter::repeat_n(b'\\' as u16, slashes + 1));
            }
            slashes = 0;
        }
        out.push(c);
    }
    out.extend(std::iter::repeat_n(b'\\' as u16, slashes));
    out.push(b'"' as u16);
    out
}

/// The block Windows wants: "NAME=value", each ended by a zero, sorted by name, with another zero at the end.
fn block(changes: &[(&str, Option<&str>)]) -> Vec<u16> {
    let mut all: BTreeMap<String, (OsString, OsString)> = std::env::vars_os().map(|(k, v)| (k.to_string_lossy().to_uppercase(), (k, v))).collect();
    for (k, v) in changes {
        all.remove(&k.to_uppercase());
        if let Some(v) = v {
            all.insert(k.to_uppercase(), (k.into(), v.into()));
        }
    }
    let mut out: Vec<u16> = all.into_values().flat_map(|(k, v)| k.encode_wide().chain([b'=' as u16]).chain(v.encode_wide()).chain([0]).collect::<Vec<_>>()).collect();
    out.push(0);
    out
}

/// Starts a console program without a console window. With a desktop, it and everything it starts open their windows there.
/// Rust's own way to start programs can't choose a desktop.
pub fn start(program: &Path, args: &[&OsStr], cwd: &Path, env: &[(&str, Option<&str>)], desk: Option<&Desk>) -> anyhow::Result<Started> {
    let pipe = || -> anyhow::Result<(File, OwnedHandle)> {
        let (r, w) = std::io::pipe()?;
        let (r, w): (OwnedHandle, OwnedHandle) = (r.into(), w.into());
        unsafe { SetHandleInformation(HANDLE(w.as_raw_handle()), HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT) }?;
        Ok((r.into(), w))
    };
    let nothing = File::open("NUL")?;
    unsafe { SetHandleInformation(HANDLE(nothing.as_raw_handle()), HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT) }?;
    let ((out, out_w), (err, err_w)) = (pipe()?, pipe()?);
    let mut line = quoted(program.as_os_str());
    for a in args {
        line.push(b' ' as u16);
        line.extend(quoted(a));
    }
    line.push(0);
    let (dir, vars) = (wide(cwd), block(env));
    let mut name = desk.map(|d| d.name.clone());
    unsafe {
        // Only these three go to the new program. Without the list, it would also get those of a program that starts at the same moment.
        let mut pass = [HANDLE(nothing.as_raw_handle()), HANDLE(out_w.as_raw_handle()), HANDLE(err_w.as_raw_handle())];
        let mut size = 0;
        let _ = InitializeProcThreadAttributeList(None, 1, None, &mut size);
        let mut room = vec![0usize; size.div_ceil(8)];
        let list = LPPROC_THREAD_ATTRIBUTE_LIST(room.as_mut_ptr() as _);
        InitializeProcThreadAttributeList(Some(list), 1, None, &mut size)?;
        UpdateProcThreadAttribute(list, 0, PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize, Some(pass.as_mut_ptr() as _), std::mem::size_of_val(&pass), None, None)?;
        let info = STARTUPINFOEXW {
            StartupInfo: STARTUPINFOW {
                cb: std::mem::size_of::<STARTUPINFOEXW>() as u32,
                lpDesktop: name.as_mut().map_or(PWSTR::null(), |n| PWSTR(n.as_mut_ptr())),
                dwFlags: STARTF_USESTDHANDLES,
                hStdInput: pass[0],
                hStdOutput: pass[1],
                hStdError: pass[2],
                ..Default::default()
            },
            lpAttributeList: list,
        };
        let mut made = PROCESS_INFORMATION::default();
        let flags = CREATE_NO_WINDOW | CREATE_UNICODE_ENVIRONMENT | EXTENDED_STARTUPINFO_PRESENT;
        let ok = CreateProcessW(None, Some(PWSTR(line.as_mut_ptr())), None, None, true, flags, Some(vars.as_ptr() as _), PCWSTR(dir.as_ptr()), &info.StartupInfo, &mut made);
        DeleteProcThreadAttributeList(list);
        ok.with_context(|| format!("Windows couldn't start {}", program.display()))?;
        let _ = CloseHandle(made.hThread);
        Ok(Started { process: OwnedHandle::from_raw_handle(made.hProcess.0), pid: made.dwProcessId, out, err })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_are_found_by_name() {
        let cmd = find_program("cmd").unwrap();
        assert!(console_program(&cmd) && !console_program(&find_program("explorer.exe").unwrap()));
        assert_eq!(find_program(&cmd.to_string_lossy()), Some(cmd));
        assert!(find_program("msedge").is_some() && find_program("no-such-program").is_none());
    }

    #[test]
    fn arguments_survive_the_command_line() {
        let q = |s: &str| String::from_utf16(&quoted(OsStr::new(s))).unwrap();
        assert_eq!(q(r"C:\a b\"), r#""C:\a b\\""#);
        assert_eq!(q(r#"say \"hi""#), r#""say \\\"hi\"""#);
    }
}
