//! Incremental UTF-8 Server-Sent Events (SSE) parser shared across all 4 wire adapters.
//!
//! Buffers raw bytes until newline boundaries so multi-byte UTF-8 codepoints split across
//! arbitrary TCP chunks decode losslessly without U+FFFD corruption (S-08 / AC-004-07).

/// Single parsed SSE frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SseFrame {
    pub event: Option<String>,
    pub data: String,
}

/// Stateful incremental SSE stream decoder resilient to arbitrary TCP chunk splits and fuzz bytes.
#[derive(Debug, Default)]
pub struct SseParser {
    buffer: Vec<u8>,
    current_event: Option<String>,
    data_lines: Vec<String>,
}

impl SseParser {
    /// Feeds raw chunk bytes and returns any complete [`SseFrame`]s.
    pub fn push_chunk(&mut self, bytes: &[u8]) -> Vec<SseFrame> {
        self.buffer.extend_from_slice(bytes);
        let mut frames = Vec::new();

        while let Some(newline_idx) = self.buffer.iter().position(|&b| b == b'\n') {
            let mut raw_line: Vec<u8> = self.buffer.drain(..=newline_idx).collect();
            if raw_line.last() == Some(&b'\n') {
                raw_line.pop();
            }
            if raw_line.last() == Some(&b'\r') {
                raw_line.pop();
            }

            let line = String::from_utf8_lossy(&raw_line);
            if line.is_empty() {
                if !self.data_lines.is_empty() {
                    frames.push(SseFrame {
                        event: self.current_event.take(),
                        data: self.data_lines.join("\n"),
                    });
                    self.data_lines.clear();
                } else {
                    self.current_event = None;
                }
                continue;
            }

            if line.starts_with(':') {
                continue;
            }

            if let Some(rest) = line.strip_prefix("event:") {
                self.current_event = Some(rest.trim().to_string());
            } else if let Some(rest) = line.strip_prefix("data:") {
                let payload = rest.strip_prefix(' ').unwrap_or(rest);
                self.data_lines.push(payload.to_string());
            }
        }

        frames
    }

    /// Flushes any trailing frame if the upstream closed without a final blank line.
    pub fn finish(&mut self) -> Option<SseFrame> {
        if !self.buffer.is_empty() {
            let tail_bytes = std::mem::take(&mut self.buffer);
            let tail = String::from_utf8_lossy(&tail_bytes);
            let trimmed = tail.trim();
            if let Some(rest) = trimmed.strip_prefix("data:") {
                self.data_lines
                    .push(rest.strip_prefix(' ').unwrap_or(rest).to_string());
            }
        }
        if self.data_lines.is_empty() {
            None
        } else {
            let data = self.data_lines.join("\n");
            self.data_lines.clear();
            Some(SseFrame {
                event: self.current_event.take(),
                data,
            })
        }
    }
}
