//! Incremental UTF-8 Server-Sent Events (SSE) parser shared across all 4 wire adapters.

/// Single parsed SSE frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SseFrame {
    pub event: Option<String>,
    pub data: String,
}

/// Stateful incremental SSE stream decoder resilient to arbitrary TCP chunk splits.
#[derive(Debug, Default)]
pub struct SseParser {
    buffer: String,
    current_event: Option<String>,
    data_lines: Vec<String>,
}

impl SseParser {
    /// Feeds raw UTF-8 chunk bytes and returns any complete [`SseFrame`]s.
    pub fn push_chunk(&mut self, bytes: &[u8]) -> Vec<SseFrame> {
        self.buffer.push_str(&String::from_utf8_lossy(bytes));
        let mut frames = Vec::new();

        while let Some(newline_idx) = self.buffer.find('\n') {
            let mut line = self.buffer.drain(..=newline_idx).collect::<String>();
            if line.ends_with('\n') {
                line.pop();
            }
            if line.ends_with('\r') {
                line.pop();
            }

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
        if !self.buffer.trim().is_empty() {
            let tail = std::mem::take(&mut self.buffer);
            if let Some(rest) = tail.trim().strip_prefix("data:") {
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
