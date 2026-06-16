import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const app = readFileSync(new URL("../src/App.tsx", import.meta.url), "utf8");
const billingPlans = readFileSync(new URL("../src/billingPlans.ts", import.meta.url), "utf8");
const css = readFileSync(new URL("../src/styles.css", import.meta.url), "utf8");
const tauriConfig = JSON.parse(
  readFileSync(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8"),
);
const tauriCapabilities = JSON.parse(
  readFileSync(
    new URL("../src-tauri/capabilities/default.json", import.meta.url),
    "utf8",
  ),
);
const countries = JSON.parse(
  readFileSync(new URL("../public/locations/countries.json", import.meta.url), "utf8"),
);

test("desktop shell exposes glass sidebar and task workspace", () => {
  assert.match(app, /className="desktop-frame"/);
  assert.match(app, /className="app-sidebar"/);
  assert.match(app, /className="tasks-table"/);
  assert.match(app, />BizFinder猎客</);
  assert.doesNotMatch(app, />地图采集器</);
  assert.match(css, /backdrop-filter:\s*blur/);
  assert.match(css, /\.app-sidebar/);
  assert.match(css, /\.desktop-frame/);
});

test("desktop app uses one custom frameless window shell", () => {
  assert.equal(tauriConfig.app.windows[0].decorations, false);
  assert.equal(tauriConfig.app.windows[0].transparent, true);
  assert.match(app, /className="window-drag-region"/);
  assert.match(app, /className="window-controls"/);
  assert.match(app, /getCurrentWindow/);
  assert.match(app, /startDragging/);
  assert.match(css, /\.window-controls/);
  assert.match(css, /\.window-control\.close/);
  assert.deepEqual(tauriCapabilities.windows, ["main"]);
  assert.ok(tauriCapabilities.permissions.includes("core:window:allow-close"));
  assert.ok(tauriCapabilities.permissions.includes("core:window:allow-minimize"));
  assert.ok(
    tauriCapabilities.permissions.includes("core:window:allow-start-dragging"),
  );
  assert.ok(
    tauriCapabilities.permissions.includes("core:window:allow-toggle-maximize"),
  );
});

test("search controls wrap the submit button inside the form card", () => {
  assert.match(css, /\.command-panel\s*\{[\s\S]*grid-template-columns:\s*1fr/);
  assert.match(css, /\.search-form\s*\{[\s\S]*grid-template-columns:\s*repeat\(12,/);
  assert.match(css, /\.search-form button\[type="submit"\]\s*\{[\s\S]*grid-column:\s*11 \/ -1/);
  assert.match(css, /\.command-message\s*\{[\s\S]*display:\s*flex/);
});

test("search form supports hierarchical location selection", () => {
  assert.match(app, /getCountries/);
  assert.match(app, /getStatesOfCountry/);
  assert.match(app, /getCitiesOfState/);
  assert.match(app, /countryCode/);
  assert.match(app, /provinceCode/);
  assert.doesNotMatch(app, /locationOptions/);
  assert.match(app, /国家/);
  assert.match(app, /省 \/ 州 \/ 地区/);
  assert.match(app, /城市/);
  assert.match(app, /自定义地区/);
  assert.match(app, /当前范围：/);
  assert.match(css, /\.location-picker/);
  assert.match(css, /\.location-picker\s*\{[\s\S]*border:\s*0/);
  assert.match(css, /\.location-grid\s*\{[\s\S]*grid-template-columns:\s*minmax\(104px,\s*1fr\)/);
});

test("country location data has Chinese display names", () => {
  const china = countries.find((country) => country.iso2 === "CN");
  const spain = countries.find((country) => country.iso2 === "ES");

  assert.equal(china?.zhName, "中国");
  assert.equal(spain?.zhName, "西班牙");
  assert.match(app, /country: "西班牙"/);
});

test("search and task management render as separate views", () => {
  assert.match(app, /"stats"/);
  assert.match(app, /activeView === "search"/);
  assert.match(app, /activeView === "tasks"/);
  assert.match(app, /activeView === "results"/);
  assert.match(app, /activeView === "stats"/);
  assert.match(app, /activeView === "plans"/);
  assert.match(app, /activeView === "settings"/);
  assert.match(app, /className="view-stack search-view"/);
  assert.match(app, /className="tasks-view"/);
});

test("sidebar routes expose product pages beyond collection", () => {
  assert.match(app, /className="results-view"/);
  assert.match(app, /className="stats-view"/);
  assert.match(app, /className="plans-view"/);
  assert.match(app, /className="settings-view"/);
  assert.match(app, /className="account-view"/);
  assert.match(app, /数据统计/);
  assert.match(app, /采集活跃度/);
  assert.match(app, /套餐与额度/);
  assert.match(app, /BIZFINDER_QUOTA_ENDPOINT/);
  assert.match(app, /BIZFINDER_AUTH_TOKEN/);
  assert.match(css, /\.stats-kpi-grid/);
  assert.match(css, /\.heatmap-board/);
  assert.match(css, /\.plan-grid/);
  assert.match(css, /\.settings-panel/);
  assert.match(css, /\.account-hero/);
});

test("pricing page presents four approved BizFinder tiers without claiming planned batch features", () => {
  for (const text of [
    "FREE 免费版",
    "PLUS 进阶版",
    "PRO 专业版",
    "ULTRA 商业版",
    "¥299 / 200 额度",
    "¥499 / 400 额度",
    "¥899 / 800 额度",
    "首次入库且包含有效电话",
  ]) {
    assert.match(`${app}\n${billingPlans}`, new RegExp(text));
  }
  assert.match(app, /批量队列规划中/);
  assert.doesNotMatch(app, /团队额度池/);
  assert.doesNotMatch(app, /多席位/);
});

test("search workspace stacks map above task panels", () => {
  assert.match(css, /\.workspace\s*\{[\s\S]*grid-template-columns:\s*1fr/);
  assert.match(css, /\.map-panel\s*\{[\s\S]*position:\s*relative/);
  assert.match(css, /\.side-panel\s*\{[\s\S]*grid-template-columns:\s*repeat\(3,/);
  assert.match(css, /\.result-panel\s*\{[\s\S]*grid-column:\s*1 \/ -1/);
  assert.doesNotMatch(
    css,
    /\.workspace\s*\{[\s\S]*grid-template-columns:\s*minmax\(420px,\s*1fr\)\s*minmax\(360px,\s*440px\)/,
  );
});

test("desktop shell prevents nested page scrollbars", () => {
  assert.match(css, /html,\s*body,\s*#root\s*\{[\s\S]*height:\s*100%/);
  assert.match(css, /html,\s*body,\s*#root\s*\{[\s\S]*overflow:\s*hidden/);
  assert.match(css, /\.app-shell\s*\{[\s\S]*height:\s*100%/);
  assert.match(css, /\.app-shell\s*\{[\s\S]*overflow:\s*hidden/);
  assert.match(css, /\.desktop-frame\s*\{[\s\S]*height:\s*100%/);
  assert.match(css, /\.app-shell\s*\{[\s\S]*padding:\s*0/);
});

test("task workspace preserves existing collection controls", () => {
  assert.match(app, /onSubmit=\{handleSubmit\}/);
  assert.match(app, /export_business_results_csv/);
  assert.match(app, /export_business_results_xlsx/);
  assert.match(app, /MapContainer/);
  assert.match(app, /list_recent_stage_events/);
});
