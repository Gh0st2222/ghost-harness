//! The agent's own cursor. It floats just above the window the agent is using, so it never covers anything else,
//! and clicks pass through it.

use crate::win::{exists, foreground, frame, minimized, visible, Rect, Win};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};
use tiny_skia::*;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

enum Msg {
    Attach(Win),
    Move { x: i32, y: i32, done: Sender<()> },
    /// Follow a drag exactly, without easing.
    Track(i32, i32),
    Press,
    Hold(bool),
    Typing(bool),
    Hide,
}

/// Where the cursor is on the desktop, for drawing it into the live view.
pub type Spot = std::sync::Arc<std::sync::Mutex<Option<(f32, f32, Look)>>>;

#[derive(Clone)]
pub struct Cursor {
    tx: Sender<Msg>,
    pub spot: Spot,
}

impl Cursor {
    pub fn start(desk: Option<&'static crate::desk::Desk>) -> Self {
        let (tx, rx) = channel();
        let spot = Spot::default();
        let s = spot.clone();
        std::thread::Builder::new()
            .name("ghost-cursor".into())
            .spawn(move || {
                if desk.is_none_or(|d| d.enter()) {
                    run(rx, s)
                }
            })
            .ok();
        Self { tx, spot }
    }
    pub fn attach(&self, w: Win) {
        let _ = self.tx.send(Msg::Attach(w));
    }
    /// Glides to a point on the desktop and returns on arrival.
    pub fn glide(&self, x: i32, y: i32) {
        let (done, wait) = channel();
        if self.tx.send(Msg::Move { x, y, done }).is_ok() {
            let _ = wait.recv_timeout(Duration::from_millis(1600));
        }
    }
    pub fn track(&self, x: i32, y: i32) {
        let _ = self.tx.send(Msg::Track(x, y));
    }
    pub fn press(&self) {
        let _ = self.tx.send(Msg::Press);
    }
    pub fn hold(&self, on: bool) {
        let _ = self.tx.send(Msg::Hold(on));
    }
    pub fn typing(&self, on: bool) {
        let _ = self.tx.send(Msg::Typing(on));
    }
    pub fn hide(&self) {
        let _ = self.tx.send(Msg::Hide);
    }
}

#[derive(Clone, Copy, Default)]
struct P(f32, f32);
impl P {
    fn lerp(self, o: P, t: f32) -> P {
        P(self.0 + (o.0 - self.0) * t, self.1 + (o.1 - self.1) * t)
    }
    fn dist(self, o: P) -> f32 {
        ((self.0 - o.0).powi(2) + (self.1 - o.1).powi(2)).sqrt()
    }
}

/// A move along a gentle arc. Speed follows the minimum-jerk curve of a human hand.
struct Glide {
    from: P,
    c1: P,
    c2: P,
    to: P,
    start: Instant,
    secs: f32,
    done: Option<Sender<()>>,
}

impl Glide {
    fn new(from: P, to: P, done: Sender<()>) -> Self {
        let d = from.dist(to);
        let (nx, ny) = if d > 0.1 { (-(to.1 - from.1) / d, (to.0 - from.0) / d) } else { (0.0, 0.0) };
        // Bow upwards more often than not, which is how a wrist moves.
        let side = if ny * (to.0 - from.0).signum() < 0.0 { 1.0 } else { -1.0 } * if fastrand::f32() < 0.8 { 1.0 } else { -1.0 };
        let bow = (d * (0.10 + fastrand::f32() * 0.10)).min(130.0) * side;
        let at = |t: f32, k: f32| {
            let p = from.lerp(to, t);
            P(p.0 + nx * bow * k, p.1 + ny * bow * k)
        };
        Self { from, c1: at(0.28, 1.0), c2: at(0.78, 0.75), to, start: Instant::now(), secs: (0.14 + 0.088 * (d / 36.0 + 1.0).log2()).clamp(0.14, 0.72), done: Some(done) }
    }
    fn at(&self, now: Instant) -> (P, bool) {
        let t = (now.duration_since(self.start).as_secs_f32() / self.secs).min(1.0);
        let s = t * t * t * (10.0 - 15.0 * t + 6.0 * t * t);
        let (a, b, c) = (self.from.lerp(self.c1, s), self.c1.lerp(self.c2, s), self.c2.lerp(self.to, s));
        (a.lerp(b, s).lerp(b.lerp(c, s), s), t >= 1.0)
    }
}

/// Everything that decides how one frame looks. Kept apart from the window so it can be drawn in a test.
#[derive(Clone, Copy)]
pub struct Look {
    pub scale: f32,
    pub tilt: f32,
    pub squeeze: f32,
    /// Offsets and strengths of the two afterimages.
    pub echo: [(f32, f32, f32); 2],
    pub ripple: Option<f32>,
    pub typing: Option<f32>,
    pub breath: f32,
    pub alpha: f32,
}

impl Default for Look {
    fn default() -> Self {
        Self { scale: 1.0, tilt: 0.0, squeeze: 1.0, echo: [(0.0, 0.0, 0.0); 2], ripple: None, typing: None, breath: 0.5, alpha: 1.0 }
    }
}

pub const SIZE: f32 = 168.0;

/// A pointer whose lower edge is the hem of a sheet. The tip is at 0,0.
fn shape() -> Path {
    let mut p = PathBuilder::new();
    p.move_to(1.6, 0.5);
    p.cubic_to(0.5, 0.1, -0.2, 0.9, 0.1, 2.0);
    p.line_to(5.6, 24.4);
    // Three folds from the left side to the right.
    p.cubic_to(6.1, 26.4, 8.2, 26.6, 9.3, 24.9);
    p.cubic_to(10.1, 23.6, 10.8, 21.9, 12.2, 21.7);
    p.cubic_to(13.9, 21.5, 14.1, 23.4, 15.8, 23.0);
    p.cubic_to(17.6, 22.6, 17.0, 20.1, 18.3, 18.8);
    p.cubic_to(19.5, 17.6, 21.6, 18.3, 23.4, 17.2);
    p.cubic_to(25.2, 16.0, 24.8, 13.8, 22.9, 12.8);
    p.close();
    p.finish().unwrap()
}

fn dot(x: f32, y: f32, r: f32) -> Path {
    PathBuilder::from_circle(x, y, r.max(0.1)).unwrap()
}

fn paint(c: Color) -> Paint<'static> {
    Paint { shader: Shader::SolidColor(c), anti_alias: true, ..Default::default() }
}

/// The cursor wears the colours of the theme: light mint, or red under Blood.
struct Tone {
    light: [u8; 3],
    ring: [u8; 3],
    echo: [u8; 3],
    body: [[u8; 3]; 3],
    edge: [u8; 3],
    eyes: [u8; 3],
}
const MINT: Tone = Tone { light: [150, 236, 205], ring: [176, 246, 219], echo: [160, 238, 210], body: [[246, 255, 251], [190, 247, 225], [112, 212, 176]], edge: [14, 32, 27], eyes: [16, 40, 33] };
const BLOOD: Tone = Tone { light: [237, 43, 72], ring: [255, 92, 114], echo: [237, 60, 86], body: [[255, 96, 116], [237, 43, 72], [190, 18, 46]], edge: [16, 4, 6], eyes: [16, 4, 6] };
static RED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn red(on: bool) {
    RED.store(on, std::sync::atomic::Ordering::Relaxed);
}
fn tone() -> &'static Tone {
    if RED.load(std::sync::atomic::Ordering::Relaxed) { &BLOOD } else { &MINT }
}
fn of([r, g, b]: [u8; 3], a: f32) -> Color {
    rgba(r, g, b, a)
}

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba8(r, g, b, (a.clamp(0.0, 1.0) * 255.0) as u8)
}

pub fn draw(px: &mut Pixmap, l: &Look) {
    px.fill(Color::TRANSPARENT);
    let c = tone();
    let s = l.scale;
    let mid = SIZE * s / 2.0;
    let base = Transform::from_translate(mid, mid);
    let a = l.alpha;

    let glow = 0.13 + 0.05 * l.breath;
    let radius = 34.0 * s;
    if let Some(sh) = RadialGradient::new(
        Point::from_xy(9.0 * s, 11.0 * s),
        Point::from_xy(9.0 * s, 11.0 * s),
        radius,
        vec![GradientStop::new(0.0, of(c.light, glow * a)), GradientStop::new(0.5, of(c.light, glow * 0.35 * a)), GradientStop::new(1.0, of(c.light, 0.0))],
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        px.fill_path(&dot(9.0 * s, 11.0 * s, radius), &Paint { shader: sh, anti_alias: true, ..Default::default() }, FillRule::Winding, base, None);
    }

    if let Some(t) = l.ripple {
        let e = 1.0 - (1.0 - t).powi(3);
        let ring = dot(0.0, 0.0, (5.0 + 24.0 * e) * s);
        let k = (1.0 - t) * a;
        px.stroke_path(&ring, &paint(of(c.edge, 0.35 * k)), &Stroke { width: (4.4 - 2.6 * t) * s, ..Default::default() }, base, None);
        px.stroke_path(&ring, &paint(of(c.ring, 0.95 * k)), &Stroke { width: (2.6 - 1.6 * t) * s, ..Default::default() }, base, None);
    }

    let body = shape();
    let put = |dx: f32, dy: f32, k: f32| base.pre_translate(dx, dy).pre_rotate(l.tilt).pre_scale(s * k * l.squeeze, s * k * l.squeeze);
    for (dx, dy, k) in l.echo.iter().rev() {
        if *k > 0.01 {
            px.fill_path(&body, &paint(of(c.echo, k * a)), FillRule::Winding, put(*dx, *dy, 0.97), None);
        }
    }

    let here = put(0.0, 0.0, 1.0);
    for (w, k) in [(6.0, 0.05), (4.2, 0.08), (2.8, 0.12)] {
        px.stroke_path(&body, &paint(rgba(0, 0, 0, k * a)), &Stroke { width: w, line_join: LineJoin::Round, ..Default::default() }, here.pre_translate(0.4, 1.4), None);
    }
    px.stroke_path(&body, &paint(of(c.edge, 0.95 * a)), &Stroke { width: 2.9, line_join: LineJoin::Round, ..Default::default() }, here, None);
    if let Some(sh) = LinearGradient::new(
        Point::from_xy(1.0, 0.0),
        Point::from_xy(15.0, 25.0),
        vec![GradientStop::new(0.0, of(c.body[0], a)), GradientStop::new(0.45, of(c.body[1], a)), GradientStop::new(1.0, of(c.body[2], a))],
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        px.fill_path(&body, &Paint { shader: sh, anti_alias: true, ..Default::default() }, FillRule::Winding, here, None);
    }
    // Two eyes, slightly apart, looking where the tip points.
    for (x, y) in [(8.3, 12.6), (12.7, 11.5)] {
        px.fill_path(&dot(0.0, 0.0, 1.0), &paint(of(c.eyes, 0.92 * a)), FillRule::Winding, here.pre_translate(x, y).pre_scale(1.15, 1.75), None);
    }

    if let Some(t) = l.typing {
        let (x, y) = (24.0 * s, 27.0 * s);
        let mut pill = PathBuilder::new();
        let (w, h, r) = (27.0 * s, 13.0 * s, 6.5 * s);
        pill.move_to(x + r, y);
        pill.line_to(x + w - r, y);
        pill.quad_to(x + w, y, x + w, y + r);
        pill.quad_to(x + w, y + h, x + w - r, y + h);
        pill.line_to(x + r, y + h);
        pill.quad_to(x, y + h, x, y + r);
        pill.quad_to(x, y, x + r, y);
        px.fill_path(&pill.finish().unwrap(), &paint(of(c.edge, 0.94 * a)), FillRule::Winding, base, None);
        for i in 0..3 {
            let k = ((t * 6.5 - i as f32 * 0.9).sin() * 0.5 + 0.5).powi(2);
            px.fill_path(&dot(x + (7.5 + 6.0 * i as f32) * s, y + (6.7 - 1.3 * k) * s, 1.75 * s), &paint(of(c.ring, (0.4 + 0.6 * k) * a)), FillRule::Winding, base, None);
        }
    }
}

/// A thin light outline around the window in use, so it's clear where the agent is.
fn draw_frame(px: &mut Pixmap, s: f32, a: f32) {
    px.fill(Color::TRANSPARENT);
    let c = tone();
    let (w, h) = (px.width() as f32, px.height() as f32);
    let pad = GLOW * s;
    for (grow, width, k) in [(3.0, 5.0, 0.10), (1.5, 3.0, 0.20), (0.0, 1.6, 0.85)] {
        let g = grow * s;
        let (x, y, x2, y2, r) = (pad - g, pad - g, w - pad + g, h - pad + g, 8.0 * s + g);
        let mut p = PathBuilder::new();
        p.move_to(x + r, y);
        p.line_to(x2 - r, y);
        p.quad_to(x2, y, x2, y + r);
        p.line_to(x2, y2 - r);
        p.quad_to(x2, y2, x2 - r, y2);
        p.line_to(x + r, y2);
        p.quad_to(x, y2, x, y2 - r);
        p.line_to(x, y + r);
        p.quad_to(x, y, x + r, y);
        p.close();
        px.stroke_path(&p.finish().unwrap(), &paint(of(c.light, k * a)), &Stroke { width: width * s, ..Default::default() }, Transform::identity(), None);
    }
}

const GLOW: f32 = 7.0;

/// A window that is only a picture: no focus, no taskbar button, and the mouse goes through it.
struct Layer {
    win: HWND,
    dc: HDC,
    bmp: HBITMAP,
    bits: *mut u8,
    size: (i32, i32),
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_NCHITTEST {
        return LRESULT(HTTRANSPARENT as isize);
    }
    DefWindowProcW(h, m, w, l)
}

impl Layer {
    fn new() -> windows::core::Result<Self> {
        unsafe {
            let inst = GetModuleHandleW(None)?;
            let class = w!("GhostOverlay");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: class, ..Default::default() });
            let win = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class,
                w!("Ghost cursor"),
                WS_POPUP,
                0, 0, 1, 1,
                None, None, Some(inst.into()), None,
            )?;
            Ok(Self { win, dc: CreateCompatibleDC(None), bmp: HBITMAP::default(), bits: std::ptr::null_mut(), size: (0, 0) })
        }
    }

    fn show(&mut self, px: &Pixmap, x: i32, y: i32) {
        let size = (px.width() as i32, px.height() as i32);
        unsafe {
            if size != self.size {
                let info = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: size.0, biHeight: -size.1, biPlanes: 1, biBitCount: 32, ..Default::default() },
                    ..Default::default()
                };
                let mut bits = std::ptr::null_mut();
                let Ok(bmp) = CreateDIBSection(Some(self.dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else { return };
                SelectObject(self.dc, bmp.into());
                if !self.bmp.is_invalid() {
                    let _ = DeleteObject(self.bmp.into());
                }
                (self.bmp, self.bits, self.size) = (bmp, bits as *mut u8, size);
            }
            let out = std::slice::from_raw_parts_mut(self.bits, (size.0 * size.1 * 4) as usize);
            for (o, i) in out.chunks_exact_mut(4).zip(px.data().chunks_exact(4)) {
                o.copy_from_slice(&[i[2], i[1], i[0], i[3]]);
            }
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
            let _ = UpdateLayeredWindow(self.win, None, Some(&POINT { x, y }), Some(&SIZE2 { cx: size.0, cy: size.1 }), Some(self.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
        }
    }

    fn set_visible(&self, on: bool) {
        unsafe {
            if IsWindowVisible(self.win).as_bool() != on {
                let _ = ShowWindow(self.win, if on { SW_SHOWNOACTIVATE } else { SW_HIDE });
            }
        }
    }
}
use windows::Win32::Foundation::SIZE as SIZE2;

/// Keeps the overlays directly above the target in the stacking order, and touches nothing when they already are.
fn stack(target: Win, frame_win: HWND, cursor: HWND) {
    unsafe {
        let next = |h: HWND| GetWindow(h, GW_HWNDNEXT).unwrap_or_default();
        if next(cursor) == frame_win && next(frame_win) == target.h() {
            return;
        }
        let mut above = GetWindow(target.h(), GW_HWNDPREV).unwrap_or_default();
        while above == cursor || above == frame_win {
            above = GetWindow(above, GW_HWNDPREV).unwrap_or_default();
        }
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
        let topmost = GetWindowLongW(target.h(), GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
        let above_is_topmost = !above.is_invalid() && GetWindowLongW(above, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
        let after = if topmost {
            HWND_TOPMOST
        } else if above.is_invalid() || above_is_topmost {
            // Directly behind a topmost window would make the overlay topmost too.
            HWND_TOP
        } else {
            above
        };
        let _ = SetWindowPos(cursor, Some(after), 0, 0, 0, 0, flags);
        let _ = SetWindowPos(frame_win, Some(cursor), 0, 0, 0, 0, flags);
    }
}

fn run(rx: Receiver<Msg>, spot: Spot) {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let (Ok(mut ring), Ok(mut layer)) = (Layer::new(), Layer::new()) else { return };
    let mut target: Option<Win> = None;
    let mut pos = P::default();
    let mut placed = false;
    let mut glide: Option<Glide> = None;
    let mut trail: Vec<(Instant, P)> = vec![];
    let (mut tilt, mut squeeze, mut squeeze_v, mut alpha) = (0.0f32, 1.0f32, 0.0f32, 0.0f32);
    let (mut held, mut hide) = (false, false);
    let mut ripple: Option<Instant> = None;
    let mut typing: Option<Instant> = None;
    let mut px = Pixmap::new(SIZE as u32, SIZE as u32).unwrap();
    let mut framed = (Rect::default(), 0.0f32);
    let mut last = Instant::now();
    let mut quiet_since = Instant::now();
    let begun = Instant::now();

    loop {
        // With nothing to show, sleep until there is.
        let mut next = if target.is_none() { rx.recv().map(Some).unwrap_or(None) } else { rx.try_recv().ok() };
        if target.is_none() && next.is_none() {
            return;
        }
        while let Some(m) = next {
            quiet_since = Instant::now();
            match m {
                Msg::Attach(w) => {
                    if target != Some(w) {
                        placed = false;
                    }
                    (target, hide) = (Some(w), false);
                }
                Msg::Move { x, y, done } => {
                    if !placed {
                        // Enter from just outside the target, so the first move is visible too.
                        pos = P(x as f32 + 120.0, y as f32 + 150.0);
                        placed = true;
                    }
                    hide = false;
                    glide = Some(Glide::new(pos, P(x as f32, y as f32), done));
                }
                Msg::Track(x, y) => {
                    glide = None;
                    pos = P(x as f32, y as f32);
                }
                Msg::Press => {
                    ripple = Some(Instant::now());
                    squeeze_v = -5.2;
                }
                Msg::Hold(on) => held = on,
                Msg::Typing(on) => typing = on.then(Instant::now),
                Msg::Hide => hide = true,
            }
            next = rx.try_recv().ok();
        }
        unsafe {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
        }

        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32().min(0.05);
        last = now;
        let Some(t) = target else { continue };
        let gone = !exists(t);
        if gone || (hide && alpha < 0.02) {
            if let Some(mut g) = glide.take() {
                g.done.take().map(|d| d.send(()));
            }
            layer.set_visible(false);
            ring.set_visible(false);
            *spot.lock().unwrap() = None;
            (target, placed, alpha, framed) = (None, false, 0.0, (Rect::default(), 0.0));
            continue;
        }

        if let Some(g) = &mut glide {
            let (p, end) = g.at(now);
            pos = p;
            if end {
                g.done.take().map(|d| d.send(()));
                glide = None;
            }
            quiet_since = now;
        }
        trail.push((now, pos));
        trail.retain(|(t, _)| now.duration_since(*t).as_millis() < 160);
        let ago = |ms: u128| trail.iter().rev().find(|(t, _)| now.duration_since(*t).as_millis() >= ms).or(trail.first()).map_or(pos, |x| x.1);
        let (e1, e2) = (ago(40), ago(85));
        let speed = pos.dist(e1) / 0.04;

        // Lean into sideways movement, spring back from clicks, fade in and out.
        let lean = ((pos.0 - e1.0) / 0.04 * 0.011).clamp(-15.0, 15.0);
        tilt += (lean - tilt) * (1.0 - (-dt * 14.0).exp());
        let rest = if held { 0.86 } else { 1.0 };
        squeeze_v += ((rest - squeeze) * 520.0 - squeeze_v * 26.0) * dt;
        squeeze = (squeeze + squeeze_v * dt).clamp(0.7, 1.15);
        let shown = visible(t) && !minimized(t);
        let want = if shown && placed && !hide { 1.0 } else { 0.0 };
        alpha += (want - alpha) * (1.0 - (-dt * 11.0).exp());
        if ripple.is_some_and(|r| now.duration_since(r).as_millis() > 460) {
            ripple = None;
        }

        let dpi = unsafe { GetDpiForWindow(t.h()) }.max(96) as f32 / 96.0;
        // The user's pointer scale setting is about 1.15 times this; a little larger reads as "not mine".
        let s = dpi * 1.12;
        let side = (SIZE * s) as u32;
        if px.width() != side {
            px = Pixmap::new(side, side).unwrap();
        }
        let calm = now.duration_since(quiet_since).as_secs_f32();
        let float = ((calm - 0.4) / 1.2).clamp(0.0, 1.0);
        let time = begun.elapsed().as_secs_f32();
        let drift = P((time * 1.1).sin() * 1.6 * float * dpi, (time * 1.57).sin() * 2.2 * float * dpi);
        let k = (speed / 900.0).clamp(0.0, 1.0);
        let look = Look {
            scale: s,
            tilt: tilt + (time * 0.9).sin() * 1.6 * float,
            squeeze,
            echo: [(e1.0 - pos.0, e1.1 - pos.1, 0.34 * k), (e2.0 - pos.0, e2.1 - pos.1, 0.17 * k)],
            ripple: ripple.map(|r| now.duration_since(r).as_secs_f32() / 0.46),
            typing: typing.map(|r| now.duration_since(r).as_secs_f32()),
            breath: (time * 1.6).sin() * 0.5 + 0.5,
            alpha,
        };
        *spot.lock().unwrap() = placed.then_some((pos.0, pos.1, look));
        draw(&mut px, &look);
        let half = side as f32 / 2.0;
        layer.show(&px, (pos.0 + drift.0 - half).round() as i32, (pos.1 + drift.1 - half).round() as i32);

        let r = frame(t);
        let ring_alpha = if shown && !hide { 1.0 } else { 0.0 };
        if framed != (r, ring_alpha) && r.w > 0 && r.h > 0 {
            let pad = (GLOW * dpi).round() as i32;
            if let Some(mut f) = Pixmap::new((r.w + pad * 2) as u32, (r.h + pad * 2) as u32) {
                if framed.0.w == r.w && framed.0.h == r.h && framed.1 == ring_alpha {
                    unsafe {
                        let _ = SetWindowPos(ring.win, None, r.x - pad, r.y - pad, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                    }
                } else {
                    draw_frame(&mut f, dpi, ring_alpha);
                    ring.show(&f, r.x - pad, r.y - pad);
                }
            }
            framed = (r, ring_alpha);
        }
        ring.set_visible(shown && !hide);
        layer.set_visible(alpha > 0.01);
        stack(t, ring.win, layer.win);

        // Full frame rate only while something moves. Idle drifting needs far less.
        let busy = glide.is_some() || ripple.is_some() || held || speed > 4.0 || (squeeze - rest).abs() > 0.004 || (alpha - want).abs() > 0.02;
        if busy {
            unsafe {
                if DwmFlush().is_err() {
                    std::thread::sleep(Duration::from_millis(8));
                }
            }
        } else {
            std::thread::sleep(Duration::from_millis(if foreground() == t || typing.is_some() { 25 } else { 40 }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws a contact sheet to look at: resting, moving, clicking and typing on dark and light.
    #[test]
    fn sheet() {
        let looks = [
            Look { scale: 3.0, ..Default::default() },
            Look { scale: 3.0, tilt: 12.0, echo: [(-30.0, 14.0, 0.34), (-66.0, 34.0, 0.17)], ..Default::default() },
            Look { scale: 3.0, squeeze: 0.86, ripple: Some(0.35), ..Default::default() },
            Look { scale: 3.0, typing: Some(0.4), ..Default::default() },
            Look::default(),
        ];
        let side = (SIZE * 3.0) as u32;
        let mut sheet = Pixmap::new(side * 5, side * 2).unwrap();
        for (row, bg) in [(0, Color::from_rgba8(30, 31, 33, 255)), (1, Color::from_rgba8(250, 250, 250, 255))] {
            for (i, l) in looks.iter().enumerate() {
                let mut px = Pixmap::new((SIZE * l.scale) as u32, (SIZE * l.scale) as u32).unwrap();
                draw(&mut px, l);
                let (x, y) = (i as u32 * side, row * side);
                sheet.fill_rect(tiny_skia::Rect::from_xywh(x as f32, y as f32, side as f32, side as f32).unwrap(), &paint(bg), Transform::identity(), None);
                let off = ((side - px.width()) / 2) as i32;
                sheet.draw_pixmap(x as i32 + off, y as i32 + off, px.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
            }
        }
        if let Ok(path) = std::env::var("GHOST_SHEET") {
            sheet.save_png(path).unwrap();
        }
    }

    #[test]
    fn glides_end_exactly_on_target() {
        let (tx, _rx) = channel();
        let g = Glide::new(P(10.0, 900.0), P(1400.0, 40.0), tx);
        let (p, end) = g.at(g.start + Duration::from_secs(2));
        assert!(end && p.dist(P(1400.0, 40.0)) < 0.01);
        assert!((0.14..=0.72).contains(&g.secs));
    }
}
