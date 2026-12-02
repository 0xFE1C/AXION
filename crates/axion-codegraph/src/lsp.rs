//! Managed LSP 3.18 stdio JSON-RPC 2.0 client, explicit download consent gate (`NFR-018-03`),
//! crash isolation (§7), and Tree-sitter lexical fallback (`REQ-018-01` §8, `ADR-0016`).

use crate::CodeGraphError;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;

/// Supported languages for managed LSP servers (`REQ-018-01`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LspLanguage {
    Rust,
    TypeScript,
    Python,
    Go,
}

impl LspLanguage {
    /// Default managed LSP binary name per language.
    #[must_use]
    pub const fn default_binary(self) -> &'static str {
        match self {
            Self::Rust => "rust-analyzer",
            Self::TypeScript => "typescript-language-server",
            Self::Python => "pyright-langserver",
            Self::Go => "gopls",
        }
    }
}

/// Explicit user consent required before downloading any LSP binary (`NFR-018-03`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LspDownloadConsent {
    NotRequested,
    Granted { consented_at_ms: i64 },
    Denied,
}

/// Managed LSP server specification & consent state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LspServerSpec {
    pub language: LspLanguage,
    pub binary_name: String,
    pub binary_path: Option<PathBuf>,
    pub download_url: String,
    pub consent: LspDownloadConsent,
}

impl LspServerSpec {
    /// Creates a default spec with `LspDownloadConsent::NotRequested` (never auto-downloads).
    #[must_use]
    pub fn default_for(language: LspLanguage) -> Self {
        Self {
            language,
            binary_name: language.default_binary().to_string(),
            binary_path: None,
            download_url: format!(
                "https://releases.axion.dev/lsp/{}",
                language.default_binary()
            ),
            consent: LspDownloadConsent::NotRequested,
        }
    }
}

/// Resolved source location returned by LSP `textDocument/definition` or `references`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LspLocation {
    pub relative_path: String,
    pub line: u32,
    pub character: u32,
    pub symbol_name: Option<String>,
    pub untrusted_data: bool,
}

/// Port trait for LSP definition & reference resolution (Article II.2: preferred + boring fallback).
pub trait LspClient {
    fn server_name(&self) -> &str;
    fn is_healthy(&self) -> bool;

    fn definition(
        &mut self,
        relative_path: &str,
        line: u32,
        character: u32,
        callee_hint: &str,
    ) -> Result<Vec<LspLocation>, CodeGraphError>;

    fn references(
        &mut self,
        relative_path: &str,
        line: u32,
        character: u32,
        symbol_name: &str,
    ) -> Result<Vec<LspLocation>, CodeGraphError>;
}

/// Encodes a JSON-RPC 2.0 message with standard LSP `Content-Length` framing (LSP 3.18).
pub fn encode_lsp_frame(payload: &Value) -> Result<Vec<u8>, CodeGraphError> {
    let body = serde_json::to_vec(payload)
        .map_err(|e| CodeGraphError::Lsp(format!("serialize LSP JSON: {e}")))?;
    let header = format!("Content-Length: {}\r\n\r\n", body.len());
    let mut framed = Vec::with_capacity(header.len() + body.len());
    framed.extend_from_slice(header.as_bytes());
    framed.extend_from_slice(&body);
    Ok(framed)
}

/// Reads and decodes one `Content-Length` framed JSON-RPC 2.0 message from an LSP stream.
pub fn decode_lsp_frame<R: BufRead>(reader: &mut R) -> Result<Value, CodeGraphError> {
    let mut content_length: Option<usize> = None;
    let mut header_line = String::new();
    loop {
        header_line.clear();
        let n = reader
            .read_line(&mut header_line)
            .map_err(|e| CodeGraphError::Lsp(format!("read LSP header: {e}")))?;
        if n == 0 {
            return Err(CodeGraphError::Lsp(
                "LSP server closed stdio stream unexpectedly (crash/EOF)".into(),
            ));
        }
        let trimmed = header_line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some(rest) = trimmed.strip_prefix("Content-Length:") {
            let parsed = rest
                .trim()
                .parse::<usize>()
                .map_err(|e| CodeGraphError::Lsp(format!("invalid Content-Length: {e}")))?;
            if parsed > 16 * 1024 * 1024 {
                return Err(CodeGraphError::Lsp(
                    "LSP frame exceeded 16 MiB safety bound".into(),
                ));
            }
            content_length = Some(parsed);
        }
    }

    let len = content_length
        .ok_or_else(|| CodeGraphError::Lsp("missing Content-Length header in LSP frame".into()))?;
    let mut body = vec![0u8; len];
    reader
        .read_exact(&mut body)
        .map_err(|e| CodeGraphError::Lsp(format!("read LSP body ({len} bytes): {e}")))?;
    serde_json::from_slice(&body)
        .map_err(|e| CodeGraphError::Lsp(format!("parse LSP JSON payload: {e}")))
}

/// Real Content-Length framed LSP 3.18 JSON-RPC 2.0 client over stdio-compatible `Read`/`Write`
/// streams with crash isolation (§7: marks unhealthy on broken pipe/EOF without panicking).
pub struct StdioJsonRpcLspClient<W: Write, R: Read> {
    name: String,
    writer: W,
    reader: BufReader<R>,
    next_id: u64,
    healthy: bool,
    workspace_root_uri: String,
}

impl<W: Write, R: Read> StdioJsonRpcLspClient<W, R> {
    /// Creates a new LSP client bound to `writer` (server stdin) and `reader` (server stdout).
    pub fn new(
        name: impl Into<String>,
        workspace_root_uri: impl Into<String>,
        writer: W,
        reader: R,
    ) -> Self {
        Self {
            name: name.into(),
            writer,
            reader: BufReader::new(reader),
            next_id: 1,
            healthy: true,
            workspace_root_uri: workspace_root_uri.into(),
        }
    }

    /// Performs LSP `initialize` handshake.
    pub fn initialize(&mut self) -> Result<Value, CodeGraphError> {
        let params = json!({
            "processId": std::process::id(),
            "rootUri": self.workspace_root_uri,
            "capabilities": {
                "textDocument": {
                    "definition": { "dynamicRegistration": false },
                    "references": { "dynamicRegistration": false }
                }
            }
        });
        self.request("initialize", params)
    }

    fn request(&mut self, method: &str, params: Value) -> Result<Value, CodeGraphError> {
        if !self.healthy {
            return Err(CodeGraphError::Lsp(format!(
                "LSP '{}' marked unhealthy after prior crash",
                self.name
            )));
        }
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        let msg = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        let framed = encode_lsp_frame(&msg)?;
        if let Err(err) = self
            .writer
            .write_all(&framed)
            .and_then(|()| self.writer.flush())
        {
            self.healthy = false;
            return Err(CodeGraphError::Lsp(format!(
                "write to LSP '{}' failed (server crashed): {err}",
                self.name
            )));
        }
        match decode_lsp_frame(&mut self.reader) {
            Ok(resp) => {
                if let Some(err_obj) = resp.get("error") {
                    return Err(CodeGraphError::Lsp(format!(
                        "LSP '{}' returned error: {err_obj}",
                        self.name
                    )));
                }
                Ok(resp.get("result").cloned().unwrap_or(Value::Null))
            }
            Err(err) => {
                self.healthy = false;
                Err(err)
            }
        }
    }
}

impl<W: Write, R: Read> LspClient for StdioJsonRpcLspClient<W, R> {
    fn server_name(&self) -> &str {
        &self.name
    }

    fn is_healthy(&self) -> bool {
        self.healthy
    }

    fn definition(
        &mut self,
        relative_path: &str,
        line: u32,
        character: u32,
        callee_hint: &str,
    ) -> Result<Vec<LspLocation>, CodeGraphError> {
        let uri = format!(
            "{}/{relative_path}",
            self.workspace_root_uri.trim_end_matches('/')
        );
        let res = self.request(
            "textDocument/definition",
            json!({
                "textDocument": { "uri": uri },
                "position": { "line": line.saturating_sub(1), "character": character },
                "calleeHint": callee_hint
            }),
        )?;
        Ok(parse_lsp_locations(&res, &self.workspace_root_uri))
    }

    fn references(
        &mut self,
        relative_path: &str,
        line: u32,
        character: u32,
        symbol_name: &str,
    ) -> Result<Vec<LspLocation>, CodeGraphError> {
        let uri = format!(
            "{}/{relative_path}",
            self.workspace_root_uri.trim_end_matches('/')
        );
        let res = self.request(
            "textDocument/references",
            json!({
                "textDocument": { "uri": uri },
                "position": { "line": line.saturating_sub(1), "character": character },
                "context": { "includeDeclaration": true },
                "symbolName": symbol_name
            }),
        )?;
        Ok(parse_lsp_locations(&res, &self.workspace_root_uri))
    }
}

fn parse_lsp_locations(result: &Value, workspace_root_uri: &str) -> Vec<LspLocation> {
    let prefix = format!("{}/", workspace_root_uri.trim_end_matches('/'));
    let items: Vec<&Value> = match result {
        Value::Array(arr) => arr.iter().collect(),
        Value::Object(_) => vec![result],
        _ => Vec::new(),
    };
    let mut out = Vec::new();
    for item in items {
        let uri = item
            .get("uri")
            .or_else(|| item.get("targetUri"))
            .and_then(Value::as_str)
            .unwrap_or("");
        if uri.is_empty() {
            continue;
        }
        let rel = uri
            .strip_prefix(&prefix)
            .or_else(|| uri.strip_prefix("file://"))
            .unwrap_or(uri)
            .trim_start_matches('/')
            .to_string();
        let range = item
            .get("range")
            .or_else(|| item.get("targetSelectionRange"))
            .and_then(|r| r.get("start"));
        let line = range
            .and_then(|s| s.get("line"))
            .and_then(Value::as_u64)
            .and_then(|v| u32::try_from(v + 1).ok())
            .unwrap_or(1);
        let character = range
            .and_then(|s| s.get("character"))
            .and_then(Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
            .unwrap_or(0);
        let symbol_name = item
            .get("symbolName")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        out.push(LspLocation {
            relative_path: rel,
            line,
            character,
            symbol_name,
            untrusted_data: true,
        });
    }
    out
}

/// Boring fallback resolver used when no LSP server is installed or after an LSP crash
/// (`REQ-018-01` §8).
#[derive(Debug, Default, Clone)]
pub struct TreeSitterFallbackResolver {
    pub reason: String,
}

impl TreeSitterFallbackResolver {
    #[must_use]
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }
}

impl LspClient for TreeSitterFallbackResolver {
    fn server_name(&self) -> &str {
        "tree_sitter_lexical_fallback"
    }

    fn is_healthy(&self) -> bool {
        false
    }

    fn definition(
        &mut self,
        _relative_path: &str,
        _line: u32,
        _character: u32,
        _callee_hint: &str,
    ) -> Result<Vec<LspLocation>, CodeGraphError> {
        Err(CodeGraphError::Lsp(self.reason.clone()))
    }

    fn references(
        &mut self,
        _relative_path: &str,
        _line: u32,
        _character: u32,
        _symbol_name: &str,
    ) -> Result<Vec<LspLocation>, CodeGraphError> {
        Err(CodeGraphError::Lsp(self.reason.clone()))
    }
}

/// Consent-gated LSP server manager (`NFR-018-03`).
#[derive(Debug, Default)]
pub struct LspManager;

/// Outcome of requesting a managed LSP installation (`NFR-018-03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LspInstallCheck {
    AlreadyInstalled {
        binary_path: PathBuf,
    },
    ConsentGrantedReadyToDownload {
        binary_name: String,
        download_url: String,
    },
}

impl LspManager {
    /// Checks whether an LSP server is installed or has explicit user consent to download.
    /// NEVER initiates a download without `LspDownloadConsent::Granted` (`NFR-018-03`).
    pub fn verify_install_or_consent(
        spec: &LspServerSpec,
    ) -> Result<LspInstallCheck, CodeGraphError> {
        if let Some(path) = &spec.binary_path
            && path.is_file()
        {
            return Ok(LspInstallCheck::AlreadyInstalled {
                binary_path: path.clone(),
            });
        }
        match spec.consent {
            LspDownloadConsent::Granted { .. } => {
                Ok(LspInstallCheck::ConsentGrantedReadyToDownload {
                    binary_name: spec.binary_name.clone(),
                    download_url: spec.download_url.clone(),
                })
            }
            LspDownloadConsent::NotRequested => Err(CodeGraphError::LspConsentRequired(format!(
                "LSP server '{}' is not installed; request user consent before downloading from {}",
                spec.binary_name, spec.download_url
            ))),
            LspDownloadConsent::Denied => Err(CodeGraphError::LspConsentRequired(format!(
                "User declined downloading LSP server '{}'; using Tree-sitter lexical fallback",
                spec.binary_name
            ))),
        }
    }
}
