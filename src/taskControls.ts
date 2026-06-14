export type TaskStatus = "idle" | "running" | "paused" | "done" | "failed";
export type TaskAction = "start" | "pause" | "resume";

export type SearchFormDraft = {
  region: string;
  countryCode: string;
  country: string;
  provinceCode: string;
  province: string;
  city: string;
  customRegion: string;
  keyword: string;
  quota: string;
  visibleBrowser: boolean;
};

export type SearchInputPayload = {
  region: string;
  keyword: string;
  target_count: number;
  visible_browser: boolean;
};

export type JobControlState = {
  job_id: number;
  status: string;
  last_cursor: string | null;
};

export type JobProgressSnapshot = {
  job_id: number;
  status: string;
  target_count: number;
  scraped_count: number;
  last_cursor: string | null;
  error_summary: string | null;
};

export type JobHistoryRow = {
  job_id: number;
  region: string;
  keyword: string;
  status: string;
  target_count: number;
  scraped_count: number;
  new_count: number;
  existing_count: number;
  last_cursor: string | null;
  error_summary: string | null;
  created_at: string;
  updated_at: string;
};

export type StageLogEvent = {
  job_id: number;
  stage: string;
  place_index: number | null;
  outcome: string;
  error: string | null;
};

export type CsvExportResult = {
  path: string;
  row_count: number;
};

export type ExportScope = "task" | "filter" | "all";
export type ExportFormat = "csv" | "xlsx";
export type XlsxExportScope = ExportScope;

export type BusinessResultRow = {
  id: number;
  job_id: number;
  name: string;
  phone: string | null;
  address: string | null;
  lat: number | null;
  lng: number | null;
  website: string | null;
  source_url: string;
  scraped_at: string | null;
};

export type BusinessMapPoint = {
  id: number;
  name: string;
  address: string | null;
  lat: number;
  lng: number;
};

export type StreetViewTarget = {
  name: string;
  lat: number;
  lng: number;
};

export type StreetViewEnv = {
  VITE_GOOGLE_MAPS_API_KEY?: string;
  VITE_GOOGLE_MAPS_EMBED_API_KEY?: string;
};

export type StreetViewUrlInput = {
  apiKey: string;
  lat: number;
  lng: number;
};

export type CoordinateInput = {
  lat: number;
  lng: number;
};

export type ScrollContainerMetrics = {
  scrollTop: number;
  clientHeight: number;
};

export type RowMetrics = {
  offsetTop: number;
  offsetHeight: number;
};

export type ResultSortField = "name" | "phone" | "address" | "scraped_at";
export type ResultSortDirection = "asc" | "desc";

export type ResultSortState = {
  sortBy: ResultSortField;
  sortDir: ResultSortDirection;
};

export type PrimaryTaskAction = {
  action: TaskAction;
  label: string;
  disabled: boolean;
};

export function getPrimaryTaskAction(status: TaskStatus): PrimaryTaskAction {
  if (status === "running") {
    return { action: "pause", label: "暂停", disabled: false };
  }

  if (status === "paused") {
    return { action: "resume", label: "继续", disabled: false };
  }

  return { action: "start", label: "开始", disabled: false };
}

export function getTaskStatusLabel(status: TaskStatus): string {
  switch (status) {
    case "idle":
      return "未开始";
    case "running":
      return "运行中";
    case "paused":
      return "已暂停";
    case "done":
      return "已完成";
    case "failed":
      return "失败";
  }
}

export function buildSearchInput(draft: SearchFormDraft): SearchInputPayload {
  const quota = Number(draft.quota);

  if (!Number.isInteger(quota) || quota < 1 || quota > 1000) {
    throw new Error("quota must be between 1 and 1000");
  }

  return {
    region: getSearchRegion(draft),
    keyword: draft.keyword.trim(),
    target_count: quota,
    visible_browser: draft.visibleBrowser,
  };
}

export function getSearchRegion(draft: SearchFormDraft): string {
  const customRegion = draft.customRegion.trim();

  if (customRegion) {
    return customRegion;
  }

  const locationParts = [draft.city, draft.province, draft.country]
    .map((part) => part.trim())
    .filter(Boolean)
    .filter((part, index, parts) => {
      const normalized = normalizeLocationPart(part);
      return (
        parts.findIndex(
          (candidate) => normalizeLocationPart(candidate) === normalized,
        ) === index
      );
    });

  return locationParts.length > 0 ? locationParts.join(" ") : draft.region.trim();
}

function normalizeLocationPart(part: string): string {
  return part.trim().replace(/\s+/g, " ").toLocaleLowerCase();
}

export function taskStatusFromJobControl(job: JobControlState): TaskStatus {
  switch (job.status) {
    case "running":
      return "running";
    case "paused":
      return "paused";
    case "done":
      return "done";
    case "failed":
      return "failed";
    default:
      return "idle";
  }
}

export function getProgressPercent(progress: JobProgressSnapshot): number {
  if (progress.target_count <= 0) {
    return 0;
  }

  return Math.min(
    100,
    Math.max(0, Math.round((progress.scraped_count / progress.target_count) * 100)),
  );
}

export function stageOutcomeLabel(outcome: string): string {
  switch (outcome) {
    case "started":
      return "开始";
    case "success":
      return "成功";
    case "error":
      return "错误";
    case "skipped":
      return "跳过";
    default:
      return outcome;
  }
}

export function getStageLabel(stage: string): string {
  switch (stage) {
    case "quota_reserve":
      return "额度预占";
    case "build_search_url":
      return "构造检索";
    case "load_page":
      return "加载页面";
    case "scroll_results":
      return "滚动加载";
    case "open_detail":
      return "点击详情";
    case "extract_detail":
      return "解析字段";
    case "save_business":
      return "落库";
    case "quota_confirm":
      return "确认扣除";
    case "quota_release":
      return "释放预占";
    default:
      return stage;
  }
}

export function getStageErrorMessage(error: unknown): string {
  if (typeof error === "string") {
    return error;
  }

  if (error && typeof error === "object" && "Validation" in error) {
    const validation = (error as { Validation: string }).Validation;
    return `输入校验失败：${validation}`;
  }

  if (error && typeof error === "object" && "CloudQuota" in error) {
    const cloudQuota = (error as { CloudQuota: string }).CloudQuota;
    return `云端授权/额度失败：${cloudQuota}`;
  }

  if (error instanceof Error) {
    return error.message;
  }

  return "操作失败，请查看日志";
}

export function getNextResultSort(
  current: ResultSortState,
  sortBy: ResultSortField,
): ResultSortState {
  if (current.sortBy === sortBy) {
    return {
      sortBy,
      sortDir: current.sortDir === "asc" ? "desc" : "asc",
    };
  }

  return {
    sortBy,
    sortDir: sortBy === "scraped_at" ? "desc" : "asc",
  };
}

export function getResultPhoneDisplay(row: BusinessResultRow): string {
  return row.phone?.trim() || "未采集";
}

export function getCsvExportMessage(result: CsvExportResult): string {
  return `已导出 ${result.row_count} 条结果：${result.path}`;
}

export function getXlsxExportMessage(
  result: CsvExportResult,
  scope: ExportScope,
): string {
  const label =
    scope === "all" ? "全部" : scope === "filter" ? "当前筛选" : "当前任务";
  return `已导出${label} ${result.row_count} 条结果：${result.path}`;
}

export function getExportScopeLabel(scope: ExportScope): string {
  switch (scope) {
    case "task":
      return "任务";
    case "filter":
      return "筛选";
    case "all":
      return "全部";
  }
}

export function getExportButtonLabel(
  format: ExportFormat,
  scope: ExportScope,
  isExporting: boolean,
): string {
  if (isExporting) {
    return "导出中";
  }

  return `${format === "csv" ? "CSV" : "Excel"} ${getExportScopeLabel(scope)}`;
}

export function getDefaultExportFileName(
  format: ExportFormat,
  scope: ExportScope,
  jobId: number | null,
): string {
  const extension = format === "csv" ? "csv" : "xlsx";
  if (scope === "all") {
    return `bizfinder-all.${extension}`;
  }

  const safeJobId = jobId ?? "current";
  const suffix = scope === "filter" ? "-filtered" : "";
  return `bizfinder-job-${safeJobId}${suffix}.${extension}`;
}

export function getJobHistorySummary(row: JobHistoryRow): string {
  return `新增 ${row.new_count} / 未新增 ${row.existing_count} / 已处理 ${row.scraped_count}`;
}

export function getBusinessMapPoints(
  rows: BusinessResultRow[],
): BusinessMapPoint[] {
  return rows
    .filter(
      (row): row is BusinessResultRow & { lat: number; lng: number } =>
        typeof row.lat === "number" &&
        typeof row.lng === "number" &&
        Number.isFinite(row.lat) &&
        Number.isFinite(row.lng) &&
        row.lat >= -90 &&
        row.lat <= 90 &&
        row.lng >= -180 &&
        row.lng <= 180,
    )
    .map((row) => ({
      id: row.id,
      name: row.name,
      address: row.address,
      lat: row.lat,
      lng: row.lng,
    }));
}

export function getInitialSelectedBusinessId(
  rows: BusinessResultRow[],
  currentId: number | null,
): number | null {
  const points = getBusinessMapPoints(rows);

  if (currentId !== null && points.some((point) => point.id === currentId)) {
    return currentId;
  }

  return points[0]?.id ?? null;
}

export function getSelectedRowScrollTop(
  container: ScrollContainerMetrics,
  row: RowMetrics,
): number {
  const visibleTop = container.scrollTop;
  const visibleBottom = visibleTop + container.clientHeight;
  const rowTop = row.offsetTop;
  const rowBottom = rowTop + row.offsetHeight;

  if (rowTop >= visibleTop && rowBottom <= visibleBottom) {
    return container.scrollTop;
  }

  return Math.max(
    0,
    rowTop - Math.round((container.clientHeight - row.offsetHeight) / 2),
  );
}

export function getStreetViewTarget(
  point: BusinessMapPoint | null,
): StreetViewTarget | null {
  if (!point) {
    return null;
  }

  return {
    name: point.name,
    lat: point.lat,
    lng: point.lng,
  };
}

export function getStreetViewApiKey(env: StreetViewEnv): string | null {
  const key =
    env.VITE_GOOGLE_MAPS_EMBED_API_KEY?.trim() ||
    env.VITE_GOOGLE_MAPS_API_KEY?.trim();

  return key || null;
}

export function buildGoogleStreetViewEmbedUrl({
  apiKey,
  lat,
  lng,
}: StreetViewUrlInput): string {
  const params = new URLSearchParams({
    key: apiKey,
    location: `${lat},${lng}`,
    fov: "80",
    pitch: "0",
  });

  return `https://www.google.com/maps/embed/v1/streetview?${params.toString()}`;
}

export function buildMapillaryFallbackUrl({ lat, lng }: CoordinateInput): string {
  const params = new URLSearchParams({
    lat: String(lat),
    lng: String(lng),
    z: "17",
  });

  return `https://www.mapillary.com/app/?${params.toString()}`;
}
