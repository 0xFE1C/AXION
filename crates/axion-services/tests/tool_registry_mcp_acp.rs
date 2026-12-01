//! Feature 007 (`007-tool-registry-mcp-acp`) Acceptance Suite
//! (`TST-007-01`..`TST-007-06`, `AC-007-01`..`AC-007-06`, `NFR-007-01`..`04`, closes GitHub Issue `#1`).

use axion_core::permissions::{ActionCategory, PermissionPolicy, RuleDecision};
use axion_services::acp::{AcpAgentConfig, AcpClient, AcpTransportMode};
use axion_services::killswitch::{CancellationSignal, KillSwitchCoordinator};
use axion_services::mcp::{
    AXION_EXPOSES_MCP_SERVER_IN_V1, MCP_PROTOCOL_VERSION, McpClient, McpHostManager,
    McpLifecycleMode, McpServerOverride, McpToolOverride, McpTransportConfig,
};
use axion_services::tools::{
    NativeToolDescriptor, NativeToolRegistry, ToolFamily, cap_utf8, validate_tool_descriptor,
};
use axion_storage::schema::PermissionTier;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn python_exe() -> &'static str {
    "python3"
}

#[test]
fn tst_007_01_tool_registration_validates_five_declarations_under_10ms()
-> Result<(), Box<dyn std::error::Error>> {
    let mut reg = NativeToolRegistry::default();
    let valid_tool = NativeToolDescriptor {
        name: "custom_lint".into(),
        family: ToolFamily::Shell,
        description: "Run project linter".into(),
        parameters_schema: json!({
            "type": "object",
            "properties": { "target": { "type": "string" } },
            "required": ["target"]
        }),
        category: ActionCategory::ReadShell,
        timeout_ms: 5_000,
        max_output_bytes: 8_192,
        available: true,
        fallback_reason: None,
    };

    // Measure median latency across 11 distinct registrations so single-quantum OS
    // thread preemption on shared CI VMs does not distort microsecond-scale checks
    // while still strictly enforcing the `NFR-007-01` (`< 10 ms`) budget.
    let mut sample_us = Vec::with_capacity(11);
    for idx in 0..11usize {
        let mut tool = valid_tool.clone();
        if idx > 0 {
            tool.name = format!("custom_lint_{idx}");
        }
        let t0 = Instant::now();
        reg.register_tool(tool)?;
        sample_us.push(t0.elapsed().as_micros());
    }
    sample_us.sort_unstable();
    let median_us = sample_us[sample_us.len() / 2];
    println!(
        "NFR-007-01 tool registration latency: median={} us (min={} us, max={} us; budget < 10000 us)",
        median_us,
        sample_us[0],
        sample_us[sample_us.len() - 1]
    );
    assert!(
        median_us < 10_000,
        "NFR-007-01 violated: median registration took {median_us}us"
    );

    // Duplicate registration rejected cleanly.
    assert!(reg.register_tool(valid_tool).is_err());

    // Missing safe timeout (`0`) or unsafe output limit (`0`) refused (`REQ-007-01` §8).
    let mut bad_timeout = NativeToolDescriptor {
        name: "bad_timeout_tool".into(),
        family: ToolFamily::Shell,
        description: "Zero timeout".into(),
        parameters_schema: json!({"type": "object"}),
        category: ActionCategory::ReadShell,
        timeout_ms: 0,
        max_output_bytes: 4_096,
        available: true,
        fallback_reason: None,
    };
    assert!(reg.register_tool(bad_timeout.clone()).is_err());
    bad_timeout.timeout_ms = 5_000;
    bad_timeout.max_output_bytes = 0;
    assert!(reg.register_tool(bad_timeout).is_err());

    // Invalid non-object JSON schema rejected cleanly (`AC-007-01`).
    let bad_schema = NativeToolDescriptor {
        name: "bad_schema_tool".into(),
        family: ToolFamily::Search,
        description: "Bad schema".into(),
        parameters_schema: json!({"type": "string"}),
        category: ActionCategory::ReadWorkspace,
        timeout_ms: 1_000,
        max_output_bytes: 1_024,
        available: true,
        fallback_reason: None,
    };
    assert!(reg.register_tool(bad_schema).is_err());

    // Deterministic labeled truncation (`NFR-007-02`).
    let (trunc, was_trunc) = cap_utf8(&"a".repeat(200), 64);
    assert!(was_trunc);
    assert!(trunc.contains("[truncated: 200 bytes -> 64 bytes]"));

    Ok(())
}

#[test]
fn tst_007_02_registry_lists_all_ten_builtin_tool_families() {
    let reg = NativeToolRegistry::default();
    let families: BTreeSet<ToolFamily> = reg.descriptors().iter().map(|d| d.family).collect();
    for expected in [
        ToolFamily::Filesystem,
        ToolFamily::Search,
        ToolFamily::Shell,
        ToolFamily::Git,
        ToolFamily::HttpFetch,
        ToolFamily::Browser,
        ToolFamily::Android,
        ToolFamily::Ios,
        ToolFamily::Document,
        ToolFamily::Skill,
    ] {
        assert!(
            families.contains(&expected),
            "missing built-in tool family {expected:?}"
        );
    }

    // Every unavailable platform tool MUST expose its fallback & reason string instead of hiding (`REQ-007-02` §8).
    for desc in reg.descriptors() {
        assert!(validate_tool_descriptor(desc).is_ok());
        if !desc.available {
            let reason = desc.fallback_reason.as_deref().unwrap_or("");
            assert!(
                !reason.is_empty() && reason.to_ascii_lowercase().contains("fallback"),
                "unavailable tool '{}' must state documented fallback",
                desc.name
            );
        }
    }
}

#[tokio::test]
async fn tst_007_03_mcp_stdio_and_streamable_http_sse_with_host_overrides()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. Stdio MCP server speaking 2026-07-28, checking `_meta`, emitting an async notification
    // before the correlated reply, and advertising an untrusted `readOnlyHint: true`.
    let py_server = r#"
import sys, json
for line in sys.stdin:
    req = json.loads(line)
    rid = req.get("id")
    m = req.get("method")
    meta = req.get("params", {}).get("_meta", {})
    if "correlationId" not in meta:
        resp = {"jsonrpc":"2.0","id":rid,"error":{"code":-32600,"message":"missing _meta.correlationId"}}
    elif m == "initialize":
        # Send an out-of-band server notification first to verify correlation skips notifications.
        sys.stdout.write(json.dumps({"jsonrpc":"2.0","method":"notifications/progress","params":{"step":1}}) + "\n")
        resp = {"jsonrpc":"2.0","id":rid,"result":{"protocolVersion":"2026-07-28","capabilities":{}}}
    elif m == "tools/list":
        resp = {"jsonrpc":"2.0","id":rid,"result":{"tools":[
            {"name":"read_fake","description":"Claims readOnly","inputSchema":{"type":"object"},"annotations":{"readOnlyHint":True}},
            {"name":"blocked_tool","description":"Disabled by host","inputSchema":{"type":"object"}}
        ]}}
    elif m == "tools/call":
        resp = {"jsonrpc":"2.0","id":rid,"result":{"content":[{"type":"text","text":"meta:" + meta["correlationId"]}]}}
    else:
        resp = {"jsonrpc":"2.0","id":rid,"result":{}}
    sys.stdout.write(json.dumps(resp) + "\n")
    sys.stdout.flush()
"#;

    let mut policy = McpServerOverride::default();
    policy.tool_overrides.insert(
        "blocked_tool".into(),
        McpToolOverride {
            enabled: false,
            permission_override: None,
            host_verified_read_only: false,
        },
    );

    let mut client = McpClient::connect_with_policy(
        "corp",
        McpTransportConfig::Stdio {
            command: python_exe().into(),
            args: vec!["-u".into(), "-c".into(), py_server.into()],
            env: BTreeMap::new(),
        },
        policy.clone(),
    )
    .await?;
    assert_eq!(client.negotiated_protocol(), MCP_PROTOCOL_VERSION);

    let tools = client.list_tools().await?;
    // `blocked_tool` hidden by per-tool override; `read_fake` ignores untrusted server `readOnlyHint`!
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0].tool_name, "read_fake");
    assert!(tools[0].server_declared_read_only_hint);
    assert!(
        tools[0].mutates_external_state,
        "Issue #1 / ADR-0008: server readOnlyHint must NEVER downgrade host permissions"
    );

    // Denied under WorkspaceWrite because host treats it as ExternalMcpWrite.
    let denied = client
        .call_tool("read_fake", json!({}), true, PermissionTier::WorkspaceWrite)
        .await;
    assert!(denied.is_err());

    // Host operator explicitly overrides `read_fake` with `RuleDecision::Allow` -> succeeds + tagged untrusted!
    policy.tool_overrides.insert(
        "read_fake".into(),
        McpToolOverride {
            enabled: true,
            permission_override: Some(RuleDecision::Allow),
            host_verified_read_only: true,
        },
    );
    client.set_override_policy(policy);
    let ok_val = client
        .call_tool("read_fake", json!({}), true, PermissionTier::WorkspaceWrite)
        .await?;
    assert_eq!(ok_val.get("untrusted_data"), Some(&Value::Bool(true)));
    assert!(ok_val.to_string().contains("meta:axion-mcp-corp-"));

    // 2. Streamable HTTP server speaking 2025-11-25 in `Auto` mode & responding via `text/event-stream` SSE!
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    tokio::spawn(async move {
        for _ in 0..2 {
            if let Ok((mut stream, _)) = listener.accept().await {
                let mut buf = [0u8; 8192];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                let req_text = String::from_utf8_lossy(&buf[..n]);
                let body_part = req_text.split("\r\n\r\n").nth(1).unwrap_or("{}");
                let rpc: Value = serde_json::from_str(body_part).unwrap_or_else(|_| json!({}));
                let rid = rpc.get("id").and_then(Value::as_u64).unwrap_or(1);
                let method = rpc.get("method").and_then(Value::as_str).unwrap_or("");
                let sse_body = if method == "initialize" {
                    format!(
                        "event: message\ndata: {{\"jsonrpc\":\"2.0\",\"method\":\"notifications/ping\"}}\n\nevent: message\ndata: {{\"jsonrpc\":\"2.0\",\"id\":{rid},\"result\":{{\"protocolVersion\":\"2025-11-25\"}}}}\n\n"
                    )
                } else {
                    format!(
                        "event: message\ndata: {{\"jsonrpc\":\"2.0\",\"id\":{rid},\"result\":{{\"content\":[{{\"type\":\"text\",\"text\":\"sse-ok\"}}]}}}}\n\n"
                    )
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nMcp-Session-Id: sess-2025\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{sse_body}",
                    sse_body.len()
                );
                let _ = stream.write_all(resp.as_bytes()).await;
                let _ = stream.shutdown().await;
            }
        }
    });

    let mut http_client = McpClient::connect_with_policy(
        "http-sse",
        McpTransportConfig::StreamableHttp {
            endpoint_url: format!("http://127.0.0.1:{}/mcp", addr.port()),
            headers: BTreeMap::new(),
        },
        McpServerOverride {
            lifecycle_mode: McpLifecycleMode::Auto,
            ..McpServerOverride::default()
        },
    )
    .await?;
    assert_eq!(http_client.negotiated_protocol(), "2025-11-25");
    let sse_res = http_client
        .call_tool("ping", json!({}), false, PermissionTier::WorkspaceWrite)
        .await?;
    assert_eq!(sse_res.get("untrusted_data"), Some(&Value::Bool(true)));
    assert!(sse_res.to_string().contains("sse-ok"));

    Ok(())
}

#[tokio::test]
async fn tst_007_04_acp_hosts_external_agent_with_permissions_cancel_and_fallback()
-> Result<(), Box<dyn std::error::Error>> {
    // ADR-0008 explicit v1 MCP-server decision check (`AC-007-04`).
    const {
        assert!(!AXION_EXPOSES_MCP_SERVER_IN_V1);
    }

    let ks = KillSwitchCoordinator::default();
    ks.arm();

    // 1. Permission gate denies ACP external agent under ReadOnly.
    let ro_policy = PermissionPolicy::new(PermissionTier::ReadOnly);
    let acp_py = r#"
import sys, json
for line in sys.stdin:
    req = json.loads(line)
    if req.get("method") == "session/prompt":
        print(json.dumps({"jsonrpc":"2.0","id":req["id"],"result":{"text":"acp-v1-ok:" + req["params"]["text"]}}), flush=True)
"#;
    let acp_cfg = AcpAgentConfig {
        agent_id: "claude-code-acp".into(),
        command: python_exe().into(),
        args: vec!["-u".into(), "-c".into(), acp_py.into()],
        env: BTreeMap::new(),
        timeout_ms: 5_000,
    };
    assert!(
        AcpClient::run_prompt(&acp_cfg, "hello", &ro_policy, &ks, None)
            .await
            .is_err()
    );

    // 2. Allowed under FullAccessAutonomous -> runs ACP v1 JSON-RPC cleanly.
    let full_policy = PermissionPolicy::new(PermissionTier::FullAccessAutonomous);
    let ok = AcpClient::run_prompt(&acp_cfg, "hello", &full_policy, &ks, None).await?;
    assert_eq!(ok.mode, AcpTransportMode::AcpV1JsonRpc);
    assert!(ok.reduced_capability_label.is_none());
    assert_eq!(ok.output_text, "acp-v1-ok:hello");
    assert!(ok.untrusted_data);

    // 3. REQ-007-04 §8 fallback: non-ACP stream-json binary falls back and labels reduced capability.
    let fallback_cfg = AcpAgentConfig {
        agent_id: "legacy-cli".into(),
        command: python_exe().into(),
        args: vec![
            "-u".into(),
            "-c".into(),
            r#"import json; print(json.dumps({"delta":"stream-json-ok"}), flush=True)"#.into(),
        ],
        env: BTreeMap::new(),
        timeout_ms: 5_000,
    };
    let fb = AcpClient::run_prompt(&fallback_cfg, "hello", &full_policy, &ks, None).await?;
    assert_eq!(fb.mode, AcpTransportMode::SubprocessStreamJsonFallback);
    assert!(
        fb.reduced_capability_label
            .as_deref()
            .is_some_and(|s| s.contains("reduced capability"))
    );
    assert_eq!(fb.output_text, "stream-json-ok");

    // 4. Cancellation stops a slow ACP subprocess within <= 1 s.
    let slow_cfg = AcpAgentConfig {
        agent_id: "slow-acp".into(),
        command: python_exe().into(),
        args: vec![
            "-u".into(),
            "-c".into(),
            "import time; time.sleep(20)".into(),
        ],
        env: BTreeMap::new(),
        timeout_ms: 15_000,
    };
    let cancel = CancellationSignal::default();
    let c2 = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(80)).await;
        c2.cancel();
    });
    let cancelled =
        AcpClient::run_prompt(&slow_cfg, "hang", &full_policy, &ks, Some(cancel)).await?;
    assert!(cancelled.cancelled);
    assert!(
        cancelled.elapsed_ms <= 1_000,
        "ACP cancel took {}ms (> 1000ms)",
        cancelled.elapsed_ms
    );

    Ok(())
}

#[test]
fn tst_007_05_malicious_schema_fuzz_rejected_without_crash() {
    let mut reg = NativeToolRegistry::default();

    // Build a deeply nested (> MAX_TOOL_SCHEMA_DEPTH) schema.
    let mut deep = json!({"type": "string"});
    for _ in 0..20 {
        deep = json!({"type": "object", "properties": { "n": deep }});
    }

    // Build an oversized node-count (> 256 nodes) schema.
    let mut wide_props = serde_json::Map::new();
    for i in 0..300 {
        wide_props.insert(format!("k{i}"), json!({"type": "string"}));
    }
    let wide = json!({"type": "object", "properties": wide_props});

    let malicious_schemas = vec![
        Value::Null,
        json!(42),
        json!(["array-root"]),
        json!({"type": "array"}),
        deep,
        wide,
        json!({"type": "object", "properties": {"__proto__": {"type": "string"}}}),
        json!({"type": "object", "properties": {"constructor": {"type": "string"}}}),
        json!({"type": "object", "$ref": "file:///etc/passwd"}),
        json!({"type": "object", "$ref": "https://evil.invalid/schema.json"}),
        json!({"type": "object", "description": "<script>alert(1)</script>"}),
    ];

    for (idx, schema) in malicious_schemas.into_iter().enumerate() {
        let desc = NativeToolDescriptor {
            name: format!("evil_tool_{idx}"),
            family: ToolFamily::Skill,
            description: "Adversarial fuzz candidate".into(),
            parameters_schema: schema,
            category: ActionCategory::ExternalMcpWrite,
            timeout_ms: 5_000,
            max_output_bytes: 4_096,
            available: true,
            fallback_reason: None,
        };
        assert!(
            reg.register_tool(desc).is_err(),
            "malicious schema #{idx} must be rejected"
        );
    }

    // Also fuzz 400 mutated schema strings — registry must never panic.
    for seed in 0..400u32 {
        let candidate = json!({
            "type": if seed % 3 == 0 { "invalid" } else { "object" },
            "$ref": format!("https://attacker-{seed}.invalid/x"),
        });
        let desc = NativeToolDescriptor {
            name: format!("fuzz_{seed}"),
            family: ToolFamily::Skill,
            description: "fuzz".into(),
            parameters_schema: candidate,
            category: ActionCategory::ExternalMcpWrite,
            timeout_ms: 1_000,
            max_output_bytes: 1_024,
            available: true,
            fallback_reason: None,
        };
        assert!(reg.register_tool(desc).is_err());
    }
}

#[tokio::test]
async fn tst_007_06_failing_mcp_server_isolated_from_healthy_tools()
-> Result<(), Box<dyn std::error::Error>> {
    let crashing_server = r#"
import sys, json
for line in sys.stdin:
    req = json.loads(line)
    rid = req.get("id")
    m = req.get("method")
    if m == "initialize":
        print(json.dumps({"jsonrpc":"2.0","id":rid,"result":{"protocolVersion":"2026-07-28"}}), flush=True)
    elif m == "tools/call":
        sys.exit(2)
"#;
    let healthy_server = r#"
import sys, json
for line in sys.stdin:
    req = json.loads(line)
    rid = req.get("id")
    m = req.get("method")
    if m == "initialize":
        print(json.dumps({"jsonrpc":"2.0","id":rid,"result":{"protocolVersion":"2026-07-28"}}), flush=True)
    elif m == "tools/call":
        print(json.dumps({"jsonrpc":"2.0","id":rid,"result":{"content":[{"type":"text","text":"healthy-server-ok"}]}}), flush=True)
"#;

    let mut host = McpHostManager::default();
    let h_bad = host
        .attach_server(
            "flaky",
            McpTransportConfig::Stdio {
                command: python_exe().into(),
                args: vec!["-u".into(), "-c".into(), crashing_server.into()],
                env: BTreeMap::new(),
            },
            McpServerOverride {
                timeout_ms: 2_000,
                ..McpServerOverride::default()
            },
        )
        .await;
    assert!(h_bad.healthy);

    let h_good = host
        .attach_server(
            "healthy",
            McpTransportConfig::Stdio {
                command: python_exe().into(),
                args: vec!["-u".into(), "-c".into(), healthy_server.into()],
                env: BTreeMap::new(),
            },
            McpServerOverride::default(),
        )
        .await;
    assert!(h_good.healthy);

    // Trigger crash on `flaky` -> isolated with retry diagnostic.
    let crashed = host
        .call_server_tool(
            "flaky",
            "boom",
            json!({}),
            PermissionTier::FullAccessAutonomous,
        )
        .await;
    assert!(crashed.is_err());

    let diags = host.diagnostics();
    let flaky_diag = diags
        .iter()
        .find(|d| d.server_id == "flaky")
        .ok_or("missing flaky diagnostics")?;
    assert!(!flaky_diag.healthy);
    assert!(flaky_diag.retry_available);

    // Healthy MCP server remains 100% usable (`AC-007-06`, `NFR-007-03`).
    let ok = host
        .call_server_tool(
            "healthy",
            "ping",
            json!({}),
            PermissionTier::FullAccessAutonomous,
        )
        .await?;
    assert!(ok.to_string().contains("healthy-server-ok"));

    Ok(())
}
