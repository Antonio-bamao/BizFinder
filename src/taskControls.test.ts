import assert from "node:assert/strict";
import test from "node:test";
import {
  buildSearchInput,
  buildGoogleStreetViewEmbedUrl,
  buildMapillaryFallbackUrl,
  getBusinessMapPoints,
  getCsvExportMessage,
  getDefaultExportFileName,
  getExportButtonLabel,
  getExportScopeLabel,
  getXlsxExportMessage,
  getJobHistorySummary,
  getInitialSelectedBusinessId,
  getProgressPercent,
  getPrimaryTaskAction,
  stageOutcomeLabel,
  getSelectedRowScrollTop,
  getStreetViewApiKey,
  getStreetViewTarget,
  getStageErrorMessage,
  getStageLabel,
  getTaskStatusLabel,
  getNextResultSort,
  getResultPhoneDisplay,
  taskStatusFromJobControl,
  type BusinessResultRow,
  type JobHistoryRow,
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
    countryCode: "",
    country: "",
    provinceCode: "",
    province: "",
    city: "",
    customRegion: "",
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

test("search input builds hierarchical location range", () => {
  const draft: SearchFormDraft = {
    region: "",
    countryCode: "CN",
    country: "中国",
    provinceCode: "GD",
    province: "广东省",
    city: "广州市",
    customRegion: "",
    keyword: "咖啡馆",
    quota: "120",
    visibleBrowser: false,
  };

  assert.deepEqual(buildSearchInput(draft), {
    region: "广州市 广东省 中国",
    keyword: "咖啡馆",
    target_count: 120,
    visible_browser: false,
  });
});

test("search input deduplicates matching province and city names", () => {
  const draft: SearchFormDraft = {
    region: "",
    countryCode: "ES",
    country: "Spain",
    provinceCode: "B",
    province: "Barcelona",
    city: "Barcelona",
    customRegion: "",
    keyword: "camisetas fútbol",
    quota: "200",
    visibleBrowser: true,
  };

  assert.deepEqual(buildSearchInput(draft), {
    region: "Barcelona Spain",
    keyword: "camisetas fútbol",
    target_count: 200,
    visible_browser: true,
  });
});

test("custom region overrides hierarchical location range", () => {
  const draft: SearchFormDraft = {
    region: "",
    countryCode: "CN",
    country: "中国",
    provinceCode: "GD",
    province: "广东省",
    city: "广州市",
    customRegion: "  中国 广东省 深圳市 南山区  ",
    keyword: "五金店",
    quota: "50",
    visibleBrowser: true,
  };

  assert.equal(buildSearchInput(draft).region, "中国 广东省 深圳市 南山区");
});

test("search input rejects invalid quota before invoking backend", () => {
  assert.throws(
    () =>
      buildSearchInput({
        region: "Barcelona",
        countryCode: "",
        country: "",
        provinceCode: "",
        province: "",
        city: "",
        customRegion: "",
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

test("stage labels include cloud quota stages", () => {
  assert.equal(getStageLabel("quota_reserve"), "额度预占");
  assert.equal(getStageLabel("quota_confirm"), "确认扣除");
  assert.equal(getStageLabel("quota_release"), "释放预占");
});

test("stage error message explains cloud quota failures", () => {
  assert.equal(
    getStageErrorMessage({
      CloudQuota: "BIZFINDER_QUOTA_ENDPOINT and BIZFINDER_AUTH_TOKEN are required",
    }),
    "云端授权/额度失败：BIZFINDER_QUOTA_ENDPOINT and BIZFINDER_AUTH_TOKEN are required",
  );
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

test("business map points only include valid coordinates", () => {
  const rows: BusinessResultRow[] = [
    {
      id: 1,
      job_id: 7,
      name: "Alpha Shop",
      phone: null,
      address: "Barcelona",
      lat: 41.390205,
      lng: 2.154007,
      website: null,
      source_url: "https://example.test/alpha",
      scraped_at: null,
    },
    {
      id: 2,
      job_id: 7,
      name: "No Coordinate",
      phone: null,
      address: null,
      lat: null,
      lng: 2.154007,
      website: null,
      source_url: "https://example.test/missing",
      scraped_at: null,
    },
    {
      id: 3,
      job_id: 7,
      name: "Invalid Latitude",
      phone: null,
      address: null,
      lat: 120,
      lng: 2.154007,
      website: null,
      source_url: "https://example.test/invalid",
      scraped_at: null,
    },
  ];

  assert.deepEqual(getBusinessMapPoints(rows), [
    {
      id: 1,
      name: "Alpha Shop",
      address: "Barcelona",
      lat: 41.390205,
      lng: 2.154007,
    },
  ]);
});

test("initial selected business prefers the current valid selection", () => {
  const rows: BusinessResultRow[] = [
    {
      id: 1,
      job_id: 7,
      name: "Alpha Shop",
      phone: null,
      address: null,
      lat: 41.390205,
      lng: 2.154007,
      website: null,
      source_url: "https://example.test/alpha",
      scraped_at: null,
    },
    {
      id: 2,
      job_id: 7,
      name: "Beta Shop",
      phone: null,
      address: null,
      lat: 41.397158,
      lng: 2.160873,
      website: null,
      source_url: "https://example.test/beta",
      scraped_at: null,
    },
  ];

  assert.equal(getInitialSelectedBusinessId(rows, 2), 2);
  assert.equal(getInitialSelectedBusinessId(rows, 99), 1);
  assert.equal(getInitialSelectedBusinessId([], 2), null);
});

test("selected row scroll target keeps visible rows stable and centers hidden rows", () => {
  assert.equal(
    getSelectedRowScrollTop(
      { scrollTop: 100, clientHeight: 220 },
      { offsetTop: 150, offsetHeight: 40 },
    ),
    100,
  );
  assert.equal(
    getSelectedRowScrollTop(
      { scrollTop: 0, clientHeight: 220 },
      { offsetTop: 420, offsetHeight: 40 },
    ),
    330,
  );
  assert.equal(
    getSelectedRowScrollTop(
      { scrollTop: 180, clientHeight: 220 },
      { offsetTop: 20, offsetHeight: 40 },
    ),
    0,
  );
});

test("street view target requires a selected point with coordinates", () => {
  assert.equal(getStreetViewTarget(null), null);
  assert.deepEqual(
    getStreetViewTarget({
      id: 1,
      name: "Alpha Shop",
      address: "Barcelona",
      lat: 41.390205,
      lng: 2.154007,
    }),
    {
      name: "Alpha Shop",
      lat: 41.390205,
      lng: 2.154007,
    },
  );
});

test("street view api key accepts embed-specific key first", () => {
  assert.equal(
    getStreetViewApiKey({
      VITE_GOOGLE_MAPS_API_KEY: "general-key",
      VITE_GOOGLE_MAPS_EMBED_API_KEY: "embed-key",
    }),
    "embed-key",
  );
  assert.equal(
    getStreetViewApiKey({
      VITE_GOOGLE_MAPS_API_KEY: " general-key ",
    }),
    "general-key",
  );
  assert.equal(getStreetViewApiKey({}), null);
});

test("street view URLs are built from encoded coordinates and key", () => {
  assert.equal(
    buildGoogleStreetViewEmbedUrl({
      apiKey: "abc 123",
      lat: 41.390205,
      lng: 2.154007,
    }),
    "https://www.google.com/maps/embed/v1/streetview?key=abc+123&location=41.390205%2C2.154007&fov=80&pitch=0",
  );
  assert.equal(
    buildMapillaryFallbackUrl({ lat: 41.390205, lng: 2.154007 }),
    "https://www.mapillary.com/app/?lat=41.390205&lng=2.154007&z=17",
  );
});

test("csv export message includes row count and output path", () => {
  assert.equal(
    getCsvExportMessage({
      row_count: 2,
      path: "C:\\Exports\\bizfinder-job-1.csv",
    }),
    "已导出 2 条结果：C:\\Exports\\bizfinder-job-1.csv",
  );
});

test("xlsx export message names the selected scope", () => {
  assert.equal(
    getXlsxExportMessage(
      {
        row_count: 3,
        path: "C:\\Exports\\bizfinder-all.xlsx",
      },
      "all",
    ),
    "已导出全部 3 条结果：C:\\Exports\\bizfinder-all.xlsx",
  );
});

test("export controls label csv and excel scopes consistently", () => {
  assert.equal(getExportScopeLabel("task"), "任务");
  assert.equal(getExportScopeLabel("filter"), "筛选");
  assert.equal(getExportScopeLabel("all"), "全部");
  assert.equal(getExportButtonLabel("csv", "task", false), "CSV 任务");
  assert.equal(getExportButtonLabel("xlsx", "filter", true), "导出中");
  assert.equal(getDefaultExportFileName("csv", "task", 7), "bizfinder-job-7.csv");
  assert.equal(
    getDefaultExportFileName("xlsx", "filter", 7),
    "bizfinder-job-7-filtered.xlsx",
  );
  assert.equal(getDefaultExportFileName("xlsx", "all", null), "bizfinder-all.xlsx");
});

test("job history summary reports new and non-new counts", () => {
  const row: JobHistoryRow = {
    job_id: 7,
    region: "Barcelona",
    keyword: "camisetas",
    status: "done",
    target_count: 25,
    scraped_count: 10,
    new_count: 6,
    existing_count: 4,
    last_cursor: null,
    error_summary: null,
    created_at: "2026-06-13T10:00:00Z",
    updated_at: "2026-06-13T11:00:00Z",
  };

  assert.equal(getJobHistorySummary(row), "新增 6 / 未新增 4 / 已处理 10");
});
