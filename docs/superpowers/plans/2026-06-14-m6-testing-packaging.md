# M6 Testing And Packaging Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Complete BizFinder M6 by adding offline parser/mock integration coverage, failure injection and boundary tests, then running real acceptance and package verification.

**Architecture:** Keep M6 as a validation layer over the existing M1-M5 architecture. Add focused tests around existing pipeline boundaries instead of changing runtime behavior first; only introduce small extraction helpers when a failing test proves a seam is needed.

**Tech Stack:** Rust/Tauri (`cargo test`, `cargo tauri build`), React/Vite (`npm test`, `npm run build`), SQLite/sqlx fixtures, existing `.context` project memory.

---

## File Structure

- Modify: `src-tauri/tests/m2_stage5_extract_detail.rs`
  Adds parser coverage for phone, source URL fallback, coordinate parsing, and missing required fields.
- Modify: `src-tauri/tests/m4_collection_runner.rs`
  Adds mock-page-style pipeline integration tests that drive the runner without real network.
- Modify: `src-tauri/tests/m2_stage2_load_page.rs`
  Adds injected navigation/proxy failure cases where current fake driver coverage is thin.
- Modify: `src-tauri/tests/m3_captcha_resume.rs`
  Adds explicit captcha and manual-resume state transition checks if missing.
- Modify: `src-tauri/tests/m1_foundation.rs`
  Adds environment boundary cases for path length and disk-space behavior.
- Modify: `src-tauri/tests/m2_stage6_save_business.rs`
  Adds empty-phone and duplicate/no-overwrite boundary checks if not already covered.
- Modify: `.context/current-status.md`
  Tracks active M6 card and next verification step.
- Modify: `.context/work-log.md`
  Records each meaningful M6 slice through the context append script.

## Task 1: M6 Entry Context

**Files:**
- Modify: `.context/current-status.md`
- Modify: `.context/work-log.md`
- Create: `docs/superpowers/plans/2026-06-14-m6-testing-packaging.md`

- [ ] **Step 1: Update current status**

Set `.context/current-status.md` to:

```markdown
- 当前阶段：M6 测试验收与打包
- 进行中：M6 首卡 `单元测试（字段解析/URL构造/电话规整/去重）+ 集成测试（mock 页面）`
- 下一步：按 TDD 补 mock HTML / fake driver 集成覆盖，先跑离线测试，不依赖真实 Google 网络。
```

- [ ] **Step 2: Append work log**

Run:

```powershell
python C:\Users\m1591\.codex\skills\project-context-os\scripts\append_work_log.py --project-root . --goal "进入 M6 测试验收与打包" --actions "推送 M1-M5.5 本地提交后读取 .context，确认 M6 阶段任务和首卡边界，创建 M6 执行计划。" --result "M6 入口已明确：先补离线 parser/mock 集成测试，再做失败注入、边界、真实巴塞罗那验收和打包。" --verification "git push origin main 已成功；已读取 master-plan/current-status/task-breakdown/design/work-log。" --next-step "执行 M6 首卡：单元测试 + mock 页面集成测试。"
```

Expected: command exits 0 and refreshes `.context/INDEX.md`.

- [ ] **Step 3: Validate context**

Run:

```powershell
python C:\Users\m1591\.codex\skills\project-context-os\scripts\validate_context.py --project-root .
```

Expected: output includes `context is valid`.

## Task 2: Parser And URL Unit Coverage

**Files:**
- Modify: `src-tauri/tests/m2_stage5_extract_detail.rs`
- Modify only if RED proves necessary: `src-tauri/src/pipeline/detail.rs`

- [ ] **Step 1: Write failing parser tests**

Add tests like:

```rust
#[tokio::test]
async fn extract_detail_drops_invalid_short_phone_but_keeps_raw_text() {
    let driver = ScriptedBusinessDetail::new(Ok(BusinessDetailSnapshot {
        name: "Invalid Phone Shop".to_string(),
        phone_raw: Some("Tel: 12".to_string()),
        address: Some("Barcelona".to_string()),
        lat: None,
        lng: None,
        website: None,
        source_url: Some("https://www.google.com/maps/place/invalid-phone".to_string()),
    }));

    let business = extract_detail_with_driver(&driver, &place())
        .await
        .expect("extract detail");

    assert_eq!(business.phone, None);
    assert_eq!(business.phone_raw.as_deref(), Some("Tel: 12"));
}

#[tokio::test]
async fn extract_detail_rejects_invalid_coordinates_from_source_url() {
    let driver = ScriptedBusinessDetail::new(Ok(BusinessDetailSnapshot {
        name: "Bad Coordinate".to_string(),
        phone_raw: None,
        address: None,
        lat: None,
        lng: None,
        website: None,
        source_url: Some(
            "https://www.google.com/maps/place/Bad/@120.0,200.0,17z/data=!3d120.0!4d200.0"
                .to_string(),
        ),
    }));

    let business = extract_detail_with_driver(&driver, &place())
        .await
        .expect("extract detail");

    assert_eq!(business.lat, None);
    assert_eq!(business.lng, None);
}
```

- [ ] **Step 2: Verify RED**

Run:

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml --test m2_stage5_extract_detail
```

Expected: any new unmet behavior fails for the asserted reason, not because of compile errors.

- [ ] **Step 3: Implement minimal fix**

Only change `src-tauri/src/pipeline/detail.rs` if the RED result proves a real gap. Keep helper scope private unless another module needs it.

- [ ] **Step 4: Verify GREEN**

Run:

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml --test m2_stage5_extract_detail
```

Expected: all `m2_stage5_extract_detail` tests pass.

## Task 3: Mock Pipeline Integration Coverage

**Files:**
- Modify: `src-tauri/tests/m4_collection_runner.rs`
- Modify only if RED proves necessary: `src-tauri/src/pipeline/runner.rs`

- [ ] **Step 1: Write failing mock pipeline tests**

Add a test that uses the existing fake pipeline style to simulate two `PlaceRef` entries:

```rust
#[tokio::test]
async fn runner_continues_after_skippable_detail_failure_in_mock_pipeline() {
    let pool = test_pool().await;
    let job_id = insert_running_job(&pool, 2).await;
    let pipeline = ScriptedPipeline::new()
        .with_places(vec![place(0, "Skip Me"), place(1, "Save Me")])
        .with_open_error(0, StageError::Timeout("detail timeout".to_string()))
        .with_business(1, business("Save Me", Some("+34 600 123 456")));

    let report = run_collection_job_with_pipeline(&pool, job_id, search_input(), pipeline)
        .await
        .expect("runner");

    assert_eq!(report.saved_count, 1);
    assert_eq!(job_status(&pool, job_id).await, "done");
}
```

Use the actual helper names already present in `m4_collection_runner.rs`; keep the test offline and deterministic.

- [ ] **Step 2: Verify RED**

Run:

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml --test m4_collection_runner
```

Expected: fails only where runner behavior is missing.

- [ ] **Step 3: Implement minimal fix**

Update `runner.rs` only enough to satisfy the mock pipeline test. Do not introduce real browser dependencies into the test.

- [ ] **Step 4: Verify GREEN**

Run:

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml --test m4_collection_runner
```

Expected: all runner tests pass.

## Task 4: Failure Injection Coverage

**Files:**
- Modify: `src-tauri/tests/m2_stage2_load_page.rs`
- Modify: `src-tauri/tests/m3_captcha_resume.rs`
- Modify only if RED proves necessary: `src-tauri/src/pipeline/browser.rs`, `src-tauri/src/db.rs`

- [ ] **Step 1: Add navigation/proxy/captcha tests**

Add or extend tests so these assertions exist:

```rust
assert_eq!(navigation_error.kind(), "navigation");
assert_eq!(captcha_error.kind(), "captcha_detected");
assert_eq!(manual_error.kind(), "manual_intervention_required");
```

Use fake drivers and in-memory SQLite. Do not require network.

- [ ] **Step 2: Verify RED**

Run:

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml --test m2_stage2_load_page --test m3_captcha_resume
```

Expected: fails only for missing failure classification or transition coverage.

- [ ] **Step 3: Implement minimal fix**

Keep changes within existing `StageError` and job state contracts. If a new behavior changes an interface contract, record an ADR before implementation.

- [ ] **Step 4: Verify GREEN**

Run:

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml --test m2_stage2_load_page --test m3_captcha_resume
```

Expected: both test targets pass.

## Task 5: Boundary Coverage

**Files:**
- Modify: `src-tauri/tests/m1_foundation.rs`
- Modify: `src-tauri/tests/m2_stage6_save_business.rs`
- Modify only if RED proves necessary: `src-tauri/src/environment.rs`, `src-tauri/src/db.rs`, `src-tauri/src/pipeline/runner.rs`

- [ ] **Step 1: Add boundary tests**

Cover:

```rust
// Environment boundary
assert_eq!(error.kind(), "validation");

// Empty phone should not become billable business phone
assert_eq!(business.phone, None);

// Duplicate should remain duplicate and not overwrite first row
assert!(matches!(second, UpsertOutcome::Duplicate));
```

- [ ] **Step 2: Verify RED**

Run:

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml --test m1_foundation --test m2_stage6_save_business
```

Expected: any gap appears as a focused test failure.

- [ ] **Step 3: Implement minimal fix**

Preserve the current duplicate-ignore policy and cloud quota rule: inserted businesses with no normalized phone are not confirmed as billable.

- [ ] **Step 4: Verify GREEN**

Run:

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml --test m1_foundation --test m2_stage6_save_business
```

Expected: both targets pass.

## Task 6: Full Offline Verification

**Files:**
- No code changes unless verification exposes a bug.

- [ ] **Step 1: Run Rust tests**

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml
```

Expected: all non-ignored Rust tests pass.

- [ ] **Step 2: Run frontend tests**

```powershell
npm test
```

Expected: task controls, location data, street-view script, and UI shell tests pass.

- [ ] **Step 3: Run frontend build**

```powershell
npm run build
```

Expected: `tsc` and `vite build` complete with exit code 0.

## Task 7: Real Barcelona Acceptance

**Files:**
- Modify: `.context/work-log.md`
- Modify only if acceptance exposes a bug: focused source/test file from the failing layer.

- [ ] **Step 1: Run ignored smoke test in headless mode**

```powershell
$env:BIZFINDER_GOOGLE_SMOKE_COUNT='3'; cargo test --manifest-path .\src-tauri\Cargo.toml --test m2_google_smoke -- --ignored
```

Expected: real Google smoke extracts at least one real merchant name/source URL per sample, unless Google blocks with captcha or network restrictions.

- [ ] **Step 2: Run visible single-sample smoke**

```powershell
$env:BIZFINDER_GOOGLE_SMOKE_COUNT='1'; $env:BIZFINDER_GOOGLE_SMOKE_VISIBLE='1'; cargo test --manifest-path .\src-tauri\Cargo.toml --test m2_google_smoke -- --ignored
```

Expected: visible mode launches and extracts one real result, or records a classified captcha/manual intervention failure.

- [ ] **Step 3: Record acceptance result**

Append a work-log entry with exact command outcomes. If Google blocks the run, record it as a known external acceptance condition, not a code pass.

## Task 8: Packaging And Compliance Check

**Files:**
- Modify if needed: `src-tauri/tauri.conf.json`
- Modify if needed: `src/App.tsx`
- Modify if needed: `.context/current-status.md`

- [ ] **Step 1: Build Tauri package**

```powershell
npm run tauri -- build
```

Expected: Windows package artifacts are created under `src-tauri/target/release/bundle`.

- [ ] **Step 2: Confirm compliance text exists**

Search:

```powershell
rg -n "Google Maps|GDPR|合法自用|ToS|合规" src .context README.md
```

Expected: user-facing or release-facing compliance risk language exists before packaging is marked accepted.

- [ ] **Step 3: Final M6 verification**

Run:

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml
npm test
npm run build
```

Expected: all offline verification passes after packaging-related edits.

## Self-Review

- Spec coverage: Covers M6 unit/parser, mock integration, failure injection, boundary tests, real Barcelona acceptance, packaging, and compliance risk confirmation.
- Placeholder scan: No `TBD`, `TODO`, or unspecified test commands remain.
- Type consistency: Plan references existing `StageError`, `UpsertOutcome`, `BusinessDetailSnapshot`, `m2_*` and `m4_*` test targets already present in the repo.
