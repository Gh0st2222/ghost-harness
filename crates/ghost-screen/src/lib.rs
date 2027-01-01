//! Lets the agent use one desktop window in the background while the person keeps using the computer.

#[cfg(not(windows))]
compile_error!("ghost-screen needs Windows");

pub mod capture;
pub mod cursor;
pub mod desk;
pub mod guard;
pub mod shield;
pub mod input;
pub mod uia;
pub mod win;

use anyhow::{bail, ensure};
use cursor::Cursor;
use desk::Desk;
use guard::Guard;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use win::*;

pub use input::Button;
pub use win::{is_forbidden, program, WindowInfo};

/// DeepSeek scales pictures to about this many pixels, so sending more is wasted.
const PIXELS: f64 = 1300.0 * 1300.0;

#[derive(Clone, Debug)]
pub enum Target {
    /// The number in brackets from the last look.
    Element(usize),
    /// A point in the last picture.
    Point(i32, i32),
}

#[derive(Clone, Debug)]
pub enum Act {
    Look,
    Click { at: Target, button: Button, times: u32 },
    /// Types at the current position, or into a control after clicking it.
    Type { at: Option<Target>, text: String },
    /// Replaces the whole value of a field, slider or dropdown.
    Set { at: Target, text: String },
    Key { keys: String },
    Scroll { at: Option<Target>, dx: i32, dy: i32 },
    Drag { from: Target, to: Target },
    Wait { ms: u64 },
}

pub struct View {
    pub note: String,
    pub elements: String,
    pub jpeg: Vec<u8>,
    pub title: String,
}

type Job = Box<dyn FnOnce(&mut Worker) + Send>;

/// One agent's hold on one window, on the user's desktop or on the hidden one.
#[derive(Default)]
pub struct Screen {
    /// A thread can only see one desktop, so each has a hand of its own.
    user: OnceLock<Hand>,
    hidden: OnceLock<Hand>,
    /// The window that is attached is on the hidden desktop.
    inside: AtomicBool,
}

/// UI Automation objects stay on their own thread.
struct Hand {
    tx: Sender<Job>,
    cursor: Cursor,
    current: Arc<Mutex<Option<Win>>>,
    desk: Option<&'static Desk>,
}

struct Worker {
    uia: Option<uia::Uia>,
    cursor: Cursor,
    guard: Guard,
    target: Option<Win>,
    nodes: Vec<uia::Node>,
    numbered: Vec<usize>,
    /// Desktop area and scale of the last picture, for turning its points into desktop points.
    area: Rect,
    scale: f64,
    last_click: Option<Win>,
    /// Windows the agent opened itself.
    started: Vec<isize>,
    /// Between turns: attached, but with no cursor on the screen.
    resting: bool,
    /// Chromium windows that were asked for their controls.
    woken: Vec<isize>,
    /// On the hidden desktop, where nobody else works.
    alone: bool,
}

impl Screen {
    fn hand(&self, inside: bool) -> &Hand {
        if inside { self.hidden.get_or_init(|| Hand::new(desk::own())) } else { self.user.get_or_init(|| Hand::new(None)) }
    }
    fn now(&self) -> &Hand {
        self.hand(self.inside.load(SeqCst))
    }

    pub async fn attach(&self, id: isize) -> anyhow::Result<View> {
        let inside = hidden_windows().iter().any(|w| w.id == id);
        if self.inside.swap(inside, SeqCst) != inside {
            if let Some(other) = if inside { self.user.get() } else { self.hidden.get() } {
                other.release().await;
            }
        }
        self.hand(inside).attach(id).await
    }

    /// Whether the attached window is on the hidden desktop.
    pub fn is_hidden(&self) -> bool {
        self.inside.load(SeqCst)
    }

    /// Opens a program and waits for its window. Hidden, it may still come up on the user's desktop: apps from the Store do.
    pub async fn launch(&self, app: String, args: String, hidden: bool) -> anyhow::Result<WindowInfo> {
        self.hand(hidden && desk::own().is_some()).launch(app, args).await
    }

    /// A click that was meant for the real mouse, done without it: when the control under the point can be operated directly and
    /// the last look didn't know that. None when the mouse is needed after all.
    pub async fn instead(&self, act: &Act) -> anyhow::Result<Option<View>> {
        let Act::Click { at, button: Button::Left, times: 1 } = act else { return Ok(None) };
        let at = at.clone();
        self.now().on(move |w| w.instead(&at)).await
    }

    pub async fn act(&self, act: Act, real: bool) -> anyhow::Result<View> {
        self.now().act(act, real).await
    }

    /// Takes the cursor off the screen between turns. The window stays attached for the next one.
    pub async fn rest(&self) {
        for h in [self.user.get(), self.hidden.get()].into_iter().flatten() {
            h.rest().await;
        }
    }

    /// The current picture for the live view, with the agent's cursor in it. Doesn't wait for a running action.
    /// With its number, and without the picture itself when it is still the one with the number `known`.
    pub async fn frame(&self, max: f64, known: u64) -> anyhow::Result<(u64, Option<Vec<u8>>)> {
        self.now().frame(max, known).await
    }

    pub async fn attached(&self) -> Option<WindowInfo> {
        self.now().attached().await
    }

    pub async fn release(&self) {
        for h in [self.user.get(), self.hidden.get()].into_iter().flatten() {
            h.release().await;
        }
    }
}

/// The windows on the hidden desktop, front to back.
pub fn hidden_windows() -> Vec<WindowInfo> {
    desk::own().and_then(|d| d.with(windows)).unwrap_or_default()
}

/// Asks a window on the hidden desktop to close, as its own button would.
pub fn close_hidden(id: isize) {
    desk::own().and_then(|d| d.with(|| ask_to_close(Win(id))));
}

/// A picture of any window on the hidden desktop, like `frame`.
pub fn hidden_frame(id: isize, max: f64, known: u64) -> anyhow::Result<(u64, Option<Vec<u8>>)> {
    let picture = || {
        see_real_pixels();
        ensure!(exists(Win(id)) && !minimized(Win(id)), "no picture");
        Ok(capture::live(&capture::shoot(Win(id))?.image, max, known))
    };
    desk::own().and_then(|d| d.with(picture)).unwrap_or_else(|| Err(anyhow::anyhow!("no hidden desktop")))
}

fn see_real_pixels() {
    use windows::Win32::UI::HiDpi::*;
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

impl Hand {
    fn new(desk: Option<&'static Desk>) -> Self {
        let (tx, rx) = channel::<Job>();
        let cursor = Cursor::start(desk);
        let c = cursor.clone();
        std::thread::Builder::new()
            .name("ghost-screen".into())
            .spawn(move || {
                if desk.is_some_and(|d| !d.enter()) {
                    return;
                }
                unsafe {
                    use windows::Win32::System::Com::*;
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                }
                see_real_pixels();
                let mut w = Worker { uia: uia::Uia::new().ok(), cursor: c, guard: Guard::default(), target: None, nodes: vec![], numbered: vec![], area: Rect::default(), scale: 1.0, last_click: None, started: vec![], resting: false, woken: vec![], alone: desk.is_some() };
                while let Ok(job) = rx.recv() {
                    job(&mut w);
                }
            })
            .expect("thread");
        Self { tx, cursor, current: Default::default(), desk }
    }

    async fn on<T: Send + 'static>(&self, f: impl FnOnce(&mut Worker) -> anyhow::Result<T> + Send + 'static) -> anyhow::Result<T> {
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.tx.send(Box::new(move |w| { let _ = tx.send(f(w)); })).map_err(|_| anyhow::anyhow!("The screen worker stopped."))?;
        rx.await.map_err(|_| anyhow::anyhow!("The screen worker stopped."))?
    }

    async fn attach(&self, id: isize) -> anyhow::Result<View> {
        let current = self.current.clone();
        self.on(move |w| {
            let t = Win(id);
            ensure!(exists(t), "That window is closed.");
            let (app, _) = app_of(t);
            ensure!(!is_forbidden(&app), "This app is off limits.");
            ensure!(!input::blocked(t), "This app runs as administrator, so Windows doesn't let Ghost use it.");
            if minimized(t) {
                reveal_behind(t);
                std::thread::sleep(Duration::from_millis(350));
            }
            w.target = Some(t);
            *current.lock().unwrap() = Some(t);
            w.last_click = None;
            w.resting = false;
            w.cursor.attach(t);
            w.watch(Some(t));
            w.look("Attached.")
        })
        .await
    }

    async fn launch(&self, app: String, args: String) -> anyhow::Result<WindowInfo> {
        let desk = self.desk;
        self.on(move |me| {
            let w = if let Some(d) = desk { launch_hidden(&app, &args, d)? } else { launch(&app, &args, &me.guard)? };
            me.started.push(w.id);
            Ok(w)
        })
        .await
    }

    async fn act(&self, act: Act, real: bool) -> anyhow::Result<View> {
        self.on(move |w| {
            if let Some(t) = w.target.filter(|_| std::mem::take(&mut w.resting)) {
                w.cursor.attach(t);
                w.watch(Some(t));
            }
            w.act(act, real)
        })
        .await
    }

    async fn rest(&self) {
        let _ = self
            .on(|w| {
                w.resting = true;
                w.cursor.hide();
                w.guard.target(None);
                Ok(())
            })
            .await;
    }

    async fn frame(&self, max: f64, known: u64) -> anyhow::Result<(u64, Option<Vec<u8>>)> {
        let t = self.current.lock().unwrap().ok_or_else(|| anyhow::anyhow!("nothing attached"))?;
        let (spot, desk) = (self.cursor.spot.clone(), self.desk);
        let picture = move || {
            see_real_pixels();
            ensure!(exists(t) && !minimized(t), "no picture");
            let mut shot = capture::shoot(t)?;
            if let Some((x, y, look)) = *spot.lock().unwrap() {
                let side = (cursor::SIZE * look.scale) as u32;
                if let Some(mut px) = tiny_skia::Pixmap::new(side, side) {
                    cursor::draw(&mut px, &look);
                    let straight: Vec<u8> = px.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect();
                    if let Some(img) = image::RgbaImage::from_raw(side, side, straight) {
                        image::imageops::overlay(&mut shot.image, &img, x as i64 - shot.area.x as i64 - side as i64 / 2, y as i64 - shot.area.y as i64 - side as i64 / 2);
                    }
                }
            }
            Ok(capture::live(&shot.image, max, known))
        };
        tokio::task::spawn_blocking(move || match desk {
            Some(d) => d.with(picture).unwrap_or_else(|| Err(anyhow::anyhow!("no hidden desktop"))),
            None => picture(),
        })
        .await?
    }

    async fn attached(&self) -> Option<WindowInfo> {
        self.on(|w| Ok(w.target().ok().and_then(|t| windows().into_iter().find(|i| i.id == t.0)))).await.ok().flatten()
    }

    async fn release(&self) {
        self.cursor.hide();
        *self.current.lock().unwrap() = None;
        let _ = self
            .on(|w| {
                w.target = None;
                w.guard.target(None);
                w.nodes.clear();
                w.numbered.clear();
                Ok(())
            })
            .await;
    }
}

impl Worker {
    /// Keeps the window from pushing itself in front of the user. On the hidden desktop there is nobody to protect.
    fn watch(&self, t: Option<Win>) {
        if !self.alone {
            self.guard.target(t);
        }
    }

    fn target(&self) -> anyhow::Result<Win> {
        let t = self.target.ok_or_else(|| anyhow::anyhow!("No window attached yet."))?;
        ensure!(exists(t), "The window was closed.");
        Ok(t)
    }

    fn look(&mut self, note: &str) -> anyhow::Result<View> {
        let t = self.target()?;
        if minimized(t) {
            reveal_behind(t);
            std::thread::sleep(Duration::from_millis(300));
        }
        let shot = capture::shoot(t)?;
        self.view(t, shot, note)
    }

    fn view(&mut self, t: Win, shot: capture::Shot, note: &str) -> anyhow::Result<View> {
        let (img, scale) = capture::fit(&shot.image, PIXELS);
        (self.area, self.scale) = (shot.area, scale);
        self.nodes = self.uia.as_ref().map(|u| u.nodes(t)).unwrap_or_default();
        // Browsers and Electron apps build their tree only after someone asks for it.
        if class(t).starts_with("Chrome_WidgetWin") && !self.woken.contains(&t.0) {
            input::wake_accessibility(t);
            let start = Instant::now();
            while !self.nodes.iter().any(|n| n.kind == "document") && start.elapsed().as_millis() < 5000 {
                std::thread::sleep(Duration::from_millis(250));
                self.nodes = self.uia.as_ref().map(|u| u.nodes(t)).unwrap_or_default();
            }
            self.woken.push(t.0);
        }
        let mut note = note.to_string();
        if class(t).starts_with("Chrome_WidgetWin") && !self.alone && covered(t) && !self.started.contains(&t.0) {
            note.push_str(" Other windows cover this app completely, and apps of this kind stop drawing then. The list of controls is current, but the picture may be old. If you need a fresh picture, ask the user to leave a corner of the window visible.");
        }
        let area = shot.area;
        let (elements, numbered) = uia::describe(&self.nodes, |x, y| (((x - area.x) as f64 * scale) as i32, ((y - area.y) as f64 * scale) as i32));
        self.numbered = numbered;
        Ok(View { note: note.trim().into(), elements, jpeg: capture::jpeg(&img, 82), title: title(t) })
    }

    fn node(&self, n: usize) -> anyhow::Result<&uia::Node> {
        self.numbered
            .get(n.wrapping_sub(1))
            .map(|i| &self.nodes[*i])
            .ok_or_else(|| anyhow::anyhow!("There is no [{n}] in the last look, which had {}. Look again.", self.numbered.len()))
    }

    fn place(&self, t: &Target) -> anyhow::Result<(i32, i32)> {
        match t {
            Target::Element(n) => Ok(self.node(*n)?.rect.center()),
            Target::Point(x, y) => {
                let p = (self.area.x + (*x as f64 / self.scale) as i32, self.area.y + (*y as f64 / self.scale) as i32);
                ensure!(self.area.has(p.0, p.1), "{x},{y} is outside the picture.");
                Ok(p)
            }
        }
    }

    /// The smallest control under a point that can be operated directly.
    fn node_at(&self, (x, y): (i32, i32)) -> Option<&uia::Node> {
        self.nodes.iter().filter(|n| n.rect.has(x, y) && n.acts && !n.state.contains(&"disabled")).min_by_key(|n| n.rect.w as i64 * n.rect.h as i64).filter(|n| n.rect.h < 140)
    }

    fn instead(&mut self, at: &Target) -> anyhow::Result<Option<View>> {
        let (t, p) = (self.target()?, self.place(at)?);
        if self.alone || self.node_at(p).is_some() {
            return Ok(None);
        }
        self.nodes = self.uia.as_ref().map(|u| u.nodes(t)).unwrap_or_default();
        self.numbered = uia::describe(&self.nodes, |x, y| (x, y)).1;
        let Some(i) = self.node_at(p).and_then(|n| self.nodes.iter().position(|m| std::ptr::eq(m, n))) else { return Ok(None) };
        let Some(number) = self.numbered.iter().position(|n| *n == i) else { return Ok(None) };
        let v = self.act(Act::Click { at: Target::Element(number + 1), button: Button::Left, times: 1 }, false)?;
        Ok(if v.note.contains("Nothing visible changed") { None } else { Some(v) })
    }

    /// If the person is working in this very window, wait for them to finish.
    fn yield_to_user(&self, t: Win) -> anyhow::Result<()> {
        if self.alone {
            return Ok(());
        }
        let start = Instant::now();
        while family(t).contains(&foreground()) && idle_ms() < 1500 {
            if start.elapsed().as_secs() > 40 {
                bail!("The user is working in this window right now. Leave it to them and continue later, or do something else first.");
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Ok(())
    }

    fn act(&mut self, act: Act, real: bool) -> anyhow::Result<View> {
        let t = self.target()?;
        if let Act::Look = act {
            return self.look("");
        }
        if let Act::Wait { ms } = act {
            std::thread::sleep(Duration::from_millis(ms.min(30_000)));
            return self.look("Waited.");
        }
        ensure!(!(real && self.alone), "This window is on your hidden screen, which has no real mouse or keyboard. Use the control's number, the keyboard, or a command line option instead. If nothing else works, start the program again with \"on_screen\": true and use it there.");
        self.yield_to_user(t)?;
        let (before, said) = (capture::shoot(t)?.image, uia::sense(&self.nodes));
        let quiet = matches!(act, Act::Key { .. });

        let done = if real {
            self.guard.pause(true);
            let r = self.do_real(t, &act);
            self.guard.pause(false);
            r
        } else {
            self.do_quietly(t, &act)
        };
        self.cursor.typing(false);
        self.cursor.hold(false);
        let how = done?;

        // Watch until the picture stops changing. If an app grabbed the focus, give it back.
        let start = Instant::now();
        let (mut shot, mut changed) = (None::<capture::Shot>, 0.0f64);
        let limit = if quiet { 700 } else { 1300 };
        loop {
            std::thread::sleep(Duration::from_millis(70));
            if !exists(t) {
                return Ok(View { note: format!("{how} The window closed."), elements: String::new(), jpeg: vec![], title: String::new() });
            }
            let now = capture::shoot(t)?;
            changed = changed.max(capture::difference(&before, &now.image));
            let still = shot.as_ref().is_some_and(|s| capture::difference(&s.image, &now.image) < 0.0008);
            shot = Some(now);
            let ms = start.elapsed().as_millis();
            // Something happened and it's over, or nothing has happened for a good while.
            if (still && changed > 0.00004 && ms > 180) || ms > limit {
                break;
            }
        }
        let note = if changed > 0.00004 || how.contains(" offers: ") {
            how
        } else if quiet {
            format!("{how} Nothing visible changed, which is normal for some shortcuts. If you expected a change, use the matching button or menu instead.")
        } else {
            format!("{how} Nothing visible changed. If you expected a change, the app may have ignored background input: try the numbered control instead of a point, a keyboard shortcut, or a menu.{}", if real || self.alone { "" } else { " As a last resort, repeat it with \"real\": true." })
        };
        let mut v = self.view(t, shot.unwrap(), &note)?;
        // A covered window isn't drawn again, but its controls tell what happened.
        if let Some((how, _)) = v.note.split_once(" Nothing visible changed") {
            if uia::sense(&self.nodes) != said {
                v.note = format!("{how} The list of controls changed. The picture is the same, perhaps because another window covers this one.");
            }
        }
        Ok(v)
    }

    fn do_quietly(&mut self, t: Win, act: &Act) -> anyhow::Result<String> {
        match act {
            Act::Click { at, button, times } => {
                if let (Target::Element(n), Some(u)) = (at, &self.uia) {
                    u.reveal(self.node(*n)?);
                }
                let p = self.place(at)?;
                self.cursor.glide(p.0, p.1);
                self.cursor.press();
                std::thread::sleep(Duration::from_millis(60));
                let named = match at {
                    Target::Element(n) => Some(self.node(*n)?),
                    Target::Point(..) => self.node_at(p),
                };
                if let Some(n) = named {
                    ensure!(!n.state.contains(&"disabled"), "\"{}\" is disabled.", n.name);
                }
                let label = named.map(|n| if n.name.is_empty() { n.kind.to_string() } else { format!("\"{}\"", n.name) }).unwrap_or_else(|| "that point".into());
                if let Some(n) = named.filter(|n| n.classic && n.kind == "dropdown" && n.handle != 0) {
                    let all = input::options(Win(n.handle));
                    if !all.is_empty() {
                        return Ok(format!("{label} offers: {}. Choose one with set and its text.", all.join(" | ")));
                    }
                }
                if *button == Button::Left && *times == 1 {
                    if let (Some(n), Some(u)) = (named.filter(|n| n.acts && !n.editable), &self.uia) {
                        if u.press(n) {
                            return Ok(format!("Clicked {label}."));
                        }
                    }
                }
                self.last_click = Some(input::click(t, p.0, p.1, *button, *times));
                Ok(format!("Clicked {label}."))
            }
            Act::Type { at, text } => {
                if let Some(at) = at {
                    let p = self.place(at)?;
                    self.cursor.glide(p.0, p.1);
                    self.cursor.press();
                    let node = match at {
                        Target::Element(n) => Some(self.node(*n)?),
                        Target::Point(..) => self.nodes.iter().filter(|n| n.editable && n.rect.has(p.0, p.1)).min_by_key(|n| n.rect.w as i64 * n.rect.h as i64),
                    };
                    // A click can pull the app to the front for a moment, so go without one where the control allows it.
                    if let Some(n) = node.filter(|n| n.editable) {
                        self.cursor.typing(true);
                        if n.classic && n.handle != 0 {
                            input::caret_to_end(Win(n.handle));
                            input::text(Win(n.handle), text);
                            self.last_click = Some(Win(n.handle));
                            return Ok("Typed the text at the end of the field.".into());
                        }
                        let own_window = n.handle != 0 && n.handle != t.0;
                        if !own_window && n.has_value && self.uia.as_ref().is_some_and(|u| u.set_value(n, &format!("{}{text}", n.value))) {
                            std::thread::sleep(Duration::from_millis(200));
                            return Ok("Typed the text at the end of the field.".into());
                        }
                    }
                    self.last_click = Some(input::click(t, p.0, p.1, Button::Left, 1));
                    std::thread::sleep(Duration::from_millis(120));
                }
                self.cursor.typing(true);
                let w = input::focused(t).or(self.last_click.filter(|w| exists(*w))).unwrap_or(t);
                input::text(w, text);
                Ok("Typed the text.".into())
            }
            Act::Set { at, text } => {
                let p = self.place(at)?;
                self.cursor.glide(p.0, p.1);
                self.cursor.press();
                let Target::Element(n) = at else { bail!("set needs the number of a control.") };
                let node = self.node(*n)?;
                self.cursor.typing(true);
                ensure!(self.uia.as_ref().is_some_and(|u| u.set_value(node, text)), "This control doesn't accept a value directly. Click it, press ctrl+a, then type.");
                std::thread::sleep(Duration::from_millis(200));
                Ok("Set the value.".into())
            }
            Act::Key { keys } => {
                let w = self.last_click.filter(|w| exists(*w)).or_else(|| input::focused(t)).unwrap_or(t);
                for one in keys.split_whitespace() {
                    let (mods, vk) = input::parse_keys(one)?;
                    input::key(w, vk, &mods);
                    std::thread::sleep(Duration::from_millis(40));
                }
                Ok(format!("Pressed {keys}."))
            }
            Act::Scroll { at, dx, dy } => {
                let p = match at {
                    Some(a) => self.place(a)?,
                    None => frame(t).center(),
                };
                self.cursor.glide(p.0, p.1);
                let area = self.nodes.iter().filter(|n| n.scrolls && n.rect.has(p.0, p.1)).min_by_key(|n| n.rect.w as i64 * n.rect.h as i64);
                if !(area.is_some_and(|n| self.uia.as_ref().is_some_and(|u| u.scroll(n, *dx, *dy)))) {
                    input::wheel(t, p.0, p.1, *dx, *dy);
                }
                Ok("Scrolled.".into())
            }
            Act::Drag { from, to } => {
                let (a, b) = (self.place(from)?, self.place(to)?);
                self.cursor.glide(a.0, a.1);
                self.cursor.press();
                self.cursor.hold(true);
                let c = self.cursor.clone();
                input::drag(t, a, b, |x, y| c.track(x, y));
                Ok("Dragged.".into())
            }
            Act::Look | Act::Wait { .. } => unreachable!(),
        }
    }

    fn do_real(&mut self, t: Win, act: &Act) -> anyhow::Result<String> {
        match act {
            Act::Click { at, button, times } => {
                let p = self.place(at)?;
                self.cursor.glide(p.0, p.1);
                self.cursor.press();
                input::borrow_desktop(t, || input::real_click(p.0, p.1, *button, *times))?;
                Ok("Clicked with the real mouse.".into())
            }
            Act::Type { at, text } => {
                let p = at.as_ref().map(|a| self.place(a)).transpose()?;
                if let Some(p) = p {
                    self.cursor.glide(p.0, p.1);
                }
                input::borrow_desktop(t, || {
                    if let Some(p) = p {
                        input::real_click(p.0, p.1, Button::Left, 1);
                    }
                    input::real_text(text)
                })?;
                Ok("Typed with the real keyboard.".into())
            }
            Act::Key { keys } => {
                let all = keys.split_whitespace().map(input::parse_keys).collect::<anyhow::Result<Vec<_>>>()?;
                input::borrow_desktop(t, || {
                    for (mods, vk) in all {
                        input::real_keys(vk, &mods);
                        std::thread::sleep(Duration::from_millis(40));
                    }
                })?;
                Ok(format!("Pressed {keys} on the real keyboard."))
            }
            other => self.do_quietly(t, other),
        }
    }
}

/// What the agent may know about the desktop: app names, and titles only where the user allowed the app.
pub fn list(allowed: impl Fn(&WindowInfo) -> bool) -> Vec<(WindowInfo, bool)> {
    windows()
        .into_iter()
        .filter(|w| !is_forbidden(&w.app))
        .map(|mut w| {
            let ok = allowed(&w);
            if !ok {
                w.title = String::new();
            }
            (w, ok)
        })
        .collect()
}

pub fn all_windows() -> Vec<WindowInfo> {
    windows()
}

