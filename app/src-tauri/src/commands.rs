//! What the interface can ask for.

use crate::App;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use ghost_core::config::{Mode, Settings};
use ghost_core::engine::{Answer, Picture};
use ghost_core::services::Service;
use ghost_core::{git, github, instructions, util};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::window::{Color, Effect, EffectsBuilder};
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_opener::OpenerExt;

type Res<T> = Result<T, String>;
/// A picture in base64, and its place on the disk if it has one.
#[derive(serde::Deserialize)]
struct Sent {
    data: String,
    path: Option<String>,
}

type FileList = (Instant, Arc<Vec<String>>);

#[derive(Default)]
pub struct FileCache(Mutex<HashMap<String, FileList>>);

fn e(x: impl std::fmt::Display) -> String {
    format!("{x:#}")
}

pub fn all() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        boot, switch_window, earlier, hours, sessions, open_session, create_session, delete_session, fork_session, export_session, search_sessions, spent, change_session, send, set_away, wind_down, stop, clear_queue, take_back, show_picture, job_output, stop_job, clear_jobs, set_aside, answer, compact, undo_note, rewind, changes, restore, repo, folder_repo, commit, push, suggest_commit, merge_copy, github, github_lists, create_pull, suggest_pull, pull, publish, copy_state, save_settings, services, connect, disconnect, models, mcp_status, extras, files,
        read_image, load_image, watch_screen, close_hidden, release_screen, browser_input, browser_open, browser_window, browser_size, browser_console, local_pages, pro_saved, read_night, open_term, write_term, resize_term, close_term, open_path, open_file, recorded, uploads, set_auto_push, spare, set_spare, copy_now, disk, disk_projects, disk_project, disk_clear, your_browser, open_link, try_notice, update_now, update_look, update_go, update_cancel, memory, save_memory, ready, quit,
        pro_begin, pro_poll, pro_pair_begin, pro_pair_redeem, pro_status, pro_plans, pro_portal, pro_revoke, pro_disconnect,
        account_status, account_start, account_poll, account_checkout, account_logout, account_avatar
    ]
}

/// Real translucency for the Glass theme.
pub fn backdrop(w: &WebviewWindow, theme: &str) {
    let fx = (theme == "glass").then(|| EffectsBuilder::new().effect(Effect::Acrylic).color(Color(18, 20, 20, 120)).build());
    let _ = w.set_effects(fx);
}

#[tauri::command]
async fn boot(app: State<'_, App>) -> Res<Value> {
    let s = app.engine.settings();
    Ok(json!({"settings": s, "has_key": s.ready(), "sessions": app.engine.list(), "home": util::home(), "user": std::env::var("USERPROFILE").unwrap_or_default(), "version": env!("CARGO_PKG_VERSION"), "two_windows": beside("ghost-ui.exe") && beside("ghost-bridge.exe"), "stop_key": app.stop_key.load(std::sync::atomic::Ordering::Relaxed)}))
}

/// The window stays hidden until the interface has drawn itself, so it never flashes white.
#[tauri::command]
async fn ready(w: WebviewWindow) -> Res<()> {
    w.show().map_err(e)
}

#[tauri::command]
async fn quit(app: AppHandle) {
    app.exit(0);
}

fn beside(name: &str) -> bool {
    std::env::current_exe().is_ok_and(|e| e.with_file_name(name).is_file())
}

/// Closes this window and opens Ghost's other one.
#[tauri::command]
async fn switch_window(h: AppHandle, app: State<'_, App>, to: String) -> Res<()> {
    app.engine.update_settings(|s| s.window = to).map_err(e)?;
    let exe = std::env::current_exe().map_err(e)?.with_file_name("ghost-app.exe");
    std::process::Command::new(exe).arg("--after").arg(std::process::id().to_string()).spawn().map_err(e)?;
    h.exit(0);
    Ok(())
}

#[tauri::command]
async fn sessions(app: State<'_, App>) -> Res<Vec<Value>> {
    Ok(app.engine.list())
}

#[tauri::command]
async fn open_session(app: State<'_, App>, id: String) -> Res<Value> {
    app.engine.snapshot(&id).map_err(e)
}

/// A part further back in a long chat.
#[tauri::command]
async fn earlier(app: State<'_, App>, id: String, before: String, to: Option<String>) -> Res<Value> {
    app.engine.earlier(&id, &before, to.as_deref()).map_err(e)
}

#[tauri::command]
async fn hours(app: State<'_, App>, id: String) -> Res<Value> {
    app.engine.hours(&id).map(|h| serde_json::json!(h)).map_err(e)
}

#[tauri::command]
async fn create_session(app: State<'_, App>, project: String, mode: Option<Mode>, copy: Option<String>) -> Res<Value> {
    // `copy` is what the session is about, which names the branch of its own copy.
    let l = match copy {
        Some(about) => app.engine.create_copy(Path::new(&project), mode, &about).await.map_err(e)?,
        None => app.engine.create(Path::new(&project), mode).map_err(e)?,
    };
    app.engine.snapshot(&l.id).map_err(e)
}

#[tauri::command]
async fn delete_session(app: State<'_, App>, id: String, with_copy: bool) -> Res<()> {
    app.terminals.close_session(&id);
    app.engine.delete(&id, with_copy).await.map_err(e)
}

#[tauri::command]
async fn fork_session(app: State<'_, App>, id: String, turn: String) -> Res<String> {
    app.engine.fork(&id, &turn).map_err(e)
}

/// Writes the conversation to a file the user chose.
#[tauri::command]
async fn export_session(app: State<'_, App>, id: String, path: String) -> Res<()> {
    let text = app.engine.open(&id).map_err(e)?.peek(|s| s.markdown());
    std::fs::write(path, text).map_err(e)
}

#[tauri::command]
async fn search_sessions(words: String) -> Res<Vec<(String, String)>> {
    tauri::async_runtime::spawn_blocking(move || ghost_core::history::search(&words)).await.map_err(e)
}

#[tauri::command]
async fn spent() -> Res<[f64; 3]> {
    tauri::async_runtime::spawn_blocking(ghost_core::history::spent).await.map_err(e)
}

#[tauri::command]
async fn change_session(app: State<'_, App>, id: String, change: Value) -> Res<()> {
    app.engine
        .change_meta(&id, |m| {
            let s = |k: &str| change[k].as_str().map(String::from);
            if let Some(t) = s("title").filter(|t| !t.trim().is_empty()) {
                m.title = util::clip(t.trim(), 90);
            }
            if let Some(x) = s("model") {
                m.model = x;
            }
            if let Some(x) = s("effort") {
                m.effort = x;
            }
            if let Ok(x) = serde_json::from_value::<Mode>(change["mode"].clone()) {
                m.mode = x;
            }
            if let Some(x) = change["pinned"].as_bool() {
                m.pinned = x;
            }
            if let Some(x) = change["archived"].as_bool() {
                m.archived = x;
            }
        })
        .map_err(e)
}

#[tauri::command]
async fn send(app: State<'_, App>, id: String, text: String, images: Vec<Sent>) -> Res<()> {
    let images = images.into_iter().map(|p| Ok(Picture { bytes: STANDARD.decode(&p.data)?, path: p.path })).collect::<Result<Vec<_>, base64::DecodeError>>().map_err(e)?;
    app.engine.send(&id, text, images).map_err(e)
}

/// `limit` is what it may cost in dollars, 0 for no limit. None means the user is back.
#[tauri::command]
async fn set_away(app: State<'_, App>, id: String, limit: Option<f64>, goal: Option<String>) -> Res<()> {
    app.engine.set_away(&id, limit, &goal.unwrap_or_default()).map_err(e)
}

/// The report about the time without the user has been read.
#[tauri::command]
async fn read_night(app: State<'_, App>, id: String) -> Res<()> {
    app.engine.read_night(&id).map_err(e)
}

/// Stop at the next safe point, or not after all.
#[tauri::command]
async fn wind_down(app: State<'_, App>, id: String, on: bool) -> Res<()> {
    app.engine.wind_down(&id, on).map_err(e)
}

#[tauri::command]
async fn stop(app: State<'_, App>, id: String) -> Res<()> {
    app.engine.stop(&id);
    Ok(())
}

#[tauri::command]
async fn take_back(app: State<'_, App>, id: String, at: usize) -> Res<Option<Value>> {
    app.engine.take_back(&id, at).map_err(e)
}

#[tauri::command]
async fn clear_queue(app: State<'_, App>, id: String) -> Res<()> {
    app.engine.clear_queue(&id).map_err(e)
}

/// The output of a background command, or null when nothing came since `known`.
#[tauri::command]
async fn job_output(app: State<'_, App>, id: String, job: String, known: Option<usize>) -> Res<Option<Value>> {
    app.engine.job_output(&id, &job, known).map_err(e)
}

#[tauri::command]
async fn stop_job(app: State<'_, App>, id: String, job: String) -> Res<()> {
    app.engine.stop_job(&id, &job).map_err(e)
}

#[tauri::command]
async fn clear_jobs(app: State<'_, App>, id: String) -> Res<()> {
    app.engine.clear_jobs(&id).map_err(e)
}

#[tauri::command]
async fn set_aside(app: State<'_, App>, id: String, call: String) -> Res<()> {
    app.engine.set_aside(&id, &call).map_err(e)
}

#[tauri::command]
async fn answer(app: State<'_, App>, id: String, ask: String, answer: Answer) -> Res<()> {
    app.engine.answer(&id, &ask, answer).map_err(e)
}

#[tauri::command]
async fn undo_note(app: State<'_, App>, id: String, entry: String) -> Res<()> {
    app.engine.undo_note(&id, &entry).map_err(e)
}

#[tauri::command]
async fn compact(app: State<'_, App>, id: String) -> Res<()> {
    app.engine.compact_now(&id).map_err(e)
}

#[tauri::command]
async fn rewind(app: State<'_, App>, id: String, entry: String, from: String, now: String, paths: Option<Vec<String>>) -> Res<Value> {
    app.engine.rewind(&id, &entry, paths.map(|p| (from, now, p))).await.map_err(e)
}

#[tauri::command]
async fn changes(app: State<'_, App>, id: String, since: Option<String>, turn: Option<String>) -> Res<Value> {
    app.engine.changes(&id, since.as_deref(), turn.as_deref()).await.map_err(e)
}

#[tauri::command]
async fn restore(app: State<'_, App>, id: String, from: String, now: String, paths: Vec<String>) -> Res<Value> {
    app.engine.restore(&id, &from, &now, &paths).await.map(|r| serde_json::json!(r)).map_err(e)
}

/// The Git repository of a session, or null.
#[tauri::command]
async fn repo(app: State<'_, App>, id: String) -> Res<Value> {
    let project = app.engine.open(&id).map_err(e)?.peek(|s| s.meta.project.clone());
    let (r, c) = tokio::join!(git::status(Path::new(&project)), app.engine.copy_state(&id));
    let r = r.map_err(e)?;
    // Commits that nobody told the app of, for example from a terminal.
    if r.as_ref().is_some_and(|r| r.ahead > 0) {
        app.engine.upload_missed(&project);
    }
    Ok(json!({"repo": r, "copy": c.map_err(e)?}))
}

/// The Git repository of a folder, before there is a session.
#[tauri::command]
async fn folder_repo(project: String) -> Res<Value> {
    git::status(Path::new(&project)).await.map(|r| json!(r)).map_err(e)
}

#[tauri::command]
async fn commit(app: State<'_, App>, id: String, paths: Vec<String>, message: String) -> Res<String> {
    app.engine.commit(&id, &paths, &message).await.map_err(e)
}

#[tauri::command]
async fn push(app: State<'_, App>, id: String, branch: String) -> Res<Option<String>> {
    app.engine.push_branch(&id, &branch).await.map_err(e)
}

/// The projects whose commits go to their remote by themselves, and how that stands.
#[tauri::command]
async fn uploads(app: State<'_, App>) -> Res<Value> {
    Ok(json!(app.engine.uploads()))
}

#[tauri::command]
async fn set_auto_push(app: State<'_, App>, id: String, on: bool) -> Res<Settings> {
    app.engine.set_auto_push(&id, on).map_err(e)?;
    Ok(app.engine.settings())
}

#[tauri::command]
async fn suggest_commit(app: State<'_, App>, id: String, paths: Vec<String>) -> Res<String> {
    app.engine.suggest_message(&id, &paths).await.map_err(e)
}

/// How the project of a session stands on GitHub, or null without a repository.
#[tauri::command]
async fn github(app: State<'_, App>, id: String, fetch: bool) -> Res<Value> {
    let project = app.engine.open(&id).map_err(e)?.peek(|s| s.meta.project.clone());
    if fetch {
        // Without a connection the last known state is still worth showing.
        let _ = git::fetch(Path::new(&project)).await;
    }
    github::state(Path::new(&project)).await.map(|h| json!(h)).map_err(e)
}

#[tauri::command]
async fn github_lists(app: State<'_, App>, id: String) -> Res<Value> {
    let project = app.engine.open(&id).map_err(e)?.peek(|s| s.meta.project.clone());
    github::lists(Path::new(&project)).await.map(|(pulls, issues)| json!({"pulls": pulls, "issues": issues})).map_err(e)
}

#[tauri::command]
async fn create_pull(app: State<'_, App>, id: String, title: String, body: String, base: String, draft: bool) -> Res<String> {
    app.engine.create_pull(&id, &title, &body, &base, draft).await.map_err(e)
}

#[tauri::command]
async fn suggest_pull(app: State<'_, App>, id: String, base: String) -> Res<(String, String)> {
    app.engine.suggest_pull(&id, &base).await.map_err(e)
}

#[tauri::command]
async fn pull(app: State<'_, App>, id: String) -> Res<u32> {
    app.engine.pull_branch(&id).await.map_err(e)
}

#[tauri::command]
async fn publish(app: State<'_, App>, id: String, name: String, private: bool) -> Res<String> {
    app.engine.publish(&id, &name, private).await.map_err(e)
}

#[tauri::command]
async fn merge_copy(app: State<'_, App>, id: String) -> Res<Value> {
    app.engine.merge_copy(&id).await.map(|m| json!(m)).map_err(e)
}

#[tauri::command]
async fn copy_state(app: State<'_, App>, id: String) -> Res<Value> {
    app.engine.copy_state(&id).await.map(|c| json!(c)).map_err(e)
}

#[tauri::command]
async fn save_settings(app: State<'_, App>, w: WebviewWindow, settings: Settings) -> Res<bool> {
    let theme = settings.theme.clone();
    app.engine.update_settings(|s| *s = settings).map_err(e)?;
    backdrop(&w, &theme);
    app.engine.follow_browser().await;
    Ok(app.engine.settings().ready())
}

#[tauri::command]
async fn services(app: State<'_, App>) -> Res<Vec<Value>> {
    Ok(app.engine.services())
}

#[tauri::command]
async fn connect(app: State<'_, App>, service: Service, key: String) -> Res<String> {
    app.engine.connect(service, &key).await.map_err(e)
}

#[tauri::command]
async fn disconnect(app: State<'_, App>, id: String) -> Res<()> {
    app.engine.disconnect(&id).await.map_err(e)
}

#[tauri::command]
async fn models(app: State<'_, App>, of: Option<String>, saved: Option<bool>) -> Res<Vec<Value>> {
    // At once what is known, or after asking one service, or all of them.
    let list = match of {
        _ if saved == Some(true) => app.engine.known_models(),
        Some(id) => {
            app.engine.refresh_service(&id).await;
            app.engine.known_models()
        }
        None => app.engine.refresh_models().await,
    };
    Ok(list.iter().map(|m| { let mut v = json!(m); v["factor"] = json!(m.factor()); v }).collect())
}

#[tauri::command]
async fn mcp_status(app: State<'_, App>) -> Res<Vec<Value>> {
    Ok(app.engine.mcp_status().await)
}

// ---- Pro subscription (Ghost Pro)

/// Starts linking this computer to a Ghost Pro plan. The interface opens `verification_uri` and shows `user_code`.
#[tauri::command]
async fn pro_begin(app: State<'_, App>) -> Res<ghost_core::pro::DeviceStart> {
    let name = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Computer".into());
    app.engine.pro_begin(&name).await.map_err(e)
}

/// One poll of the device flow: `None` while waiting, the tier's name once linked and connected.
#[tauri::command]
async fn pro_poll(app: State<'_, App>, code: String) -> Res<Option<String>> {
    app.engine.pro_poll(&code).await.map_err(e)
}

/// A code to show on this computer so another one can join the same plan.
#[tauri::command]
async fn pro_pair_begin(app: State<'_, App>) -> Res<ghost_core::pro::PairStart> {
    app.engine.pro_pair_begin().await.map_err(e)
}

/// Joins the plan of another computer with the code it shows.
#[tauri::command]
async fn pro_pair_redeem(app: State<'_, App>, code: String) -> Res<()> {
    let name = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Computer".into());
    app.engine.pro_pair_redeem(&code, &name).await.map_err(e)
}

/// The plan and its usage. Cached for 30 seconds unless `force` is set; the last known copy offline.
#[tauri::command]
async fn pro_status(app: State<'_, App>, force: Option<bool>) -> Res<Option<ghost_core::pro::ProMe>> {
    Ok(app.engine.pro_status(30_000, force.unwrap_or(false)).await)
}

/// The plan and the account as they were last time, without asking anybody.
#[tauri::command]
async fn pro_saved(app: State<'_, App>) -> Res<Value> {
    Ok(json!({"pro": app.engine.pro_cached(), "account": app.engine.account_saved()}))
}

/// The plans (prices, limits, taglines) for the in-app plans dialog.
#[tauri::command]
async fn pro_plans(app: State<'_, App>) -> Res<ghost_core::pro::PlanList> {
    app.engine.pro_plans().await.map_err(e)
}

/// The billing portal's address (Manage subscription). `tier` is the plan the customer picked in the plans dialog.
#[tauri::command]
async fn pro_portal(app: State<'_, App>, tier: Option<String>) -> Res<String> {
    app.engine.pro_portal(tier.as_deref()).await.map_err(e)
}

/// Revokes this computer's token on the gateway and signs it out here.
#[tauri::command]
async fn pro_revoke(app: State<'_, App>) -> Res<()> {
    app.engine.pro_revoke().await.map_err(e)
}

/// Signs this computer out of Pro; the subscription keeps running until cancelled in the portal.
#[tauri::command]
async fn pro_disconnect(app: State<'_, App>) -> Res<()> {
    app.engine.pro_disconnect().await.map_err(e)
}

// ---- Pro account (Continue with Google / GitHub)

/// The signed-in account and its plans; None while signed out. Links this computer to the plan when the account has one.
#[tauri::command]
async fn account_status(app: State<'_, App>) -> Res<Option<ghost_core::account::AccountView>> {
    app.engine.account_status().await.map_err(e)
}

/// Starts "Continue with Google / GitHub": the interface opens `url` in the browser and polls `account_poll`.
#[tauri::command]
async fn account_start(app: State<'_, App>, provider: String) -> Res<ghost_core::account::AuthStart> {
    app.engine.account_start(&provider).await.map_err(e)
}

/// One poll of the sign-in: pending, signed in with the account and its plans, or why it failed.
#[tauri::command]
async fn account_poll(app: State<'_, App>, code: String) -> Res<ghost_core::account::AccountPoll> {
    Ok(app.engine.account_poll(&code).await)
}

/// Buys a plan for the signed-in account: the checkout page to open in the browser.
#[tauri::command]
async fn account_checkout(app: State<'_, App>, tier: String) -> Res<String> {
    app.engine.account_checkout(&tier).await.map_err(e)
}

/// The account's picture as a `data:` address the interface can show; None when it can't be fetched.
#[tauri::command]
async fn account_avatar(app: State<'_, App>, url: String) -> Res<Option<String>> {
    Ok(app.engine.account_avatar(&url).await)
}

/// Signs out of the account and stops using its plan on this computer.
#[tauri::command]
async fn account_logout(app: State<'_, App>) -> Res<()> {
    app.engine.account_logout().await.map_err(e)
}

/// Guides and saved prompts for the slash menu.
#[tauri::command]
async fn extras(project: String) -> Res<Value> {
    let p = PathBuf::from(project);
    Ok(json!({"skills": instructions::skills(&p), "commands": instructions::commands(&p)}))
}

fn all_files(app: &App, project: &str) -> Arc<Vec<String>> {
    if let Some((t, l)) = app.files.0.lock().unwrap().get(project) {
        if t.elapsed().as_secs() < 8 {
            return l.clone();
        }
    }
    let root = Path::new(project);
    let walk = ignore::WalkBuilder::new(root).hidden(true).require_git(false).filter_entry(|e| e.file_name() != "node_modules").build();
    let list: Vec<String> = walk.flatten().skip(1).take(40_000).filter_map(|e| {
        let dir = e.file_type()?.is_dir();
        Some(e.path().strip_prefix(root).ok()?.to_string_lossy().replace('\\', "/") + if dir { "/" } else { "" })
    }).collect();
    let list = Arc::new(list);
    app.files.0.lock().unwrap().insert(project.into(), (Instant::now(), list.clone()));
    list
}

/// Higher is better. Letters must appear in order; hits in the file name and at word starts count more.
fn score(path: &str, want: &str) -> Option<i32> {
    let low = path.to_lowercase();
    let name = low.trim_end_matches('/').rfind('/').map_or(0, |i| i + 1);
    if let Some(i) = low[name..].find(want) {
        return Some(1000 - i as i32 * 4 - path.len() as i32 / 2);
    }
    if let Some(i) = low.find(want) {
        return Some(600 - i as i32 - path.len() as i32 / 2);
    }
    let (mut points, mut last, mut at) = (0, None, 0);
    for c in want.chars() {
        let i = at + low[at..].find(c)?;
        points += if last.is_some_and(|l| l + 1 == i) { 8 } else if i == 0 || matches!(low.as_bytes()[i - 1], b'/' | b'-' | b'_' | b'.' | b' ') { 6 } else { 1 };
        last = Some(i);
        at = i + c.len_utf8();
    }
    Some(points - path.len() as i32 / 3)
}

#[tauri::command]
async fn files(app: State<'_, App>, project: String, query: String) -> Res<Vec<String>> {
    let want = query.to_lowercase();
    let all = all_files(&app, &project);
    let mut hits: Vec<(i32, &String)> = all.iter().filter_map(|p| Some((if want.is_empty() { -(p.matches('/').count() as i32) } else { score(p, &want)? }, p))).collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.len().cmp(&b.1.len())));
    Ok(hits.into_iter().take(12).map(|h| h.1.clone()).collect())
}

fn data_url(bytes: &[u8]) -> Res<String> {
    let kind = image::guess_format(bytes).map_err(e)?.to_mime_type();
    Ok(format!("data:{kind};base64,{}", STANDARD.encode(bytes)))
}

/// Pictures that belong to a session. Nothing else on the disk can be read this way.
#[tauri::command]
async fn read_image(path: String) -> Res<String> {
    let p = std::fs::canonicalize(&path).map_err(e)?;
    let root = std::fs::canonicalize(util::home().join("sessions")).map_err(e)?;
    if !p.starts_with(root) {
        return Err("Not a session picture.".into());
    }
    data_url(&std::fs::read(p).map_err(e)?)
}

/// A picture the user added, or took back with a message.
#[tauri::command]
async fn load_image(path: String) -> Res<String> {
    if std::fs::metadata(&path).map_err(e)?.len() > 25_000_000 {
        return Err("That picture is larger than 25 MB.".into());
    }
    data_url(&std::fs::read(path).map_err(e)?)
}

/// A picture the agent shows in its answer.
#[tauri::command]
async fn show_picture(app: State<'_, App>, id: String, path: String) -> Res<Value> {
    let project = app.engine.open(&id).map_err(e)?.peek(|s| s.meta.project.clone());
    let path = path.trim_start_matches("file:///");
    let p = util::resolve(Path::new(&project), path);
    if util::on_network(&p.to_string_lossy()) && !util::on_network(&project) {
        return Err("Pictures from other computers aren't loaded.".into());
    }
    if std::fs::metadata(&p).map_err(e)?.len() > 25_000_000 {
        return Err("That picture is larger than 25 MB.".into());
    }
    let bytes = std::fs::read(&p).map_err(e)?;
    let url = if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("svg")) { format!("data:image/svg+xml;base64,{}", STANDARD.encode(&bytes)) } else { data_url(&bytes)? };
    Ok(json!({"url": url, "path": p}))
}

#[tauri::command]
async fn watch_screen(app: State<'_, App>, id: String, on: bool, window: Option<isize>) -> Res<()> {
    app.engine.watch_screen(&id, on, window).map_err(e)
}

#[tauri::command]
async fn close_hidden(window: isize) -> Res<()> {
    tauri::async_runtime::spawn_blocking(move || ghost_core::engine::close_hidden(window)).await.map_err(|x| x.to_string())
}

#[tauri::command]
async fn release_screen(app: State<'_, App>, id: String) -> Res<()> {
    app.engine.release_screen(&id).await.map_err(e)
}

#[tauri::command]
async fn browser_input(app: State<'_, App>, id: String, event: Value) -> Res<()> {
    app.engine.browser.user_input(&id, &event).await.map_err(e)
}

#[tauri::command]
async fn browser_open(app: State<'_, App>, id: String, url: String) -> Res<()> {
    let b = &app.engine.browser;
    match url.as_str() {
        "back" => b.history(&id, true).await,
        "forward" => b.history(&id, false).await,
        "reload" => b.reload(&id).await,
        u => b.open(&id, u).await,
    }
    .map(|_| ())
    .map_err(e)
}

/// Shows the page as on another device. A width of 0 keeps the size.
#[tauri::command]
async fn browser_size(app: State<'_, App>, id: String, width: u32, height: u32, dark: Option<bool>) -> Res<()> {
    app.engine.browser.resize(&id, width, height, dark).await.map(|_| ()).map_err(e)
}

#[tauri::command]
async fn browser_console(app: State<'_, App>, id: String) -> Res<String> {
    app.engine.browser.console(&id).await.map_err(e)
}

/// Development servers that answer on this computer.
#[tauri::command]
async fn local_pages() -> Res<Vec<ghost_core::local::Page>> {
    Ok(ghost_core::local::pages().await)
}

/// Shows the agent's browser as a normal window, for sign-ins that need one.
#[tauri::command]
async fn browser_window(app: State<'_, App>, on: bool) -> Res<()> {
    app.engine.browser.set_visible(on).await.map_err(e)
}

#[tauri::command]
async fn open_term(app: State<'_, App>, handle: AppHandle, id: String, cwd: String, cols: u16, rows: u16) -> Res<()> {
    app.terminals.open(handle, id, &cwd, cols, rows).map_err(e)
}

#[tauri::command]
async fn write_term(app: State<'_, App>, id: String, text: String) -> Res<()> {
    app.terminals.write(&id, &text).map_err(e)
}

#[tauri::command]
async fn resize_term(app: State<'_, App>, id: String, cols: u16, rows: u16) -> Res<()> {
    app.terminals.resize(&id, cols, rows).map_err(e)
}

#[tauri::command]
async fn close_term(app: State<'_, App>, id: String) -> Res<()> {
    app.terminals.close(&id);
    Ok(())
}

/// Folders open in Explorer. Files are shown there instead of started, since a file the agent wrote could be a program.
#[tauri::command]
async fn open_path(app: AppHandle, path: String) -> Res<()> {
    if util::on_network(&path) && !app.state::<App>().engine.settings().recent_projects.iter().any(|p| util::is_inside(Path::new(&path), Path::new(p))) {
        return Err("This path is on another computer. Open it in Explorer yourself if you trust it.".into());
    }
    if Path::new(&path).is_dir() {
        app.opener().open_path(path, None::<&str>).map_err(e)
    } else {
        app.opener().reveal_item_in_dir(path).map_err(e)
    }
}

/// Programs that run what they are given instead of showing it.
const RUNS: &[&str] = &["wscript", "cscript", "mshta", "cmd", "powershell", "pwsh", "python", "pythonw", "py", "pyw", "node", "deno", "bun", "java", "javaw", "ruby", "perl", "php", "regedit", "msiexec", "rundll32", "bash", "sh", "wsl", "autohotkey", "autoit3", "mmc", "hh"];
/// Kinds of files that are programs themselves, or lead to one.
const PROGRAMS: &[&str] = &["exe", "com", "scr", "pif", "cpl", "msi", "msp", "msix", "appx", "appinstaller", "bat", "cmd", "ps1", "psm1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "hta", "lnk", "url", "reg", "jar", "scf", "inf", "msc", "chm", "application", "appref-ms", "settingcontent-ms", "library-ms", "search-ms", "diagcab", "iso", "img", "vhd", "vhdx", "xll", "gadget", "py", "pyw", "sh"];

/// The program Windows opens this kind of file with, without ".exe".
fn usual_program(ext: &str) -> Option<String> {
    use windows::core::{HSTRING, PWSTR};
    use windows::Win32::UI::Shell::{AssocQueryStringW, ASSOCF_NONE, ASSOCSTR_EXECUTABLE};
    let mut buf = [0u16; 1024];
    let mut n = buf.len() as u32;
    let r = unsafe { AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_EXECUTABLE, &HSTRING::from(format!(".{ext}")), None, Some(PWSTR(buf.as_mut_ptr())), &mut n) };
    r.ok().ok()?;
    let path = String::from_utf16_lossy(&buf[..(n as usize).saturating_sub(1).min(buf.len())]);
    Some(Path::new(&path).file_stem()?.to_string_lossy().to_lowercase()).filter(|s| !s.is_empty() && !s.contains('%'))
}

/// How a file can be opened without running it: "open", "text" for the plain editor, or "show" for Explorer only.
fn way_to_open(ext: &str, usual: Option<&str>, text: bool) -> &'static str {
    let runs = usual.is_some_and(|u| RUNS.iter().any(|r| u == *r || u.starts_with("python") || u.starts_with("autohotkey")));
    // An editor the user chose for scripts is fine. Windows' own programs for them aren't.
    let editor = usual.is_some_and(|u| ["code", "code - insiders", "cursor", "windsurf", "vscodium", "notepad", "notepad++", "sublime_text", "devenv", "zed", "rider64", "idea64", "pycharm64", "webstorm64", "gvim", "emacs"].contains(&u));
    if usual.is_some() && !runs && (editor || !PROGRAMS.contains(&ext)) {
        "open"
    } else if text {
        "text"
    } else {
        "show"
    }
}

/// Opens a file of the project in its usual program. The agent may have written it, so nothing that would run is started. Returns what was done.
#[tauri::command]
async fn open_file(app: AppHandle, id: String, path: String) -> Res<&'static str> {
    let project = app.state::<App>().engine.open(&id).map_err(e)?.peek(|s| s.meta.project.clone());
    let p = util::resolve(Path::new(&project), &path);
    if !util::is_inside(&p, Path::new(&project)) {
        return Err("Only files of the project are opened from here.".into());
    }
    // A link could lead anywhere.
    let real_file = PathBuf::from(std::fs::canonicalize(&p).map_err(|_| "This file is no longer there.".to_string())?.to_string_lossy().trim_start_matches(r"\\?\").to_string());
    let real = std::fs::canonicalize(&project).map_err(e)?;
    if !util::is_inside(&real_file, Path::new(real.to_string_lossy().trim_start_matches(r"\\?\"))) || !p.is_file() {
        return Err("Only files of the project are opened from here.".into());
    }
    let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mut head = vec![0; 8000];
    let n = std::fs::File::open(&p).and_then(|mut f| std::io::Read::read(&mut f, &mut head)).map_err(e)?;
    let how = way_to_open(&ext, usual_program(&ext).as_deref(), !head[..n].contains(&0));
    // The tests run while someone uses the computer.
    if std::env::var_os("GHOST_QUIET").is_none() {
        match how {
            "open" => app.opener().open_path(p.to_string_lossy(), None::<&str>).map_err(e)?,
            "text" => drop(std::process::Command::new("notepad.exe").arg(&p).spawn().map_err(e)?),
            _ => app.opener().reveal_item_in_dir(&p).map_err(e)?,
        }
    }
    Ok(how)
}

/// A file as it was in one of the compared states, to show more around a change.
#[tauri::command]
async fn recorded(app: State<'_, App>, id: String, blob: String) -> Res<String> {
    app.engine.recorded(&id, &blob).await.map_err(e)
}

/// Free space, and what Ghost itself takes.
#[tauri::command]
async fn disk(app: State<'_, App>) -> Res<Value> {
    use ghost_core::disk;
    let projects = app.engine.known_projects();
    tokio::task::spawn_blocking(move || {
        let mut names: Vec<String> = std::iter::once(ghost_core::util::home().to_string_lossy().to_string()).chain(projects).filter(|p| p.as_bytes().get(1) == Some(&b':')).map(|p| p[..2].to_uppercase()).collect();
        names.sort();
        names.dedup();
        let drives: Vec<Value> = names.into_iter().filter_map(|n| disk::room(Path::new(&format!("{n}\\"))).map(|(free, total)| json!({"name": n, "free": free, "total": total}))).collect();
        json!({"drives": drives, "own": disk::own()})
    }).await.map_err(e)
}

#[tauri::command]
async fn disk_projects(app: State<'_, App>) -> Res<Vec<String>> {
    Ok(app.engine.known_projects())
}

#[tauri::command]
async fn disk_project(path: String) -> Res<ghost_core::disk::Report> {
    Ok(ghost_core::disk::report(path.into()).await)
}

/// Deletes what the user chose in the settings. Only what can be made again is accepted.
#[tauri::command]
async fn disk_clear(app: State<'_, App>, path: String) -> Res<u64> {
    if path == "own:cache" {
        return tokio::task::spawn_blocking(ghost_core::disk::clear_cache).await.map_err(e)?;
    }
    ghost_core::disk::clear(Path::new(&path), &app.engine.known_projects()).await
}

/// The browser a copy is made of.
#[tauri::command]
async fn your_browser(app: State<'_, App>) -> Res<Value> {
    app.engine.follow_browser().await;
    let f = app.engine.browser.yours();
    Ok(json!({"name": f.as_ref().map(|f| f.name.clone()).unwrap_or_default(), "signed": f.is_some_and(|f| f.family == ghost_core::SIGNED), "trouble": app.engine.browser.trouble()}))
}

/// How the second copy stands.
#[tauri::command]
async fn spare(app: State<'_, App>) -> Res<Value> {
    Ok(json!(app.engine.spare_state()))
}

/// Chooses the folder for the second copy. An empty one switches it off.
#[tauri::command]
async fn set_spare(app: State<'_, App>, folder: String) -> Res<Settings> {
    app.engine.set_spare(&folder).map_err(e)?;
    Ok(app.engine.settings())
}

#[tauri::command]
async fn copy_now(app: State<'_, App>) -> Res<()> {
    app.engine.copy_now();
    Ok(())
}

#[tauri::command]
async fn open_link(app: AppHandle, url: String) -> Res<()> {
    if !url.starts_with("https://") && !url.starts_with("http://") && !url.starts_with("mailto:") {
        return Err("Only web links can be opened.".into());
    }
    // The window tests click the same buttons; they must not open a browser on the desktop.
    if std::env::var_os("GHOST_QUIET").is_some() {
        return Ok(());
    }
    app.opener().open_url(url, None::<&str>).map_err(e)
}

#[tauri::command]
async fn try_notice(app: AppHandle) -> Res<()> {
    crate::notice::try_one(&app)
}

#[tauri::command]
async fn update_now(app: AppHandle) -> Res<crate::update::Now> {
    Ok(crate::update::now(&app))
}

#[tauri::command]
async fn update_look(app: AppHandle) -> Res<()> {
    crate::update::look(&app, true).await;
    Ok(())
}

#[tauri::command]
async fn update_go(app: AppHandle, wait: bool) -> Res<()> {
    crate::update::go(app, wait).await;
    Ok(())
}

#[tauri::command]
async fn update_cancel(app: AppHandle) -> Res<()> {
    crate::update::cancel(&app);
    Ok(())
}

#[tauri::command]
async fn memory(project: Option<String>) -> Res<String> {
    Ok(std::fs::read_to_string(instructions::memory_file(project.as_deref().map(Path::new))).unwrap_or_default())
}

#[tauri::command]
async fn save_memory(project: Option<String>, text: String) -> Res<()> {
    let f = instructions::memory_file(project.as_deref().map(Path::new));
    if let Some(p) = f.parent() {
        std::fs::create_dir_all(p).map_err(e)?;
    }
    std::fs::write(f, text).map_err(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_that_runs_is_started() {
        assert_eq!(way_to_open("rs", Some("code"), true), "open");
        assert_eq!(way_to_open("html", Some("chrome"), true), "open");
        assert_eq!(way_to_open("png", Some("photos"), false), "open");
        // Windows runs .js and .bat files on a double click. In an editor they are only text.
        assert_eq!(way_to_open("js", Some("wscript"), true), "text");
        assert_eq!(way_to_open("js", Some("code"), true), "open");
        assert_eq!(way_to_open("py", Some("python3.12"), true), "text");
        assert_eq!(way_to_open("rb", Some("ruby"), true), "text");
        assert_eq!(way_to_open("bat", None, true), "text");
        assert_eq!(way_to_open("exe", None, false), "show");
        assert_eq!(way_to_open("msi", Some("msiexec"), false), "show");
        assert_eq!(way_to_open("lnk", Some("something"), false), "show");
        assert_eq!(way_to_open("rs", None, true), "text");
        assert_eq!(way_to_open("", None, true), "text");
    }
}
