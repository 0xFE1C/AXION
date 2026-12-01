# R14 - Transport Shims

Status: **Decided** for architecture; challenge handling is bounded by ToS, not by engineering.
Access date for all sources: 2026-12-01.

## 1. Findings

- SSE framing is specified in WHATWG server-sent events; loopback redirect is the sanctioned
  native-app OAuth pattern (RFC 8252); cookie scoping is RFC 6265.
- LiteLLM's core is MIT with a separately licensed `enterprise/` tree; one-api is MIT. Both are
  references for multi-provider translation and fallbacks.
- **`browserless` is `SSPL-1.0 OR Browserless Commercial License`** - not redistributable in a
  closed-source or Apache-2.0 desktop product without a commercial license. Reject as a dependency.
- Cloudflare-class challenges have no public spec. Bypassing them likely breaches provider ToS;
  that is a **product limitation**, not a shim engineering problem.

## 2. Architecture recommendation

- Loopback-only server on an ephemeral port with a per-run bearer token from the gateway.
- Keychain-backed cookie jar per account; handle CSRF and origin headers explicitly.
- Re-frame the provider's SSE into the normalized event model with bounded buffering and keep-alive.
- Rules are data: endpoints, selectors, header templates, transforms, updatable by the capability
  file without a rebuild; invalid rules fall back to the last known good set.
- On a bot challenge: stop, show "open browser and solve", and resume the turn afterwards. Never
  silently retry a challenge.

## 3. Adopt / reject

- **Adopt:** WHATWG SSE framing, RFC 8252 loopback redirect, RFC 6265 cookie handling, data-driven
  rules, loopback bearer auth, LiteLLM/one-api as design references.
- **Reject:** browserless (SSPL/commercial); automated challenge bypass; any public proxy mode.
- **Adopt-with-work:** measured latency budget for re-framing and challenge resume.

## 4. Risks and open questions

- Challenge behavior changes without notice; the capability file must be able to disable a rule.
- Cookie rotation and CSRF tokens can break mid-turn; diagnostics must name the failing step.
- The shim's threat model (ADR-0023) must cover local-process access to the loopback port and rule
  tampering.
- No live shim has been built; all claims are design-level.

## 5. References

- SSE: https://html.spec.whatwg.org/multipage/server-sent-events.html
- RFC 8252 (native app OAuth): https://www.rfc-editor.org/rfc/rfc8252.html
- RFC 6265 (cookies): https://www.rfc-editor.org/rfc/rfc6265.html
- LiteLLM: https://github.com/BerriAI/litellm (LICENSE) and https://docs.litellm.ai/docs/simple_proxy
- one-api: https://github.com/songquanpeng/one-api
- browserless license: https://raw.githubusercontent.com/browserless/browserless/main/LICENSE

## 6. Acceptance bar

Requires a spike (S-10) with recorded fixtures, challenge solve-and-resume, and a latency measurement;
M3 work. No working-shim claim is made.
