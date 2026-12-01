//! S-08 Provider Stream Fixtures Replay, Split-Chunk Determinism, Unmappable-Event Erroring,
//! and Deterministic Fuzz Tests (`M0-08`, `AC-004-03`, `AC-004-07`, `AC-004-08`, `AC-004-09`, `S-08`).

use axion_providers::anthropic::parse_anthropic_frame;
use axion_providers::gemini::parse_gemini_frame;
use axion_providers::ir::{CanonicalStreamEvent, UsageMetrics};
use axion_providers::openai_chat::parse_openai_chat_frame;
use axion_providers::openai_responses::parse_openai_responses_frame;
use axion_providers::sse::SseParser;
use std::path::PathBuf;

fn fixture_bytes(name: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let manifest_dir =
        PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".to_string()));
    let path = manifest_dir
        .join("../..")
        .join("tests/fixtures/providers")
        .join(name);
    Ok(std::fs::read(path)?)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct NormalizedReplay {
    response_id: Option<String>,
    reasoning: String,
    signature: Option<String>,
    text: String,
    tool_calls: Vec<(usize, String, String, String)>,
    usage: UsageMetrics,
    stop_reason: String,
}

fn replay_openai_chat(
    raw: &[u8],
    chunk_size: usize,
) -> Result<NormalizedReplay, Box<dyn std::error::Error>> {
    let mut parser = SseParser::default();
    let mut stop_reason = String::from("stop");
    let mut events = Vec::new();
    let mut saw_done = false;

    for chunk in raw.chunks(chunk_size) {
        for frame in parser.push_chunk(chunk) {
            if frame.data.trim() == "[DONE]" {
                saw_done = true;
                break;
            }
            events.extend(parse_openai_chat_frame(&frame.data, &mut stop_reason)?);
        }
        if saw_done {
            break;
        }
    }
    if !saw_done
        && let Some(frame) = parser.finish()
        && frame.data.trim() != "[DONE]"
    {
        events.extend(parse_openai_chat_frame(&frame.data, &mut stop_reason)?);
    }
    Ok(fold_events(events, stop_reason))
}

fn replay_openai_responses(
    raw: &[u8],
    chunk_size: usize,
) -> Result<NormalizedReplay, Box<dyn std::error::Error>> {
    let mut parser = SseParser::default();
    let mut stop_reason = String::from("completed");
    let mut events = Vec::new();

    for chunk in raw.chunks(chunk_size) {
        for frame in parser.push_chunk(chunk) {
            events.extend(parse_openai_responses_frame(
                frame.event.as_deref(),
                &frame.data,
                &mut stop_reason,
            )?);
        }
    }
    if let Some(frame) = parser.finish() {
        events.extend(parse_openai_responses_frame(
            frame.event.as_deref(),
            &frame.data,
            &mut stop_reason,
        )?);
    }
    Ok(fold_events(events, stop_reason))
}

fn replay_anthropic(
    raw: &[u8],
    chunk_size: usize,
) -> Result<NormalizedReplay, Box<dyn std::error::Error>> {
    let mut parser = SseParser::default();
    let mut usage = UsageMetrics::default();
    let mut stop_reason = String::from("end_turn");
    let mut events = Vec::new();

    for chunk in raw.chunks(chunk_size) {
        for frame in parser.push_chunk(chunk) {
            events.extend(parse_anthropic_frame(
                frame.event.as_deref(),
                &frame.data,
                &mut usage,
                &mut stop_reason,
            )?);
        }
    }
    if let Some(frame) = parser.finish() {
        events.extend(parse_anthropic_frame(
            frame.event.as_deref(),
            &frame.data,
            &mut usage,
            &mut stop_reason,
        )?);
    }
    events.push(CanonicalStreamEvent::Usage(usage));
    Ok(fold_events(events, stop_reason))
}

fn replay_gemini(
    raw: &[u8],
    chunk_size: usize,
) -> Result<NormalizedReplay, Box<dyn std::error::Error>> {
    let mut parser = SseParser::default();
    let mut tool_idx = 0usize;
    let mut stop_reason = String::from("STOP");
    let mut events = Vec::new();

    for chunk in raw.chunks(chunk_size) {
        for frame in parser.push_chunk(chunk) {
            events.extend(parse_gemini_frame(
                &frame.data,
                &mut tool_idx,
                &mut stop_reason,
            )?);
        }
    }
    if let Some(frame) = parser.finish() {
        events.extend(parse_gemini_frame(
            &frame.data,
            &mut tool_idx,
            &mut stop_reason,
        )?);
    }
    Ok(fold_events(events, stop_reason))
}

fn fold_events(events: Vec<CanonicalStreamEvent>, stop_reason: String) -> NormalizedReplay {
    let mut response_id = None;
    let mut reasoning = String::new();
    let mut signature = None;
    let mut text = String::new();
    let mut tool_calls: Vec<(usize, String, String, String)> = Vec::new();
    let mut usage = UsageMetrics::default();

    for ev in events {
        match ev {
            CanonicalStreamEvent::ResponseId(id) => response_id = Some(id),
            CanonicalStreamEvent::ReasoningDelta(r) => reasoning.push_str(&r),
            CanonicalStreamEvent::ThinkingSignature(s) => signature = Some(s),
            CanonicalStreamEvent::TextDelta(t) => text.push_str(&t),
            CanonicalStreamEvent::ToolCallStart {
                index,
                tool_call_id,
                tool_name,
            } => tool_calls.push((index, tool_call_id, tool_name, String::new())),
            CanonicalStreamEvent::ToolCallArgsDelta {
                index,
                arguments_delta,
            } => {
                if let Some(entry) = tool_calls.iter_mut().find(|c| c.0 == index) {
                    entry.3.push_str(&arguments_delta);
                }
            }
            CanonicalStreamEvent::Usage(u) => usage = u,
            CanonicalStreamEvent::Completed { .. } => {}
        }
    }

    NormalizedReplay {
        response_id,
        reasoning,
        signature,
        text,
        tool_calls,
        usage,
        stop_reason,
    }
}

#[test]
fn tst_004_03_stream_parsers_normalize_all_four_wire_protocols()
-> Result<(), Box<dyn std::error::Error>> {
    let chat = replay_openai_chat(&fixture_bytes("openai_chat_completions.sse")?, 4096)?;
    assert_eq!(chat.response_id.as_deref(), Some("chatcmpl-s08-001"));
    assert_eq!(chat.reasoning, "Inspecting repository graph...");
    assert_eq!(chat.text, "Halo AXION — 日本語テスト OK.");
    assert_eq!(
        chat.tool_calls,
        vec![(
            0,
            "call_s08_1".to_string(),
            "read_file".to_string(),
            "{\"path\":\"Cargo.toml\"}".to_string()
        )]
    );
    assert_eq!(chat.usage.input_tokens, 210);
    assert_eq!(chat.usage.output_tokens, 64);
    assert_eq!(chat.usage.cache_read_tokens, 128);
    assert_eq!(chat.usage.reasoning_tokens, 18);
    assert_eq!(chat.stop_reason, "tool_calls");

    let resp = replay_openai_responses(&fixture_bytes("openai_responses.sse")?, 4096)?;
    assert_eq!(resp.response_id.as_deref(), Some("resp_s08_001"));
    assert_eq!(resp.reasoning, "Checking adapter contracts...");
    assert_eq!(resp.text, "Responses API verified — 安全.");
    assert_eq!(
        resp.tool_calls,
        vec![(
            1,
            "fc_s08_1".to_string(),
            "run_check".to_string(),
            "{\"suite\":\"s08\"}".to_string()
        )]
    );
    assert_eq!(resp.usage.input_tokens, 150);
    assert_eq!(resp.usage.output_tokens, 42);
    assert_eq!(resp.usage.cache_read_tokens, 64);
    assert_eq!(resp.usage.reasoning_tokens, 16);
    assert_eq!(resp.stop_reason, "completed");

    let ant = replay_anthropic(&fixture_bytes("anthropic_messages.sse")?, 4096)?;
    assert_eq!(ant.response_id.as_deref(), Some("msg_s08_001"));
    assert_eq!(ant.reasoning, "Verifying S-08 invariants...");
    assert_eq!(ant.signature.as_deref(), Some("sig_s08_verified"));
    assert_eq!(ant.text, "Anthropic stream — 完了.");
    assert_eq!(
        ant.tool_calls,
        vec![(
            2,
            "toolu_s08_1".to_string(),
            "inspect_diff".to_string(),
            "{\"file\":\"sse.rs\"}".to_string()
        )]
    );
    assert_eq!(ant.usage.input_tokens, 320);
    assert_eq!(ant.usage.output_tokens, 95);
    assert_eq!(ant.usage.cache_read_tokens, 200);
    assert_eq!(ant.usage.cache_creation_tokens, 40);
    assert_eq!(ant.stop_reason, "tool_use");

    let gem = replay_gemini(&fixture_bytes("gemini_native.sse")?, 4096)?;
    assert_eq!(gem.reasoning, "Reasoning over schema...");
    assert_eq!(gem.signature.as_deref(), Some("gem_sig_01"));
    assert_eq!(gem.text, "Gemini native — 準備完了.");
    assert_eq!(
        gem.tool_calls,
        vec![(
            0,
            "gemini_call_0".to_string(),
            "verify_spec".to_string(),
            "{\"id\":\"S-08\"}".to_string()
        )]
    );
    assert_eq!(gem.usage.input_tokens, 180);
    assert_eq!(gem.usage.output_tokens, 52);
    assert_eq!(gem.usage.reasoning_tokens, 21);
    assert_eq!(gem.usage.cache_read_tokens, 90);
    assert_eq!(gem.stop_reason, "STOP");
    Ok(())
}

#[test]
fn tst_004_07_recorded_fixtures_replay_identically_under_arbitrary_chunk_splits()
-> Result<(), Box<dyn std::error::Error>> {
    // 1-byte chunks split every single multi-byte UTF-8 character and CRLF across TCP boundaries!
    let split_sizes = [1usize, 2, 3, 7, 19, 64, 4096];

    let chat_raw = fixture_bytes("openai_chat_completions.sse")?;
    let chat_ref = replay_openai_chat(&chat_raw, chat_raw.len())?;
    for sz in split_sizes {
        assert_eq!(
            replay_openai_chat(&chat_raw, sz)?,
            chat_ref,
            "openai_chat drifted at chunk size {sz}"
        );
    }

    let resp_raw = fixture_bytes("openai_responses.sse")?;
    let resp_ref = replay_openai_responses(&resp_raw, resp_raw.len())?;
    for sz in split_sizes {
        assert_eq!(
            replay_openai_responses(&resp_raw, sz)?,
            resp_ref,
            "openai_responses drifted at chunk size {sz}"
        );
    }

    let ant_raw = fixture_bytes("anthropic_messages.sse")?;
    let ant_ref = replay_anthropic(&ant_raw, ant_raw.len())?;
    for sz in split_sizes {
        assert_eq!(
            replay_anthropic(&ant_raw, sz)?,
            ant_ref,
            "anthropic drifted at chunk size {sz}"
        );
    }

    let gem_raw = fixture_bytes("gemini_native.sse")?;
    let gem_ref = replay_gemini(&gem_raw, gem_raw.len())?;
    for sz in split_sizes {
        assert_eq!(
            replay_gemini(&gem_raw, sz)?,
            gem_ref,
            "gemini drifted at chunk size {sz}"
        );
    }

    // Verify CRLF line endings normalize identically to LF (normalize first in case checkout used CRLF).
    let ant_lf = String::from_utf8(ant_raw)?.replace("\r\n", "\n");
    let ant_crlf = ant_lf.replace('\n', "\r\n");
    assert_eq!(replay_anthropic(ant_lf.as_bytes(), 3)?, ant_ref);
    assert_eq!(replay_anthropic(ant_crlf.as_bytes(), 3)?, ant_ref);
    Ok(())
}

#[test]
fn tst_004_09_unmappable_and_malformed_events_surface_raw_payload_errors()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. Malformed JSON surfaces raw payload on all 4 adapters.
    let broken_json = "{\"truncated\": [1, 2";
    let mut stop = String::new();
    let mut usage = UsageMetrics::default();
    let mut tool_idx = 0usize;

    let e1 = parse_openai_chat_frame(broken_json, &mut stop)
        .err()
        .ok_or("openai_chat accepted broken JSON")?;
    assert_eq!(e1.code(), "AXION_ERR_GW_PROTOCOL_MISMATCH");
    assert!(e1.to_string().contains(broken_json));

    let e2 =
        parse_openai_responses_frame(Some("response.output_text.delta"), broken_json, &mut stop)
            .err()
            .ok_or("openai_responses accepted broken JSON")?;
    assert_eq!(e2.code(), "AXION_ERR_GW_PROTOCOL_MISMATCH");
    assert!(e2.to_string().contains(broken_json));

    let e3 = parse_anthropic_frame(
        Some("content_block_delta"),
        broken_json,
        &mut usage,
        &mut stop,
    )
    .err()
    .ok_or("anthropic accepted broken JSON")?;
    assert_eq!(e3.code(), "AXION_ERR_GW_PROTOCOL_MISMATCH");
    assert!(e3.to_string().contains(broken_json));

    let e4 = parse_gemini_frame(broken_json, &mut tool_idx, &mut stop)
        .err()
        .ok_or("gemini accepted broken JSON")?;
    assert_eq!(e4.code(), "AXION_ERR_GW_PROTOCOL_MISMATCH");
    assert!(e4.to_string().contains(broken_json));

    // 2. Unknown / unmappable events surface ProtocolMismatch with exact raw payload.
    let unknown_chat = "{\"unexpected_vendor_field\":true}";
    let u1 = parse_openai_chat_frame(unknown_chat, &mut stop)
        .err()
        .ok_or("openai_chat silently ignored unmappable frame")?;
    assert!(u1.to_string().contains(unknown_chat));

    let unknown_resp = "{\"type\":\"response.experimental_future_event\",\"payload\":42}";
    let u2 = parse_openai_responses_frame(None, unknown_resp, &mut stop)
        .err()
        .ok_or("openai_responses silently ignored unmappable event")?;
    assert!(u2.to_string().contains(unknown_resp));

    let unknown_ant = "{\"type\":\"mystery_anthropic_event\",\"x\":1}";
    let u3 = parse_anthropic_frame(None, unknown_ant, &mut usage, &mut stop)
        .err()
        .ok_or("anthropic silently ignored unmappable event")?;
    assert!(u3.to_string().contains(unknown_ant));

    let unknown_gem = "{\"unrecognizedGeminiEnvelope\":123}";
    let u4 = parse_gemini_frame(unknown_gem, &mut tool_idx, &mut stop)
        .err()
        .ok_or("gemini silently ignored unmappable frame")?;
    assert!(u4.to_string().contains(unknown_gem));

    // 3. Inline provider error objects surface error with raw payload (never dropped).
    let err_payload =
        "{\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"busy\"}}";
    assert!(parse_openai_chat_frame(err_payload, &mut stop).is_err());
    assert!(parse_openai_responses_frame(Some("error"), err_payload, &mut stop).is_err());
    assert!(parse_anthropic_frame(Some("error"), err_payload, &mut usage, &mut stop).is_err());
    assert!(parse_gemini_frame(err_payload, &mut tool_idx, &mut stop).is_err());
    Ok(())
}

struct XorShift64(u64);

impl XorShift64 {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn fill_bytes(&mut self, buf: &mut [u8]) {
        for b in buf.iter_mut() {
            *b = (self.next_u64() & 0xFF) as u8;
        }
    }
}

#[test]
fn tst_004_08_fuzz_sse_and_all_four_wire_parsers_zero_panics()
-> Result<(), Box<dyn std::error::Error>> {
    let seeds: Vec<Vec<u8>> = vec![
        fixture_bytes("openai_chat_completions.sse")?,
        fixture_bytes("openai_responses.sse")?,
        fixture_bytes("anthropic_messages.sse")?,
        fixture_bytes("gemini_native.sse")?,
        b"data: {}\n\n".to_vec(),
        b"event: \xFF\xFE\ndata: \x00\x80\xFF\r\n\r\n".to_vec(),
        b"data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":18446744073709551615}]}}]}\n\n"
            .to_vec(),
        b"data: {\"usage\":{\"prompt_tokens\":9999999999999999999}}\n\n".to_vec(),
    ];

    let mut rng = XorShift64(0xA105_5080_DEAD_BEEF);
    let iterations = 3_000usize; // 3,000 inputs * 4 parsers = 12,000 parser evaluations
    let mut frames_processed = 0usize;

    for i in 0..iterations {
        let mut input = if i % 3 == 0 {
            let len = usize::try_from(rng.next_u64() % 256).unwrap_or(64);
            let mut raw = vec![0u8; len];
            rng.fill_bytes(&mut raw);
            raw
        } else {
            let mut mutated = seeds[i % seeds.len()].clone();
            if !mutated.is_empty() {
                let flips = usize::try_from((rng.next_u64() % 6) + 1).unwrap_or(1);
                for _ in 0..flips {
                    let pos = usize::try_from(rng.next_u64()).unwrap_or(0) % mutated.len();
                    mutated[pos] ^= ((rng.next_u64() & 0xFF) as u8).max(1);
                }
                if rng.next_u64().is_multiple_of(4) {
                    let cut = usize::try_from(rng.next_u64()).unwrap_or(0) % (mutated.len() + 1);
                    mutated.truncate(cut);
                }
            }
            mutated
        };

        // Occasionally inject random newline/SSE markers to hit framing edge cases.
        if i % 5 == 0 {
            input.splice(0..0, b"event: fuzz\ndata: ".iter().copied());
            input.extend_from_slice(b"\n\n");
        }

        let chunk_sz = usize::try_from((rng.next_u64() % 17) + 1).unwrap_or(1);
        let mut sse = SseParser::default();
        let mut frames = Vec::new();
        for c in input.chunks(chunk_sz) {
            frames.extend(sse.push_chunk(c));
        }
        if let Some(tail) = sse.finish() {
            frames.push(tail);
        }

        let mut stop = String::new();
        let mut usage = UsageMetrics::default();
        let mut tool_idx = 0usize;

        for frame in &frames {
            frames_processed += 1;
            let _ = parse_openai_chat_frame(&frame.data, &mut stop);
            let _ = parse_openai_responses_frame(frame.event.as_deref(), &frame.data, &mut stop);
            let _ =
                parse_anthropic_frame(frame.event.as_deref(), &frame.data, &mut usage, &mut stop);
            let _ = parse_gemini_frame(&frame.data, &mut tool_idx, &mut stop);
        }
    }

    println!(
        "TST-004-08 S-08 fuzz report: iterations={iterations} parser_evals={} frames_processed={frames_processed} panics=0",
        iterations * 4
    );
    assert!(frames_processed > 500);
    Ok(())
}
