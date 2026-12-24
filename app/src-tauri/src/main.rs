#![windows_subsystem = "windows"]

mod commands;
mod terminal;

use ghost_core::engine::{Event, Kind};
use ghost_core::Engine;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tauri_plugin_notification::NotificationExt;

pub struct App {
    pub engine: Arc<Engine>,
    pub terminals: terminal::Terminals,
    pub files: commands::FileCache,
    /// Whether Ctrl+Alt+Esc is ours. Another program may already hold it.
    pub stop_key: AtomicBool,
}

/// Tells the user about something that needs them, unless they're already looking at the app.
fn notify(app: &AppHandle, e: &Event) {
    let Some(state) = app.try_state::<App>() else { return };
    let away = app.get_webview_window("main").is_none_or(|w| !w.is_focused().unwrap_or(false));
    if !away || !state.engine.settings().notify {
        return;
    }
    let text = match &e.kind {
        Kind::Ask { ask } if ask.kind == "question" => format!("Ghost has a question: {}", ask.title),
        Kind::Ask { ask } => format!("Ghost needs your OK: {}", ask.title),
        Kind::Ended { ok: true } => "Ghost is done.".into(),
        Kind::Ended { ok: false } => "Ghost stopped with a problem.".into(),
        _ => return,
    };
    let title = state.engine.open(&e.session).map(|l| l.with(|s| s.meta.title.clone())).unwrap_or_default();
    // The taskbar button blinks until the window is looked at, for those who miss the notification.
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.request_user_attention(Some(tauri::UserAttentionType::Informational));
    }
    let _ = app.notification().builder().title(if title.is_empty() { "Ghost".into() } else { title }).body(text).show();
}

fn main() {
    let mut builder = tauri::Builder::default();
    let mut context = tauri::generate_context!();
    let quiet = std::env::var("GHOST_QUIET").ok();
    if let Some(place) = &quiet {
        // The tests run while someone uses the computer: off the screen, and never in front.
        // This has to be known before the window exists, because a new one takes the focus.
        for w in &mut context.config_mut().app.windows {
            (w.focus, w.focusable, w.skip_taskbar, w.center) = (false, false, true, false);
            (w.x, w.y) = (Some(place.parse().ok().filter(|x| *x != 1.0).unwrap_or(-9000.0)), Some(100.0));
        }
    }
    if quiet.is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }));
    }
    let app = builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _, e| {
                    if e.state() == ShortcutState::Pressed {
                        app.state::<App>().engine.stop_all();
                    }
                })
                .build(),
        )
        .setup(|app| {
            let handle = app.handle().clone();
            let h = handle.clone();
            let engine = Engine::new(Arc::new(move |e: Event| {
                let _ = h.emit("ghost", &e);
                if matches!(e.kind, Kind::Ask { .. } | Kind::Ended { .. }) {
                    let h = h.clone();
                    // Reads the session, so it must not run inside the engine's own call.
                    tauri::async_runtime::spawn(async move { notify(&h, &e) });
                }
            }));
            let theme = engine.settings().theme;
            let e = engine.clone();
            tauri::async_runtime::spawn(async move {
                // Not while the window is still opening.
                tokio::time::sleep(std::time::Duration::from_secs(90)).await;
                loop {
                    e.clean_undo().await;
                    tokio::time::sleep(std::time::Duration::from_secs(6 * 3600)).await;
                }
            });
            app.manage(App { engine, terminals: Default::default(), files: Default::default(), stop_key: AtomicBool::new(false) });
            // Stops the agent from anywhere, also while it works in another window.
            let ours = app.global_shortcut().register(Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::Escape)).is_ok();
            app.state::<App>().stop_key.store(ours, Ordering::Relaxed);
            if let Some(w) = app.get_webview_window("main") {
                commands::backdrop(&w, &theme);
            }
            Ok(())
        })
        .on_window_event(|w, e| {
            if let WindowEvent::CloseRequested { api, .. } = e {
                let engine = &w.state::<App>().engine;
                let jobs = engine.jobs();
                if engine.running() > 0 || jobs > 0 {
                    api.prevent_close();
                    let _ = w.emit("closing", jobs);
                }
            }
        })
        .invoke_handler(commands::all())
        .build(context)
        .expect("Ghost couldn't start");
    app.run(|app, e| {
        if let tauri::RunEvent::Exit = e {
            let state = app.state::<App>();
            state.terminals.close_all();
            tauri::async_runtime::block_on(state.engine.shutdown());
        }
    });
}
