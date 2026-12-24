//! Watches for apps that push themselves in front of the user while the agent works with them, and undoes it.

use crate::win::*;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

#[derive(Default)]
struct State {
    /// The window the agent uses.
    target: Option<Win>,
    /// While a program starts: the windows that existed before. Any other that jumps in front came from the launch.
    launching: Option<HashSet<isize>>,
    /// Real input is being sent with the user's consent.
    paused: bool,
}

#[derive(Clone, Default)]
pub struct Guard {
    state: Arc<Mutex<State>>,
    running: Arc<AtomicBool>,
}

/// Whether the user brought `front` forward themself.
fn meant(front: Win, user: Win, keys: Instant, click: (Instant, Win), enter: Instant) -> bool {
    let recent = |t: Instant| t.elapsed().as_millis() < 600;
    let same = |a: Win, b: Win| a.0 != 0 && thread_pid(a).1 == thread_pid(b).1;
    recent(keys) || (recent(click.0) && (same(click.1, front) || is_shell(click.1))) || ((recent(enter) || recent(click.0)) && is_shell(user))
}

fn is_shell(w: Win) -> bool {
    matches!(exe(thread_pid(w).1).as_str(), "explorer" | "searchhost" | "startmenuexperiencehost" | "shellexperiencehost")
}

impl Guard {
    pub fn target(&self, t: Option<Win>) {
        self.state.lock().unwrap().target = t;
        self.wake();
    }
    pub fn launching(&self, before: Option<HashSet<isize>>) {
        self.state.lock().unwrap().launching = before;
        self.wake();
    }
    pub fn pause(&self, on: bool) {
        self.state.lock().unwrap().paused = on;
    }

    fn wake(&self) {
        if self.running.swap(true, Ordering::SeqCst) {
            return;
        }
        let me = self.clone();
        std::thread::Builder::new().name("ghost-guard".into()).spawn(move || me.watch()).ok();
    }

    fn watch(self) {
        let mut user = foreground();
        // How the user switches windows: Alt or the Windows key, a click on that window, or something in the taskbar
        // or Start menu. A click or Enter anywhere else is ordinary work and says nothing about a window that pops up.
        let long_ago = Instant::now() - Duration::from_secs(10);
        let (mut keys, mut click, mut enter) = (long_ago, (long_ago, Win(0)), long_ago);
        loop {
            std::thread::sleep(Duration::from_millis(8));
            let down = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0 as i32) } as u16 & 0x8001 != 0;
            if [VK_MENU, VK_LWIN, VK_RWIN].into_iter().any(down) {
                keys = Instant::now();
            }
            if down(VK_RETURN) {
                enter = Instant::now();
            }
            if [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].into_iter().any(down) {
                click = (Instant::now(), under_pointer());
            }
            let (ours, paused) = {
                let s = self.state.lock().unwrap();
                if s.target.is_none() && s.launching.is_none() {
                    self.running.store(false, Ordering::SeqCst);
                    return;
                }
                let front = foreground();
                if front == user || front.0 == 0 {
                    continue;
                }
                let new = s.launching.as_ref().is_some_and(|b| !b.contains(&front.0));
                let owned = s.target.is_some_and(|t| thread_pid(t).1 == thread_pid(front).1 && family(t).contains(&front));
                ((new || owned).then_some(front), s.paused)
            };
            match ours {
                Some(front) if !paused && !meant(front, user, keys, click, enter) && exists(user) => {
                    put_directly_behind(front, user);
                    give_focus(user);
                    if std::env::var_os("TRACE").is_some() {
                        println!("  guard: {} pushed forward, given back: {}", exe(thread_pid(front).1), foreground() == user);
                    }
                }
                // Consent was given and focus will be handed back by whoever paused this.
                Some(_) if paused => {}
                _ => user = foreground(),
            }
        }
    }
}
