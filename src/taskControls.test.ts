import assert from "node:assert/strict";
import test from "node:test";
import {
  buildSearchInput,
  getPrimaryTaskAction,
  getTaskStatusLabel,
  taskStatusFromJobControl,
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
