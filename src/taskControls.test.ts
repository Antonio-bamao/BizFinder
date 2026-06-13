import assert from "node:assert/strict";
import test from "node:test";
import {
  buildSearchInput,
  getProgressPercent,
  getPrimaryTaskAction,
  stageOutcomeLabel,
  getTaskStatusLabel,
  getNextResultSort,
  getResultPhoneDisplay,
  taskStatusFromJobControl,
  type BusinessResultRow,
  type ResultSortState,
  type SearchFormDraft,
} from "./taskControls.js";

test("primary task action follows task status", () => {
  assert.deepEqual(getPrimaryTaskAction("idle"), {
    action: "start",
    label: "开始",
    disabled: false,
  });
  assert.deepEqual(getPrimaryTaskAction("running"), {
    action: "pause",
    label: "暂停",
    disabled: false,
  });
  assert.deepEqual(getPrimaryTaskAction("paused"), {
    action: "resume",
    label: "继续",
    disabled: false,
  });
  assert.equal(getTaskStatusLabel("failed"), "失败");
});

test("search input trims text and keeps quota numeric", () => {
  const draft: SearchFormDraft = {
    region: "  Barcelona  ",
    keyword: "  camisetas de futbol ",
    quota: "200",
    visibleBrowser: true,
  };

  assert.deepEqual(buildSearchInput(draft), {
    region: "Barcelona",
    keyword: "camisetas de futbol",
    target_count: 200,
    visible_browser: true,
  });
});

test("search input rejects invalid quota before invoking backend", () => {
  assert.throws(
    () =>
      buildSearchInput({
        region: "Barcelona",
        keyword: "shops",
        quota: "1001",
        visibleBrowser: false,
      }),
    /quota must be between 1 and 1000/,
  );
});

test("job control response maps backend status to task status", () => {
  assert.equal(
    taskStatusFromJobControl({ job_id: 1, status: "running", last_cursor: null }),
    "running",
  );
  assert.equal(
    taskStatusFromJobControl({
      job_id: 1,
      status: "paused",
      last_cursor: "place_index:7",
    }),
    "paused",
  );
});

test("progress percent clamps to the target count", () => {
  assert.equal(
    getProgressPercent({
      job_id: 1,
      status: "running",
      target_count: 25,
      scraped_count: 5,
      last_cursor: null,
      error_summary: null,
    }),
    20,
  );
  assert.equal(
    getProgressPercent({
      job_id: 1,
      status: "running",
      target_count: 10,
      scraped_count: 99,
      last_cursor: null,
      error_summary: null,
    }),
    100,
  );
});

test("stage outcome labels are user facing", () => {
  assert.equal(stageOutcomeLabel("started"), "开始");
  assert.equal(stageOutcomeLabel("success"), "成功");
  assert.equal(stageOutcomeLabel("error"), "错误");
  assert.equal(stageOutcomeLabel("skipped"), "跳过");
});

test("result sort toggles direction on the same field", () => {
  const current: ResultSortState = { sortBy: "name", sortDir: "asc" };

  assert.deepEqual(getNextResultSort(current, "name"), {
    sortBy: "name",
    sortDir: "desc",
  });
  assert.deepEqual(getNextResultSort(current, "scraped_at"), {
    sortBy: "scraped_at",
    sortDir: "desc",
  });
});

test("business result phone display stays textual", () => {
  const row: BusinessResultRow = {
    id: 1,
    job_id: 7,
    name: "Alpha Shop",
    phone: "+34600123456",
    address: null,
    lat: null,
    lng: null,
    website: null,
    source_url: "https://example.test",
    scraped_at: null,
  };

  assert.equal(getResultPhoneDisplay(row), "+34600123456");
  assert.equal(getResultPhoneDisplay({ ...row, phone: null }), "未采集");
});
