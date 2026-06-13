import { FormEvent, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import L from "leaflet";
import { MapContainer, Marker, Popup, TileLayer, useMap } from "react-leaflet";
import "leaflet/dist/leaflet.css";
import {
  buildSearchInput,
  buildGoogleStreetViewEmbedUrl,
  buildMapillaryFallbackUrl,
  getBusinessMapPoints,
  getCsvExportMessage,
  getInitialSelectedBusinessId,
  getJobHistorySummary,
  getNextResultSort,
  getProgressPercent,
  getPrimaryTaskAction,
  getResultPhoneDisplay,
  getSelectedRowScrollTop,
  getStreetViewApiKey,
  getStreetViewTarget,
  getTaskStatusLabel,
  getXlsxExportMessage,
  stageOutcomeLabel,
  taskStatusFromJobControl,
  type BusinessResultRow,
  type CsvExportResult,
  type JobControlState,
  type JobHistoryRow,
  type JobProgressSnapshot,
  type ResultSortField,
  type ResultSortState,
  type SearchFormDraft,
  type SearchInputPayload,
  type StageLogEvent,
  type TaskStatus,
  type XlsxExportScope,
} from "./taskControls";

const defaultMapCenter: [number, number] = [41.3874, 2.1686];

type StreetViewStatus =
  | "idle"
  | "missing_key"
  | "checking"
  | "available"
  | "unavailable"
  | "error";

const pipelineStages = [
  "构造检索",
  "加载页面",
  "滚动加载",
  "点击详情",
  "解析字段",
  "落库",
];

function stageErrorMessage(error: unknown) {
  if (typeof error === "string") {
    return error;
  }

  if (error && typeof error === "object" && "Validation" in error) {
    const validation = (error as { Validation: string }).Validation;
    return `输入校验失败：${validation}`;
  }

  if (error instanceof Error) {
    return error.message;
  }

  return "操作失败，请查看日志";
}

export default function App() {
  const [draft, setDraft] = useState<SearchFormDraft>({
    region: "",
    keyword: "",
    quota: "200",
    visibleBrowser: true,
  });
  const [status, setStatus] = useState<TaskStatus>("idle");
  const [lastInput, setLastInput] = useState<SearchInputPayload | null>(null);
  const [activeJob, setActiveJob] = useState<JobControlState | null>(null);
  const [jobHistory, setJobHistory] = useState<JobHistoryRow[]>([]);
  const [progress, setProgress] = useState<JobProgressSnapshot | null>(null);
  const [stageLogs, setStageLogs] = useState<StageLogEvent[]>([]);
  const [results, setResults] = useState<BusinessResultRow[]>([]);
  const [resultFilter, setResultFilter] = useState("");
  const [resultSort, setResultSort] = useState<ResultSortState>({
    sortBy: "scraped_at",
    sortDir: "desc",
  });
  const [selectedBusinessId, setSelectedBusinessId] = useState<number | null>(
    null,
  );
  const [streetViewStatus, setStreetViewStatus] =
    useState<StreetViewStatus>("idle");
  const [streetViewMessage, setStreetViewMessage] = useState("");
  const [isResultLoading, setIsResultLoading] = useState(false);
  const [isExportingCsv, setIsExportingCsv] = useState(false);
  const [xlsxExportScope, setXlsxExportScope] =
    useState<XlsxExportScope | null>(null);
  const [message, setMessage] = useState("等待输入搜索条件");
  const [isSubmitting, setIsSubmitting] = useState(false);
  const resultTableRef = useRef<HTMLDivElement | null>(null);
  const primaryAction = useMemo(() => getPrimaryTaskAction(status), [status]);
  const progressPercent = progress ? getProgressPercent(progress) : 0;
  const mapPoints = useMemo(() => getBusinessMapPoints(results), [results]);
  const selectedMapPoint =
    mapPoints.find((point) => point.id === selectedBusinessId) ?? null;
  const streetViewTarget = useMemo(
    () => getStreetViewTarget(selectedMapPoint),
    [selectedMapPoint],
  );
  const streetViewApiKey = useMemo(
    () =>
      getStreetViewApiKey({
        VITE_GOOGLE_MAPS_API_KEY: import.meta.env.VITE_GOOGLE_MAPS_API_KEY,
        VITE_GOOGLE_MAPS_EMBED_API_KEY:
          import.meta.env.VITE_GOOGLE_MAPS_EMBED_API_KEY,
      }),
    [],
  );
  const streetViewEmbedUrl =
    streetViewTarget && streetViewApiKey && streetViewStatus === "available"
      ? buildGoogleStreetViewEmbedUrl({
          apiKey: streetViewApiKey,
          lat: streetViewTarget.lat,
          lng: streetViewTarget.lng,
        })
      : null;
  const mapillaryFallbackUrl = streetViewTarget
    ? buildMapillaryFallbackUrl(streetViewTarget)
    : null;

  const updateDraft = <Key extends keyof SearchFormDraft>(
    key: Key,
    value: SearchFormDraft[Key],
  ) => {
    setDraft((current) => ({ ...current, [key]: value }));
  };

  const refreshJobHistory = async () => {
    const history = await invoke<JobHistoryRow[]>("list_job_history", { limit: 8 });
    setJobHistory(history);
  };

  const handleSubmit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();

    if (primaryAction.action === "pause") {
      if (!activeJob) {
        setStatus("failed");
        setMessage("缺少当前任务，无法暂停");
        return;
      }

      setIsSubmitting(true);
      setMessage("正在暂停任务");
      try {
        const paused = await invoke<JobControlState>("pause_collection_job", {
          jobId: activeJob.job_id,
          lastCompletedPlaceIndex: null,
        });
        setActiveJob(paused);
        setStatus(taskStatusFromJobControl(paused));
        setMessage("任务已暂停，断点已保留");
      } catch (error) {
        setStatus("failed");
        setMessage(stageErrorMessage(error));
      } finally {
        setIsSubmitting(false);
      }
      return;
    }

    if (primaryAction.action === "resume") {
      if (!activeJob) {
        setStatus("failed");
        setMessage("缺少当前任务，无法继续");
        return;
      }

      setIsSubmitting(true);
      setMessage("正在继续任务");
      try {
        const resumed = await invoke<JobControlState>("resume_collection_job", {
          jobId: activeJob.job_id,
        });
        setActiveJob(resumed);
        setStatus(taskStatusFromJobControl(resumed));
        setMessage(
          resumed.last_cursor
            ? `任务已继续，将从 ${resumed.last_cursor} 恢复`
            : "任务已继续",
        );
      } catch (error) {
        setStatus("failed");
        setMessage(stageErrorMessage(error));
      } finally {
        setIsSubmitting(false);
      }
      return;
    }

    setIsSubmitting(true);
    setMessage("正在校验搜索条件");

    try {
      const input = buildSearchInput(draft);
      await invoke<SearchInputPayload>("validate_search_input", {
        input,
      });
      const job = await invoke<JobControlState>("start_collection_job", { input });
      setLastInput(input);
      setActiveJob(job);
      setResultFilter("");
      setResults([]);
      setStatus(taskStatusFromJobControl(job));
      setMessage(`任务 #${job.job_id} 已创建并启动`);
      void refreshJobHistory();
    } catch (error) {
      setStatus("failed");
      setMessage(stageErrorMessage(error));
    } finally {
      setIsSubmitting(false);
    }
  };

  useEffect(() => {
    let cancelled = false;

    const refresh = async () => {
      try {
        const history = await invoke<JobHistoryRow[]>("list_job_history", {
          limit: 8,
        });
        if (!cancelled) {
          setJobHistory(history);
        }
      } catch (error) {
        if (!cancelled) {
          setMessage(`任务历史刷新失败：${stageErrorMessage(error)}`);
        }
      }
    };

    void refresh();
    const timer = window.setInterval(refresh, 5000);

    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, []);

  useEffect(() => {
    if (!activeJob) {
      setProgress(null);
      setStageLogs([]);
      setResults([]);
      setSelectedBusinessId(null);
      return;
    }

    let cancelled = false;

    const refreshTelemetry = async () => {
      try {
        setIsResultLoading(true);
        const [nextProgress, nextLogs, nextResults] = await Promise.all([
          invoke<JobProgressSnapshot>("get_job_progress", {
            jobId: activeJob.job_id,
          }),
          invoke<StageLogEvent[]>("list_recent_stage_events", {
            jobId: activeJob.job_id,
            limit: 12,
          }),
          invoke<BusinessResultRow[]>("list_business_results", {
            jobId: activeJob.job_id,
            filter: resultFilter,
            sortBy: resultSort.sortBy,
            sortDir: resultSort.sortDir,
            limit: 200,
          }),
        ]);

        if (cancelled) {
          return;
        }

        setProgress(nextProgress);
        setStageLogs(nextLogs);
        setResults(nextResults);
        setActiveJob((current) =>
          current && current.job_id === nextProgress.job_id
            ? {
                ...current,
                status: nextProgress.status,
                last_cursor: nextProgress.last_cursor,
              }
            : current,
        );
        setStatus(
          taskStatusFromJobControl({
            job_id: nextProgress.job_id,
            status: nextProgress.status,
            last_cursor: nextProgress.last_cursor,
          }),
        );
        void refreshJobHistory();
      } catch (error) {
        if (!cancelled) {
          setMessage(`进度刷新失败：${stageErrorMessage(error)}`);
        }
      } finally {
        if (!cancelled) {
          setIsResultLoading(false);
        }
      }
    };

    void refreshTelemetry();
    const timer = window.setInterval(refreshTelemetry, 2000);

    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [activeJob?.job_id, resultFilter, resultSort.sortBy, resultSort.sortDir]);

  useEffect(() => {
    setSelectedBusinessId((current) =>
      getInitialSelectedBusinessId(results, current),
    );
  }, [results]);

  useEffect(() => {
    if (selectedBusinessId === null || !resultTableRef.current) {
      return;
    }

    const container = resultTableRef.current;
    const row = container.querySelector<HTMLTableRowElement>(
      `tr[data-business-id="${selectedBusinessId}"]`,
    );

    if (!row) {
      return;
    }

    container.scrollTop = getSelectedRowScrollTop(container, row);
  }, [selectedBusinessId]);

  useEffect(() => {
    if (!streetViewTarget) {
      setStreetViewStatus("idle");
      setStreetViewMessage("选择有坐标的商家后查看实景");
      return;
    }

    if (!streetViewApiKey) {
      setStreetViewStatus("missing_key");
      setStreetViewMessage("未配置 Google Maps API Key，主流程不受影响");
      return;
    }

    let cancelled = false;
    setStreetViewStatus("checking");
    setStreetViewMessage("正在探测 Google 街景");

    probeGoogleStreetView(streetViewTarget, streetViewApiKey)
      .then((available) => {
        if (cancelled) {
          return;
        }

        setStreetViewStatus(available ? "available" : "unavailable");
        setStreetViewMessage(
          available ? "Google 街景可用" : "附近未发现可用 Google 街景",
        );
      })
      .catch((error) => {
        if (cancelled) {
          return;
        }

        setStreetViewStatus("error");
        setStreetViewMessage(
          error instanceof Error ? error.message : "街景探测失败",
        );
      });

    return () => {
      cancelled = true;
    };
  }, [streetViewApiKey, streetViewTarget]);

  const updateResultSort = (sortBy: ResultSortField) => {
    setResultSort((current) => getNextResultSort(current, sortBy));
  };

  const exportCsv = async () => {
    if (!activeJob) {
      setMessage("缺少当前任务，无法导出");
      return;
    }

    setIsExportingCsv(true);
    setMessage("正在导出 CSV");
    try {
      const exported = await invoke<CsvExportResult>("export_business_results_csv", {
        jobId: activeJob.job_id,
        filter: resultFilter,
      });
      setMessage(getCsvExportMessage(exported));
    } catch (error) {
      setMessage(`CSV 导出失败：${stageErrorMessage(error)}`);
    } finally {
      setIsExportingCsv(false);
    }
  };

  const exportXlsx = async (scope: XlsxExportScope) => {
    if (!activeJob && scope !== "all") {
      setMessage("缺少当前任务，无法导出 Excel");
      return;
    }

    setXlsxExportScope(scope);
    setMessage("正在导出 Excel");
    try {
      const exported = await invoke<CsvExportResult>("export_business_results_xlsx", {
        jobId: activeJob?.job_id ?? null,
        filter: resultFilter,
        scope,
      });
      setMessage(getXlsxExportMessage(exported, scope));
    } catch (error) {
      setMessage(`Excel 导出失败：${stageErrorMessage(error)}`);
    } finally {
      setXlsxExportScope(null);
    }
  };

  const viewHistoryJob = (row: JobHistoryRow) => {
    setActiveJob({
      job_id: row.job_id,
      status: row.status,
      last_cursor: row.last_cursor,
    });
    setLastInput({
      region: row.region,
      keyword: row.keyword,
      target_count: row.target_count,
      visible_browser: draft.visibleBrowser,
    });
    setStatus(taskStatusFromJobControl(row));
    setMessage(`正在查看任务 #${row.job_id}`);
  };

  return (
    <main className="app-shell">
      <section className="toolbar" aria-label="搜索条件">
        <div>
          <h1>BizFinder</h1>
          <p>本地优先的 Google Maps 商家采集客户端</p>
        </div>
        <form className="search-form" onSubmit={handleSubmit}>
          <label>
            地区
            <input
              value={draft.region}
              placeholder="Barcelona"
              maxLength={100}
              disabled={status === "running" || isSubmitting}
              onChange={(event) => updateDraft("region", event.target.value)}
            />
          </label>
          <label>
            关键词
            <input
              value={draft.keyword}
              placeholder="camisetas de fútbol"
              maxLength={100}
              disabled={status === "running" || isSubmitting}
              onChange={(event) => updateDraft("keyword", event.target.value)}
            />
          </label>
          <label>
            上限
            <input
              value={draft.quota}
              type="number"
              min={1}
              max={1000}
              disabled={status === "running" || isSubmitting}
              onChange={(event) => updateDraft("quota", event.target.value)}
            />
          </label>
          <label className="checkbox-field">
            <input
              type="checkbox"
              checked={draft.visibleBrowser}
              disabled={status === "running" || isSubmitting}
              onChange={(event) =>
                updateDraft("visibleBrowser", event.target.checked)
              }
            />
            显示浏览器
          </label>
          <button type="submit" disabled={primaryAction.disabled || isSubmitting}>
            {isSubmitting ? "校验中" : primaryAction.label}
          </button>
        </form>
      </section>

      <section className="workspace">
        <div className="map-panel">
          <MapContainer
            className="business-map"
            center={defaultMapCenter}
            zoom={12}
            scrollWheelZoom
          >
            <TileLayer
              attribution='&copy; <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a>'
              url="https://{s}.tile.openstreetmap.org/{z}/{x}/{y}.png"
            />
            <MapViewport points={mapPoints} selectedPoint={selectedMapPoint} />
            {mapPoints.map((point) => (
              <Marker
                key={point.id}
                position={[point.lat, point.lng]}
                icon={businessMarkerIcon(point.id === selectedBusinessId)}
                eventHandlers={{
                  click: () => setSelectedBusinessId(point.id),
                }}
              >
                <Popup>
                  <strong>{point.name}</strong>
                  {point.address ? <p>{point.address}</p> : null}
                </Popup>
              </Marker>
            ))}
          </MapContainer>
          <div className="map-status">
            {activeJob
              ? mapPoints.length > 0
                ? `${mapPoints.length} 个坐标点`
                : "当前结果暂无可用坐标"
              : "启动任务后显示 OSM 标记点"}
          </div>
        </div>
        <div className="side-panel">
          <section className="panel status-panel" aria-live="polite">
            <div>
              <h2>任务</h2>
              <p>{message}</p>
            </div>
            <strong data-status={status}>{getTaskStatusLabel(status)}</strong>
            {lastInput ? (
              <dl className="task-summary">
                {activeJob ? (
                  <div>
                    <dt>任务</dt>
                    <dd>#{activeJob.job_id}</dd>
                  </div>
                ) : null}
                <div>
                  <dt>地区</dt>
                  <dd>{lastInput.region}</dd>
                </div>
                <div>
                  <dt>关键词</dt>
                  <dd>{lastInput.keyword}</dd>
                </div>
                <div>
                  <dt>配额</dt>
                  <dd>{lastInput.target_count}</dd>
                </div>
                {activeJob?.last_cursor ? (
                  <div>
                    <dt>断点</dt>
                    <dd>{activeJob.last_cursor}</dd>
                  </div>
                ) : null}
              </dl>
            ) : null}
          </section>
          <section className="panel progress-panel">
            <div className="panel-heading">
              <h2>实时进度</h2>
              {progress ? <span>{progressPercent}%</span> : null}
            </div>
            {progress ? (
              <>
                <div className="progress-track" aria-label="采集进度">
                  <div style={{ width: `${progressPercent}%` }} />
                </div>
                <dl className="progress-metrics">
                  <div>
                    <dt>已采集</dt>
                    <dd>{progress.scraped_count}</dd>
                  </div>
                  <div>
                    <dt>目标</dt>
                    <dd>{progress.target_count}</dd>
                  </div>
                  <div>
                    <dt>状态</dt>
                    <dd>{getTaskStatusLabel(taskStatusFromJobControl(progress))}</dd>
                  </div>
                </dl>
                {progress.error_summary ? (
                  <p className="error-summary">{progress.error_summary}</p>
                ) : null}
              </>
            ) : (
              <div className="compact-empty">等待任务启动</div>
            )}
          </section>
          <section className="panel">
            <h2>流水线</h2>
            <ol className="stage-list">
              {pipelineStages.map((stage, index) => (
                <li key={stage}>
                  <span>{index + 1}</span>
                  {stage}
                </li>
              ))}
            </ol>
          </section>
          <section className="panel log-panel">
            <h2>日志</h2>
            {stageLogs.length > 0 ? (
              <ol className="log-list">
                {stageLogs.map((event, index) => (
                  <li key={`${event.stage}-${event.place_index ?? "job"}-${index}`}>
                    <span data-outcome={event.outcome}>
                      {stageOutcomeLabel(event.outcome)}
                    </span>
                    <div>
                      <strong>{event.stage}</strong>
                      <p>
                        {event.place_index === null
                          ? "任务级事件"
                          : `结果 #${event.place_index}`}
                      </p>
                      {event.error ? <p>{event.error}</p> : null}
                    </div>
                  </li>
                ))}
              </ol>
            ) : (
              <div className="compact-empty">等待阶段日志</div>
            )}
          </section>
          <section className="panel history-panel">
            <div className="panel-heading">
              <h2>任务历史</h2>
              <span>{jobHistory.length} 个</span>
            </div>
            {jobHistory.length > 0 ? (
              <ol className="history-list">
                {jobHistory.map((row) => (
                  <li
                    key={row.job_id}
                    className={
                      row.job_id === activeJob?.job_id ? "is-selected" : undefined
                    }
                  >
                    <div>
                      <strong>
                        #{row.job_id} {row.region} / {row.keyword}
                      </strong>
                      <p>{getJobHistorySummary(row)}</p>
                      {row.error_summary ? <p>{row.error_summary}</p> : null}
                    </div>
                    <button
                      type="button"
                      className="secondary-button"
                      onClick={() => viewHistoryJob(row)}
                    >
                      查看
                    </button>
                  </li>
                ))}
              </ol>
            ) : (
              <div className="compact-empty">暂无历史任务</div>
            )}
          </section>
          <section className="panel street-view-panel">
            <div className="panel-heading">
              <h2>实景</h2>
              {streetViewTarget ? (
                <span data-street-view-status={streetViewStatus}>
                  {streetViewStatusLabel(streetViewStatus)}
                </span>
              ) : null}
            </div>
            {streetViewEmbedUrl ? (
              <iframe
                title={`${streetViewTarget?.name ?? "商家"} Google 街景`}
                src={streetViewEmbedUrl}
                loading="lazy"
                referrerPolicy="no-referrer-when-downgrade"
              />
            ) : (
              <div className="street-view-empty">
                <strong>{streetViewTarget?.name ?? "未选择商家"}</strong>
                <p>{streetViewMessage || "选择有坐标的商家后查看实景"}</p>
                {mapillaryFallbackUrl ? (
                  <a
                    href={mapillaryFallbackUrl}
                    target="_blank"
                    rel="noreferrer"
                  >
                    打开 Mapillary 附近影像
                  </a>
                ) : null}
              </div>
            )}
          </section>
          <section className="panel result-panel">
            <div className="panel-heading">
              <h2>结果</h2>
              {activeJob ? (
                <div className="result-heading-actions">
                  <span>{results.length} 条</span>
                  <button
                    type="button"
                    className="secondary-button"
                    disabled={isExportingCsv}
                    onClick={exportCsv}
                  >
                    {isExportingCsv ? "导出中" : "导出 CSV"}
                  </button>
                </div>
              ) : null}
            </div>
            <div className="result-tools">
              <label>
                筛选
                <input
                  value={resultFilter}
                  placeholder="名称 / 电话 / 地址 / 网站"
                  disabled={!activeJob}
                  onChange={(event) => setResultFilter(event.target.value)}
                />
              </label>
              <div className="export-tools" aria-label="Excel 导出范围">
                <button
                  type="button"
                  className="secondary-button"
                  disabled={!activeJob || xlsxExportScope !== null}
                  onClick={() => exportXlsx("task")}
                >
                  {xlsxExportScope === "task" ? "导出中" : "Excel 任务"}
                </button>
                <button
                  type="button"
                  className="secondary-button"
                  disabled={!activeJob || xlsxExportScope !== null}
                  onClick={() => exportXlsx("filter")}
                >
                  {xlsxExportScope === "filter" ? "导出中" : "Excel 筛选"}
                </button>
                <button
                  type="button"
                  className="secondary-button"
                  disabled={xlsxExportScope !== null}
                  onClick={() => exportXlsx("all")}
                >
                  {xlsxExportScope === "all" ? "导出中" : "Excel 全部"}
                </button>
              </div>
            </div>
            {activeJob && results.length > 0 ? (
              <div className="result-table-wrap" ref={resultTableRef}>
                <table className="result-table">
                  <thead>
                    <tr>
                      <th>
                        <button
                          type="button"
                          className="sort-button"
                          onClick={() => updateResultSort("name")}
                        >
                          名称{resultSort.sortBy === "name" ? sortMark(resultSort) : ""}
                        </button>
                      </th>
                      <th>
                        <button
                          type="button"
                          className="sort-button"
                          onClick={() => updateResultSort("phone")}
                        >
                          电话{resultSort.sortBy === "phone" ? sortMark(resultSort) : ""}
                        </button>
                      </th>
                      <th>
                        <button
                          type="button"
                          className="sort-button"
                          onClick={() => updateResultSort("address")}
                        >
                          地址{resultSort.sortBy === "address" ? sortMark(resultSort) : ""}
                        </button>
                      </th>
                      <th>
                        <button
                          type="button"
                          className="sort-button"
                          onClick={() => updateResultSort("scraped_at")}
                        >
                          时间{resultSort.sortBy === "scraped_at" ? sortMark(resultSort) : ""}
                        </button>
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    {results.map((row) => (
                      <tr
                        key={row.id}
                        data-business-id={row.id}
                        className={
                          row.id === selectedBusinessId ? "is-selected" : undefined
                        }
                        tabIndex={0}
                        onClick={() => setSelectedBusinessId(row.id)}
                        onKeyDown={(event) => {
                          if (event.key === "Enter" || event.key === " ") {
                            event.preventDefault();
                            setSelectedBusinessId(row.id);
                          }
                        }}
                      >
                        <td>
                          <a href={row.source_url} target="_blank" rel="noreferrer">
                            {row.name}
                          </a>
                          {row.website ? (
                            <a
                              className="website-link"
                              href={row.website}
                              target="_blank"
                              rel="noreferrer"
                            >
                              官网
                            </a>
                          ) : null}
                        </td>
                        <td>{getResultPhoneDisplay(row)}</td>
                        <td>{row.address || "未采集"}</td>
                        <td>{row.scraped_at || "-"}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            ) : (
              <div className="empty-state">
                {activeJob
                  ? isResultLoading
                    ? "正在刷新结果"
                    : "暂无匹配结果"
                  : "等待任务开始后填充商家表格"}
              </div>
            )}
          </section>
        </div>
      </section>
    </main>
  );
}

function sortMark(sort: ResultSortState) {
  return sort.sortDir === "asc" ? " ↑" : " ↓";
}

function MapViewport({
  points,
  selectedPoint,
}: {
  points: ReturnType<typeof getBusinessMapPoints>;
  selectedPoint: ReturnType<typeof getBusinessMapPoints>[number] | null;
}) {
  const map = useMap();

  useEffect(() => {
    if (selectedPoint) {
      map.setView([selectedPoint.lat, selectedPoint.lng], Math.max(map.getZoom(), 14), {
        animate: true,
      });
      return;
    }

    if (points.length === 1) {
      map.setView([points[0].lat, points[0].lng], 14, { animate: true });
      return;
    }

    if (points.length > 1) {
      map.fitBounds(
        points.map((point) => [point.lat, point.lng] as [number, number]),
        { maxZoom: 14, padding: [32, 32] },
      );
    }
  }, [map, points, selectedPoint]);

  return null;
}

function businessMarkerIcon(selected: boolean) {
  return L.divIcon({
    className: selected ? "business-marker is-selected" : "business-marker",
    html: "<span></span>",
    iconSize: selected ? [22, 22] : [16, 16],
    iconAnchor: selected ? [11, 11] : [8, 8],
    popupAnchor: [0, -10],
  });
}

function streetViewStatusLabel(status: StreetViewStatus) {
  switch (status) {
    case "checking":
      return "探测中";
    case "available":
      return "可用";
    case "unavailable":
      return "无街景";
    case "missing_key":
      return "缺配置";
    case "error":
      return "失败";
    case "idle":
      return "待选择";
  }
}

type GoogleMapsNamespace = {
  maps?: {
    StreetViewService: new () => {
      getPanorama(
        request: {
          location: { lat: number; lng: number };
          radius: number;
          source?: unknown;
        },
        callback: (data: unknown, status: string) => void,
      ): void;
    };
    StreetViewSource?: {
      OUTDOOR: unknown;
    };
    StreetViewStatus?: {
      OK: string;
    };
  };
};

type GoogleMapsWindow = Window & {
  google?: GoogleMapsNamespace;
};

let googleMapsScriptPromise: Promise<void> | null = null;

function probeGoogleStreetView(
  target: { lat: number; lng: number },
  apiKey: string,
): Promise<boolean> {
  return loadGoogleMapsScript(apiKey).then(
    () =>
      new Promise((resolve, reject) => {
        const maps = (window as GoogleMapsWindow).google?.maps;

        if (!maps?.StreetViewService) {
          reject(new Error("Google Maps 街景服务不可用"));
          return;
        }

        const service = new maps.StreetViewService();
        service.getPanorama(
          {
            location: { lat: target.lat, lng: target.lng },
            radius: 50,
            source: maps.StreetViewSource?.OUTDOOR,
          },
          (_data, status) => {
            resolve(status === (maps.StreetViewStatus?.OK ?? "OK"));
          },
        );
      }),
  );
}

function loadGoogleMapsScript(apiKey: string): Promise<void> {
  const maps = (window as GoogleMapsWindow).google?.maps;
  if (maps?.StreetViewService) {
    return Promise.resolve();
  }

  if (googleMapsScriptPromise) {
    return googleMapsScriptPromise;
  }

  googleMapsScriptPromise = new Promise((resolve, reject) => {
    const script = document.createElement("script");
    const params = new URLSearchParams({ key: apiKey });

    script.src = `https://maps.googleapis.com/maps/api/js?${params.toString()}`;
    script.async = true;
    script.dataset.bizfinderGoogleMaps = "true";
    script.onload = () => resolve();
    script.onerror = () => reject(new Error("Google Maps 脚本加载失败"));
    document.head.appendChild(script);
  });

  return googleMapsScriptPromise;
}
