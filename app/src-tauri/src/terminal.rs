//! The user's own terminal next to the conversation.

use base64::Engine as _;
use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use serde_json::json;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};

struct Term {
    pty: Box<dyn MasterPty + Send>,
    input: Box<dyn Write + Send>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
}

#[derive(Default)]
pub struct Terminals(Mutex<HashMap<String, Term>>);

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize { cols: cols.max(20), rows: rows.max(4), pixel_width: 0, pixel_height: 0 }
}

impl Terminals {
    pub fn open(&self, app: AppHandle, id: String, cwd: &str, cols: u16, rows: u16) -> anyhow::Result<()> {
        if self.0.lock().unwrap().contains_key(&id) {
            return self.resize(&id, cols, rows);
        }
        let pair = native_pty_system().openpty(size(cols, rows))?;
        let shell = ghost_core::shell::powershell().to_string_lossy().to_string();
        let mut cmd = CommandBuilder::new(shell);
        cmd.arg("-NoLogo");
        cmd.cwd(cwd);
        let child = pair.slave.spawn_command(cmd)?;
        drop(pair.slave);
        let mut output = pair.master.try_clone_reader()?;
        let input = pair.master.take_writer()?;
        self.0.lock().unwrap().insert(id.clone(), Term { pty: pair.master, input, child });
        std::thread::spawn(move || {
            let mut buf = [0u8; 16384];
            while let Ok(n) = output.read(&mut buf) {
                if n == 0 {
                    break;
                }
                let data = base64::engine::general_purpose::STANDARD.encode(&buf[..n]);
                let _ = app.emit("terminal", json!({"id": id, "data": data}));
            }
            let _ = app.emit("terminal", json!({"id": id, "ended": true}));
        });
        Ok(())
    }

    pub fn write(&self, id: &str, text: &str) -> anyhow::Result<()> {
        if let Some(t) = self.0.lock().unwrap().get_mut(id) {
            t.input.write_all(text.as_bytes())?;
            t.input.flush()?;
        }
        Ok(())
    }

    pub fn resize(&self, id: &str, cols: u16, rows: u16) -> anyhow::Result<()> {
        if let Some(t) = self.0.lock().unwrap().get(id) {
            t.pty.resize(size(cols, rows))?;
        }
        Ok(())
    }

    pub fn close(&self, id: &str) {
        if let Some(mut t) = self.0.lock().unwrap().remove(id) {
            let _ = t.child.kill();
        }
    }

    /// The terminals of one session. The second is named `session#2`, and so on.
    pub fn close_session(&self, session: &str) {
        let ids: Vec<String> = self.0.lock().unwrap().keys().filter(|i| i.split('#').next() == Some(session)).cloned().collect();
        ids.iter().for_each(|i| self.close(i));
    }

    pub fn close_all(&self) {
        let ids: Vec<String> = self.0.lock().unwrap().keys().cloned().collect();
        ids.iter().for_each(|i| self.close(i));
    }
}
