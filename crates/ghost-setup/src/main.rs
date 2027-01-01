//! Ghost's installer and uninstaller. The same program is both: with files inside it installs them, without it removes Ghost.
//!
//! ```text
//! (nothing)              opens the window
//! --quiet, /S            installs without a window; /D=C:\folder chooses the folder, --no-desktop leaves out the shortcut
//! --update <process>     waits for Ghost to close, updates it and starts it again
//! --remove <folder>      removes Ghost; with --quiet without asking, with --data also sessions, settings and keys
//! --pack <out> <name>=<path>...   builds the installer
//! --dress <program> <other>       gives a program the icon and the version of another one, and no console
//! ```
#![windows_subsystem = "windows"]

mod pack;
mod paint;
mod window;
mod work;

use std::path::{Path, PathBuf};
use windows::core::HSTRING;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::CreateMutexW;
use work::{Place, Wish};

fn main() {
    let r = run();
    if let Err(e) = &r {
        eprintln!("{e:#}");
    }
    std::process::exit(r.unwrap_or(1));
}

fn run() -> anyhow::Result<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |names: &[&str]| args.iter().any(|a| names.iter().any(|n| a.eq_ignore_ascii_case(n)));
    let after = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
    let me = std::env::current_exe()?;

    if let Some(out) = after("--pack") {
        let parts: Vec<_> = args.iter().skip(2).filter_map(|a| a.split_once('=')).map(|(n, p)| (n.to_string(), PathBuf::from(p))).collect();
        pack::build(&me, Path::new(out), &parts)?;
        return Ok(0);
    }

    if let (Some(to), Some(from)) = (after("--dress"), args.get(2)) {
        pack::dress(Path::new(to), Path::new(from))?;
        return Ok(0);
    }

    let place = Place::here()?;
    let quiet = has(&["--quiet", "/S"]);
    let carried = pack::carried();

    // The uninstaller can't delete itself while it runs, so a copy does the work.
    if carried.is_none() && after("--remove").is_none() {
        let dir = me.parent().unwrap().to_path_buf();
        // Some folders for temporary files can be written to but not listed. Then the old copies stay, and that is all.
        for e in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.starts_with("ghost-remove-") && n.ends_with(".exe") {
                let _ = std::fs::remove_file(e.path());
            }
        }
        let copy = std::env::temp_dir().join(format!("ghost-remove-{}.exe", std::process::id()));
        std::fs::copy(&me, &copy)?;
        let mut c = std::process::Command::new(&copy);
        c.arg("--remove").arg(&dir).args(args.iter().filter(|a| ["--quiet", "/s", "/S", "--data"].contains(&a.as_str()))).current_dir(std::env::temp_dir());
        // Scripts wait for the result. The window doesn't need that, and this program has to be gone by then.
        if quiet {
            c.arg("--parent").arg(std::process::id().to_string());
        }
        c.spawn()?;
        return Ok(0);
    }

    let once = unsafe { CreateMutexW(None, false, &HSTRING::from(format!("Ghost setup {}", place.keys.replace('\\', "/"))))? };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        if !quiet {
            window::show_other();
        }
        anyhow::bail!("Ghost's setup is already open");
    }

    let code = if let Some(dir) = after("--remove").map(PathBuf::from) {
        if quiet {
            let _com = work::Com::new();
            if let Some(p) = after("--parent").and_then(|p| p.parse().ok()) {
                work::wait_for(p, std::time::Duration::from_secs(10));
            }
            anyhow::ensure!(work::running(&dir).is_empty(), "Ghost is open. Close it first.");
            work::remove(&place, &dir, has(&["--data"]), &mut |_, _| true)?;
            0
        } else {
            window::run(place, window::Job::Remove { dir })?
        }
    } else {
        let data = carried.unwrap();
        if quiet {
            let _com = work::Com::new();
            let dir = args.iter().find_map(|a| a.strip_prefix("/D=")).map_or_else(|| place.usual(), PathBuf::from);
            anyhow::ensure!(work::running(&dir).is_empty(), "Ghost is open. Close it first.");
            let update = place.installed().is_some();
            work::install(&place, &Wish { dir, desktop: !update && !has(&["--no-desktop"]), update }, data, &mut |_, _| true)?;
            0
        } else if let Some(pid) = after("--update").and_then(|p| p.parse().ok()) {
            window::run(place, window::Job::Update { data, pid })?
        } else {
            window::run(place, window::Job::Install { data })?
        }
    };
    unsafe {
        let _ = CloseHandle(once);
    }
    Ok(code)
}
