# M6 Parser And Mock Page Test Design

## Goal

Complete offline M6 coverage for field parsing, URL construction, phone normalization, duplicate handling, and mock-page integration.

## Test Layers

### Pure And Boundary Tests

Extend the existing Rust integration tests for:

- search URL trimming, Unicode/reserved-character encoding, blank input, and length limits;
- phone normalization for valid international text, invalid short values, and raw-text preservation;
- coordinate parsing with valid and out-of-range Google Maps URLs;
- duplicate-ignore behavior for matching name/address and missing-address records.

Production code changes are allowed only when a new test demonstrates a behavioral gap.

### Static HTML Fixture Tests

Add local HTML fixtures representing:

1. a complete Google Maps-style detail panel with name, phone, address, website, and source URL metadata;
2. a malformed detail page missing the required detail panel or business-name selector.

A test-only `HtmlBusinessDetailDriver` uses `dom_query` and the production `GOOGLE_MAPS_SELECTORS` values to convert fixture HTML into `BusinessDetailSnapshot`. The snapshot then flows through `extract_detail_with_driver`, so phone, whitespace, fallback, and coordinate behavior remains owned by production code.

The fixture driver must return `StageError::SelectorMissing` for missing required selectors. It must not duplicate production phone or coordinate normalization.

### Mock Pipeline Integration

Extend the existing offline `CollectionPipeline` fake to script a skippable detail failure for one place followed by a valid business for another place. The runner must:

- record the failed place and continue;
- persist the valid later business;
- advance progress only for completed places;
- finish the job as `done`;
- keep structured stage logs.

If the current runner aborts the whole job for a skippable per-place error, add the smallest orchestration change consistent with existing `StageError` and quota contracts.

## Dependencies

Add `dom_query = "0.27"` as a Rust dev dependency. The crate already exists in the resolved dependency graph, so this introduces no new production runtime dependency.

## Fixture Ownership

Fixtures live under `src-tauri/tests/fixtures/` and contain only the minimal DOM needed by the production selector adapter. They are not full copies of Google pages and contain no external assets or scripts.

## Acceptance

- Tests are deterministic, offline, and do not launch Chrome.
- Fixture parsing uses production selector constants.
- Invalid short phones become `None` while `phone_raw` remains available.
- Out-of-range coordinates are not persisted.
- Duplicate records remain ignored.
- A skippable detail failure does not prevent a later valid result from being saved.
- Targeted and full non-ignored Rust tests pass.
- Formatting, diff, and `.context` validation pass.
