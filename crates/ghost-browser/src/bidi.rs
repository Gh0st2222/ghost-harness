//! Firefox and its relatives speak WebDriver BiDi. The rest of this crate asks in the words of DevTools, and this says the
//! same in theirs, so that both kinds of browser behave alike.

use super::{Conn, Live, OnLive};
use anyhow::{anyhow, bail};
use serde_json::{json, Map, Value};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const EVENTS: [&str; 7] = ["browsingContext.load", "browsingContext.userPromptOpened", "log.entryAdded", "network.beforeRequestSent", "network.responseCompleted", "network.fetchError", "browsingContext.contextDestroyed"];

/// The answers come with the type of each value. This makes plain JSON of them.
fn plain(v: &Value) -> Value {
    let list = |v: &Value| v["value"].as_array().into_iter().flatten().map(plain).collect::<Vec<_>>();
    match v["type"].as_str().unwrap_or("") {
        "string" | "boolean" | "bigint" | "date" => v["value"].clone(),
        // NaN and the like come as words.
        "number" => v["value"].clone(),
        "array" | "set" | "nodelist" | "htmlcollection" => Value::Array(list(v)),
        "object" | "map" => Value::Object(v["value"].as_array().into_iter().flatten().filter_map(|p| Some((p[0].as_str().map(String::from).or_else(|| plain(&p[0]).as_str().map(String::from))?, plain(&p[1])))).collect::<Map<_, _>>()),
        "regexp" => json!(format!("/{}/{}", v["value"]["pattern"].as_str().unwrap_or(""), v["value"]["flags"].as_str().unwrap_or(""))),
        "undefined" | "null" => Value::Null,
        "node" => json!(format!("<{}>", v["value"]["localName"].as_str().unwrap_or("node"))),
        other => json!(format!("[{other}]")),
    }
}

/// Keys without a letter have a place of their own in the private part of Unicode.
fn key(name: &str) -> String {
    let c = match name {
        "Enter" => '\u{E007}', "Tab" => '\u{E004}', "Escape" => '\u{E00C}', "Backspace" => '\u{E003}', "Delete" => '\u{E017}', "ArrowUp" => '\u{E013}', "ArrowDown" => '\u{E015}', "ArrowLeft" => '\u{E012}', "ArrowRight" => '\u{E014}',
        "Home" => '\u{E011}', "End" => '\u{E010}', "PageUp" => '\u{E00E}', "PageDown" => '\u{E00F}',
        f if f.len() > 1 && f.to_lowercase().starts_with('f') => char::from_u32(0xE030 + f[1..].parse::<u32>().unwrap_or(1)).unwrap_or('\u{E031}'),
        o => return o.to_string(),
    };
    c.to_string()
}

impl Conn {
    async fn ask(&self, method: &str, params: Value) -> anyhow::Result<Value> {
        self.send(None, method, params).await
    }

    async fn act(&self, tab: &str, kind: &str, id: &str, actions: Value) -> anyhow::Result<Value> {
        let mut source = json!({"type": kind, "id": id, "actions": actions});
        if kind == "pointer" {
            source["parameters"] = json!({"pointerType": "mouse"});
        }
        self.ask("input.performActions", json!({"context": tab, "actions": [source]})).await
    }

    async fn script(&self, tab: &str, code: &str) -> anyhow::Result<Value> {
        let run = |code: String| self.ask("script.evaluate", json!({"expression": code, "target": {"context": tab}, "awaitPromise": true, "userActivation": true, "resultOwnership": "none", "serializationOptions": {"maxObjectDepth": 12, "maxDomDepth": 0}}));
        let failed = |r: &Value| r["exceptionDetails"]["text"].as_str().map(String::from);
        let mut r = run(code.to_string()).await?;
        let wrong = failed(&r).filter(|t| t.contains("SyntaxError")).unwrap_or_default();
        if wrong.contains("redeclaration") {
            // An earlier script used the same name. Inside a block it's free again, and a block still has a value.
            r = run(format!("{{{code}\n}}")).await?;
        } else if wrong.contains("await") {
            // `await` needs a function around it, and that only gives back what it's told to: the last statement.
            let tidy = code.trim().trim_end_matches(';');
            let cut = tidy.rfind([';', '\n']).map_or(0, |i| i + 1);
            for (head, tail) in [("", tidy), (&tidy[..cut], &tidy[cut..]), (tidy, "undefined")] {
                r = run(format!("(async()=>{{{head}\nreturn ({tail}\n)}})()")).await?;
                if !failed(&r).is_some_and(|t| t.contains("SyntaxError")) {
                    break;
                }
            }
        }
        match failed(&r) {
            Some(t) => Ok(json!({"exceptionDetails": {"text": t, "exception": {"description": t}}})),
            None => Ok(json!({"result": {"value": plain(&r["result"])}})),
        }
    }

    pub(super) async fn translated(&self, tab: Option<&str>, method: &str, p: Value) -> anyhow::Result<Value> {
        let t = tab.unwrap_or("");
        let whole = |v: &Value| json!(v.as_f64().unwrap_or(0.0).round() as i64);
        Ok(match method {
            "Browser.setDownloadBehavior" => self.ask("browser.setDownloadBehavior", json!({"downloadBehavior": {"type": "denied"}})).await?,
            "Browser.close" => self.ask("browser.close", json!({})).await?,
            "Target.createTarget" => {
                let c = self.ask("browsingContext.create", json!({"type": "tab"})).await?;
                json!({"targetId": c["context"]})
            }
            "Target.attachToTarget" => json!({"sessionId": p["targetId"]}),
            "Emulation.setDeviceMetricsOverride" => self.ask("browsingContext.setViewport", json!({"context": t, "viewport": {"width": p["width"], "height": p["height"]}, "devicePixelRatio": p["deviceScaleFactor"].as_f64().filter(|f| *f > 0.0).unwrap_or(1.0)})).await?,
            "Emulation.setEmulatedMedia" => bail!("This browser can't pretend another color scheme. The size was changed."),
            "Page.navigate" => {
                // Pages that load forever still count as open.
                match tokio::time::timeout(Duration::from_secs(12), self.ask("browsingContext.navigate", json!({"context": t, "url": p["url"], "wait": "interactive"}))).await {
                    Ok(Err(e)) => json!({"errorText": e.to_string()}),
                    _ => json!({}),
                }
            }
            "Page.reload" => self.ask("browsingContext.reload", json!({"context": t, "wait": "none"})).await?,
            "Page.getNavigationHistory" => json!({"currentIndex": 1, "entries": [{"id": -1}, {"id": 0}, {"id": 1}]}),
            "Page.navigateToHistoryEntry" => self.ask("browsingContext.traverseHistory", json!({"context": t, "delta": p["entryId"]})).await.map_err(|_| anyhow!("There is no page to go to."))?,
            "Page.close" => self.ask("browsingContext.close", json!({"context": t})).await?,
            "Page.getLayoutMetrics" => {
                let s = self.script(t, "({width: document.documentElement.scrollWidth, height: Math.max(document.documentElement.scrollHeight, document.body?.scrollHeight || 0)})").await?;
                json!({"cssContentSize": s["result"]["value"]})
            }
            "Page.captureScreenshot" => {
                let mut q = json!({"context": t, "origin": if p["captureBeyondViewport"] == true { "document" } else { "viewport" }, "format": {"type": "image/jpeg", "quality": p["quality"].as_f64().unwrap_or(80.0) / 100.0}});
                if p["clip"].is_object() {
                    q["clip"] = json!({"type": "box", "x": 0, "y": 0, "width": p["clip"]["width"], "height": p["clip"]["height"]});
                }
                let r = self.ask("browsingContext.captureScreenshot", q).await?;
                // The live view shows what was just seen. This browser has no stream of pictures.
                if p["captureBeyondViewport"] != true {
                    self.frame(t, r["data"].as_str().unwrap_or(""));
                }
                r
            }
            "Runtime.evaluate" => self.script(t, p["expression"].as_str().unwrap_or("")).await?,
            "Input.dispatchMouseEvent" => {
                let button = match p["button"].as_str() { Some("right") => 2, Some("middle") => 1, _ => 0 };
                let (x, y) = (whole(&p["x"]), whole(&p["y"]));
                match p["type"].as_str().unwrap_or("") {
                    "mouseWheel" => match self.act(t, "wheel", "wheel", json!([{"type": "scroll", "x": x, "y": y, "deltaX": whole(&p["deltaX"]), "deltaY": whole(&p["deltaY"])}])).await {
                        Ok(r) => r,
                        // Some pages, such as the browser's own error page, take no wheel.
                        Err(_) => self.script(t, &format!("scrollBy({}, {})", whole(&p["deltaX"]), whole(&p["deltaY"]))).await?,
                    },
                    "mouseMoved" => self.act(t, "pointer", "mouse", json!([{"type": "pointerMove", "x": x, "y": y}])).await?,
                    "mousePressed" => self.act(t, "pointer", "mouse", json!([{"type": "pointerMove", "x": x, "y": y}, {"type": "pointerDown", "button": button}])).await?,
                    _ => self.act(t, "pointer", "mouse", json!([{"type": "pointerUp", "button": button}])).await?,
                }
            }
            "Input.insertText" => {
                let text = p["text"].as_str().unwrap_or("");
                // Like pasting, and as quick. Fields in frames of other sites only take keys.
                let put = self.script(t, &format!("(()=>{{const e=document.activeElement;return !!e&&e.tagName!=='IFRAME'&&document.execCommand('insertText',false,{})}})()", json!(text))).await?;
                if put["result"]["value"] != true {
                    let keys: Vec<Value> = text.chars().flat_map(|c| {
                        let k = if c == '\n' { key("Enter") } else { c.to_string() };
                        [json!({"type": "keyDown", "value": k}), json!({"type": "keyUp", "value": k})]
                    }).collect();
                    self.act(t, "key", "keys", json!(keys)).await?;
                }
                json!({})
            }
            "Input.dispatchKeyEvent" => {
                let m = p["modifiers"].as_i64().unwrap_or(0);
                let mut keys: Vec<String> = [(1, '\u{E00A}'), (2, '\u{E009}'), (4, '\u{E03D}'), (8, '\u{E008}')].iter().filter(|(b, _)| m & b != 0).map(|(_, c)| c.to_string()).collect();
                keys.push(key(p["key"].as_str().unwrap_or("")));
                let up = p["type"] == "keyUp";
                if up {
                    keys.reverse();
                }
                let kind = if up { "keyUp" } else { "keyDown" };
                self.act(t, "key", "keys", keys.into_iter().map(|k| json!({"type": kind, "value": k})).collect()).await?
            }
            // Listening is set up once for all tabs.
            _ => json!({}),
        })
    }

    fn frame(&self, tab: &str, data: &str) {
        let (Some(state), Some(live)) = (self.tabs.lock().unwrap().get(tab).cloned(), self.live.as_ref()) else { return };
        let (width, height) = state.lock().unwrap().size;
        let name = self.names.lock().unwrap().get(tab).cloned().unwrap_or_default();
        live(Live::Frame { tab: name, data: data.into(), width, height });
    }

    /// Keeps the live view going for a while after something happened, for pages that move.
    pub(super) fn follow(self: &Arc<Self>, tab: &str) {
        let Some(state) = self.tabs.lock().unwrap().get(tab).cloned() else { return };
        let first = {
            let mut s = state.lock().unwrap();
            s.follow.replace(Instant::now() + Duration::from_secs(12)).is_none()
        };
        if !first {
            return;
        }
        let (weak, tab) = (Arc::downgrade(self), tab.to_string());
        tokio::spawn(async move {
            let mut last = String::new();
            loop {
                tokio::time::sleep(Duration::from_millis(700)).await;
                let Some(c) = weak.upgrade() else { return };
                if state.lock().unwrap().follow.is_none_or(|t| t < Instant::now()) {
                    break;
                }
                let Ok(r) = c.ask("browsingContext.captureScreenshot", json!({"context": tab, "format": {"type": "image/jpeg", "quality": 0.6}})).await else { break };
                let data = r["data"].as_str().unwrap_or("").to_string();
                if data != last {
                    c.frame(&tab, &data);
                    last = data;
                }
            }
            state.lock().unwrap().follow = None;
        });
    }

    pub(super) fn heard(&self, v: &Value, _live: &OnLive) {
        let p = &v["params"];
        let tab = p["context"].as_str().or(p["source"]["context"].as_str()).unwrap_or("");
        let Some(state) = self.tabs.lock().unwrap().get(tab).cloned() else { return };
        let mut s = state.lock().unwrap();
        let request = || p["request"]["request"].as_str().unwrap_or("").to_string();
        match v["method"].as_str().unwrap_or("") {
            "browsingContext.load" => s.loads += 1,
            "browsingContext.userPromptOpened" => {
                let kind = p["type"].as_str().unwrap_or("");
                s.dialogs.push(format!("\"{}\" ({kind})", p["message"].as_str().unwrap_or("")));
                let _ = self.post(None, self.next.fetch_add(1, Ordering::Relaxed), "browsingContext.handleUserPrompt", json!({"context": tab, "accept": matches!(kind, "alert" | "beforeunload")}));
            }
            "log.entryAdded" => {
                let at = &p["stackTrace"]["callFrames"][0];
                let place = if p["type"] == "javascript" && at["url"].is_string() { format!(" ({}:{})", at["url"].as_str().unwrap_or(""), at["lineNumber"].as_i64().unwrap_or(0) + 1) } else { String::new() };
                let level = match p["level"].as_str().unwrap_or("info") { "warn" => "warning", "info" => "log", l => l };
                s.log(format!("{level}: {}{place}", p["text"].as_str().unwrap_or("")));
            }
            "network.beforeRequestSent" => drop(s.busy.insert(request(), Instant::now())),
            "network.responseCompleted" => {
                s.busy.remove(&request());
                let code = p["response"]["status"].as_i64().unwrap_or(0);
                if code >= 400 && !p["request"]["url"].as_str().is_some_and(|u| u.ends_with("/favicon.ico")) {
                    s.log(format!("error: The server answered {code} for {}", p["request"]["url"].as_str().unwrap_or("")));
                }
            }
            "network.fetchError" => {
                s.busy.remove(&request());
                let why = p["errorText"].as_str().unwrap_or("failed");
                if !why.contains("ABORT") && s.failed.len() < 40 {
                    s.failed.push(format!("{why} {}", p["request"]["url"].as_str().unwrap_or("")));
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_plain_values() {
        let v = json!({"type": "object", "value": [["a", {"type": "array", "value": [{"type": "number", "value": 2}, {"type": "null"}]}], ["b", {"type": "string", "value": "x"}]]});
        assert_eq!(plain(&v), json!({"a": [2, null], "b": "x"}));
        assert_eq!(plain(&json!({"type": "function"})), json!("[function]"));
    }
}
