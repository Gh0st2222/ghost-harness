//! `/responses`, OpenAI's newer format. Nothing is stored there: the thoughts come back encrypted and are sent along again.

use super::{call_id, function, room, say, think, On, Quirks, Reader};
use crate::history::{flow, valid_args, Native, Part, Pictures, Step, ToolCall};
use crate::provider::{Delta, Failure, Reply, Request};
use serde_json::{json, Value};
use std::time::Instant;

fn parts(list: Vec<Part>) -> Vec<Value> {
    list.into_iter()
        .map(|p| match p {
            Part::Text(text) => json!({"type": "input_text", "text": text}),
            Part::Picture(kind, data) => json!({"type": "input_image", "image_url": format!("data:{kind};base64,{data}")}),
        })
        .collect()
}

pub fn body(r: &Request<'_>, service: &str, quirks: &Quirks) -> Value {
    let no = |q: &str| quirks.contains(q);
    let mut input: Vec<Value> = vec![];
    for step in flow(r.entries, if r.model.vision { Pictures::InTool } else { Pictures::None }) {
        match step {
            Step::User(p) => input.push(json!({"role": "user", "content": parts(p)})),
            Step::Assistant { text, calls, native, .. } => match native.filter(|n| n.by == r.model.id).and_then(|n| n.data.as_array()) {
                Some(items) => input.extend(items.iter().cloned()),
                None => {
                    if !text.trim().is_empty() {
                        input.push(json!({"role": "assistant", "content": [{"type": "output_text", "text": text}]}));
                    }
                    input.extend(calls.iter().map(|c| json!({"type": "function_call", "call_id": call_id(&c.id, service), "name": c.name, "arguments": valid_args(c)})));
                }
            },
            Step::Tool { call, parts: mut p, .. } => {
                let output = match p.as_mut_slice() {
                    [Part::Text(t)] => json!(std::mem::take(t)),
                    _ => json!(parts(p)),
                };
                input.push(json!({"type": "function_call_output", "call_id": call_id(call, service), "output": output}));
            }
        }
    }
    let mut body = json!({"model": r.model.name_there(), "instructions": r.system, "input": input, "stream": true, "store": false});
    if !no("max_output_tokens") {
        body["max_output_tokens"] = json!(room(r));
    }
    if !no("prompt_cache_key") {
        body["prompt_cache_key"] = json!(r.session);
    }
    if !r.tools.is_empty() {
        let tools = r.tools.iter().map(|t| {
            let (name, about, schema) = function(t);
            json!({"type": "function", "name": name, "description": about, "parameters": schema, "strict": false})
        });
        body["tools"] = tools.collect();
    }
    if let Some(e) = r.model.effort(r.effort) {
        let mut how = json!({});
        if !no("effort") {
            how["effort"] = json!(e);
        }
        if !no("summary") {
            how["summary"] = json!("auto");
        }
        body["reasoning"] = how;
        if !no("encrypted_content") {
            body["include"] = json!(["reasoning.encrypted_content"]);
        }
    }
    body
}

pub struct Read {
    started: Instant,
    items: Vec<(u64, Value)>,
    /// The call being written: its name and size so far.
    writing: (String, usize),
}

impl Default for Read {
    fn default() -> Self {
        Self { started: Instant::now(), items: vec![], writing: Default::default() }
    }
}

impl Reader for Read {
    fn take(&mut self, v: &Value, reply: &mut Reply, on: On<'_>) -> Result<(), Failure> {
        let delta = v["delta"].as_str().unwrap_or("");
        match v["type"].as_str().unwrap_or("") {
            "response.output_text.delta" | "response.refusal.delta" => say(reply, delta, on),
            "response.reasoning_summary_text.delta" | "response.reasoning_text.delta" => think(reply, delta, self.started, on),
            "response.reasoning_summary_part.added" if !reply.reasoning.is_empty() => think(reply, "\n\n", self.started, on),
            "response.output_item.added" => {
                let item = &v["item"];
                if item["type"] == "function_call" {
                    self.writing = (item["name"].as_str().unwrap_or("").into(), 0);
                    on(Delta::Call(&self.writing.0, 0));
                } else if item["type"] == "message" && !reply.text.is_empty() {
                    say(reply, "\n\n", on);
                }
            }
            "response.function_call_arguments.delta" => {
                self.writing.1 += delta.len();
                on(Delta::Call(&self.writing.0, self.writing.1));
            }
            "response.output_item.done" => self.items.push((v["output_index"].as_u64().unwrap_or(self.items.len() as u64), v["item"].clone())),
            kind @ ("response.completed" | "response.incomplete") => {
                let res = &v["response"];
                let u = &res["usage"];
                let n = |v: &Value| v.as_u64().unwrap_or(0);
                reply.usage.input = n(&u["input_tokens"]);
                reply.usage.cached = n(&u["input_tokens_details"]["cached_tokens"]);
                reply.usage.written = n(&u["input_tokens_details"]["cache_write_tokens"]);
                reply.usage.output = n(&u["output_tokens"]);
                if self.items.is_empty() {
                    self.items = res["output"].as_array().into_iter().flatten().cloned().enumerate().map(|(i, x)| (i as u64, x)).collect();
                }
                let calls = self.items.iter().any(|(_, i)| i["type"] == "function_call");
                reply.finish = if kind == "response.incomplete" {
                    if res["incomplete_details"]["reason"] == "content_filter" {
                        return Err(Failure::hard("The answer was held back by the content filter of the service."));
                    }
                    "length"
                } else if calls {
                    "tool_calls"
                } else {
                    "stop"
                }
                .into();
            }
            "response.failed" | "error" => {
                let e = if v["response"]["error"].is_object() { &v["response"]["error"] } else if v["error"].is_object() { &v["error"] } else { v };
                let text = e["message"].as_str().unwrap_or("The model server reported an error.");
                return Err(if e["code"].as_str().is_some_and(|c| c.contains("policy") || c.contains("context_length") || c.contains("quota") || c.contains("invalid")) { Failure::hard(text) } else { Failure::soft(text) });
            }
            _ => {}
        }
        Ok(())
    }

    fn end(&mut self, r: &Request<'_>, reply: &mut Reply) {
        self.items.sort_by_key(|(at, _)| *at);
        // Of an answer that was cut off, only the text is kept. Its thoughts may not go back without what followed them.
        if reply.finish != "tool_calls" && reply.finish != "stop" {
            return;
        }
        for (_, i) in self.items.iter().filter(|(_, i)| i["type"] == "function_call") {
            let s = |k: &str| i[k].as_str().unwrap_or("").to_string();
            reply.calls.push(ToolCall { id: s("call_id"), name: s("name"), args: s("arguments") });
        }
        if self.items.last().is_some_and(|(_, i)| i["type"] != "reasoning") {
            reply.native = Some(Native { by: r.model.id.clone(), data: self.items.drain(..).map(|(_, i)| i).collect() });
        }
    }
}
