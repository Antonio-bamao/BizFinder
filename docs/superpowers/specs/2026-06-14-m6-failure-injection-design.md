# M6 Failure Injection Design

## Goal

Add deterministic offline coverage for network loss, proxy failure, Google captcha, and Google Maps selector drift without changing the existing `StageError` contract.

## Approach

Use two existing injection boundaries:

1. `PageLoader` scripts browser navigation outcomes and verifies retry/classification behavior.
2. `CollectionPipeline` scripts pipeline-stage failures and verifies persisted job state, structured error summaries, logs, and quota release.

No test changes the host network, launches a real proxy, or calls Google.

## Failure Matrix

| Scenario | Injected failure | Expected error | Retry | Job state |
| --- | --- | --- | --- | --- |
| Network loss | Chromium-style DNS/network navigation error | `navigation` | Retry to configured limit | `failed` after exhaustion |
| Proxy unavailable | Chromium `ERR_PROXY_CONNECTION_FAILED` navigation error | `navigation` | Retry to configured limit | `failed` after exhaustion |
| Captcha | Google `/sorry/` navigation outcome or pipeline captcha error | `captcha_detected` | No generic navigation retry | `paused`, cursor retained for resume |
| Selector drift | Missing results-feed selector | `selector_missing` | No navigation retry | `failed` with selector context |

## Test Boundaries

### Browser Layer

Extend `m2_stage2_load_page.rs` with explicit network-loss and bad-proxy cases. Assert final error kind, attempt count, exponential backoff calls, and preservation of the last Chromium error text.

### Runner And Persistence Layer

Extend `m4_collection_runner.rs` with injected load-page failures for network, proxy, and captcha. Assert:

- network/proxy failures persist `failed` and a structured `navigation:` summary;
- captcha persists `paused`, does not overwrite the last completed cursor, and records `captcha_detected`;
- selector drift persists `failed`, includes the missing selector, writes an error stage event, and releases all unprocessed quota.

Use `m3_captcha_resume.rs` to retain the existing pause/resume contract check.

## Production Changes

Tests are expected to pass against the current contracts. Production code changes are allowed only after a RED test demonstrates a missing behavior. Any fix must remain within existing `StageError`, job-state, logging, and quota APIs.

## Acceptance

- All four scenarios run offline and deterministically.
- Each scenario verifies externally visible behavior, not only fake call counts.
- Targeted tests pass.
- Full Rust test suite, formatting check, diff check, and `.context` validation pass.
- The real Google smoke test remains ignored and is not required for this card.
