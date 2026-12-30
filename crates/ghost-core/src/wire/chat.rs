//! `/chat/completions`, the format most servers speak.

use super::{call_id, room, say, think, On, Quirks, Reader};
use crate::history::{flow, valid_args, Entry, Native, Part, Pictures, Step, ToolCall};
use crate::models::Model;
use crate::provider::{Failure, Reply, Request};
use serde_json::{json, Value};
use std::time::Instant;

fn parts(list: Vec<Part>) -> Value {
    if list.iter().all(|p| matches!(p, Part::Text(_))) {
        return json!(texts(&list));
    }
    list.into_iter()
        .map(|p| match p {
            Part::Text(text) => json!({"type": "text", "text": text}),
            Part::Picture(kind, data) => json!({"type": "image_url", "image_url": {"url": format!("data:{kind};base64,{data}")}}),
        })
        .collect()
}

fn texts(list: &[Part]) -> String {
    list.iter().filter_map(|p| if let Part::Text(t) = p { Some(t.as_str()) } else { None }).collect::<Vec<_>>().join("\n")
}

pub fn messages(system: &str, entries: &[Entry], pictures: Pictures, model: &Model) -> Vec<Value> {
    let service = model.service();
    let mut out = vec![json!({"role": "system", "content": system})];
    // Pictures wait here until all results of a turn are listed.
    let mut held: Vec<(String, Vec<Part>)> = vec![];
    let release = |held: &mut Vec<(String, Vec<Part>)>, out: &mut Vec<Value>| {
        for (name, pictures) in held.drain(..) {
            let mut list = vec![Part::Text(format!("Image from {name}:"))];
            list.extend(pictures);
            out.push(json!({"role": "user", "content": parts(list)}));
        }
    };
    for step in flow(entries, pictures) {
        if !matches!(step, Step::Tool { .. }) {
            release(&mut held, &mut out);
        }
        match step {
            Step::User(list) => out.push(json!({"role": "user", "content": parts(list)})),
            Step::Assistant { reasoning, text, calls, native } => {
                let mut m = json!({"role": "assistant", "content": text});
                if model.echo {
                    m["reasoning_content"] = json!(reasoning);
                }
                let extra = native.filter(|n| n.by == model.id).map(|n| &n.data);
                for key in ["reasoning_details", "extra_content"] {
                    if let Some(v) = extra.map(|x| &x[key]).filter(|v| !v.is_null()) {
                        m[key] = v.clone();
                    }
                }
                if !calls.is_empty() {
                    // The arguments must be valid JSON or the server may reject every later request.
                    let list = calls.iter().enumerate().map(|(i, c)| {
                        let mut v = json!({"id": call_id(&c.id, service), "type": "function", "function": {"name": c.name, "arguments": valid_args(c)}});
                        if let Some(x) = extra.map(|x| &x["calls"][i]).filter(|v| !v.is_null()) {
                            v["extra_content"] = x.clone();
                        }
                        v
                    });
                    m["tool_calls"] = list.collect();
                }
                out.push(m);
            }
            Step::Tool { call, name, parts: mut list, .. } => {
                let seen = list.iter().any(|p| matches!(p, Part::Picture(..)));
                if seen && pictures == Pictures::AfterTool {
                    held.push((name.into(), list.drain(1..).collect()));
                }
                out.push(json!({"role": "tool", "tool_call_id": call_id(call, service), "content": parts(list)}));
            }
        }
    }
    release(&mut held, &mut out);
    out
}

pub fn body(r: &Request<'_>, service: &str, quirks: &Quirks) -> Value {
    let no = |q: &str| quirks.contains(q);
    let pictures = match (r.model.vision, no("pictures")) {
        (false, _) => Pictures::None,
        (true, true) => Pictures::AfterTool,
        (true, false) => Pictures::InTool,
    };
    let mut list = messages(r.system, r.entries, pictures, r.model);
    for m in &mut list {
        for key in ["reasoning_content", "reasoning_details", "extra_content"] {
            if no(key) {
                m.as_object_mut().map(|m| m.remove(key));
            }
        }
    }
    if no("bridge") {
        // Some want an answer between a result and the next message.
        let mut at = 1;
        while at < list.len() {
            if list[at]["role"] == "user" && list[at - 1]["role"] == "tool" {
                list.insert(at, json!({"role": "assistant", "content": "Understood."}));
            }
            at += 1;
        }
    }
    // Claude only reuses what is marked. The services that pass it on take the marks in this format too.
    if matches!(service, "openrouter" | "vercel") && r.model.name_there().starts_with("anthropic/") && !no("cache_control") {
        let last = list.len() - 1;
        for at in [0, last] {
            let c = &mut list[at]["content"];
            if let Some(text) = c.as_str() {
                *c = json!([{"type": "text", "text": text}]);
            }
            if let Some(p) = c.as_array_mut().and_then(|a| a.iter_mut().rfind(|p| p["type"] == "text")) {
                p["cache_control"] = json!({"type": "ephemeral"});
            }
        }
    }
    let mut body = json!({"model": r.model.name_there(), "messages": list, "stream": true});
    if !no("stream_options") {
        body["stream_options"] = json!({"include_usage": true});
    }
    body[if no("max_tokens") { "max_completion_tokens" } else { "max_tokens" }] = json!(room(r));
    if !r.tools.is_empty() {
        body["tools"] = json!(r.tools);
    }
    if let Some(e) = r.model.effort(r.effort).filter(|_| !no("reasoning_effort")) {
        body["reasoning_effort"] = json!(e);
    }
    body
}

pub struct Read {
    started: Instant,
    /// Text that may turn out to be a tag.
    held: String,
    /// Within `<think>`. None as long as it isn't clear whether the answer begins with it.
    tag: Option<bool>,
    /// Only blank lines came since the closing tag.
    blank: bool,
    calls: Vec<Value>,
    details: Vec<Value>,
    extra: Value,
}

impl Default for Read {
    fn default() -> Self {
        Self { started: Instant::now(), held: String::new(), tag: None, blank: false, calls: vec![], details: vec![], extra: Value::Null }
    }
}

const OPEN: &str = "<think>";
const CLOSE: &str = "</think>";

impl Read {
    /// Small servers leave the thoughts of a model in its text, between tags.
    fn text(&mut self, s: &str, reply: &mut Reply, on: On<'_>) {
        if self.tag == Some(false) {
            let s = if self.blank { s.trim_start() } else { s };
            self.blank &= s.is_empty();
            return say(reply, s, on);
        }
        self.held.push_str(s);
        if self.tag.is_none() {
            let begin = self.held.trim_start();
            if let Some(rest) = begin.strip_prefix(OPEN) {
                self.held = rest.into();
                self.tag = Some(true);
            } else if OPEN.starts_with(begin) {
                return;
            } else {
                self.tag = Some(false);
                return say(reply, &std::mem::take(&mut self.held), on);
            }
        }
        if let Some((thought, rest)) = self.held.split_once(CLOSE) {
            think(reply, thought, self.started, on);
            // The blank lines after the tag belong to it.
            let rest = rest.trim_start().to_string();
            self.held.clear();
            self.tag = Some(false);
            self.blank = rest.is_empty();
            return say(reply, &rest, on);
        }
        // The end may be the beginning of the closing tag.
        let keep = (1..CLOSE.len()).rev().find(|n| self.held.ends_with(&CLOSE[..*n])).unwrap_or(0);
        let rest = self.held.split_off(self.held.len() - keep);
        think(reply, &std::mem::replace(&mut self.held, rest), self.started, on);
    }

    fn details(&mut self, list: &[Value], reply: &mut Reply, on: On<'_>, heard: bool) {
        for d in list {
            let new = d["text"].as_str().or(d["summary"].as_str()).unwrap_or("");
            if !heard {
                think(reply, new, self.started, on);
            }
            match self.details.last_mut().filter(|l| l["type"] == d["type"] && l["index"] == d["index"]) {
                Some(l) => {
                    for (k, v) in d.as_object().into_iter().flatten() {
                        match (l[k].as_str(), v.as_str()) {
                            (Some(a), Some(b)) if matches!(k.as_str(), "text" | "summary" | "data") => l[k] = json!(format!("{a}{b}")),
                            _ if !v.is_null() => l[k] = v.clone(),
                            _ => {}
                        }
                    }
                }
                None => self.details.push(d.clone()),
            }
        }
    }
}

impl Reader for Read {
    fn take(&mut self, v: &Value, reply: &mut Reply, on: On<'_>) -> Result<(), Failure> {
        // The Pro gateway adds one line with the receipt of this call before [DONE].
        if let Some(g) = v.get("ghost_usage").filter(|g| g.is_object()) {
            if let Ok(u) = serde_json::from_value::<crate::pro::ProUse>(g.clone()) {
                reply.pro = Some(u);
            }
        }
        let u = &v["usage"];
        if u.is_object() {
            let n = |v: &Value| v.as_u64().unwrap_or(0);
            let more = &u["prompt_tokens_details"];
            reply.usage.input = n(&u["prompt_tokens"]);
            reply.usage.output = n(&u["completion_tokens"]);
            reply.usage.cached = u["prompt_cache_hit_tokens"].as_u64().or(more["cached_tokens"].as_u64()).unwrap_or(0);
            reply.usage.written = n(&more["cache_write_tokens"]);
            reply.billed = u["cost"].as_f64().or_else(|| u["cost_usd"].as_f64());
        }
        let choice = &v["choices"][0];
        let d = &choice["delta"];
        let thought = d["reasoning_content"].as_str().or(d["reasoning"].as_str()).unwrap_or("");
        think(reply, thought, self.started, on);
        self.details(d["reasoning_details"].as_array().map_or(&[], Vec::as_slice), reply, on, !thought.is_empty());
        match &d["content"] {
            Value::String(s) if !s.is_empty() => self.text(s, reply, on),
            // Mistral sends thoughts and text as parts.
            Value::Array(list) => {
                for p in list {
                    for t in p["thinking"].as_array().into_iter().flatten() {
                        think(reply, t["text"].as_str().unwrap_or(""), self.started, on);
                    }
                    say(reply, p["text"].as_str().unwrap_or(""), on);
                }
            }
            _ => {}
        }
        if !d["extra_content"].is_null() {
            self.extra = d["extra_content"].clone();
        }
        for c in d["tool_calls"].as_array().into_iter().flatten() {
            // Without a number, a new name begins a new call.
            let next = if c["function"]["name"].as_str().is_some_and(|n| !n.is_empty()) { reply.calls.len() } else { reply.calls.len().saturating_sub(1) };
            let at = c["index"].as_u64().map_or(next, |i| i as usize).min(63);
            if reply.calls.len() <= at {
                reply.calls.resize(at + 1, ToolCall::default());
                self.calls.resize(at + 1, Value::Null);
            }
            let call = &mut reply.calls[at];
            if let Some(id) = c["id"].as_str().filter(|s| !s.is_empty()) {
                call.id = id.into();
            }
            if let Some(n) = c["function"]["name"].as_str().filter(|s| !s.is_empty()) {
                call.name = n.into();
            }
            match &c["function"]["arguments"] {
                Value::String(a) => call.args.push_str(a),
                a @ Value::Object(_) => call.args = a.to_string(),
                _ => {}
            }
            if !c["extra_content"].is_null() {
                self.calls[at] = c["extra_content"].clone();
            }
            on(crate::provider::Delta::Call(&call.name, call.args.len()));
        }
        if let Some(f) = choice["finish_reason"].as_str() {
            reply.finish = f.into();
        }
        Ok(())
    }

    fn end(&mut self, r: &Request<'_>, reply: &mut Reply) {
        if !self.held.is_empty() {
            let rest = std::mem::take(&mut self.held);
            if self.tag == Some(true) { reply.reasoning.push_str(&rest) } else { reply.text.push_str(&rest) }
        }
        let mut data = json!({});
        if self.calls.iter().any(|c| !c.is_null()) {
            data["calls"] = json!(self.calls);
        }
        if !self.details.is_empty() {
            data["reasoning_details"] = json!(self.details);
        }
        if !self.extra.is_null() {
            data["extra_content"] = self.extra.take();
        }
        if data.as_object().is_some_and(|d| !d.is_empty()) {
            reply.native = Some(Native { by: r.model.id.clone(), data });
        }
    }
}
