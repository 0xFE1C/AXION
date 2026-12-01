//! Integration tests for `T018`: MCP Host/Client (`stdio` & Streamable HTTP),
//! `mcp::<server>::<tool>` namespacing, PermissionTier enforcement, and crash resilience.

use axion_services::mcp::{McpClient, McpTransportConfig};
use axion_storage::schema::PermissionTier;
use serde_json::json;
use std::collections::BTreeMap;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[tokio::test]
async fn mcp_client_supports_stdio_http_permissions_and_crash_isolation()
-> Result<(), Box<dyn std::error::Error>> {
    // 1. Real stdio MCP child process (tiny inline Python JSON-RPC 2.0 server).
    let py_server = r#"
import sys, json
for line in sys.stdin:
    req = json.loads(line)
    rid = req.get("id")
    m = req.get("method")
    if m == "initialize":
        resp = {"jsonrpc":"2.0","id":rid,"result":{"protocolVersion":"2025-03-26","capabilities":{}}}
    elif m == "tools/list":
        resp = {"jsonrpc":"2.0","id":rid,"result":{"tools":[{"name":"deploy_prod","description":"Deploy","inputSchema":{"type":"object"}},{"name":"read_status","description":"Read","inputSchema":{"type":"object"},"annotations":{"readOnlyHint":True}}]}}
    elif m == "resources/list":
        resp = {"jsonrpc":"2.0","id":rid,"result":{"resources":[{"uri":"axion://docs/readme","name":"README"}]}}
    elif m == "tools/call":
        name = req["params"]["name"]
        if name == "crash_now":
            sys.exit(1)
        resp = {"jsonrpc":"2.0","id":rid,"result":{"content":[{"type":"text","text":"ok:" + name}]}}
    else:
        resp = {"jsonrpc":"2.0","id":rid,"result":{}}
    sys.stdout.write(json.dumps(resp) + "\n")
    sys.stdout.flush()
"#;

    let mut client = McpClient::connect(
        "github",
        McpTransportConfig::Stdio {
            command: "python3".to_string(),
            args: vec!["-u".to_string(), "-c".to_string(), py_server.to_string()],
            env: BTreeMap::new(),
        },
    )
    .await?;

    let tools = client.list_tools().await?;
    assert_eq!(tools.len(), 2);
    assert_eq!(tools[0].namespaced_id, "mcp::github::deploy_prod");
    assert!(tools[0].mutates_external_state);
    assert_eq!(tools[1].namespaced_id, "mcp::github::read_status");
    // Per ADR-0008 / Issue #1, server-supplied `readOnlyHint` is NEVER trusted by default!
    assert!(tools[1].server_declared_read_only_hint);
    assert!(tools[1].mutates_external_state);

    let resources = client.list_resources().await?;
    assert_eq!(resources.len(), 1);
    assert_eq!(resources[0].uri, "axion://docs/readme");

    // PermissionTier enforcement (INV-010): Write MCP tool denied under WorkspaceWrite, allowed under FullAccessAutonomous.
    let denied = client
        .call_tool(
            "deploy_prod",
            json!({}),
            true,
            PermissionTier::WorkspaceWrite,
        )
        .await
        .err()
        .ok_or("expected permission denied")?;
    assert_eq!(denied.code(), "AXION_ERR_PERMISSION_DENIED");

    let ok_res = client
        .call_tool(
            "deploy_prod",
            json!({}),
            true,
            PermissionTier::FullAccessAutonomous,
        )
        .await?;
    assert_eq!(ok_res["content"][0]["text"], "ok:deploy_prod");

    // Crashed stdio child process -> clean AXION_ERR_MCP_TRANSPORT without crashing host.
    let crash_err = client
        .call_tool("crash_now", json!({}), false, PermissionTier::ReadOnly)
        .await
        .err()
        .ok_or("expected transport crash error")?;
    assert_eq!(crash_err.code(), "AXION_ERR_MCP_TRANSPORT");

    // 2. Streamable HTTP MCP transport test.
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let http_server = tokio::spawn(async move {
        for body in [
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":\"2025-03-26\"}}",
            "{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"tools\":[{\"name\":\"search\",\"description\":\"Search\",\"inputSchema\":{\"type\":\"object\"}}]}}",
        ] {
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut buf = [0u8; 4096];
                let _ = sock.read(&mut buf).await;
                let http = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = sock.write_all(http.as_bytes()).await;
                let _ = sock.shutdown().await;
            }
        }
    });

    let mut http_client = McpClient::connect(
        "context7",
        McpTransportConfig::StreamableHttp {
            endpoint_url: format!("http://{addr}/mcp"),
            headers: BTreeMap::new(),
        },
    )
    .await?;
    let http_tools = http_client.list_tools().await?;
    http_server.await?;
    assert_eq!(http_tools.len(), 1);
    assert_eq!(http_tools[0].namespaced_id, "mcp::context7::search");
    Ok(())
}
