//! The formats in which services take a conversation and send an answer. Each turns the same history into its own request,
//! and reads the stream of events that comes back.

pub mod chat;
pub mod messages;
pub mod responses;

use crate::provider::{Delta, Failure, Reply, Request};
use serde_json::Value;
use std::borrow::Cow;
use std::collections::HashSet;
use std::time::Instant;

/// What a service refused before, so it isn't sent again.
pub type Quirks = HashSet<String>;

pub type On<'a> = &'a mut (dyn FnMut(Delta) + Send);

/// Reads one answer.
pub trait Reader: Send {
    fn take(&mut self, event: &Value, reply: &mut Reply, on: On<'_>) -> Result<(), Failure>;
    /// After the last event. Puts together what has to be sent back later.
    fn end(&mut self, _r: &Request<'_>, _reply: &mut Reply) {}
}

/// Adds to the thoughts and notes how long they took.
fn think(reply: &mut Reply, s: &str, started: Instant, on: On<'_>) {
    if !s.is_empty() {
        reply.reasoning.push_str(s);
        reply.think_ms = started.elapsed().as_millis() as u64;
        on(Delta::Reasoning(s));
    }
}

fn say(reply: &mut Reply, s: &str, on: On<'_>) {
    if !s.is_empty() {
        reply.text.push_str(s);
        on(Delta::Text(s));
    }
}

/// The name of a call as every service accepts it. A session can go from one service to another, and each makes these up differently.
fn call_id<'a>(id: &'a str, service: &str) -> Cow<'a, str> {
    let short = service == "mistral";
    let fits = id.bytes().all(|b| b.is_ascii_alphanumeric() || !short && matches!(b, b'_' | b'-')) && if short { id.len() == 9 } else { (1..=64).contains(&id.len()) };
    if fits {
        return id.into();
    }
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    id.hash(&mut h);
    let digits = format!("{:016x}", h.finish());
    if short { digits[..9].to_string().into() } else { format!("call_{digits}").into() }
}

/// The function part of a tool definition: name, description and parameters.
fn function(t: &Value) -> (&Value, &Value, &Value) {
    let f = &t["function"];
    (&f["name"], &f["description"], &f["parameters"])
}

/// How much an answer may hold. A small model needs most of its room for the conversation.
fn room(r: &Request<'_>) -> u64 {
    r.model.output.clamp(1_024, 64_000).min((r.model.context / 3).max(1_024))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::history::{Entry, Native, ToolCall, Usage};
    use crate::models::Model;
    use crate::services::Api;
    use serde_json::json;

    pub fn model(id: &str, api: Api) -> Model {
        Model { id: id.into(), api, context: 1_000_000, output: 64_000, vision: true, efforts: ["low", "medium", "high"].map(String::from).to_vec(), ..Default::default() }
    }

    fn user(t: &str) -> Entry {
        Entry::User { id: "u".into(), ts: 0, text: t.into(), images: vec![], files: vec![], context: String::new(), auto: false, checkpoint: None }
    }

    fn answer(text: &str, ids: &[&str], native: Option<Native>) -> Entry {
        let calls = ids.iter().map(|i| ToolCall { id: i.to_string(), name: "read".into(), args: r#"{"path":"a"}"#.into() }).collect();
        Entry::Assistant { id: "a".into(), ts: 0, reasoning: "hm".into(), text: text.into(), calls, usage: Usage::default(), stopped: false, think_ms: 0, native }
    }

    fn result(id: &str, ok: bool) -> Entry {
        Entry::Tool { id: "t".into(), ts: 0, call_id: id.into(), name: "read".into(), ok, output: "found".into(), images: vec![], view: json!({}), ms: 0 }
    }

    pub fn request<'a>(m: &'a Model, entries: &'a [Entry], tools: &'a [Value], s: &'a crate::Settings) -> Request<'a> {
        Request { settings: s, model: m, effort: "max", session: "ses", system: "Be kind.", entries, tools }
    }

    fn read(reader: &mut dyn Reader, r: &Request<'_>, events: &[Value]) -> Reply {
        let mut reply = Reply::default();
        for e in events {
            reader.take(e, &mut reply, &mut |_| {}).map_err(|f| f.text).unwrap();
        }
        reader.end(r, &mut reply);
        reply
    }

    #[test]
    fn claude_gets_back_exactly_what_it_sent() {
        let (m, s) = (model("anthropic:claude-opus-5-6", Api::Messages), crate::Settings::default());
        let tools = [json!({"type": "function", "function": {"name": "read", "description": "Reads", "parameters": {"type": "object"}}})];
        let start = [user("hi")];
        let r = request(&m, &start, &tools, &s);
        let reply = read(&mut messages::Read::default(), &r, &[
            json!({"type": "message_start", "message": {"usage": {"input_tokens": 10, "cache_read_input_tokens": 100, "cache_creation_input_tokens": 5, "output_tokens": 1}}}),
            json!({"type": "content_block_start", "index": 0, "content_block": {"type": "thinking", "thinking": "", "signature": ""}}),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "thinking_delta", "thinking": "Let me "}}),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "thinking_delta", "thinking": "look."}}),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "signature_delta", "signature": "SIG"}}),
            json!({"type": "content_block_stop", "index": 0}),
            json!({"type": "content_block_start", "index": 1, "content_block": {"type": "text", "text": ""}}),
            json!({"type": "content_block_delta", "index": 1, "delta": {"type": "text_delta", "text": "Looking."}}),
            json!({"type": "content_block_start", "index": 2, "content_block": {"type": "tool_use", "id": "toolu_1", "name": "read", "input": {}}}),
            json!({"type": "content_block_delta", "index": 2, "delta": {"type": "input_json_delta", "partial_json": "{\"path\":"}}),
            json!({"type": "content_block_delta", "index": 2, "delta": {"type": "input_json_delta", "partial_json": "\"a\"}"}}),
            json!({"type": "message_delta", "delta": {"stop_reason": "tool_use"}, "usage": {"output_tokens": 42}}),
            json!({"type": "message_stop"}),
        ]);
        assert_eq!((reply.reasoning.as_str(), reply.text.as_str(), reply.finish.as_str()), ("Let me look.", "Looking.", "tool_calls"));
        assert_eq!(reply.calls, [ToolCall { id: "toolu_1".into(), name: "read".into(), args: r#"{"path":"a"}"#.into() }]);
        assert_eq!((reply.usage.input, reply.usage.cached, reply.usage.written, reply.usage.output), (115, 100, 5, 42));
        let native = reply.native.unwrap();
        assert_eq!(native.data, json!([{"type": "thinking", "thinking": "Let me look.", "signature": "SIG"}, {"type": "text", "text": "Looking."}, {"type": "tool_use", "id": "toolu_1", "name": "read", "input": {"path": "a"}}]));

        let all = [user("hi"), Entry::Assistant { id: "a".into(), ts: 0, reasoning: reply.reasoning, text: reply.text, calls: reply.calls, usage: reply.usage, stopped: false, think_ms: 0, native: Some(native.clone()) }, result("toolu_1", false), user("and")];
        let b = messages::body(&request(&m, &all, &tools, &s), "anthropic", &Quirks::new());
        assert_eq!(b["messages"][1]["content"], native.data);
        assert_eq!(b["messages"][2]["content"][0], json!({"type": "tool_result", "tool_use_id": "toolu_1", "content": [{"type": "text", "text": "found"}], "is_error": true}));
        assert_eq!(b["messages"][3]["content"][0]["text"], "and");
        // "max" isn't offered by this model, so it gets the strongest it has.
        assert_eq!(b["output_config"]["effort"], "high");
        assert_eq!(b["tools"][0]["input_schema"], json!({"type": "object"}));
        // Signed thoughts of one service mean nothing to another.
        let other = messages::body(&request(&model("minimax:m4", Api::Messages), &all, &tools, &s), "minimax", &Quirks::new());
        assert_eq!(other["messages"][1]["content"], json!([{"type": "text", "text": "Looking."}, {"type": "tool_use", "id": "toolu_1", "name": "read", "input": {"path": "a"}}]));
        assert!(other["fallbacks"].is_null());
    }

    #[test]
    fn a_cut_answer_leaves_no_open_call() {
        let (m, s) = (model("anthropic:x", Api::Messages), crate::Settings::default());
        let reply = read(&mut messages::Read::default(), &request(&m, &[], &[], &s), &[
            json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": "So"}}),
            json!({"type": "content_block_start", "index": 1, "content_block": {"type": "tool_use", "id": "t", "name": "write", "input": {}}}),
            json!({"type": "content_block_delta", "index": 1, "delta": {"type": "input_json_delta", "partial_json": "{\"content\":\"half"}}),
            json!({"type": "message_delta", "delta": {"stop_reason": "max_tokens"}, "usage": {}}),
        ]);
        assert_eq!((reply.calls.len(), reply.finish.as_str(), reply.text.as_str()), (0, "length", "So"));
        assert_eq!(reply.native.unwrap().data, json!([{"type": "text", "text": "So"}]));
    }

    #[test]
    fn openai_gets_its_items_back() {
        let (m, s) = (model("openai:gpt", Api::Responses), crate::Settings::default());
        let tools = [json!({"type": "function", "function": {"name": "read", "description": "Reads", "parameters": {"type": "object"}}})];
        let think = json!({"type": "reasoning", "id": "rs_1", "summary": [{"type": "summary_text", "text": "Hm."}], "encrypted_content": "XYZ"});
        let call = json!({"type": "function_call", "id": "fc_1", "call_id": "call_1", "name": "read", "arguments": "{\"path\":\"a\"}", "status": "completed"});
        let reply = read(&mut responses::Read::default(), &request(&m, &[], &tools, &s), &[
            json!({"type": "response.reasoning_summary_text.delta", "delta": "Hm."}),
            json!({"type": "response.output_item.done", "output_index": 0, "item": think}),
            json!({"type": "response.output_item.added", "output_index": 1, "item": {"type": "function_call", "call_id": "call_1", "name": "read", "arguments": ""}}),
            json!({"type": "response.function_call_arguments.delta", "output_index": 1, "delta": "{\"path\":\"a\"}"}),
            json!({"type": "response.output_item.done", "output_index": 1, "item": call}),
            json!({"type": "response.completed", "response": {"usage": {"input_tokens": 50, "input_tokens_details": {"cached_tokens": 30}, "output_tokens": 9}}}),
        ]);
        assert_eq!((reply.reasoning.as_str(), reply.finish.as_str(), reply.calls[0].args.as_str()), ("Hm.", "tool_calls", "{\"path\":\"a\"}"));
        assert_eq!((reply.usage.input, reply.usage.cached, reply.usage.output), (50, 30, 9));
        let all = [user("hi"), answer("", &["call_1"], reply.native), result("call_1", true)];
        let b = responses::body(&request(&m, &all, &tools, &s), "openai", &Quirks::new());
        assert_eq!(b["input"], json!([{"role": "user", "content": [{"type": "input_text", "text": "hi"}]}, think, call, {"type": "function_call_output", "call_id": "call_1", "output": "found"}]));
        assert_eq!((b["tools"][0]["name"].as_str(), b["store"].as_bool()), (Some("read"), Some(false)));
        // Another model of the same service can't read those thoughts.
        let b = responses::body(&request(&model("openai:other", Api::Responses), &all, &tools, &s), "openai", &Quirks::new());
        assert_eq!(b["input"][1], json!({"type": "function_call", "call_id": "call_1", "name": "read", "arguments": "{\"path\":\"a\"}"}));
    }

    #[test]
    fn gemini_gets_its_signatures_back() {
        let (m, s) = (model("google:gemini", Api::Chat), crate::Settings::default());
        let sign = json!({"google": {"thought_signature": "S"}});
        let reply = read(&mut chat::Read::default(), &request(&m, &[], &[], &s), &[
            json!({"choices": [{"delta": {"tool_calls": [{"index": 0, "id": "f:1/x", "extra_content": sign, "function": {"name": "read", "arguments": "{}"}}]}, "finish_reason": "tool_calls"}]}),
        ]);
        let all = [user("hi"), answer("", &["f:1/x"], reply.native), result("f:1/x", true)];
        let b = chat::body(&request(&m, &all, &[], &s), "google", &Quirks::new());
        assert_eq!(b["messages"][2]["tool_calls"][0]["extra_content"], sign);
        assert!(b["messages"][2]["reasoning_content"].is_null());
        // The name is made safe, in the call and in its answer.
        let id = b["messages"][2]["tool_calls"][0]["id"].as_str().unwrap();
        assert!(id.starts_with("call_") && b["messages"][3]["tool_call_id"] == id);
        assert_eq!(call_id("f:1/x", "mistral").len(), 9);
    }

    #[test]
    fn thoughts_in_tags_are_thoughts() {
        let (m, s) = (model("ollama:qwen", Api::Chat), crate::Settings::default());
        let part = |t: &str| json!({"choices": [{"delta": {"content": t}}]});
        let reply = read(&mut chat::Read::default(), &request(&m, &[], &[], &s), &[part("<th"), part("ink>I wonder"), part(" a < b</thi"), part("nk>\n\nYes, <b>"), part("done</b>.")]);
        assert_eq!((reply.reasoning.as_str(), reply.text.as_str()), ("I wonder a < b", "Yes, <b>done</b>."));
        let reply = read(&mut chat::Read::default(), &request(&m, &[], &[], &s), &[part("<"), part("p>")]);
        assert_eq!(reply.text, "<p>");
        let reply = read(&mut chat::Read::default(), &request(&m, &[], &[], &s), &[part("<")]);
        assert_eq!(reply.text, "<");
    }

    #[test]
    fn a_refused_field_is_left_out() {
        let (m, s) = (model("groq:x", Api::Chat), crate::Settings::default());
        let e = [user("hi")];
        let b = chat::body(&request(&m, &e, &[], &s), "groq", &Quirks::from(["reasoning_effort".to_string(), "max_tokens".into(), "stream_options".into()]));
        assert!(b["reasoning_effort"].is_null() && b["max_tokens"].is_null() && b["stream_options"].is_null() && b["max_completion_tokens"] == 64_000);
    }

    #[test]
    fn a_pro_receipt_rides_along_and_other_streams_have_none() {
        let (m, s) = (model("ghostpro:deepseek/deepseek-v4.1-flash-1214", Api::Chat), crate::Settings::default());
        let r = request(&m, &[], &[], &s);
        let reply = read(
            &mut chat::Read::default(),
            &r,
            &[
                json!({"id": "x", "choices": [{"delta": {"content": "Hi"}}]}),
                json!({"choices": [], "usage": {"prompt_tokens": 10, "completion_tokens": 2, "cost_usd": 0.00042}}),
                json!({"ghost_usage": {"cost_usd": 0.00042, "used_period_usd": 1.5, "used_week_usd": 1.2, "used_5h_usd": 0.3, "remaining_usd": 28.5}}),
                json!({"choices": [{"delta": {}, "finish_reason": "stop"}]}),
            ],
        );
        assert_eq!(reply.text, "Hi");
        let receipt = reply.pro.clone().unwrap();
        assert_eq!((receipt.cost_usd, receipt.used_period_usd, receipt.used_week_usd, receipt.used_5h_usd, receipt.remaining_usd), (0.00042, 1.5, 1.2, 0.3, 28.5));
        assert_eq!(reply.billed, Some(0.00042));
        // An ordinary stream carries no receipt and costs the estimated price as before.
        let plain = read(&mut chat::Read::default(), &r, &[json!({"choices": [{"delta": {"content": "Hi"}, "finish_reason": "stop"}]})]);
        assert!(plain.pro.is_none());
        assert_eq!(plain.billed, None);
    }
}
