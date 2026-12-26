//! Looking for a new version, getting it and handing over to its installer.

use crate::App;
use ghost_core::update::{self, Found};
use ghost_core::util::now_ms;
use serde::Serialize;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tokio_util::sync::CancellationToken;

#[derive(Serialize, Clone, Default)]
pub struct Now {
    /// "", "looking", "loading", "waiting" for the work to end, or "leaving".
    doing: &'static str,
    found: Option<Found>,
    /// Bytes that are here already.
    done: u64,
    error: String,
    /// When it last asked, in milliseconds. 0 means never.
    looked: i64,
    /// Only an installed Ghost can be updated. A copy built from the source can't.
    installed: bool,
}

#[derive(Default)]
pub struct Updates {
    now: Mutex<Now>,
    stop: Mutex<CancellationToken>,
}

fn installed() -> bool {
    std::env::current_exe().is_ok_and(|e| e.with_file_name("files.txt").is_file() && e.with_file_name("uninstall.exe").is_file())
}

fn change(app: &AppHandle, f: impl FnOnce(&mut Now)) {
    let now = {
        let state = app.state::<App>();
        let mut n = state.updates.now.lock().unwrap();
        f(&mut n);
        n.clone()
    };
    let _ = app.emit("update", now);
}

pub fn now(app: &AppHandle) -> Now {
    app.state::<App>().updates.now.lock().unwrap().clone()
}

/// Asks at the start and twice a day.
pub async fn keep_looking(app: AppHandle) {
    change(&app, |n| n.installed = installed());
    update::sweep();
    // The tests and builds under development only look when they have something to look at.
    if std::env::var_os("GHOST_UPDATES").is_none() && (cfg!(debug_assertions) || std::env::var_os("GHOST_QUIET").is_some()) {
        return;
    }
    tokio::time::sleep(Duration::from_secs(if std::env::var_os("GHOST_QUIET").is_some() { 1 } else { 20 })).await;
    loop {
        if app.state::<App>().engine.settings().updates {
            look(&app, false).await;
        }
        tokio::time::sleep(Duration::from_secs(12 * 3600)).await;
    }
}

/// `asked` by the user, who then also wants to hear that it didn't work.
pub async fn look(app: &AppHandle, asked: bool) {
    if !now(app).doing.is_empty() {
        return;
    }
    change(app, |n| (n.doing, n.error) = ("looking", String::new()));
    let r = update::look().await;
    change(app, |n| {
        n.doing = "";
        match r {
            Ok(f) => (n.found, n.looked) = (f, now_ms()),
            Err(e) if asked => n.error = format!("{e:#}."),
            Err(_) => {}
        }
    });
}

/// Gets the new version, lets the work come to a safe point if the user wants it to go on afterwards, and makes way for the installer.
pub async fn go(app: AppHandle, wait: bool) {
    let Now { doing, found: Some(found), installed: true, .. } = now(&app) else { return };
    if !doing.is_empty() {
        return;
    }
    let stop = CancellationToken::new();
    *app.state::<App>().updates.stop.lock().unwrap() = stop.clone();
    change(&app, |n| (n.doing, n.done, n.error) = ("loading", 0, String::new()));
    let mut last = Instant::now();
    let r = tokio::select! {
        r = update::fetch(&found, |b| {
            if last.elapsed() > Duration::from_millis(120) {
                last = Instant::now();
                change(&app, |n| n.done = b);
            }
        }) => r,
        _ = stop.cancelled() => return change(&app, |n| n.doing = ""),
    };
    let file = match r {
        Ok(f) => f,
        Err(e) => return change(&app, |n| (n.doing, n.error) = ("", format!("{e:#}."))),
    };
    let engine = app.state::<App>().engine.clone();
    if wait {
        change(&app, |n| n.doing = "waiting");
        // Between two steps nothing runs for a moment, so it has to be quiet for a while.
        let mut quiet = 0;
        while quiet < 6 {
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_millis(500)) => {}
                _ = stop.cancelled() => {
                    engine.unpause_all();
                    return change(&app, |n| n.doing = "");
                }
            }
            // Again each time, because the user can start something new meanwhile.
            engine.pause_all();
            quiet = if engine.running() == 0 { quiet + 1 } else { 0 };
        }
    }
    change(&app, |n| n.doing = "leaving");
    // It may have been lying there for hours.
    let r = if let Err(e) = engine.keep_paused() {
        Err(format!("Ghost couldn't note what to go on with, so it didn't update: {e:#}."))
    } else if update::matches(&file, &found) {
        std::process::Command::new(&file).arg("--update").arg(std::process::id().to_string()).current_dir(std::env::temp_dir()).spawn().map_err(|e| format!("The installer didn't start: {e}."))
    } else {
        Err("The download was changed on the disk, so it wasn't started. Try again.".into())
    };
    match r {
        Ok(_) => app.exit(0),
        Err(e) => {
            engine.unpause_all();
            change(&app, |n| (n.doing, n.error) = ("", e))
        }
    }
}

pub fn cancel(app: &AppHandle) {
    app.state::<App>().updates.stop.lock().unwrap().cancel();
}
