//! The window. Its texts, buttons and boxes are real Windows controls, so the keyboard and screen readers work,
//! but each is drawn in Ghost's look.

use crate::paint::*;
use crate::work::{self, Place, Wish, APP};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::NotifyWinEvent;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASS: PCWSTR = w!("GhostSetup");
const SIZE: (f32, f32) = (560.0, 412.0);
const LEFT: f32 = 44.0;
const LINE: f32 = 96.0;
const MARK: f32 = 50.0;

const ACT: usize = 1; // IDOK, which Enter presses
const OTHER: usize = 2; // IDCANCEL, which Esc presses
const FOLDER: usize = 3;
const BOX: usize = 4;
const TITLE: usize = 10;
const BODY: usize = 11;
const PATH: usize = 12;
const NOTE: usize = 13;
const VERSION: usize = 14;

/// SS_OWNERDRAW and SS_NOPREFIX
const OWN_TEXT: u32 = 0x8d;

const NEWS: u32 = WM_APP + 1;
const TIMER: usize = 1;
const WATCH: usize = 2;

pub enum Job {
    Install { data: &'static [u8] },
    /// Ghost started this by itself and waits to be started again.
    Update { data: &'static [u8], pid: u32 },
    Remove { dir: PathBuf },
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Screen {
    Start,
    Busy,
    /// Ghost has to be closed first.
    Open,
    Done,
    Failed,
}

#[derive(Default)]
struct News {
    part: f32,
    end: Option<Result<(), (String, bool)>>,
}

struct App {
    job: Job,
    place: Place,
    dir: PathBuf,
    had: Option<String>,
    screen: Screen,
    paint: Paint,
    window: HWND,
    scale: f32,
    news: Arc<Mutex<News>>,
    stop: Arc<AtomicBool>,
    /// Where the mark is on its line, from 0 to 1.
    at: f32,
    began: Instant,
    moves: bool,
    error: String,
}

/// Only the window's own thread uses it.
static mut APP_STATE: *mut App = std::ptr::null_mut();
fn app<'a>() -> Option<&'a mut App> {
    unsafe { APP_STATE.as_mut() }
}

pub fn run(place: Place, job: Job) -> anyhow::Result<i32> {
    unsafe {
        let _com = work::Com::new();
        let me: HINSTANCE = GetModuleHandleW(None)?.into();
        InitCommonControlsEx(&INITCOMMONCONTROLSEX { dwSize: 8, dwICC: ICC_STANDARD_CLASSES }).ok()?;
        let icon = |s| LoadImageW(Some(me), PCWSTR(1 as *const u16), IMAGE_ICON, s, s, LR_SHARED).map(|h| HICON(h.0)).unwrap_or_default();
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(handle),
            hInstance: me,
            hIcon: icon(32),
            hIconSm: icon(16),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: CLASS,
            ..Default::default()
        });
        let had = place.installed();
        let dir = match &job {
            Job::Remove { dir } => dir.clone(),
            _ => place.usual(),
        };
        let title = if matches!(job, Job::Remove { .. }) { w!("Remove Ghost") } else { w!("Ghost Setup") };
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let window = CreateWindowExW(WS_EX_CONTROLPARENT, CLASS, title, style, CW_USEDEFAULT, CW_USEDEFAULT, 600, 450, None, None, Some(me), None)?;
        let wanted = std::env::var("GHOST_SETUP_SCALE").ok().filter(|_| place.test).and_then(|s| s.parse().ok());
        let scale = wanted.unwrap_or(GetDpiForWindow(window) as f32 / 96.0);
        let mut on = windows::core::BOOL(1);
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as *mut _), Default::default());
        let auto = matches!(job, Job::Update { .. });
        APP_STATE = Box::into_raw(Box::new(App {
            job,
            dir,
            had: had.map(|h| h.0),
            place,
            screen: Screen::Start,
            paint: Paint::new()?,
            window,
            scale,
            news: Default::default(),
            stop: Default::default(),
            at: 0.0,
            began: Instant::now(),
            moves: on.as_bool(),
            error: String::new(),
        }));
        let a = app().unwrap();
        a.frame_colours();
        for id in [TITLE, BODY, PATH, NOTE, VERSION] {
            CreateWindowExW(Default::default(), w!("STATIC"), None, WS_CHILD | WINDOW_STYLE(OWN_TEXT), 0, 0, 0, 0, Some(window), Some(HMENU(id as *mut _)), Some(me), None)?;
        }
        // In the order of the Tab key.
        for (id, s) in [(FOLDER, BS_PUSHBUTTON), (BOX, BS_AUTOCHECKBOX), (ACT, BS_DEFPUSHBUTTON), (OTHER, BS_PUSHBUTTON)] {
            CreateWindowExW(Default::default(), w!("BUTTON"), None, WS_CHILD | WS_TABSTOP | WINDOW_STYLE(s as u32), 0, 0, 0, 0, Some(window), Some(HMENU(id as *mut _)), Some(me), None)?;
        }
        let first = !matches!(a.job, Job::Remove { .. }) && (a.had.is_none() || a.place.desktop_link().exists());
        SendMessageW(a.control(BOX), BM_SETCHECK, Some(WPARAM(first as usize)), None);

        // In the middle of the screen it opened on.
        let mut r = RECT { left: 0, top: 0, right: (SIZE.0 * scale) as i32, bottom: (SIZE.1 * scale) as i32 };
        AdjustWindowRectExForDpi(&mut r, style, false, WS_EX_CONTROLPARENT, (96.0 * scale) as u32)?;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let mut m = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTOPRIMARY), &mut m);
        let k = m.rcWork;
        SetWindowPos(window, None, (k.left + k.right - w) / 2, (k.top + k.bottom - h) / 2, w, h, SWP_NOZORDER | SWP_NOACTIVATE)?;
        a.go(Screen::Start);
        if a.place.test {
            // Whoever sits at the computer isn't disturbed.
            let _ = SetWindowPos(window, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        } else {
            let _ = ShowWindow(window, SW_SHOWNORMAL);
            let _ = SetForegroundWindow(window);
        }
        if auto {
            a.begin();
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if !IsDialogMessageW(window, &msg).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let a = Box::from_raw(APP_STATE);
        APP_STATE = std::ptr::null_mut();
        Ok(if a.screen == Screen::Done { 0 } else { 1 })
    }
}

impl App {
    fn control(&self, id: usize) -> HWND {
        unsafe { GetDlgItem(Some(self.window), id as i32).unwrap_or_default() }
    }
    fn removes(&self) -> bool {
        matches!(self.job, Job::Remove { .. })
    }
    fn updates(&self) -> bool {
        matches!(self.job, Job::Update { .. })
    }
    fn checked(&self) -> bool {
        unsafe { SendMessageW(self.control(BOX), BM_GETCHECK, None, None).0 == 1 }
    }

    fn frame_colours(&self) {
        unsafe {
            let dark = windows::core::BOOL(!self.paint.c.plain as i32);
            let _ = DwmSetWindowAttribute(self.window, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as *const _, 4);
            // The title bar in the colour of the window, on Windows 11.
            let c = self.paint.c.back;
            let c = if self.paint.c.plain { 0xffff_ffffu32 } else { (c & 255) << 16 | c & 0xff00 | c >> 16 };
            let _ = DwmSetWindowAttribute(self.window, DWMWA_CAPTION_COLOR, &c as *const _ as *const _, 4);
        }
    }

    /// Shows one screen: what it says and which controls it has.
    fn go(&mut self, screen: Screen) {
        self.screen = screen;
        let new = env!("CARGO_PKG_VERSION");
        let update = self.had.is_some();
        let (title, body): (String, String);
        let (mut path, mut note, mut boxed, mut act, mut other) = (String::new(), String::new(), "", "", "");
        match screen {
            Screen::Start if self.removes() => {
                title = "Remove Ghost".into();
                body = "Takes Ghost off this computer. Your projects stay as they are, and so do your sessions and settings, in case you come back.".into();
                boxed = "Remove my sessions, settings and saved keys too";
                note = "Sessions and settings go to the recycle bin. Keys are deleted.".into();
                (act, other) = ("Remove", "Keep Ghost");
            }
            Screen::Start => {
                path = self.dir.display().to_string();
                boxed = "Shortcut on the desktop";
                other = "Cancel";
                (title, body, act) = match &self.had {
                    Some(v) if v == new => ("Install Ghost again".into(), format!("Version {new} is already here. This puts all its files back in order. Your sessions, settings and keys stay."), "Install again"),
                    Some(v) if newer(v, new) => ("Go back to an older Ghost".into(), format!("You have version {v}, and this is {new}. Your sessions, settings and keys stay."), "Go back"),
                    Some(v) => (format!("Update Ghost to {new}"), format!("You have version {v}. Your sessions, settings and keys stay."), "Update"),
                    None => ("Install Ghost".into(), "An agent that works on your computer, with the AI service you choose. No administrator needed.".into(), "Install"),
                };
            }
            Screen::Busy => {
                title = if self.removes() { "Removing Ghost" } else if update { "Updating Ghost" } else { "Installing Ghost" }.into();
                body = "This takes a few seconds.".into();
                if !self.removes() {
                    other = "Cancel";
                }
            }
            Screen::Open => {
                title = "Ghost is open".into();
                body = "It goes on here as soon as Ghost is closed. If Ghost is still working, it asks you first.".into();
                (act, other) = ("Close Ghost", "Cancel");
            }
            Screen::Done if self.removes() => {
                title = "Ghost is removed".into();
                body = "Thank you for trying it.".into();
                other = "Close";
            }
            Screen::Done => {
                title = if update { format!("Ghost is now {new}") } else { "Ghost is ready".into() };
                body = "You find it in the start menu, under Ghost.".into();
                (act, other) = ("Open Ghost", "Close");
            }
            Screen::Failed => {
                title = if self.removes() { "Ghost wasn't fully removed" } else if update { "Ghost wasn't updated" } else { "Ghost wasn't installed" }.into();
                body = self.error.clone();
                if update && !self.removes() && self.place.installed().is_some() {
                    note = "The version you had is still there and works.".into();
                }
                (act, other) = ("Try again", if self.updates() { "Open Ghost" } else { "Close" });
            }
        }
        let change = if screen == Screen::Start && !self.removes() && !update { "Change" } else { "" };
        let version = if self.removes() { String::new() } else { format!("Version {new}") };

        let wide = SIZE.0 - LEFT * 2.0;
        let mut y = LINE + 28.0;
        let mut place: Vec<(usize, String, D2D)> = vec![];
        place.push((TITLE, title, (LEFT, y, wide, 36.0)));
        y += 44.0;
        let high = self.paint.measure(&body, Type::Body, wide).1.min(140.0);
        place.push((BODY, body, (LEFT, y, wide, high)));
        y += high + 18.0;
        let cw = if change.is_empty() { 0.0 } else { self.paint.measure(change, Type::Button, 300.0).0 + 28.0 };
        place.push((PATH, path.clone(), (LEFT, y, if cw > 0.0 { wide - cw - 12.0 } else { wide }, 32.0)));
        place.push((FOLDER, change.into(), (LEFT + wide - cw + 2.5, y, cw, 32.0)));
        if !path.is_empty() {
            y += 40.0;
        }
        let bw = self.paint.measure(boxed, Type::Body, wide).0 + 34.0;
        place.push((BOX, boxed.into(), (LEFT - 1.5, y, bw, 28.0)));
        if !boxed.is_empty() {
            y += 28.0;
        }
        // Below a box it explains the box.
        place.push((NOTE, note, (if boxed.is_empty() { LEFT } else { LEFT + 30.0 }, y, wide - 30.0, 20.0)));
        let by = SIZE.1 - 38.0 - 36.0;
        // Room for the ring around the one that has the keyboard, so the edges still line up with the text.
        let mut x = LEFT - 2.5;
        for (id, s) in [(ACT, act), (OTHER, other)] {
            let w = if s.is_empty() { 0.0 } else { (self.paint.measure(s, Type::Button, 300.0).0 + 40.0).max(88.0) };
            place.push((id, s.into(), (x, by, w, 38.0)));
            x += if w > 0.0 { w + 10.0 } else { 0.0 };
        }
        place.push((VERSION, version, (SIZE.0 - LEFT - 160.0, by, 160.0, 38.0)));
        let s = self.scale;
        unsafe {
            for (id, text, (x, y, w, h)) in place {
                let c = self.control(id);
                let _ = SetWindowTextW(c, &HSTRING::from(text.as_str()));
                let _ = SetWindowPos(c, None, (x * s).round() as i32, (y * s).round() as i32, (w * s).ceil() as i32, (h * s).round() as i32, SWP_NOZORDER | SWP_NOACTIVATE);
                let _ = ShowWindow(c, if text.is_empty() { SW_HIDE } else { SW_SHOWNA });
                let _ = InvalidateRect(Some(c), None, true);
            }
            let first = if act.is_empty() { OTHER } else { ACT };
            // In a test the focus would bring the window to the front, and what the user types would press its buttons.
            if !(act.is_empty() && other.is_empty() || self.place.test && std::env::var_os("GHOST_QUIET").is_some()) {
                let _ = SetFocus(Some(self.control(first)));
            }
            let _ = InvalidateRect(Some(self.window), None, false);
            SetTimer(Some(self.window), TIMER, 16, None);
            // Says the new screen to a screen reader.
            NotifyWinEvent(EVENT_OBJECT_NAMECHANGE, self.control(TITLE), OBJID_WINDOW.0, 0);
        }
    }

    fn begin(&mut self) {
        let dir = self.dir.clone();
        let (place, news, stop, window) = (self.place.clone(), self.news.clone(), self.stop.clone(), self.window.0 as isize);
        let waits = if let Job::Update { pid, .. } = self.job { Some(pid) } else { None };
        if waits.is_none() && !self.others().is_empty() {
            self.go(Screen::Open);
            unsafe { SetTimer(Some(self.window), WATCH, 400, None) };
            return;
        }
        *news.lock().unwrap() = News::default();
        stop.store(false, Ordering::SeqCst);
        self.at = 0.0;
        self.go(Screen::Busy);
        let ticked = self.checked();
        let wish = Wish { dir: dir.clone(), desktop: ticked && waits.is_none(), update: waits.is_some() };
        let (data, removes) = match self.job {
            Job::Install { data } | Job::Update { data, .. } => (data, false),
            Job::Remove { .. } => (&[][..], true),
        };
        // The box is how someone who has the shortcut takes it away.
        if !removes && waits.is_none() && !ticked && work::target(&place.desktop_link()).is_some_and(|t| t.starts_with(&dir)) {
            let _ = std::fs::remove_file(place.desktop_link());
        }
        std::thread::spawn(move || {
            let _com = work::Com::new();
            let tell = |n: Option<f32>, end| {
                let mut s = news.lock().unwrap();
                if let Some(p) = n {
                    s.part = p;
                }
                if end {
                    drop(s);
                    unsafe {
                        let _ = PostMessageW(Some(HWND(window as *mut _)), NEWS, WPARAM(0), LPARAM(0));
                    }
                }
            };
            let mut step = |p: f32, _: &str| {
                tell(Some(p), false);
                !stop.load(Ordering::SeqCst)
            };
            let r = (|| {
                if let Some(pid) = waits {
                    work::wait_for(pid, Duration::from_secs(90));
                    let end = Instant::now() + Duration::from_secs(20);
                    while !work::running(&dir).is_empty() && Instant::now() < end {
                        std::thread::sleep(Duration::from_millis(200));
                    }
                    anyhow::ensure!(work::running(&dir).is_empty(), "Ghost is still open. Close it and try again.");
                }
                if removes { work::remove(&place, &dir, ticked, &mut step) } else { work::install(&place, &wish, data, &mut step) }
            })();
            news.lock().unwrap().end = Some(r.map_err(|e| (plain(&format!("{e:#}")), work::cancelled(&e))));
            tell(None, true);
        });
    }

    fn others(&self) -> Vec<(u32, PathBuf)> {
        work::running(&self.dir)
    }

    /// Asks Ghost to close, the way its own close button does.
    fn ask_to_close(&self) {
        let pids: Vec<u32> = self.others().iter().map(|o| o.0).collect();
        unsafe extern "system" fn each(w: HWND, l: LPARAM) -> windows::core::BOOL {
            unsafe {
                let pids = &*(l.0 as *const Vec<u32>);
                let mut pid = 0;
                GetWindowThreadProcessId(w, Some(&mut pid));
                if pids.contains(&pid) && IsWindowVisible(w).as_bool() && GetWindow(w, GW_OWNER).is_err() {
                    let _ = PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0));
                    // Its question, if it has one, should be in front.
                    let _ = SetForegroundWindow(w);
                }
                true.into()
            }
        }
        unsafe {
            let _ = EnumWindows(Some(each), LPARAM(&pids as *const _ as isize));
        }
        // A program without a window, such as the command line, has to be closed by hand.
        if !self.others().iter().any(|o| o.1.ends_with(APP) || o.1.ends_with("ghost-ui.exe")) {
            unsafe {
                let _ = SetWindowTextW(self.control(BODY), w!("Ghost is running in a terminal. End it there, and this goes on by itself."));
                let _ = InvalidateRect(Some(self.control(BODY)), None, true);
            }
        }
    }

    fn click(&mut self, id: usize) {
        match (id, self.screen) {
            (ACT, Screen::Start | Screen::Failed) => self.begin(),
            (ACT, Screen::Open) => self.ask_to_close(),
            (ACT, Screen::Done) if !self.removes() => {
                self.start_ghost();
                self.close();
            }
            (OTHER, Screen::Busy) => {
                self.stop.store(true, Ordering::SeqCst);
            }
            (OTHER, Screen::Open) => {
                unsafe {
                    let _ = KillTimer(Some(self.window), WATCH);
                }
                self.go(Screen::Start);
            }
            (OTHER, _) => {
                if self.updates() && self.screen == Screen::Failed {
                    self.start_ghost();
                }
                self.close();
            }
            (FOLDER, _) => {
                if let Some(d) = self.choose() {
                    self.dir = work::fit(&d);
                    self.go(Screen::Start);
                    unsafe {
                        let _ = SetFocus(Some(self.control(FOLDER)));
                    }
                }
            }
            _ => {}
        }
    }

    fn close(&self) {
        unsafe {
            let _ = DestroyWindow(self.window);
        }
    }

    fn start_ghost(&self) {
        unsafe {
            // It may come to the front, since the user just clicked here.
            let _ = AllowSetForegroundWindow(ASFW_ANY);
        }
        let _ = std::process::Command::new(self.dir.join(APP)).current_dir(&self.dir).spawn();
    }

    fn choose(&self) -> Option<PathBuf> {
        unsafe {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            d.SetOptions(FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
            d.SetTitle(w!("Folder for Ghost")).ok()?;
            let near = self.dir.ancestors().find(|p| p.is_dir())?;
            if let Ok(i) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(near), None) {
                let _ = d.SetFolder(&i);
            }
            d.Show(Some(self.window)).ok()?;
            let p = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as *const _));
            s.map(Into::into)
        }
    }

    /// One frame: the mark glides after the work.
    fn frame(&mut self) {
        let (part, ended) = {
            let n = self.news.lock().unwrap();
            (n.part, n.end.is_some())
        };
        let goal = match self.screen {
            Screen::Busy if ended => 1.0,
            Screen::Busy => part,
            Screen::Done => 1.0,
            Screen::Failed => self.at,
            _ => 0.0,
        };
        self.at = if self.moves { self.at + (goal - self.at) * 0.14 } else { goal };
        if (goal - self.at).abs() < 0.002 {
            self.at = goal;
        }
        if self.screen == Screen::Busy && ended {
            let failed = matches!(self.news.lock().unwrap().end, Some(Err(_)));
            // It arrives before the next screen comes.
            if failed || self.at > 0.995 {
                self.ended();
            }
        } else if self.screen != Screen::Busy && self.at == goal {
            unsafe {
                let _ = KillTimer(Some(self.window), TIMER);
            }
        }
        unsafe {
            let r = RECT { left: 0, top: 0, right: 100_000, bottom: ((LINE + 20.0) * self.scale) as i32 };
            let _ = InvalidateRect(Some(self.window), Some(&r), false);
        }
    }

    fn ended(&mut self) {
        let Some(end) = self.news.lock().unwrap().end.take() else { return };
        match end {
            Ok(()) if self.updates() => {
                self.screen = Screen::Done;
                self.start_ghost();
                self.close();
            }
            Ok(()) => self.go(Screen::Done),
            // Ghost closed for this, so it comes back in any case.
            Err((_, true)) if self.updates() => {
                self.start_ghost();
                self.close();
            }
            Err((_, true)) => self.go(Screen::Start),
            Err((e, _)) => {
                self.error = e;
                self.go(Screen::Failed);
            }
        }
    }

    fn draw(&self, dc: HDC, r: &RECT) {
        self.paint.on(dc, r, self.scale, |p, w, _| unsafe {
            p.to.Clear(Some(&colour(p.c.back, 1.0)));
            let far = w - LEFT;
            let x = LEFT + (far - LEFT - MARK) * self.at;
            // It floats a little while it travels.
            let rise = if self.moves && self.screen == Screen::Busy { (self.began.elapsed().as_secs_f32() * 3.2).sin() * 2.5 } else { 0.0 };
            let y = LINE - MARK - 8.0 + rise;
            let along = |from: f32, to: f32, c: u32, a: f32| -> windows::core::Result<()> {
                if to > from {
                    p.to.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(from, LINE - 1.0, to - from, 2.0), radiusX: 1.0, radiusY: 1.0 }, &p.brush(c, a)?);
                }
                Ok(())
            };
            along(LEFT, far, p.c.line, 1.0)?;
            let there = LEFT + (far - LEFT) * self.at;
            along(LEFT, there, if self.screen == Screen::Failed { p.c.soft } else { p.c.light }, 1.0)?;
            if self.screen != Screen::Failed {
                p.glow(x + MARK / 2.0, y + MARK / 2.0, 46.0, 0.22)?;
            }
            p.mark(x, y, MARK, if self.screen == Screen::Failed { p.c.soft } else { p.c.light })
        });
    }

    fn draw_text(&self, d: &DRAWITEMSTRUCT) {
        let s = words(d.hwndItem);
        let (t, c, wrap) = match d.CtlID as usize {
            TITLE => (Type::Title, self.paint.c.text, true),
            BODY => (Type::Body, self.paint.c.soft, true),
            NOTE => (Type::Small, self.paint.c.soft, true),
            _ => (Type::Small, self.paint.c.soft, false),
        };
        self.paint.on(d.hDC, &d.rcItem, self.scale, |p, w, h| {
            unsafe { p.to.Clear(Some(&colour(p.c.back, 1.0))) };
            let mut x = 0.0;
            if d.CtlID as usize == VERSION {
                x = w - p.measure(&s, t, w).0;
            }
            p.text(&s, t, rect(x, 0.0, w - x, h), c, false, wrap)
        });
    }

    fn draw_button(&self, d: &NMCUSTOMDRAW) {
        let id = d.hdr.idFrom;
        let has = |f: NMCUSTOMDRAW_DRAW_STATE_FLAGS| d.uItemState.0 & f.0 != 0;
        let (hot, down) = (has(CDIS_HOT), has(CDIS_SELECTED));
        let focus = has(CDIS_FOCUS) && unsafe { SendMessageW(d.hdr.hwndFrom, WM_QUERYUISTATE, None, None).0 as u32 & UISF_HIDEFOCUS == 0 };
        let s = words(d.hdr.hwndFrom);
        self.paint.on(d.hdc, &d.rc, self.scale, |p, w, h| unsafe {
            p.to.Clear(Some(&colour(p.c.back, 1.0)));
            let round = |r, k| D2D1_ROUNDED_RECT { rect: r, radiusX: k, radiusY: k };
            let ring = |r, k| -> windows::core::Result<()> {
                if focus {
                    p.to.DrawRoundedRectangle(&round(r, k), &p.brush(p.c.light, 1.0)?, 2.0, None);
                }
                Ok(())
            };
            if id == BOX {
                let on = self.checked();
                let b = rect(1.5, (h - 18.0) / 2.0, 18.0, 18.0);
                if on {
                    p.to.FillRoundedRectangle(&round(b, 5.0), &p.brush(p.c.light, 1.0)?);
                    p.tick(b, p.c.eyes)?;
                } else {
                    p.to.FillRoundedRectangle(&round(b, 5.0), &p.brush(if hot { p.c.hover } else { p.c.raised }, 1.0)?);
                    p.to.DrawRoundedRectangle(&round(b, 5.0), &p.brush(p.c.soft, if p.c.plain { 1.0 } else { 0.7 })?, 1.0, None);
                }
                ring(rect(1.0, 1.0, w - 2.0, h - 2.0), 7.0)?;
                return p.text(&s, Type::Body, rect(30.0, 0.0, w - 30.0, h), p.c.text, false, false);
            }
            let main = id == ACT;
            let (fill, text) = match (main, hot || down) {
                (true, false) => (p.c.act, p.c.on_act),
                (true, true) => (p.c.act_hover, p.c.on_act),
                (false, false) => (p.c.raised, p.c.text),
                (false, true) => (p.c.hover, p.c.text),
            };
            let b = rect(2.5, 2.5, w - 5.0, h - 5.0);
            p.to.FillRoundedRectangle(&round(b, 9.0), &p.brush(fill, if down { 0.85 } else { 1.0 })?);
            if p.c.plain {
                p.to.DrawRoundedRectangle(&round(b, 9.0), &p.brush(p.c.text, 1.0)?, 1.0, None);
            }
            ring(rect(1.0, 1.0, w - 2.0, h - 2.0), 10.5)?;
            p.text(&s, Type::Button, b, text, true, false)
        });
    }
}

type D2D = (f32, f32, f32, f32);

fn words(w: HWND) -> String {
    unsafe {
        let mut b = vec![0u16; GetWindowTextLengthW(w) as usize + 1];
        let n = GetWindowTextW(w, &mut b);
        String::from_utf16_lossy(&b[..n as usize])
    }
}

/// Without the numbers that Windows adds to its messages.
fn plain(e: &str) -> String {
    let e = match (e.find(" (os error "), e.rfind(')')) {
        (Some(a), Some(b)) if a < b => format!("{}{}", &e[..a], &e[b + 1..]),
        _ => e.into(),
    };
    format!("{}.", e.trim_end_matches('.'))
}

/// Whether version `a` comes after `b`.
pub fn newer(a: &str, b: &str) -> bool {
    let n = |s: &str| s.split('.').map(|p| p.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    n(a) > n(b)
}

extern "system" fn handle(w: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let Some(a) = app() else { return DefWindowProcW(w, m, wp, lp) };
        match m {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(w, &mut ps);
                let mut r = RECT::default();
                let _ = GetClientRect(w, &mut r);
                let mem = CreateCompatibleDC(Some(dc));
                let bmp = CreateCompatibleBitmap(dc, r.right, r.bottom);
                let old = SelectObject(mem, bmp.into());
                a.draw(mem, &r);
                let k = ps.rcPaint;
                let _ = BitBlt(dc, k.left, k.top, k.right - k.left, k.bottom - k.top, Some(mem), k.left, k.top, SRCCOPY);
                SelectObject(mem, old);
                let _ = DeleteObject(bmp.into());
                let _ = DeleteDC(mem);
                let _ = EndPaint(w, &ps);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_PRINTCLIENT => {
                let mut r = RECT::default();
                let _ = GetClientRect(w, &mut r);
                a.draw(HDC(wp.0 as *mut _), &r);
            }
            WM_DRAWITEM => {
                a.draw_text(&*(lp.0 as *const DRAWITEMSTRUCT));
                return LRESULT(1);
            }
            WM_NOTIFY => {
                let h = &*(lp.0 as *const NMHDR);
                if h.code == NM_CUSTOMDRAW {
                    let d = &*(lp.0 as *const NMCUSTOMDRAW);
                    if d.dwDrawStage == CDDS_PREERASE || d.dwDrawStage == CDDS_PREPAINT {
                        a.draw_button(d);
                        return LRESULT(CDRF_SKIPDEFAULT as isize);
                    }
                }
            }
            WM_COMMAND if wp.0 >> 16 == 0 => a.click(wp.0 & 0xffff),
            // Which button Enter presses.
            DM_GETDEFID => return LRESULT((DC_HASDEFID << 16) as isize | ACT as isize),
            WM_TIMER if wp.0 == TIMER => a.frame(),
            WM_TIMER if wp.0 == WATCH => {
                if a.screen == Screen::Open && a.others().is_empty() {
                    let _ = KillTimer(Some(w), WATCH);
                    if !a.place.test {
                        let _ = SetForegroundWindow(w);
                    }
                    a.begin();
                }
            }
            NEWS => {
                SetTimer(Some(w), TIMER, 16, None);
            }
            WM_DPICHANGED => {
                a.scale = (wp.0 & 0xffff) as f32 / 96.0;
                let r = &*(lp.0 as *const RECT);
                let _ = SetWindowPos(w, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                let s = a.screen;
                a.go(s);
            }
            WM_SETTINGCHANGE | WM_SYSCOLORCHANGE => {
                a.paint.c = Colours::now();
                a.frame_colours();
                let _ = RedrawWindow(Some(w), None, None, RDW_INVALIDATE | RDW_ALLCHILDREN);
            }
            WM_CLOSE => {
                // While it works, closing means cancelling, and that is safe until the files are swapped.
                if a.screen == Screen::Busy {
                    a.stop.store(true, Ordering::SeqCst);
                } else {
                    a.close();
                }
            }
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(w, m, wp, lp),
        }
        LRESULT(0)
    }
}

/// Brings the window of an installer that is already open to the front.
pub fn show_other() {
    unsafe {
        if let Ok(w) = FindWindowW(CLASS, None) {
            let _ = ShowWindow(w, SW_RESTORE);
            let _ = SetForegroundWindow(w);
        }
    }
}
