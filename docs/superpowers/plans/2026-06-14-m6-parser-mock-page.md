# M6 Parser And Mock Page Test Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Complete deterministic offline coverage for parser boundaries, production CSS selectors against static HTML, and runner continuation after a skippable per-place failure.

**Architecture:** Keep normalization in `extract_detail_with_driver`; a test-only HTML driver uses `dom_query` and `GOOGLE_MAPS_SELECTORS` to create snapshots from fixtures. Extend collection orchestration so per-place navigation/selector/timeout/parse failures are logged and skipped, while captcha and other task-level failures still stop the job.

**Tech Stack:** Rust, Tokio tests, sqlx SQLite fixtures, `dom_query` dev dependency, existing pipeline traits and JSONL logging.

---

### Task 1: Parser Boundary Unit Tests

**Files:**
- Modify: `src-tauri/tests/m2_stage5_extract_detail.rs`

- [ ] **Step 1: Add invalid-phone and invalid-coordinate tests**

Add:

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
        source_url: Some(
            "https://www.google.com/maps/place/invalid-phone".to_string(),
        ),
    }));

    let business = extract_detail_with_driver(&driver, &place())
        .await
        .expect("extract detail");

    assert_eq!(business.phone, None);
    assert_eq!(business.phone_raw.as_deref(), Some("Tel: 12"));
}

#[tokio::test]
async fn extract_detail_rejects_out_of_range_coordinates_from_source_url() {
    let driver = ScriptedBusinessDetail::new(Ok(BusinessDetailSnapshot {
        name: "Bad Coordinate Shop".to_string(),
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

- [ ] **Step 2: Run the parser target**

Run:

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml --test m2_stage5_extract_detail
```

Expected: the new tests pass if current normalization already satisfies the contract. If either fails, the output must identify the phone-length or coordinate-range gap.

- [ ] **Step 3: Apply a minimal parser fix only after RED**

Modify `src-tauri/src/pipeline/detail.rs` only if Step 2 proves a gap. Keep the six-digit minimum and latitude/longitude range checks private to the detail module.

- [ ] **Step 4: Verify URL and duplicate coverage remains GREEN**

Run:

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml --test m2_stage1_search_url --test m2_stage5_extract_detail --test m2_stage6_save_business
```

Expected: URL construction, field/phone parsing, coordinates, and duplicate-ignore tests all pass.

### Task 2: Static HTML Fixture Integration

**Files:**
- Modify: `src-tauri/Cargo.toml`
- Create: `src-tauri/tests/fixtures/google_maps_detail_complete.html`
- Create: `src-tauri/tests/fixtures/google_maps_detail_missing_name.html`
- Create: `src-tauri/tests/m6_mock_page.rs`

- [ ] **Step 1: Add minimal HTML fixtures**

Create the complete fixture:

```html
<!doctype html>
<html>
  <body data-source-url="https://www.google.com/maps/place/Azul/@41.390205,2.154007,17z">
    <main role="main">
      <h1> Azul Football Shirts </h1>
      <button data-item-id="phone:main" aria-label="Teléfono: +34 900 123 456"></button>
      <button data-item-id="address" aria-label="Carrer de Mallorca 1, Barcelona"></button>
      <a data-item-id="authority" href="https://azul.example">Website</a>
    </main>
  </body>
</html>
```

Create the malformed fixture with `[role='main']` present but no `h1`, while retaining optional phone/address elements.

- [ ] **Step 2: Add the fixture parser test with the desired driver API**

Add `dom_query = "0.27"` under `[dev-dependencies]`, then create `m6_mock_page.rs` with:

```rust
struct HtmlBusinessDetailDriver {
    html: &'static str,
}

impl BusinessDetailDriver for HtmlBusinessDetailDriver {
    fn read_detail(
        &self,
    ) -> impl Future<Output = Result<BusinessDetailSnapshot, StageError>> + Send {
        let result = snapshot_from_html(self.html);
        async move { result }
    }
}
```

`snapshot_from_html` must:

- parse with `dom_query::Document`;
- select the panel and fields using `GOOGLE_MAPS_SELECTORS`;
- prefer `aria-label`, then text for phone/address;
- prefer `href`, then `aria-label`, then text for website;
- read test-only source URL from `body[data-source-url]`;
- return `SelectorMissing` for absent panel or name.

Add tests:

```rust
#[tokio::test]
async fn mock_detail_page_uses_production_selectors_and_normalization() {
    let business = extract_detail_with_driver(
        &HtmlBusinessDetailDriver {
            html: include_str!("fixtures/google_maps_detail_complete.html"),
        },
        &place(),
    )
    .await
    .expect("extract fixture");

    assert_eq!(business.name, "Azul Football Shirts");
    assert_eq!(business.phone.as_deref(), Some("+34900123456"));
    assert_eq!(business.lat, Some(41.390205));
    assert_eq!(business.lng, Some(2.154007));
    assert_eq!(business.website.as_deref(), Some("https://azul.example"));
}

#[tokio::test]
async fn mock_detail_page_reports_missing_business_name_selector() {
    let error = extract_detail_with_driver(
        &HtmlBusinessDetailDriver {
            html: include_str!("fixtures/google_maps_detail_missing_name.html"),
        },
        &place(),
    )
    .await
    .expect_err("missing name");

    assert_eq!(error.kind(), "selector_missing");
    assert!(error.to_string().contains(GOOGLE_MAPS_SELECTORS.business_name.css));
}
```

- [ ] **Step 3: Verify the mock-page tests**

Run:

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml --test m6_mock_page
```

Expected: both fixture tests pass without Chrome or network access.

### Task 3: Continue After Skippable Place Failure

**Files:**
- Modify: `src-tauri/tests/m4_collection_runner.rs`
- Modify after RED: `src-tauri/src/pipeline/detail.rs`
- Modify after RED: `src-tauri/src/pipeline/runner.rs`

- [ ] **Step 1: Write the failing runner continuation test**

Use `FakePipeline::open_detail_failure()` with two places, where index 0 returns `StageError::Timeout` and index 1 returns a valid business:

```rust
#[tokio::test]
async fn collection_runner_skips_detail_timeout_and_saves_later_place() {
    let pool = test_pool().await;
    let input = search_input();
    let job_id = running_job(&pool, &input).await;
    let temp_dir = tempfile::tempdir().expect("temp dir");
    let log_file = temp_dir.path().join("pipeline.jsonl");
    let pipeline = FakePipeline::open_detail_failure();

    run_collection_job_with_pipeline(&pool, &log_file, job_id, &input, &pipeline)
        .await
        .expect("skippable place failure");

    let row: (String, i64, Option<String>) =
        sqlx::query_as("SELECT status, scraped_count, last_cursor FROM jobs WHERE id = ?")
            .bind(job_id)
            .fetch_one(&pool)
            .await
            .expect("job row");
    assert_eq!(row.0, "done");
    assert_eq!(row.1, 1);
    assert_eq!(row.2.as_deref(), Some("place_index:1"));

    let names: Vec<(String,)> =
        sqlx::query_as("SELECT name FROM businesses WHERE job_id = ? ORDER BY id")
            .bind(job_id)
            .fetch_all(&pool)
            .await
            .expect("business rows");
    assert_eq!(names, vec![("Business 1".to_string(),)]);

    let log = std::fs::read_to_string(log_file).expect("log");
    assert!(log.contains(r#""stage":"open_detail""#));
    assert!(log.contains("detail panel"));
    assert!(log.contains(r#""stage":"save_business""#));
}
```

- [ ] **Step 2: Run and verify RED**

Run:

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml --test m4_collection_runner collection_runner_skips_detail_timeout_and_saves_later_place -- --exact
```

Expected: FAIL because the current non-quota runner returns the first timeout and marks the job failed.

- [ ] **Step 3: Expose the existing skippable-error classifier within the crate**

Change:

```rust
fn is_skippable_place_error(error: &StageError) -> bool
```

to:

```rust
pub(crate) fn is_skippable_place_error(error: &StageError) -> bool
```

Import it in `runner.rs` from `pipeline::detail`.

- [ ] **Step 4: Continue after skippable errors in collection loops**

For the non-quota loop, wrap open/extract/save for one place in a result and:

```rust
match place_result {
    Ok(()) => record_place_progress(pool, job_id, place.index).await?,
    Err(error) if is_skippable_place_error(&error) => continue,
    Err(error) => return Err(error),
}
```

Apply the same classification in quota and persistent loops after the current place has been released/settled. Skippable errors continue; captcha and other non-skippable errors still return immediately. Do not increment progress for skipped places.

- [ ] **Step 5: Update the existing quota timeout test**

Rename the current test to `collection_runner_releases_failed_place_and_continues_with_quota` and assert a successful completion:

```rust
assert_eq!(
    quota.events(),
    [
        "reserve:2",
        "release:reservation-1:0:stage_failed",
        "release:reservation-1:1:duplicate_or_empty_phone",
    ]
);
```

Assert job status `done`, scraped count `1`, and only Business 1 is stored.

- [ ] **Step 6: Verify runner tests are GREEN**

Run:

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml --test m4_collection_runner
```

Expected: all runner tests pass, including quota release, captcha pause, failure injection, and resume coverage.

### Task 4: Tracking And Full Verification

**Files:**
- Modify: `docs/superpowers/plans/2026-06-14-m6-testing-packaging.md`
- Modify: `.context/current-status.md`
- Modify: `.context/task-breakdown.md`
- Modify: `.context/work-log.md`
- Modify if RED exposes a defect: `.context/bug-log.md`

- [ ] **Step 1: Mark parser and mock integration tasks complete**

Check Task 2 and Task 3 in the M6 testing plan. Update current status to include:

```markdown
M6 已完成 `单元测试（字段解析/URL构造/电话规整/去重）+ 集成测试（mock 页面）`
```

Set the next step to the real Barcelona acceptance run.

- [ ] **Step 2: Record any proven orchestration bug**

If the RED runner test confirms one skippable place aborts the job, record symptom, root cause, resolution, and prevention in `.context/bug-log.md`.

- [ ] **Step 3: Run targeted verification**

Run:

```powershell
cargo fmt --manifest-path .\src-tauri\Cargo.toml
cargo test --manifest-path .\src-tauri\Cargo.toml --test m2_stage1_search_url --test m2_stage5_extract_detail --test m2_stage6_save_business --test m4_collection_runner --test m6_mock_page
```

Expected: all targeted tests pass.

- [ ] **Step 4: Run full verification**

Run:

```powershell
cargo fmt --manifest-path .\src-tauri\Cargo.toml --check
cargo test --manifest-path .\src-tauri\Cargo.toml
python C:\Users\m1591\.codex\skills\project-context-os\scripts\validate_context.py --project-root .
git diff --check
```

Expected: all non-ignored Rust tests pass, context is valid, and formatting/diff checks succeed. The real Google smoke test remains ignored.

- [ ] **Step 5: Commit**

```powershell
git add .
git commit -m "test: add M6 parser and mock page coverage"
```
