//! Type errors in TypeScript, from the project's own compiler.
//!
//! `tsserver` is the part of TypeScript that editors talk to. It keeps the project loaded, so the answer
//! after an edit takes milliseconds. The first one can take a while in a large project.

use crate::check::Problem;
use crate::shell::job;
use anyhow::anyhow;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

/// Loading a large project can take this long. Nobody waits for it: the answer comes with a later step.
const PATIENCE: Duration = Duration::from_secs(90);
pub const IDLE: Duration = Duration::from_secs(600);

struct Server {
    stdin: tokio::process::ChildStdin,
    out: BufReader<tokio::process::ChildStdout>,
    seq: u64,
    /// Open files with the text the server knows.
    open: HashMap<PathBuf, String>,
    used: Instant,
    _child: tokio::process::Child,
    _job: Option<job::Job>,
}

#[derive(Default)]
pub struct Types {
    servers: Mutex<HashMap<PathBuf, Arc<tokio::sync::Mutex<Option<Server>>>>>,
}

/// The compiler installed in the project, looked for from the file upwards but never outside the repository.
fn compiler(project: &Path, file: &Path) -> Option<PathBuf> {
    let top = project.ancestors().find(|p| p.join(".git").exists()).unwrap_or(project);
    file.ancestors().skip(1).take_while(|d| crate::util::is_inside(d, top)).map(|d| d.join("node_modules/typescript/lib/tsserver.js")).find(|p| p.is_file())
}

pub fn covers(file: &Path) -> bool {
    matches!(file.extension().and_then(|e| e.to_str()), Some("ts" | "tsx" | "mts" | "cts"))
}

fn slashes(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

impl Server {
    fn start(js: &Path, project: &Path) -> anyhow::Result<Self> {
        let node = crate::mcp::find_program("node").ok_or_else(|| anyhow!("Node isn't installed"))?;
        let mut cmd = tokio::process::Command::new(node);
        // Without the first flag it would download type packages on its own.
        cmd.arg(js).args(["--disableAutomaticTypingAcquisition", "--suppressDiagnosticEvents", "--locale", "en"]);
        cmd.current_dir(project).env_remove("GHOST_API_KEY").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true);
        #[cfg(windows)]
        cmd.creation_flags(crate::util::NO_WINDOW);
        let mut child = cmd.spawn()?;
        let _job = job::Job::new().inspect(|j| {
            if let Some(h) = child.raw_handle() {
                j.add(h);
            }
        });
        let (stdin, out) = child.stdin.take().zip(child.stdout.take()).ok_or_else(|| anyhow!("no pipes"))?;
        Ok(Self { stdin, out: BufReader::new(out), seq: 0, open: HashMap::new(), used: Instant::now(), _child: child, _job })
    }

    /// Sends one request and reads until its answer comes. One at a time, so nothing gets mixed up.
    async fn ask(&mut self, command: &str, arguments: Value) -> anyhow::Result<Value> {
        self.seq += 1;
        let line = format!("{}\n", json!({"seq": self.seq, "type": "request", "command": command, "arguments": arguments}));
        self.stdin.write_all(line.as_bytes()).await?;
        self.stdin.flush().await?;
        loop {
            let mut size = 0;
            loop {
                let mut head = String::new();
                anyhow::ensure!(self.out.read_line(&mut head).await? > 0, "the compiler stopped");
                if let Some(n) = head.strip_prefix("Content-Length:") {
                    size = n.trim().parse()?;
                } else if head.trim().is_empty() && size > 0 {
                    break;
                }
            }
            let mut body = vec![0; size];
            self.out.read_exact(&mut body).await?;
            let v: Value = serde_json::from_slice(&body)?;
            if v["type"] == "response" && v["request_seq"] == self.seq {
                anyhow::ensure!(v["success"] == true, "{}", v["message"].as_str().unwrap_or("refused"));
                return Ok(v["body"].clone());
            }
        }
    }

    async fn tell(&mut self, project: &Path, changes: Vec<(PathBuf, Option<String>)>) -> anyhow::Result<()> {
        let files: Vec<Value> = changes.iter().filter_map(|(p, t)| Some(json!({"file": slashes(p), "fileContent": t.as_ref()?, "projectRootPath": slashes(project)}))).collect();
        let closed: Vec<String> = changes.iter().filter(|c| c.1.is_none()).map(|c| slashes(&c.0)).collect();
        self.ask("updateOpen", json!({"openFiles": files, "changedFiles": [], "closedFiles": closed})).await?;
        for (p, t) in changes {
            match t {
                Some(t) => self.open.insert(p, t),
                None => self.open.remove(&p),
            };
        }
        Ok(())
    }

    /// Commands and other programs change files too. The server only watches those that aren't open.
    async fn refresh(&mut self, project: &Path, but: &Path) -> anyhow::Result<()> {
        let mut changes = vec![];
        for (p, t) in self.open.iter().filter(|(p, _)| *p != but) {
            match std::fs::read_to_string(p) {
                Ok(now) if now == *t => {}
                Ok(now) => changes.push((p.clone(), Some(now))),
                Err(_) => changes.push((p.clone(), None)),
            }
        }
        if changes.is_empty() { Ok(()) } else { self.tell(project, changes).await }
    }

    async fn problems(&mut self, file: &Path) -> anyhow::Result<Vec<Problem>> {
        let at = json!({"file": slashes(file)});
        // A file no tsconfig covers is judged with guessed settings. That would only cause false alarms.
        let info = self.ask("projectInfo", json!({"file": slashes(file), "needFileNameList": false})).await?;
        if !info["configFileName"].as_str().is_some_and(|n| n.ends_with(".json")) || info["languageServiceDisabled"] == true {
            return Ok(vec![]);
        }
        let found = self.ask("semanticDiagnosticsSync", at).await?;
        let text = self.open.get(file).cloned().unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        Ok(found
            .as_array()
            .into_iter()
            .flatten()
            .filter(|d| d["category"] == "error")
            .map(|d| {
                let line = d["start"]["line"].as_u64().unwrap_or(1) as usize;
                Problem {
                    line,
                    column: d["start"]["offset"].as_u64().unwrap_or(1) as usize,
                    text: format!("{} (TS{})", crate::util::clip(d["text"].as_str().unwrap_or("").trim(), 500), d["code"]),
                    code: crate::util::clip(lines.get(line - 1).unwrap_or(&"").trim(), 160),
                }
            })
            .collect())
    }
}

impl Types {
    /// Type errors in a file as it is on disk now. `before` is asked about first when given, for comparison.
    /// None when this project can't be checked.
    pub async fn check(&self, project: &Path, file: &Path, before: Option<String>) -> Option<(Option<Vec<Problem>>, Vec<Problem>)> {
        let js = compiler(project, file)?;
        let slot = self.servers.lock().unwrap().entry(js.clone()).or_default().clone();
        let mut held = slot.lock().await;
        let work = async {
            if held.is_none() {
                *held = Some(Server::start(&js, project)?);
            }
            let s = held.as_mut().ok_or_else(|| anyhow!("gone"))?;
            s.used = Instant::now();
            s.refresh(project, file).await?;
            let old = match before {
                Some(t) => {
                    s.tell(project, vec![(file.into(), Some(t))]).await?;
                    Some(s.problems(file).await?)
                }
                None => None,
            };
            let now = std::fs::read_to_string(file)?;
            if s.open.get(file) != Some(&now) {
                s.tell(project, vec![(file.into(), Some(now))]).await?;
            }
            anyhow::Ok((old, s.problems(file).await?))
        };
        match tokio::time::timeout(PATIENCE, work).await {
            Ok(Ok(r)) => Some(r),
            // Stuck or broken: the next edit starts a fresh one.
            _ => {
                *held = None;
                None
            }
        }
    }

    /// Ends servers nobody has used for a while. A large project takes a lot of memory.
    pub fn rest(&self) {
        self.servers.lock().unwrap().retain(|_, s| match s.try_lock() {
            Ok(s) => s.as_ref().is_some_and(|s| s.used.elapsed() < IDLE),
            Err(_) => true,
        });
    }

    /// Ends the servers that run for one folder, which would otherwise keep it in use.
    pub async fn leave(&self, folder: &Path) {
        let mine: Vec<_> = self.servers.lock().unwrap().iter().filter(|(p, _)| crate::util::is_inside(p, folder)).map(|(p, s)| (p.clone(), s.clone())).collect();
        for (p, s) in mine {
            self.servers.lock().unwrap().remove(&p);
            *s.lock().await = None;
        }
    }

    pub fn stop(&self) {
        self.servers.lock().unwrap().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Uses the compiler of Ghost's own interface, through a link in a throwaway project.
    fn project() -> Option<(tempfile::TempDir, PathBuf)> {
        let ours = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/ui/node_modules").canonicalize().ok()?;
        let ours = PathBuf::from(ours.to_string_lossy().trim_start_matches(r"\\?\"));
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("p");
        std::fs::create_dir(&p).unwrap();
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(p.join("node_modules")).arg(ours).output().ok()?;
        assert!(made.status.success());
        std::fs::write(p.join("tsconfig.json"), "{ \"compilerOptions\": { \"strict\": true, \"noEmit\": true, \"types\": [] }, \"include\": [\"src\"] }").unwrap();
        std::fs::create_dir(p.join("src")).unwrap();
        Some((t, p))
    }

    #[tokio::test]
    async fn finds_type_errors_across_files() {
        let Some((_t, p)) = project() else { return eprintln!("skipped: app/ui has no TypeScript installed") };
        let (a, b) = (p.join("src/a.ts"), p.join("src/b.ts"));
        let old = "export const wide: number = 'was wrong before';\nexport function tide(port: string): number { return port.length; }\n";
        std::fs::write(&a, old).unwrap();
        std::fs::write(&b, "import { tide } from './a';\nexport const high: number = tide('Vlissingen');\n").unwrap();
        let t = Types::default();
        let (had, now) = t.check(&p, &b, Some(String::new())).await.unwrap();
        assert_eq!((had.unwrap().len(), now.len()), (0, 0));
        // The other file changes on disk while the server has this one open.
        std::fs::write(&a, old.replace("port: string", "port: number").replace("port.length", "port")).unwrap();
        let (had, now) = t.check(&p, &a, Some(old.into())).await.unwrap();
        assert!(crate::check::new_ones(&had.unwrap(), now).is_empty(), "the old mistake isn't new");
        let (_, now) = t.check(&p, &b, None).await.unwrap();
        assert!(now.len() == 1 && now[0].line == 2 && now[0].text.contains("not assignable") && now[0].code.contains("Vlissingen"), "{now:?}");
        // Not part of any tsconfig, so no guessing.
        let c = p.join("loose.ts");
        std::fs::write(&c, "const x: number = 'a';\n").unwrap();
        assert!(t.check(&p, &c, None).await.unwrap().1.is_empty());
        t.leave(&p).await;
        assert!(t.check(Path::new("C:\\Windows"), Path::new("C:\\Windows\\x.ts"), None).await.is_none());
        std::fs::remove_dir(p.join("node_modules")).unwrap();
    }
}
