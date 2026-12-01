# Data Model - Feature 024

Status: Draft (CR-001).

## Entities

- `ProviderPlaybook { provider, version, last_verified, release_status, levels: [LevelSpec], sources }`
- `LevelSpec { level, status, steps, credential_location, endpoint, verification, fallback, disclosure }`
- `VerificationResult { provider, level, ok, duration_ms, reason, checked_at }`

No secrets. Runtime constants come from the capability file; playbooks are static docs plus registry metadata.
