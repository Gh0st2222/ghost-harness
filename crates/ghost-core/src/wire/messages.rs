//! `/messages`, the format of Anthropic.

use super::{call_id, function, room, say, think, On, Quirks, Reader};
use crate::history::{flow, valid_args, Native, Part, Pictures, Step, ToolCall};
use crate::provider::{Delta, Failure, Reply, Request};
use serde_json::{json, Value};
use std::time::Instant;

fn parts(list: Vec<Part>) -> Vec<Value> {
    let many = list.len() > 1;
    list.into_iter()
        // An empty text is refused.
        .filter(|p| !(many && matches!(p, Part::Text(t) if t.trim().is_empty())))
        .map(|p| match p {
            Part::Text(text) => json!({"type": "text", "text": text}),
            Part::Picture(kind, data) => json!({"type": "image", "source": {"type": "base64", "media_type": kind, "data": data}}),
        })
        .collect()
}

pub fn body(r: &Request<'_>, service: &str, quirks: &Quirks) -> Value {
    let no = |q: &str| quirks.contains(q);
    let own = service == "anthropic";
    let mut list: Vec<Value> = vec![];
    for step in flow(r.entries, if r.model.vision { Pictures::InTool } else { Pictures::None }) {
        match step {
            Step::User(p) => list.push(json!({"role": "user", "content": parts(p)})),
            Step::Assistant { text, calls, native, .. } => {
                // Thoughts are signed. They go back untouched to the service that made them, and are left out anywhere else.
                let content = match native.filter(|n| n.by.split(':').next() == Some(service) && n.data.is_array()) {
                    Some(n) => n.data.clone(),
                    None => {
                        let mut c = vec![];
                        if !text.trim().is_empty() {
                            c.push(json!({"type": "text", "text": text}));
                        }
                        c.extend(calls.iter().map(|c| json!({"type": "tool_use", "id": call_id(&c.id, service), "name": c.name, "input": serde_json::from_str::<Value>(valid_args(c)).unwrap_or(json!({}))})));
                        json!(c)
                    }
                };
                list.push(json!({"role": "assistant", "content": content}));
            }
            Step::Tool { call, ok, parts: p, .. } => {
                let mut block = json!({"type": "tool_result", "tool_use_id": call_id(call, service), "content": parts(p)});
                if !ok {
                    block["is_error"] = json!(true);
                }
                // All results of one turn belong into one message.
                match list.last_mut().filter(|m| m["content"][0]["type"] == "tool_result") {
                    Some(m) => m["content"].as_array_mut().unwrap().push(block),
                    None => list.push(json!({"role": "user", "content": [block]})),
                }
            }
        }
    }
    let mark = json!({"type": "ephemeral"});
    let mut system = json!([{"type": "text", "text": r.system}]);
    let mut body = json!({"model": r.model.name_there(), "max_tokens": room(r), "stream": true});
    if !no("cache_control") {
        system[0]["cache_control"] = mark.clone();
        if own {
            body["cache_control"] = mark;
        } else if let Some(last) = list.last_mut().and_then(|m| m["content"].as_array_mut()).and_then(|c| c.last_mut()) {
            last["cache_control"] = mark;
        }
    }
    body["system"] = system;
    body["messages"] = json!(list);
    if !r.tools.is_empty() {
        let tools = r.tools.iter().map(|t| {
            let (name, about, schema) = function(t);
            let mut t = json!({"name": name, "description": about, "input_schema": schema});
            if own && !no("eager_input_streaming") {
                t["eager_input_streaming"] = json!(true);
            }
            t
        });
        body["tools"] = tools.collect();
    }
    let effort = r.model.effort(r.effort);
    if r.model.budget {
        // Older models think up to a number of tokens.
        let most = room(r) / 2;
        body["thinking"] = json!({"type": "enabled", "budget_tokens": match effort.as_deref() { Some("low") => 2_048, Some("max") => most.max(1_024), _ => most.min(12_000).max(1_024) }});
    } else if effort.is_some() {
        if !no("thinking") {
            body["thinking"] = json!({"type": "adaptive"});
            if r.model.claude() && !no("display") {
                body["thinking"]["display"] = json!("summarized");
            }
        }
        if !no("effort") {
            body["output_config"] = json!({"effort": effort});
        }
    }
    if drops(quirks, r.session) && !body["thinking"].is_null() {
        body["thinking"]["block_binding"] = json!({"prefix_mismatch_behavior": "drop_block"});
    }
    if own && r.model.claude() && !no("fallbacks") {
        body["fallbacks"] = json!("default");
    }
    body
}

/// Whether thoughts that no longer fit the conversation are to be dropped, which happens after old pictures were taken out of it.
pub fn drops(quirks: &Quirks, session: &str) -> bool {
    quirks.contains(&format!("binding {session}"))
}

/// Features that have to be asked for by name.
pub fn betas(body: &Value) -> Vec<&'static str> {
    let mut out = vec![];
    if !body["fallbacks"].is_null() {
        out.push("server-side-fallback-2026-07-01");
    }
    if !body["thinking"]["block_binding"].is_null() {
        out.push("thinking-binding-controls-2026-08-01");
    }
    out
}

pub struct Read {
    started: Instant,
    blocks: Vec<Value>,
    /// The arguments of each call as they arrive.
    inputs: Vec<String>,
    refused: Option<String>,
}

impl Default for Read {
    fn default() -> Self {
        Self { started: Instant::now(), blocks: vec![], inputs: vec![], refused: None }
    }
}

fn append(v: &mut Value, s: &str) {
    *v = json!(format!("{}{s}", v.as_str().unwrap_or("")));
}

impl Reader for Read {
    fn take(&mut self, v: &Value, reply: &mut Reply, on: On<'_>) -> Result<(), Failure> {
        let at = (v["index"].as_u64().unwrap_or(0) as usize).min(511);
        match v["type"].as_str().unwrap_or("") {
            "message_start" => usage(&v["message"]["usage"], reply),
            "content_block_start" => {
                if self.blocks.len() <= at {
                    self.blocks.resize(at + 1, Value::Null);
                    self.inputs.resize(at + 1, String::new());
                }
                let b = &v["content_block"];
                match b["type"].as_str().unwrap_or("") {
                    "text" => {
                        // Blocks that follow each other are paragraphs.
                        if !reply.text.is_empty() && !reply.text.ends_with('\n') {
                            say(reply, "\n\n", on);
                        }
                        say(reply, b["text"].as_str().unwrap_or(""), on);
                    }
                    "thinking" => {
                        if !reply.reasoning.is_empty() && !reply.reasoning.ends_with('\n') {
                            think(reply, "\n\n", self.started, on);
                        }
                        think(reply, b["thinking"].as_str().unwrap_or(""), self.started, on);
                    }
                    "tool_use" => on(Delta::Call(b["name"].as_str().unwrap_or(""), 0)),
                    "fallback" => think(reply, "\n\n(The model declined this request, and another Claude model took over.)\n\n", self.started, on),
                    _ => {}
                }
                self.blocks[at] = b.clone();
            }
            "content_block_delta" => {
                let Some(b) = self.blocks.get_mut(at) else { return Ok(()) };
                let d = &v["delta"];
                let s = |k: &str| d[k].as_str().unwrap_or("");
                match d["type"].as_str().unwrap_or("") {
                    "text_delta" => {
                        append(&mut b["text"], s("text"));
                        say(reply, s("text"), on);
                    }
                    "thinking_delta" => {
                        append(&mut b["thinking"], s("thinking"));
                        think(reply, s("thinking"), self.started, on);
                    }
                    "signature_delta" => append(&mut b["signature"], s("signature")),
                    "input_json_delta" => {
                        self.inputs[at].push_str(s("partial_json"));
                        on(Delta::Call(b["name"].as_str().unwrap_or(""), self.inputs[at].len()));
                    }
                    _ => {}
                }
            }
            "message_delta" => {
                usage(&v["usage"], reply);
                if let Some(why) = v["delta"]["stop_reason"].as_str() {
                    reply.finish = match why {
                        "tool_use" => "tool_calls",
                        "max_tokens" | "pause_turn" => "length",
                        "schema_enforcement_failed" => return Err(Failure::soft("The model wrote a call that doesn't fit its tool.")),
                        "model_context_window_exceeded" => return Err(Failure::hard("The conversation is longer than this model can take in. Type /compact, or choose a model with more room.")),
                        "refusal" => {
                            let said = v["delta"]["stop_details"]["explanation"].as_str().unwrap_or("");
                            self.refused = Some(format!("The model declined this request.{}{said}", if said.is_empty() { "" } else { " " }));
                            "refusal"
                        }
                        _ => "stop",
                    }
                    .into();
                }
            }
            "error" => return Err(Failure::soft(v["error"]["message"].as_str().unwrap_or("The model server reported an error."))),
            _ => {}
        }
        match self.refused.take() {
            Some(why) => Err(Failure::hard(why)),
            None => Ok(()),
        }
    }

    fn end(&mut self, r: &Request<'_>, reply: &mut Reply) {
        let whole = reply.finish == "tool_calls";
        for (b, raw) in self.blocks.iter_mut().zip(&self.inputs) {
            if b["type"] != "tool_use" {
                continue;
            }
            // Of an answer that was cut off, calls may be incomplete. They must not run, and an open call may not stay either.
            if !whole {
                *b = Value::Null;
                continue;
            }
            let args = if raw.trim().is_empty() { b["input"].to_string() } else { raw.clone() };
            b["input"] = crate::util::parse_args(&args).ok().filter(Value::is_object).unwrap_or_else(|| json!({"INVALID_JSON": args}));
            reply.calls.push(ToolCall { id: b["id"].as_str().unwrap_or("").into(), name: b["name"].as_str().unwrap_or("").into(), args });
        }
        self.blocks.retain(|b| b.is_object() && !(b["type"] == "text" && b["text"].as_str().unwrap_or("").trim().is_empty()));
        if !self.blocks.is_empty() {
            reply.native = Some(Native { by: r.model.id.clone(), data: json!(std::mem::take(&mut self.blocks)) });
        }
    }
}

fn usage(u: &Value, reply: &mut Reply) {
    let n = |k: &str| u[k].as_u64();
    if let Some(fresh) = n("input_tokens") {
        let (read, written) = (n("cache_read_input_tokens").unwrap_or(0), n("cache_creation_input_tokens").unwrap_or(0));
        // The last event may name the new tokens only.
        if fresh + read + written >= reply.usage.input {
            reply.usage.input = fresh + read + written;
            reply.usage.cached = read;
            reply.usage.written = written;
        }
    }
    if let Some(out) = n("output_tokens") {
        reply.usage.output = out;
    }
}
