//! Windows notifications: what they say, and what a click in them does.

use crate::App;
use ghost_core::engine::{Answer, Ask, Event, Kind};
use ghost_core::history::Entry;
use ghost_core::util::clip;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Listener, Manager};
use windows::core::{Interface, HSTRING};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{NotificationSetting, ToastActivatedEventArgs, ToastNotification, ToastNotificationManager};

/// The name Windows knows Ghost by. The shortcut in the start menu has it too.
const NAME: &str = "app.ghost.harness";
/// Windows only takes back what has a group.
const GROUP: &str = "ghost";
/// A longer request doesn't fit, and nobody should allow what they can't read in full.
const READABLE: usize = 170;

/// Those on the screen or in the notification centre, by tag. A click only arrives while they are kept.
#[derive(Default)]
pub struct Notices(Mutex<HashMap<String, ToastNotification>>);

#[derive(Debug, PartialEq, Default)]
struct Notice {
    title: String,
    text: String,
    /// The small line at the bottom.
    foot: String,
    /// What each button says and does.
    buttons: Vec<(String, String)>,
    long: bool,
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' => out.push('\n'),
            // XML has no way to write these.
            c if c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}') => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

impl Notice {
    fn xml(&self, session: &str) -> String {
        let buttons: String = self.buttons.iter().map(|(name, does)| format!("<action content=\"{}\" arguments=\"{}\"/>", esc(name), esc(does))).collect();
        format!(
            "<toast launch=\"open|{}\"{}><visual><binding template=\"ToastGeneric\"><text hint-maxLines=\"2\">{}</text><text>{}</text>{}</binding></visual>{}</toast>",
            esc(session),
            if self.long { " duration=\"long\"" } else { "" },
            esc(&self.title),
            esc(&self.text),
            if self.foot.is_empty() { String::new() } else { format!("<text placement=\"attribution\">{}</text>", esc(&self.foot)) },
            if buttons.is_empty() { buttons } else { format!("<actions>{buttons}</actions>") },
        )
    }
}

/// Something that waits for the user. It can be answered right there when all of it can be read there.
fn of_ask(session: &str, name: &str, ask: &Ask) -> Notice {
    let does = |what: &str| format!("{what}|{session}|{}", ask.id);
    if ask.kind == "question" {
        let options: Vec<&str> = ask.view["options"].as_array().into_iter().flatten().filter_map(|o| o.as_str().or(o["label"].as_str())).collect();
        let all = ask.title.len() <= READABLE && ask.view["multiple"].as_bool() != Some(true) && options.len() <= 4 && options.iter().all(|o| o.len() <= 40);
        return Notice {
            title: "Ghost has a question".into(),
            text: clip(&ask.title, READABLE),
            foot: name.into(),
            buttons: if all { options.iter().enumerate().map(|(i, o)| (o.to_string(), format!("{}|{i}", does("pick")))).collect() } else { vec![] },
            long: true,
        };
    }
    let reason = if ask.reason.is_empty() { String::new() } else { format!("{}.", ask.reason.trim_end_matches('.')) };
    let text = [reason.as_str(), ask.detail.trim()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
    // Changes to a file can only be judged when they are seen.
    let all = ask.view["patch"].is_null() && text.len() <= READABLE && text.lines().count() <= 3 && ask.title.len() <= 90 && !text.is_empty();
    Notice {
        title: format!("OK? {}", clip(&ask.title, 90)),
        text: clip(&text, READABLE),
        foot: name.into(),
        buttons: if all { vec![("Allow once".into(), does("allow")), ("Refuse".into(), does("refuse"))] } else { vec![] },
        long: true,
    }
}

/// Text as it reads without its Markdown.
fn plain(s: &str) -> String {
    let mut out = vec![];
    let mut code = false;
    for l in s.lines().map(str::trim) {
        if l.starts_with("```") {
            code = !code;
        } else if !code && !l.is_empty() && !l.starts_with('|') && !l.chars().all(|c| c == '-') {
            let l = l.trim_start_matches('#').trim_start_matches("- ").trim_start_matches("* ").trim();
            out.push(l.replace("**", "").replace('`', ""));
        }
    }
    out.join("\n")
}

fn span(ms: u64) -> String {
    match ms / 1000 {
        s if s < 60 => format!("{s} s"),
        s if s < 3600 => format!("{} min", s / 60),
        s => format!("{} h {} min", s / 3600, s % 3600 / 60),
    }
}

/// How the work ended. None when there is nothing to tell. With `more` stages to go, it can be sent on right there.
fn of_end(session: &str, name: &str, ok: bool, more: bool, entries: &[Entry]) -> Option<Notice> {
    let from = entries.iter().rposition(|e| matches!(e, Entry::User { auto: false, .. })).unwrap_or(0);
    let run = &entries[from..];
    let (mut ms, mut files, mut said, mut wrong) = (0, std::collections::HashSet::new(), String::new(), String::new());
    for e in run {
        match e {
            Entry::Turn { ms: m, files: f, .. } => {
                ms += m;
                files.extend(f.iter().map(|f| f.path.as_str()));
            }
            Entry::Assistant { text, .. } if !text.trim().is_empty() => said = plain(text),
            Entry::Error { text, .. } => wrong = text.clone(),
            // Its notes to itself after condensing aren't for the user.
            Entry::Summary { .. } if run.len() == 1 => return None,
            _ => {}
        }
    }
    let mut foot = vec![];
    if ms >= 1000 {
        foot.push(format!("Took {}", span(ms)));
    }
    if !files.is_empty() {
        foot.push(format!("{} file{} changed", files.len(), if files.len() == 1 { "" } else { "s" }));
    }
    let name = clip(name, 60);
    Some(Notice {
        title: if ok && more { format!("Stopped with stages left: {name}") } else if ok { format!("Done: {name}") } else { format!("Stopped with a problem: {name}") },
        text: clip(if ok || wrong.is_empty() { &said } else { &wrong }, 220),
        foot: foot.join(", "),
        buttons: if more { vec![("Keep going".into(), format!("go|{session}"))] } else { vec![] },
        // It would stand still until somebody sees this.
        long: more,
    })
}

/// Tells the user about something that needs them, unless they're already looking at the app.
pub async fn tell(app: AppHandle, e: Event) {
    let state = app.state::<App>();
    let n = match &e.kind {
        Kind::Answered { ask } => return state.notices.remove(ask),
        Kind::Started => return state.notices.remove(&e.session),
        Kind::Ask { .. } | Kind::Ended { .. } | Kind::Standing { .. } | Kind::Told { .. } => &e.kind,
        _ => return,
    };
    if !state.engine.settings().notify || looking(&app) {
        return;
    }
    let Ok(live) = state.engine.open(&e.session) else { return };
    let (name, team) = live.peek(|s| (s.meta.title.clone(), s.meta.team.is_some()));
    // The members of a team stop and begin all the time. The user hears when all of it is done.
    if team && matches!(n, Kind::Ended { .. }) {
        return;
    }
    let name = if name.is_empty() { "Ghost".into() } else { name };
    let (tag, notice) = match n {
        Kind::Ask { ask } => (ask.id.clone(), Some(of_ask(&e.session, &name, ask))),
        Kind::Ended { ok } => {
            // A message that came at the last moment starts it again right away. And who stopped it knows.
            tokio::time::sleep(Duration::from_millis(400)).await;
            if live.is_running() || live.was_stopped() {
                return;
            }
            (e.session.clone(), live.peek(|s| of_end(&e.session, &name, *ok, ghost_core::road::open(&s.meta.stages), &s.entries)))
        }
        Kind::Standing { title, text } => (format!("{}-score", e.session), Some(Notice { title: title.clone(), text: format!("{text} Ghost knows and decides itself how to go on."), foot: clip(&name, 60), ..Default::default() })),
        Kind::Told { title, text } => (format!("{}-team", e.session), Some(Notice { title: title.clone(), text: clip(text, 400), ..Default::default() })),
        _ => return,
    };
    let Some(notice) = notice else { return };
    // The taskbar button blinks until the window is looked at, for those who miss the notification.
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.request_user_attention(Some(tauri::UserAttentionType::Informational));
    }
    // The tests run while someone uses the computer, so theirs go to the notification centre without a sound.
    let _ = show(&app, &tag, &e.session, &notice, std::env::var_os("GHOST_QUIET").is_some());
}

fn looking(app: &AppHandle) -> bool {
    app.get_webview_window("main").is_some_and(|w| w.is_focused().unwrap_or(false))
}

fn show(app: &AppHandle, tag: &str, session: &str, n: &Notice, quiet: bool) -> windows::core::Result<()> {
    let xml = XmlDocument::new()?;
    xml.LoadXml(&HSTRING::from(n.xml(session)))?;
    let toast = ToastNotification::CreateToastNotification(&xml)?;
    toast.SetTag(&HSTRING::from(short(tag)))?;
    toast.SetGroup(&HSTRING::from(GROUP))?;
    toast.SetSuppressPopup(quiet)?;
    let h = app.clone();
    toast.Activated(&TypedEventHandler::new(move |_, args: windows::core::Ref<'_, windows::core::IInspectable>| {
        let did = args.as_ref().and_then(|a| a.cast::<ToastActivatedEventArgs>().ok()).and_then(|a| a.Arguments().ok());
        if let Some(did) = did {
            clicked(&h, &did.to_string());
        }
        Ok(())
    }))?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(NAME))?.Show(&toast)?;
    app.state::<App>().notices.0.lock().unwrap().insert(tag.into(), toast);
    Ok(())
}

/// The tests can't click in a real notification, so they say what a click would.
pub fn listen_for_tests(app: &AppHandle) {
    if std::env::var_os("GHOST_QUIET").is_some() {
        let h = app.clone();
        app.listen("notice-click", move |e| match serde_json::from_str::<String>(e.payload()) {
            Ok(did) if did == "clear" => h.state::<App>().notices.clear(),
            Ok(did) => clicked(&h, &did),
            Err(_) => {}
        });
    }
}

/// Windows allows 64 letters.
fn short(tag: &str) -> &str {
    &tag[..tag.len().min(64)]
}

/// What "Keep going" says to the agent.
const GO_ON: &str = "Keep going until your road map is finished.";

/// What a click asks for: "open|session", "go|session", "allow|session|ask", "refuse|session|ask" or "pick|session|ask|number".
fn clicked(app: &AppHandle, did: &str) {
    let mut p = did.split('|');
    let (what, session, ask, at) = (p.next().unwrap_or(""), p.next().unwrap_or(""), p.next().unwrap_or(""), p.next().and_then(|n| n.parse::<usize>().ok()));
    let state = app.state::<App>();
    let answer = match what {
        "allow" => Answer { allow: true, ..Default::default() },
        "refuse" => Answer::default(),
        "pick" => {
            let label = state.engine.open(session).ok().and_then(|l| l.asked(ask)).and_then(|a| {
                let o = a.view["options"].get(at?)?.clone();
                o.as_str().or(o["label"].as_str()).map(String::from)
            });
            // It was answered in the window meanwhile.
            let Some(note) = label else { return };
            Answer { allow: true, note, ..Default::default() }
        }
        "go" => {
            // An old notification, or a second click: it's already at work.
            if state.engine.open(session).is_ok_and(|l| !l.is_running()) {
                let (engine, session) = (state.engine.clone(), session.to_string());
                // Work starts on the runtime, and Windows calls from a thread of its own.
                tauri::async_runtime::spawn(async move { engine.send(&session, GO_ON.into(), vec![]) });
            }
            return;
        }
        _ => {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
            if !session.is_empty() {
                let _ = app.emit("show", session);
            }
            return;
        }
    };
    let _ = state.engine.answer(session, ask, answer);
}

impl Notices {
    fn remove(&self, tag: &str) {
        if self.0.lock().unwrap().remove(tag).is_some() {
            if let Ok(h) = ToastNotificationManager::History() {
                let _ = h.RemoveGroupedTagWithId(&HSTRING::from(short(tag)), &HSTRING::from(GROUP), &HSTRING::from(NAME));
            }
        }
    }

    /// The user looks at the window, or it closes.
    pub fn clear(&self) {
        let tags: Vec<String> = self.0.lock().unwrap().keys().cloned().collect();
        tags.iter().for_each(|t| self.remove(t));
    }
}

/// Shows one on request, or says why Windows wouldn't.
pub fn try_one(app: &AppHandle) -> Result<(), String> {
    let e = |e: windows::core::Error| format!("Windows didn't show it: {}", e.message());
    show(app, "try", "", &Notice { title: "This is how Ghost tells you".into(), text: "It comes when work is finished or something needs you, and the window isn't in front.".into(), ..Default::default() }, false).map_err(e)?;
    let on = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(NAME)).and_then(|n| n.Setting());
    match on {
        Ok(NotificationSetting::DisabledForApplication) => Err("Notifications from Ghost are switched off in Windows, under Settings > System > Notifications.".into()),
        Ok(NotificationSetting::DisabledForUser) => Err("Notifications are switched off in Windows, under Settings > System > Notifications.".into()),
        Ok(NotificationSetting::DisabledByGroupPolicy) => Err("Your organisation has switched notifications off.".into()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ask(kind: &str, title: &str, detail: &str) -> Ask {
        Ask { id: "ask_1".into(), reason: "It deletes files".into(), ..Ask::new(kind, title.into(), detail) }
    }
    fn valid(n: &Notice) {
        let x = XmlDocument::new().unwrap();
        x.LoadXml(&HSTRING::from(n.xml("ses_1"))).unwrap_or_else(|e| panic!("{e}: {}", n.xml("ses_1")));
    }

    #[test]
    fn only_what_can_be_read_can_be_allowed() {
        let n = of_ask("ses_1", "Clean up", &ask("command", "Delete the old build", "Remove-Item 'a & b' <x> \"q\"\u{1b}[0m"));
        assert_eq!(n.buttons, [("Allow once".to_string(), "allow|ses_1|ask_1".to_string()), ("Refuse".into(), "refuse|ses_1|ask_1".into())]);
        assert_eq!(n.text, "It deletes files.\nRemove-Item 'a & b' <x> \"q\"\u{1b}[0m");
        valid(&n);
        // Too long, too many lines, a change to a file, and nothing but the model's own words.
        assert!(of_ask("s", "", &ask("command", "Tidy", &"x ".repeat(200))).buttons.is_empty());
        assert!(of_ask("s", "", &ask("command", "Tidy", "a\nb\nc\nd")).buttons.is_empty());
        let mut a = ask("edit", "Change x", "");
        a.view = json!({"patch": "@@"});
        assert!(of_ask("s", "", &a).buttons.is_empty());
        a = Ask { reason: String::new(), ..ask("command", "Tidy", "") };
        assert!(of_ask("s", "", &a).buttons.is_empty());
    }

    #[test]
    fn questions_can_be_answered() {
        let mut a = ask("question", "Which picture?", "");
        a.view = json!({"options": [{"label": "A cello bow"}, "Waves & \"foam\""], "multiple": false});
        let n = of_ask("ses_1", "Poster", &a);
        assert_eq!(n.buttons[1], ("Waves & \"foam\"".into(), "pick|ses_1|ask_1|1".into()));
        valid(&n);
        a.view["multiple"] = json!(true);
        assert!(of_ask("s", "", &a).buttons.is_empty());
    }

    #[test]
    fn says_how_it_ended() {
        let e = |v: serde_json::Value| serde_json::from_value::<Entry>(v).unwrap();
        let user = e(json!({"type": "user", "id": "u", "ts": 1, "text": "Go"}));
        let said = e(json!({"type": "assistant", "id": "a", "ts": 1, "reasoning": "", "text": "## All done\n\nThe times are in **tide.js**.\n\n```js\nx\n```\n| a |\n|---|", "calls": []}));
        let turn = e(json!({"type": "turn", "id": "t", "ts": 1, "ms": 754000, "before": null, "after": null, "files": [{"path": "tide.js", "added": 1, "removed": 0, "kind": "added"}]}));
        let n = of_end("ses_1", "Tide clock", true, false, &[user.clone(), said.clone(), turn.clone()]).unwrap();
        assert_eq!((n.title.as_str(), n.text.as_str(), n.foot.as_str()), ("Done: Tide clock", "All done\nThe times are in tide.js.", "Took 12 min, 1 file changed"));
        assert!(n.buttons.is_empty());
        valid(&n);
        let n = of_end("ses_1", "Tide clock", true, true, &[user.clone(), said.clone(), turn.clone()]).unwrap();
        assert_eq!((n.title.as_str(), &n.buttons[0]), ("Stopped with stages left: Tide clock", &("Keep going".to_string(), "go|ses_1".to_string())));
        valid(&n);
        let err = e(json!({"type": "error", "id": "x", "ts": 1, "text": "No credit left."}));
        let n = of_end("ses_1", "Tide clock", false, false, &[user, said, turn, err]).unwrap();
        assert_eq!((n.title.as_str(), n.text.as_str()), ("Stopped with a problem: Tide clock", "No credit left."));
    }

    /// Asks Windows itself, without a banner on the screen, and cleans up: cargo test -p ghost-app -- --ignored windows_takes_it
    #[test]
    #[ignore]
    fn windows_takes_it() {
        let id = HSTRING::from(NAME);
        let xml = XmlDocument::new().unwrap();
        xml.LoadXml(&HSTRING::from(of_ask("ses_1", "Clean up", &ask("command", "Delete the old build", "Remove-Item old")).xml("ses_1"))).unwrap();
        let t = ToastNotification::CreateToastNotification(&xml).unwrap();
        t.SetTag(&HSTRING::from("test-by-ghost")).unwrap();
        t.SetGroup(&HSTRING::from(GROUP)).unwrap();
        t.SetSuppressPopup(true).unwrap();
        ToastNotificationManager::CreateToastNotifierWithId(&id).unwrap().Show(&t).unwrap();
        std::thread::sleep(Duration::from_millis(800));
        let h = ToastNotificationManager::History().unwrap();
        let there = || h.GetHistoryWithId(&id).unwrap().into_iter().any(|t| t.Tag().unwrap() == "test-by-ghost");
        assert!(there(), "Windows doesn't have it");
        h.RemoveGroupedTagWithId(&HSTRING::from("test-by-ghost"), &HSTRING::from(GROUP), &id).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        assert!(!there(), "it is still there");
    }
}
