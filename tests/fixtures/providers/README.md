# Provider Stream Fixtures (S-08 / M0-08)

Synthetic, token-free wire-protocol SSE fixtures used to deterministically replay and contract-test
all four AXION wire adapters without live credentials or network calls (Constitution Art. IV/V,
ADR-0006, S-08).

| Fixture | Protocol | Features Exercised |
| --- | --- | --- |
| `openai_chat_completions.sse` | OpenAI Chat Completions (`/v1/chat/completions`) | `reasoning_content`, UTF-8 text deltas (`Halo — 日本語`), split `tool_calls` JSON args, cached + reasoning usage, `[DONE]` |
| `openai_responses.sse` | OpenAI Responses (`/v1/responses`) | `response.created`, `response.reasoning_summary_text.delta`, `response.output_text.delta`, `response.output_item.added` (`function_call`), `response.function_call_arguments.delta`, lifecycle no-ops, `response.completed` usage |
| `anthropic_messages.sse` | Anthropic Messages (`/v1/messages`) | `message_start` cache tokens, `ping`, `thinking_delta`, `signature_delta`, `text_delta`, `tool_use` + `input_json_delta`, `message_delta`, `message_stop` |
| `gemini_native.sse` | Google Gemini Native (`streamGenerateContent?alt=sse`) | `thought: true` + `thoughtSignature`, UTF-8 text part, `functionCall`, `finishReason: STOP`, `usageMetadata` (prompt, candidate, thought, cached) |
| `kimi_moonshot_chat.sse` | Moonshot / Kimi OpenAI-compatible (`/v1/chat/completions`, `AC-024-03`) | `kimi-k3.1-pro` reasoning delta, text chunks, usage metrics, `[DONE]` terminator |
| `zai_glm_chat.sse` | Z.ai / Zhipu GLM Standard API (`/api/paas/v4/chat/completions`, `AC-024-03`) | `glm-5.3` text chunks, stop finish_reason, usage metrics, `[DONE]` terminator |

No API keys, OAuth tokens, cookies, or live provider calls appear in this directory. Live provider
verification is deferred to S-09.
