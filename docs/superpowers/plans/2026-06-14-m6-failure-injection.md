# M6 Failure Injection Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add deterministic offline verification for network loss, proxy failure, captcha pause, and selector drift across browser retry and collection job persistence.

**Architecture:** Script browser outcomes through the existing `PageLoader` boundary and script pipeline failures through `CollectionPipeline`. Preserve the existing `StageError` variants; if captcha currently falls through to generic failure handling, add one centralized runner error finalizer that pauses captcha jobs and fails all other errors.

**Tech Stack:** Rust, Tokio tests, sqlx SQLite in-memory fixtures, existing fake browser/pipeline/quota implementations.

---

### Task 1: Browser Navigation Failure Classification

**Files:**
- Modify: `src-tauri/tests/m2_stage2_load_page.rs`

- [x] **Step 1: Write failing network-loss and proxy-failure tests**

Add two explicit tests using `RecordingPageLoader::scripted`:

```rust
#[tokio::test]
async fn load_page_classifies_network_loss_after_retry_exhaustion() {
    let driver = RecordingPageLoader::scripted(vec![
        Err(StageError::Navigation("net::ERR_INTERNET_DISCONNECTED".to_string())),
        Err(StageError::Navigation("net::ERR_INTERNET_DISCONNECTED".to_string())),
        Err(StageError::Navigation("net::ERR_INTERNET_DISCONNECTED".to_string())),
    ]);

    let error = load_page_with_retry_and_driver(
        &driver,
        &browser_options(tempfile::tempdir().expect("temp dir").path()),
        "https://www.google.com/maps/search/Barcelona",
        NavigationRetryOptions {
            max_attempts: 3,
            initial_backoff: Duration::from_millis(10),
        },
        &RecordingRetryDelayer::default(),
    )
    .await
    .expect_err("offline navigation must fail");

    assert_eq!(error.kind(), "navigation");
    assert!(error.to_string().contains("ERR_INTERNET_DISCONNECTED"));
    assert_eq!(driver.calls.lock().expect("calls").len(), 3);
}
```

The proxy test uses `net::ERR_PROXY_CONNECTION_FAILED`, two attempts, and asserts the final error text and attempt count. Reuse or extract a local `browser_options(&Path)` fixture only if it reduces repeated setup.

- [x] **Step 2: Run tests and verify current behavior**

Run:

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml --test m2_stage2_load_page
```

Expected: new cases either pass against the existing retry contract or fail with a focused mismatch in classification, attempts, or final error preservation.

- [x] **Step 3: Apply the minimum browser-layer fix only if RED**

Modify `src-tauri/src/pipeline/browser.rs` only if the test proves a gap. Keep network and proxy failures as `StageError::Navigation`; do not add variants or inspect host networking.

- [x] **Step 4: Verify browser tests are GREEN**

Run:

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml --test m2_stage2_load_page
```

Expected: all browser navigation tests pass.

### Task 2: Runner Failure State And Persistence

**Files:**
- Modify: `src-tauri/tests/m4_collection_runner.rs`
- Modify only after RED: `src-tauri/src/pipeline/runner.rs`

- [x] **Step 1: Extend the fake pipeline with injectable stage errors**

Replace boolean-only load/scroll failure configuration with optional cloned `StageError` fixtures or an equivalent focused enum:

```rust
#[derive(Debug, Clone)]
enum InjectedFailure {
    Network,
    Proxy,
    Captcha,
    Selector,
}
```

Map fixtures to:

```rust
StageError::Navigation("net::ERR_INTERNET_DISCONNECTED".to_string())
StageError::Navigation("net::ERR_PROXY_CONNECTION_FAILED".to_string())
StageError::CaptchaDetected
StageError::SelectorMissing("results feed".to_string())
```

Keep existing successful and quota tests behavior unchanged.

- [x] **Step 2: Add job-state tests for network and proxy failure**

For each load-page failure, run `run_collection_job_with_pipeline_and_quota` and assert:

```rust
assert_eq!(error.kind(), "navigation");
assert_eq!(job.status, "failed");
assert!(job.error_summary.contains("navigation:"));
assert!(job.error_summary.contains(expected_chromium_error));
assert_eq!(
    quota.events(),
    [
        "reserve:2",
        "release:reservation-1:0:stage_failed",
        "release:reservation-1:1:stage_failed",
    ]
);
```

Also assert the JSONL log records `"stage":"load_page"` and `"outcome":"error"`.

- [x] **Step 3: Add captcha pause test and verify RED**

Inject `StageError::CaptchaDetected` from `load_page` after pre-populating `last_cursor = 'place_index:0'`. Assert:

```rust
assert_eq!(error.kind(), "captcha_detected");
assert_eq!(job.status, "paused");
assert_eq!(job.last_cursor.as_deref(), Some("place_index:0"));
assert_eq!(
    job.error_summary.as_deref(),
    Some("captcha_detected: user verification required")
);
```

Assert all reserved quota is released as `stage_failed` and the log records the captcha load-page error.

Run:

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml --test m4_collection_runner collection_runner_pauses_on_captcha
```

Expected: FAIL because the current runner finalizer marks the job `failed`.

- [x] **Step 4: Add centralized captcha-aware error finalization**

In `src-tauri/src/pipeline/runner.rs`, import `pause_job_for_captcha_with_pool` and add:

```rust
async fn finalize_collection_job_error(
    pool: &SqlitePool,
    job_id: i64,
    error: &StageError,
) -> Result<(), StageError> {
    if matches!(error, StageError::CaptchaDetected) {
        pause_job_for_captcha_with_pool(pool, job_id, None).await?;
    } else {
        fail_collection_job(pool, job_id, error).await?;
    }
    Ok(())
}
```

Replace each public runner wrapper's direct `fail_collection_job` call with `finalize_collection_job_error`. Do not alter per-stage logging or quota release.

- [x] **Step 5: Strengthen selector-drift assertions**

Extend the existing scroll selector failure test to assert:

```rust
assert_eq!(error.kind(), "selector_missing");
assert_eq!(job.status, "failed");
assert!(job.error_summary.contains("results feed"));
assert!(log_content.contains(r#""stage":"scroll_results""#));
assert!(log_content.contains(r#""outcome":"error""#));
```

Retain the existing all-reservations-released assertion.

- [x] **Step 6: Verify runner and captcha tests are GREEN**

Run:

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml --test m4_collection_runner --test m3_captcha_resume
```

Expected: all tests pass; captcha pauses and all non-captcha injected failures fail with structured summaries.

### Task 3: Project Tracking And Full Verification

**Files:**
- Modify: `docs/superpowers/plans/2026-06-14-m6-testing-packaging.md`
- Modify: `.context/current-status.md`
- Modify: `.context/task-breakdown.md`
- Modify: `.context/work-log.md`
- Modify if a production bug is proven: `.context/bug-log.md`

- [x] **Step 1: Mark M6 failure injection complete**

Check Task 4 steps in the M6 testing plan and update current status with:

```markdown
M6 已完成 `注入失败场景测试（断网/代理失效/验证码/选择器失效）`
```

Record the offline failure matrix, exact production fix if required, and the next M6 card.

- [x] **Step 2: Record any proven captcha-finalization bug**

If the captcha test is RED because the runner persisted `failed`, record the symptom, root cause, fix, and regression test in `.context/bug-log.md`.

- [x] **Step 3: Run formatting and targeted verification**

Run:

```powershell
cargo fmt --manifest-path .\src-tauri\Cargo.toml
cargo test --manifest-path .\src-tauri\Cargo.toml --test m2_stage2_load_page --test m3_captcha_resume --test m4_collection_runner
```

Expected: all targeted tests pass.

- [x] **Step 4: Run full verification**

Run:

```powershell
cargo fmt --manifest-path .\src-tauri\Cargo.toml --check
cargo test --manifest-path .\src-tauri\Cargo.toml
python C:\Users\m1591\.codex\skills\project-context-os\scripts\validate_context.py --project-root .
git diff --check
```

Expected: formatting passes, all non-ignored Rust tests pass, context is valid, and diff check is clean. The real Google smoke test remains ignored.

- [x] **Step 5: Commit the implementation**

```powershell
git add .
git commit -m "test: cover M6 injected failures"
```
