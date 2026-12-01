# R09 - Sandboxing and Safety

Status: **Researched**; per-OS guarantees differ sharply, and the local kill switch is a flag, not a
mechanism.
Access date for all sources: 2026-12-01.

## 1. Findings

### Linux

- Landlock is a stackable, unprivileged LSM (Linux >= 5.13, `CONFIG_SECURITY_LANDLOCK=y`).
  ABI v1 5.13, v2 5.19, v3 6.2 (truncate), v4 6.7 (TCP), v5 6.10 (ioctl_dev), v6 6.12
  (signal/abstract-socket scoping), v7 6.15, v8 7.0, v9 7.1, v10 7.2 (UDP); kernel docs already
  describe v12.
- Filesystem, TCP/UDP ports, and signal scope are confinable. **Process-tree termination is not a
  Landlock job.**
- seccomp filters syscalls only; kernel docs state it "isn't a sandbox" (no path filtering) and needs
  `no_new_privs`.

### Windows

- AppContainer isolates file/registry access with capabilities; restricted tokens provide a weaker
  baseline.
- Job objects give the reliable tree kill: with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, closing the last
  job handle terminates all associated processes, including child jobs.

### macOS

- Only the **App Sandbox** (entitlements, signed apps) is publicly documented. `sandbox-exec`/Seatbelt
  has no public Apple reference (the archived man page 404s); use it if needed but never promise a
  guarantee from it.

### Prompt injection

- OWASP Top 10 for LLM Applications **2025**: LLM01 Prompt Injection, LLM06 Excessive Agency, LLM10
  Unbounded Consumption are the primary references.

## 2. Per-OS guarantee tiers

| OS | Enforced confinement | Tree kill | Notes |
| --- | --- | --- | --- |
| Linux | Landlock fs + TCP (>= 6.7); no sandbox below 5.13 | process group / cgroup v2 kill (verify availability) | Refuse unattended runs without Landlock |
| macOS | App Sandbox for signed helper; Seatbelt undocumented | SIGKILL to process group + `simctl shutdown` | State the weaker guarantee for third-party confinement |
| Windows | AppContainer + restricted token + job object | Job object kill-on-close | Strongest tree guarantee; restricted-token-only fallback is weaker for files |

## 3. Local baseline gaps

`crates/axion-runtime-desktop/src/safety.rs`:

- `HardwareKillSwitch` only flips an `AtomicBool`; it does not terminate processes.
- The "<100 ms" figure times the store call, not process termination.
- No process-tree kill, no OS hotkey registration.
- `Ctrl+Shift+Esc` collides with Windows Task Manager.
- No sandbox or egress allowlist exists in the desktop crate.

## 4. Recommendation

- **Adopt** a per-OS capability probe that returns a guarantee tier (enforced / partial / unavailable)
  and drives the UI text.
- **Adopt** Landlock + seccomp on Linux (fs + TCP, >= 6.7), App Sandbox + signed helper on macOS,
  AppContainer + restricted token + job object on Windows.
- **Adopt** job objects/cgroups/process groups for the kill switch, with a measured
  terminate-everything time, not a flag flip.
- **Adopt-with-work** an egress allowlist; **reject** claiming a macOS hard guarantee from
  `sandbox-exec`.
- **Refuse** unattended runs when no confinement is available; require Full Access with disclosure.

## 5. Risks and open questions

- Landlock ABI 11/12 kernel versions, cgroup v2 `cgroup.kill` availability, and idb/Xcode private API
  stability are unverified.
- The kill-switch hotkey must be chosen per OS and tested; a global hotkey is a security-sensitive
  surface.
- Threat-model review is required at M4/G3.

## 6. References

- Landlock: https://docs.kernel.org/userspace-api/landlock.html and
  https://docs.rs/landlock/latest/landlock/enum.ABI.html
- seccomp: https://docs.kernel.org/userspace-api/seccomp_filter.html
- AppContainer: https://learn.microsoft.com/en-us/windows/win32/secauthz/appcontainer-isolation
- Restricted tokens: https://learn.microsoft.com/en-us/windows/win32/secauthz/restricted-tokens
- Job objects: https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects
- macOS App Sandbox: https://developer.apple.com/documentation/security/app-sandbox
- OWASP LLM Top 10: https://genai.owasp.org/llm-top-10/
- Local: `crates/axion-runtime-desktop/src/safety.rs`, `tests/desktop_safety_and_a11y.rs`.

## 7. Acceptance bar

Requires S-06 prototypes on all three OSes and an escape-attempt suite; no sandbox guarantee is
claimed today.
