import {
  FormEvent,
  MouseEvent,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  getCitiesOfState,
  getCountries,
  getStatesOfCountry,
  type LocationCity,
  type LocationCountry,
  type LocationState,
} from "./locationData";
import L from "leaflet";
import { MapContainer, Marker, Popup, TileLayer, useMap } from "react-leaflet";
import "leaflet/dist/leaflet.css";
import {
  buildSearchInput,
  buildGoogleStreetViewEmbedUrl,
  buildMapillaryFallbackUrl,
  getBusinessMapPoints,
  getCsvExportMessage,
  getDefaultExportFileName,
  getExportButtonLabel,
  getInitialSelectedBusinessId,
  getJobHistorySummary,
  getNextResultSort,
  getProgressPercent,
  getPrimaryTaskAction,
  getSearchRegion,
  getResultPhoneDisplay,
  getSelectedRowScrollTop,
  getStageLabel,
  getStreetViewApiKey,
  getStreetViewTarget,
  getStageErrorMessage,
  getTaskStatusLabel,
  getXlsxExportMessage,
  stageOutcomeLabel,
  taskStatusFromJobControl,
  type BusinessResultRow,
  type CsvExportResult,
  type ExportFormat,
  type ExportScope,
  type JobControlState,
  type JobHistoryRow,
  type JobProgressSnapshot,
  type ResultSortField,
  type ResultSortState,
  type SearchFormDraft,
  type SearchInputPayload,
  type StageLogEvent,
  type TaskStatus,
} from "./taskControls";

const defaultMapCenter: [number, number] = [41.3874, 2.1686];

type StreetViewStatus =
  | "idle"
  | "missing_key"
  | "checking"
  | "available"
  | "unavailable"
  | "error";

type ActiveView =
  | "search"
  | "tasks"
  | "results"
  | "stats"
  | "plans"
  | "settings"
  | "account";
type StatsRange = "7d" | "30d" | "all";

const pipelineStages = [
  "额度预占",
  "构造检索",
  "加载页面",
  "滚动加载",
  "点击详情",
  "解析字段",
  "落库",
  "确认/释放",
];

const pageCopyByView: Record<ActiveView, { title: string; description: string }> = {
  search: {
    title: "搜索采集",
    description: "输入地区、关键词和上限，启动新的地图数据采集作业。",
  },
  tasks: {
    title: "任务管理",
    description: "查看和管理您所有的地图数据采集作业。",
  },
  results: {
    title: "结果中心",
    description: "集中筛选、查看、导出本地采集到的商家数据。",
  },
  stats: {
    title: "数据统计",
    description: "查看采集产出、结果质量、地区关键词和任务稳定性表现。",
  },
  plans: {
    title: "套餐与额度",
    description: "查看当前授权、额度消耗和云端套餐接入状态。",
  },
  settings: {
    title: "设置",
    description: "配置采集偏好、地图服务、导出格式和本地数据策略。",
  },
  account: {
    title: "用户中心",
    description: "管理账号登录、设备授权、卡密兑换和本机数据状态。",
  },
};

const planCards = [
  {
    name: "基础版",
    label: "适合试用",
    price: "云端同步",
    description: "用于验证关键词、地区选择和少量样本采集。",
    features: ["单设备使用", "本地任务记录", "CSV 导出", "基础采集流水线"],
  },
  {
    name: "专业版",
    label: "当前版本",
    price: "云端同步",
    description: "面向稳定获客流程，支持更多导出和任务管理能力。",
    features: ["Excel 导出", "街景辅助预览", "断点续跑", "额度预占与释放"],
  },
  {
    name: "团队版",
    label: "协作预留",
    price: "联系开通",
    description: "为多席位、团队额度池和审计需求保留的升级路径。",
    features: ["团队席位", "统一额度池", "导出权限", "操作审计"],
  },
];

const accountStats = [
  { label: "当前授权", value: "专业版", tone: "blue" },
  { label: "云端额度", value: "待连接", tone: "amber" },
  { label: "本地任务", value: "自动保存", tone: "green" },
];

function getCountryLabel(country: LocationCountry): string {
  return country.zhName || country.native || country.name;
}

function getCountryRegionName(country: LocationCountry): string {
  return country.name || country.native || getCountryLabel(country);
}

function getStateLabel(state: LocationState): string {
  return state.zhName || state.native || state.name;
}

function getStateRegionName(state: LocationState): string {
  return state.name || state.native || getStateLabel(state);
}

function getCityLabel(city: LocationCity): string {
  return city.zhName || city.native || city.name;
}

function getCityRegionName(city: LocationCity): string {
  return city.name || city.native || getCityLabel(city);
}

function sortByName<T>(items: T[], getLabel: (item: T) => string): T[] {
  return [...items].sort((first, second) =>
    getLabel(first).localeCompare(getLabel(second), "zh-Hans"),
  );
}

export default function App() {
  const [activeView, setActiveView] = useState<ActiveView>("search");
  const [statsRange, setStatsRange] = useState<StatsRange>("all");
  const [draft, setDraft] = useState<SearchFormDraft>({
    region: "",
    countryCode: "ES",
    country: "Spain",
    provinceCode: "B",
    province: "Barcelona",
    city: "Barcelona",
    customRegion: "",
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
  const [csvExportScope, setCsvExportScope] = useState<ExportScope | null>(null);
  const [xlsxExportScope, setXlsxExportScope] =
    useState<ExportScope | null>(null);
  const [lastExport, setLastExport] = useState<CsvExportResult | null>(null);
  const [message, setMessage] = useState("等待输入搜索条件");
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [countries, setCountries] = useState<LocationCountry[]>([]);
  const [provinceOptions, setProvinceOptions] = useState<LocationState[]>([]);
  const [cityOptions, setCityOptions] = useState<LocationCity[]>([]);
  const [isLocationLoading, setIsLocationLoading] = useState(false);
  const resultTableRef = useRef<HTMLDivElement | null>(null);
  const primaryAction = useMemo(() => getPrimaryTaskAction(status), [status]);
  const progressPercent = progress ? getProgressPercent(progress) : 0;
  const isExporting = csvExportScope !== null || xlsxExportScope !== null;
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
  const searchRegionPreview = getSearchRegion(draft);

  const updateDraft = <Key extends keyof SearchFormDraft>(
    key: Key,
    value: SearchFormDraft[Key],
  ) => {
    setDraft((current) => ({ ...current, [key]: value }));
  };
  const controlWindow = async (action: "minimize" | "toggleMaximize" | "close") => {
    if (!("__TAURI_INTERNALS__" in window)) {
      return;
    }

    const appWindow = getCurrentWindow();

    try {
      if (action === "minimize") {
        await appWindow.minimize();
        return;
      }

      if (action === "toggleMaximize") {
        await appWindow.toggleMaximize();
        return;
      }

      await appWindow.close();
    } catch (error) {
      setMessage(`窗口操作失败：${getStageErrorMessage(error)}`);
    }
  };
  const startWindowDrag = (event: MouseEvent<HTMLDivElement>) => {
    if (event.button !== 0 || !("__TAURI_INTERNALS__" in window)) {
      return;
    }

    void getCurrentWindow().startDragging().catch((error) => {
      setMessage(`窗口拖动失败：${getStageErrorMessage(error)}`);
    });
  };
  const updateCountry = (countryCode: string) => {
    const country = countries.find((item) => item.iso2 === countryCode);

    setDraft((current) => ({
      ...current,
      countryCode,
      country: country ? getCountryRegionName(country) : "",
      provinceCode: "",
      province: "",
      city: "",
      customRegion: "",
      region: "",
    }));
  };
  const updateProvince = (provinceCode: string) => {
    const province = provinceOptions.find((item) => item.iso2 === provinceCode);

    setDraft((current) => ({
      ...current,
      provinceCode,
      province: province ? getStateRegionName(province) : "",
      city: "",
      customRegion: "",
      region: "",
    }));
  };
  const updateCity = (city: string) => {
    setDraft((current) => ({
      ...current,
      city,
      customRegion: "",
      region: "",
    }));
  };

  const refreshJobHistory = async () => {
    const history = await invoke<JobHistoryRow[]>("list_job_history", { limit: 8 });
    setJobHistory(history);
  };

  useEffect(() => {
    let cancelled = false;

    setIsLocationLoading(true);
    getCountries()
      .then((loadedCountries) => {
        if (cancelled) {
          return;
        }

        setCountries(sortByName(loadedCountries, getCountryLabel));
        setMessage((current) =>
          current.startsWith("地区数据加载失败") ? "等待输入搜索条件" : current,
        );
      })
      .catch((error) => {
        if (!cancelled) {
          setMessage(`地区数据加载失败：${getStageErrorMessage(error)}`);
        }
      })
      .finally(() => {
        if (!cancelled) {
          setIsLocationLoading(false);
        }
      });

    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    let cancelled = false;

    if (!draft.countryCode) {
      setProvinceOptions([]);
      setCityOptions([]);
      return () => {
        cancelled = true;
      };
    }

    setIsLocationLoading(true);
    getStatesOfCountry(draft.countryCode)
      .then((states) => {
        if (cancelled) {
          return;
        }

        setProvinceOptions(sortByName(states, getStateLabel));
        setMessage((current) =>
          current.startsWith("省州数据加载失败") ? "等待输入搜索条件" : current,
        );
      })
      .catch((error) => {
        if (!cancelled) {
          setProvinceOptions([]);
          setCityOptions([]);
          setMessage(`省州数据加载失败：${getStageErrorMessage(error)}`);
        }
      })
      .finally(() => {
        if (!cancelled) {
          setIsLocationLoading(false);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [draft.countryCode]);

  useEffect(() => {
    let cancelled = false;

    if (!draft.countryCode || !draft.provinceCode) {
      setCityOptions([]);
      return () => {
        cancelled = true;
      };
    }

    setIsLocationLoading(true);
    getCitiesOfState(draft.countryCode, draft.provinceCode)
      .then((cities) => {
        if (cancelled) {
          return;
        }

        setCityOptions(sortByName(cities, getCityLabel));
        setMessage((current) =>
          current.startsWith("城市数据加载失败") ? "等待输入搜索条件" : current,
        );
      })
      .catch((error) => {
        if (!cancelled) {
          setCityOptions([]);
          setMessage(`城市数据加载失败：${getStageErrorMessage(error)}`);
        }
      })
      .finally(() => {
        if (!cancelled) {
          setIsLocationLoading(false);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [draft.countryCode, draft.provinceCode]);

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
        setMessage(getStageErrorMessage(error));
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
          visibleBrowser: lastInput?.visible_browser ?? draft.visibleBrowser,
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
        setMessage(getStageErrorMessage(error));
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
      setMessage(getStageErrorMessage(error));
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
          setMessage(`任务历史刷新失败：${getStageErrorMessage(error)}`);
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
          setMessage(`进度刷新失败：${getStageErrorMessage(error)}`);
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

  const selectExportPath = async (
    format: ExportFormat,
    scope: ExportScope,
  ): Promise<string | null> => {
    const defaultFileName = getDefaultExportFileName(
      format,
      scope,
      activeJob?.job_id ?? null,
    );

    return await invoke<string | null>("select_export_path", {
      defaultFileName,
      extension: format === "csv" ? "csv" : "xlsx",
    });
  };

  const exportCsv = async (scope: ExportScope) => {
    if (!activeJob && scope !== "all") {
      setMessage("缺少当前任务，无法导出");
      return;
    }

    setCsvExportScope(scope);
    setMessage("请选择 CSV 保存位置");
    try {
      const path = await selectExportPath("csv", scope);
      if (!path) {
        setMessage("已取消 CSV 导出");
        return;
      }

      setMessage("正在导出 CSV");
      const exported = await invoke<CsvExportResult>("export_business_results_csv", {
        jobId: activeJob?.job_id ?? null,
        filter: resultFilter,
        scope,
        path,
      });
      setLastExport(exported);
      setMessage(getCsvExportMessage(exported));
    } catch (error) {
      setMessage(`CSV 导出失败：${getStageErrorMessage(error)}`);
    } finally {
      setCsvExportScope(null);
    }
  };

  const exportXlsx = async (scope: ExportScope) => {
    if (!activeJob && scope !== "all") {
      setMessage("缺少当前任务，无法导出 Excel");
      return;
    }

    setXlsxExportScope(scope);
    setMessage("请选择 Excel 保存位置");
    try {
      const path = await selectExportPath("xlsx", scope);
      if (!path) {
        setMessage("已取消 Excel 导出");
        return;
      }

      setMessage("正在导出 Excel");
      const exported = await invoke<CsvExportResult>("export_business_results_xlsx", {
        jobId: activeJob?.job_id ?? null,
        filter: resultFilter,
        scope,
        path,
      });
      setLastExport(exported);
      setMessage(getXlsxExportMessage(exported, scope));
    } catch (error) {
      setMessage(`Excel 导出失败：${getStageErrorMessage(error)}`);
    } finally {
      setXlsxExportScope(null);
    }
  };

  const openLastExportDir = async () => {
    if (!lastExport) {
      return;
    }

    try {
      await invoke("open_export_parent_dir", { path: lastExport.path });
    } catch (error) {
      setMessage(`打开导出目录失败：${getStageErrorMessage(error)}`);
    }
  };

  const revealLastExport = async () => {
    if (!lastExport) {
      return;
    }

    try {
      await invoke("reveal_export_file", { path: lastExport.path });
    } catch (error) {
      setMessage(`定位导出文件失败：${getStageErrorMessage(error)}`);
    }
  };

  const renderExportTools = (ariaLabel: string) => (
    <div className="export-tools" aria-label={ariaLabel}>
      {(["task", "filter", "all"] as ExportScope[]).map((scope) => (
        <button
          key={`csv-${scope}`}
          type="button"
          className="secondary-button"
          disabled={(scope !== "all" && !activeJob) || isExporting}
          onClick={() => exportCsv(scope)}
        >
          {getExportButtonLabel("csv", scope, csvExportScope === scope)}
        </button>
      ))}
      {(["task", "filter", "all"] as ExportScope[]).map((scope) => (
        <button
          key={`xlsx-${scope}`}
          type="button"
          className="secondary-button"
          disabled={(scope !== "all" && !activeJob) || isExporting}
          onClick={() => exportXlsx(scope)}
        >
          {getExportButtonLabel("xlsx", scope, xlsxExportScope === scope)}
        </button>
      ))}
      <button
        type="button"
        className="secondary-button"
        disabled={!lastExport || isExporting}
        onClick={openLastExportDir}
      >
        打开目录
      </button>
      <button
        type="button"
        className="secondary-button"
        disabled={!lastExport || isExporting}
        onClick={revealLastExport}
      >
        定位文件
      </button>
    </div>
  );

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

  const taskRows =
    jobHistory.length > 0
      ? jobHistory
        : activeJob && lastInput
        ? [
            {
              job_id: activeJob.job_id,
              region: lastInput.region,
              keyword: lastInput.keyword,
              status: activeJob.status,
              target_count: lastInput.target_count,
              scraped_count: progress?.scraped_count ?? 0,
              new_count: results.length,
              existing_count: 0,
              last_cursor: activeJob.last_cursor,
              error_summary: progress?.error_summary ?? null,
              created_at: "",
              updated_at: "",
            } satisfies JobHistoryRow,
          ]
        : [];
  const statsTaskRows = filterJobRowsByRange(taskRows, statsRange);
  const statsTotalTarget = statsTaskRows.reduce(
    (total, row) => total + row.target_count,
    0,
  );
  const statsTotalScraped = statsTaskRows.reduce(
    (total, row) => total + row.scraped_count,
    0,
  );
  const statsNewCount = statsTaskRows.reduce((total, row) => total + row.new_count, 0);
  const statsExistingCount = statsTaskRows.reduce(
    (total, row) => total + row.existing_count,
    0,
  );
  const statsDoneTasks = statsTaskRows.filter((row) => row.status === "done").length;
  const statsFailedTasks = statsTaskRows.filter((row) => row.status === "failed").length;
  const statsActiveTasks = statsTaskRows.filter((row) =>
    ["running", "paused"].includes(row.status),
  ).length;
  const statsPhoneCount = results.filter(
    (row) => row.phone && row.phone.trim().length > 0,
  ).length;
  const statsWebsiteCount = results.filter(
    (row) => row.website && row.website.trim().length > 0,
  ).length;
  const statsAddressCount = results.filter(
    (row) => row.address && row.address.trim().length > 0,
  ).length;
  const statsProgressRate = percentOf(statsTotalScraped, statsTotalTarget);
  const statsNewRate = percentOf(statsNewCount, statsNewCount + statsExistingCount);
  const statsDisplayNewCount = statsNewCount || results.length;
  const statsDisplayNewRate = percentOf(
    statsDisplayNewCount,
    Math.max(statsTotalScraped, results.length),
  );
  const statsPhoneRate = percentOf(statsPhoneCount, results.length);
  const statsWebsiteRate = percentOf(statsWebsiteCount, results.length);
  const statsMapRate = percentOf(mapPoints.length, results.length);
  const statsTrend = buildTrendBuckets(statsTaskRows, progress?.scraped_count ?? 0);
  const statsTrendMax = Math.max(
    1,
    ...statsTrend.map((item) => item.collected + item.duplicate),
  );
  const statsHeatmap = buildHeatmapCells(statsTaskRows, progress?.scraped_count ?? 0);
  const statsKeywordRows = buildGroupedPerformance(statsTaskRows, "keyword");
  const statsRegionRows = buildGroupedPerformance(statsTaskRows, "region");
  const statsQualityRows = [
    {
      label: "电话覆盖",
      value: statsPhoneRate,
      count: statsPhoneCount,
      tone: "green",
    },
    {
      label: "官网覆盖",
      value: statsWebsiteRate,
      count: statsWebsiteCount,
      tone: "blue",
    },
    {
      label: "地址完整",
      value: percentOf(statsAddressCount, results.length),
      count: statsAddressCount,
      tone: "amber",
    },
    {
      label: "可定位",
      value: statsMapRate,
      count: mapPoints.length,
      tone: "indigo",
    },
  ];
  const statsStageRows = pipelineStages.map((stage) => {
    const events = stageLogs.filter((event) => event.stage === stage);
    const failed = events.filter((event) => event.outcome === "error").length;
    return {
      stage,
      total: events.length,
      health: events.length > 0 ? percentOf(events.length - failed, events.length) : 0,
    };
  });
  const pageCopy = pageCopyByView[activeView];

  return (
    <main className="app-shell">
      <div
        className="window-drag-region"
        aria-hidden="true"
        onMouseDown={startWindowDrag}
        onDoubleClick={() => void controlWindow("toggleMaximize")}
      />
      <div className="window-controls" aria-label="窗口控制">
        <button
          type="button"
          className="window-control"
          aria-label="最小化"
          title="最小化"
          onClick={() => void controlWindow("minimize")}
        >
          <span aria-hidden="true" />
        </button>
        <button
          type="button"
          className="window-control"
          aria-label="最大化或还原"
          title="最大化或还原"
          onClick={() => void controlWindow("toggleMaximize")}
        >
          <span aria-hidden="true" />
        </button>
        <button
          type="button"
          className="window-control close"
          aria-label="关闭"
          title="关闭"
          onClick={() => void controlWindow("close")}
        >
          <span aria-hidden="true" />
        </button>
      </div>
      <div className="desktop-frame">
        <aside className="app-sidebar" aria-label="主导航">
          <div className="brand-lockup">
            <strong>BizFinder猎客</strong>
            <span>专业版</span>
          </div>
          <nav className="sidebar-nav">
            <button
              type="button"
              className={activeView === "search" ? "is-active" : undefined}
              aria-current={activeView === "search" ? "page" : undefined}
              onClick={() => setActiveView("search")}
            >
              <span className="nav-icon nav-search" aria-hidden="true" />
              <span>搜索</span>
            </button>
            <button
              type="button"
              className={activeView === "tasks" ? "is-active" : undefined}
              aria-current={activeView === "tasks" ? "page" : undefined}
              onClick={() => setActiveView("tasks")}
            >
              <span className="nav-icon nav-task" aria-hidden="true" />
              <span>任务</span>
            </button>
            <button
              type="button"
              className={activeView === "results" ? "is-active" : undefined}
              aria-current={activeView === "results" ? "page" : undefined}
              onClick={() => setActiveView("results")}
            >
              <span className="nav-icon nav-result" aria-hidden="true" />
              <span>结果</span>
            </button>
            <button
              type="button"
              className={activeView === "stats" ? "is-active" : undefined}
              aria-current={activeView === "stats" ? "page" : undefined}
              onClick={() => setActiveView("stats")}
            >
              <span className="nav-icon nav-stats" aria-hidden="true" />
              <span>统计</span>
            </button>
            <button
              type="button"
              className={activeView === "settings" ? "is-active" : undefined}
              aria-current={activeView === "settings" ? "page" : undefined}
              onClick={() => setActiveView("settings")}
            >
              <span className="nav-icon nav-setting" aria-hidden="true" />
              <span>设置</span>
            </button>
          </nav>
          <div className="sidebar-footer">
            <button type="button" onClick={() => setActiveView("plans")}>
              套餐升级
            </button>
            <button
              type="button"
              className={activeView === "account" ? "is-active account-link" : "account-link"}
              aria-current={activeView === "account" ? "page" : undefined}
              onClick={() => setActiveView("account")}
            >
              <span className="nav-icon nav-account" aria-hidden="true" />
              <span>用户中心</span>
            </button>
          </div>
        </aside>

        <section className="app-content">
          <header className="page-header">
            <div>
              <h1>{pageCopy.title}</h1>
              <p>{pageCopy.description}</p>
            </div>
            {activeView === "tasks" ? (
              <div className="page-actions">
                <label className="task-search">
                  <span className="search-glyph" aria-hidden="true" />
                  <input
                    value={resultFilter}
                    placeholder="搜索任务ID或关键词..."
                    disabled={!activeJob}
                    onChange={(event) => setResultFilter(event.target.value)}
                  />
                </label>
                <button type="button" className="filter-button">筛选</button>
              </div>
            ) : null}
          </header>

          {activeView === "search" ? (
            <div className="view-stack search-view">
              <section id="search" className="command-panel" aria-label="搜索条件">
                <form className="search-form" onSubmit={handleSubmit}>
                  <fieldset className="location-picker">
                    <legend>
                      <span>地区范围</span>
                      <strong>
                        当前范围：{searchRegionPreview || "请选择国家或输入自定义地区"}
                      </strong>
                    </legend>
                    <div className="location-grid">
                      <label>
                        国家
                        <select
                          value={draft.countryCode}
                          disabled={
                            status === "running" ||
                            isSubmitting ||
                            (isLocationLoading && countries.length === 0)
                          }
                          onChange={(event) => updateCountry(event.target.value)}
                        >
                          <option value="">
                            {isLocationLoading && countries.length === 0
                              ? "加载国家中"
                              : "选择国家"}
                          </option>
                          {countries.map((country) => (
                            <option key={country.iso2} value={country.iso2}>
                              {getCountryLabel(country)}
                            </option>
                          ))}
                        </select>
                      </label>
                      <label>
                        省 / 州 / 地区
                        <select
                          value={draft.provinceCode}
                          disabled={
                            !draft.countryCode ||
                            status === "running" ||
                            isSubmitting ||
                            (isLocationLoading && provinceOptions.length === 0)
                          }
                          onChange={(event) => updateProvince(event.target.value)}
                        >
                          <option value="">
                            {isLocationLoading &&
                            draft.countryCode &&
                            provinceOptions.length === 0
                              ? "加载省份中"
                              : "不限省份"}
                          </option>
                          {provinceOptions.map((province) => (
                            <option
                              key={`${province.country_code}-${province.iso2}-${province.id}`}
                              value={province.iso2}
                            >
                              {getStateLabel(province)}
                            </option>
                          ))}
                        </select>
                      </label>
                      <label>
                        城市
                        <select
                          value={draft.city}
                          disabled={
                            !draft.provinceCode ||
                            status === "running" ||
                            isSubmitting ||
                            (isLocationLoading && cityOptions.length === 0)
                          }
                          onChange={(event) => updateCity(event.target.value)}
                        >
                          <option value="">
                            {isLocationLoading &&
                            draft.provinceCode &&
                            cityOptions.length === 0
                              ? "加载城市中"
                              : "不限城市"}
                          </option>
                          {cityOptions.map((city) => (
                            <option
                              key={`${city.country_code}-${city.state_code}-${city.id}`}
                              value={getCityRegionName(city)}
                            >
                              {getCityLabel(city)}
                            </option>
                          ))}
                        </select>
                      </label>
                      <label>
                        自定义地区
                        <input
                          value={draft.customRegion}
                          placeholder="可填中文/英文/当地语言，如：美国 Florida Miami"
                          maxLength={120}
                          disabled={status === "running" || isSubmitting}
                          onChange={(event) =>
                            updateDraft("customRegion", event.target.value)
                          }
                        />
                      </label>
                    </div>
                  </fieldset>
                  <label className="keyword-field">
                    关键词
                    <input
                      value={draft.keyword}
                      placeholder="camisetas de fútbol"
                      maxLength={100}
                      disabled={status === "running" || isSubmitting}
                      onChange={(event) => updateDraft("keyword", event.target.value)}
                    />
                  </label>
                  <label className="quota-field">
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
                <div className="command-message" data-status={status}>
                  <strong>{getTaskStatusLabel(status)}</strong>
                  <span>{message}</span>
                </div>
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
                      <strong>{getStageLabel(event.stage)}</strong>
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
              {renderExportTools("结果导出")}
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
            </div>
          ) : activeView === "tasks" ? (
            <section className="tasks-view" aria-label="任务管理">
              <section id="tasks" className="tasks-card" aria-label="任务列表">
                <table className="tasks-table">
                  <thead>
                    <tr>
                      <th>任务ID</th>
                      <th>关键词</th>
                      <th>地区</th>
                      <th>状态</th>
                      <th>进度</th>
                      <th>创建时间</th>
                      <th>操作</th>
                    </tr>
                  </thead>
                  <tbody>
                    {taskRows.length > 0 ? (
                      taskRows.map((row) => {
                        const rowStatus = taskStatusFromJobControl(row);
                        const percent =
                          row.target_count > 0
                            ? Math.min(
                                100,
                                Math.round((row.scraped_count / row.target_count) * 100),
                              )
                            : 0;

                        return (
                          <tr
                            key={row.job_id}
                            className={
                              row.job_id === activeJob?.job_id ? "is-selected" : undefined
                            }
                          >
                            <td>#{row.job_id}</td>
                            <td>{row.keyword}</td>
                            <td>{row.region}</td>
                            <td>
                              <span className="status-pill" data-status={rowStatus}>
                                {getTaskStatusLabel(rowStatus)}
                              </span>
                            </td>
                            <td>
                              <div className="table-progress">
                                <span>
                                  <i style={{ width: `${percent}%` }} />
                                </span>
                                <strong>{percent}%</strong>
                              </div>
                              <small>
                                {row.scraped_count} / {row.target_count} 条数据
                              </small>
                            </td>
                            <td>{formatTaskTime(row.created_at || row.updated_at)}</td>
                            <td>
                              <button
                                type="button"
                                className="table-action"
                                onClick={() => viewHistoryJob(row)}
                              >
                                查看
                              </button>
                            </td>
                          </tr>
                        );
                      })
                    ) : (
                      <tr>
                        <td colSpan={7}>
                          <div className="table-empty">创建任务后会在这里显示采集作业</div>
                        </td>
                      </tr>
                    )}
                  </tbody>
                </table>
                <div className="table-footer">
                  <span>
                    显示 {taskRows.length > 0 ? 1 : 0} 至 {taskRows.length}，共{" "}
                    {taskRows.length} 条结果
                  </span>
                  <div>
                    <button type="button" className="pagination-button">‹</button>
                    <button type="button" className="pagination-button is-current">1</button>
                    <button type="button" className="pagination-button">›</button>
                  </div>
                </div>
              </section>
            </section>
          ) : activeView === "results" ? (
            <section className="results-view" aria-label="结果中心">
              <div className="metric-strip">
                <article>
                  <span>当前任务</span>
                  <strong>{activeJob ? `#${activeJob.job_id}` : "未选择"}</strong>
                  <p>{lastInput ? `${lastInput.region} · ${lastInput.keyword}` : "从任务管理选择历史任务"}</p>
                </article>
                <article>
                  <span>本页结果</span>
                  <strong>{results.length}</strong>
                  <p>{isResultLoading ? "正在刷新本地数据库" : "按当前筛选条件显示"}</p>
                </article>
                <article>
                  <span>可定位商家</span>
                  <strong>{mapPoints.length}</strong>
                  <p>带经纬度的商家会同步到地图</p>
                </article>
                <article>
                  <span>导出能力</span>
                  <strong>CSV / Excel</strong>
                  <p>支持当前任务、筛选结果或全量导出</p>
                </article>
              </div>

              <section className="results-board" aria-label="商家结果">
                <div className="board-toolbar">
                  <label className="wide-search">
                    <span className="search-glyph" aria-hidden="true" />
                    <input
                      value={resultFilter}
                      placeholder="筛选名称、电话、地址或网站"
                      disabled={!activeJob}
                      onChange={(event) => setResultFilter(event.target.value)}
                    />
                  </label>
                  {renderExportTools("结果导出")}
                </div>
                {activeJob && results.length > 0 ? (
                  <div className="result-table-wrap result-table-large" ref={resultTableRef}>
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
                              采集时间{resultSort.sortBy === "scraped_at" ? sortMark(resultSort) : ""}
                            </button>
                          </th>
                        </tr>
                      </thead>
                      <tbody>
                        {results.map((row) => (
                          <tr
                            key={row.id}
                            data-business-id={row.id}
                            className={row.id === selectedBusinessId ? "is-selected" : undefined}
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
                  <div className="empty-state result-empty">
                    {activeJob
                      ? isResultLoading
                        ? "正在刷新结果"
                        : "当前筛选条件下暂无商家"
                      : "先从搜索页创建任务，或在任务管理里打开历史任务"}
                  </div>
                )}
              </section>
            </section>
          ) : activeView === "stats" ? (
            <section className="stats-view" aria-label="数据统计">
              <div className="stats-overview">
                <section>
                  <span className="section-kicker">采集运营</span>
                  <h2>看清任务产出、名单质量和采集稳定性</h2>
                  <p>
                    统计基于本机任务记录、当前结果集和最近流水线日志生成。后续接入云端后，
                    这里可以直接升级为跨设备运营报表。
                  </p>
                </section>
                <div className="range-switch" aria-label="统计时间范围">
                  <button
                    type="button"
                    className={statsRange === "7d" ? "is-active" : undefined}
                    onClick={() => setStatsRange("7d")}
                  >
                    近 7 天
                  </button>
                  <button
                    type="button"
                    className={statsRange === "30d" ? "is-active" : undefined}
                    onClick={() => setStatsRange("30d")}
                  >
                    近 30 天
                  </button>
                  <button
                    type="button"
                    className={statsRange === "all" ? "is-active" : undefined}
                    onClick={() => setStatsRange("all")}
                  >
                    全部记录
                  </button>
                </div>
              </div>

              <div className="stats-kpi-grid">
                <article>
                  <span>已采集商家</span>
                  <strong>{formatNumber(statsTotalScraped)}</strong>
                  <p>目标完成度 {statsProgressRate}%</p>
                </article>
                <article>
                  <span>新增名单</span>
                  <strong>{formatNumber(statsDisplayNewCount)}</strong>
                  <p>新增占比 {statsNewRate || statsDisplayNewRate}%</p>
                </article>
                <article>
                  <span>电话覆盖</span>
                  <strong>{statsPhoneRate}%</strong>
                  <p>{formatNumber(statsPhoneCount)} 条结果带电话</p>
                </article>
                <article>
                  <span>完成任务</span>
                  <strong>{formatNumber(statsDoneTasks)}</strong>
                  <p>{statsActiveTasks} 个任务正在运行或暂停</p>
                </article>
              </div>

              <section className="stats-card heatmap-card">
                <div className="stats-card-heading">
                  <div>
                    <h2>采集活跃度</h2>
                    <p>颜色越深，代表当天采集产出越高。</p>
                  </div>
                  <div className="stats-mini-summary" aria-label="采集摘要">
                    <span>{formatNumber(statsTotalTarget)} 目标</span>
                    <span>{formatNumber(statsExistingCount)} 去重</span>
                    <span>{formatNumber(statsFailedTasks)} 失败</span>
                  </div>
                </div>
                <div className="heatmap-board" aria-label="采集活跃热力图">
                  {statsHeatmap.map((cell) => (
                    <span
                      key={cell.key}
                      className={`heat-cell level-${cell.level}`}
                      title={`${cell.label}: ${cell.value}`}
                      aria-label={`${cell.label}: ${cell.value}`}
                    />
                  ))}
                </div>
                <div className="heatmap-legend">
                  <span>少</span>
                  <i className="level-0" />
                  <i className="level-1" />
                  <i className="level-2" />
                  <i className="level-3" />
                  <i className="level-4" />
                  <span>多</span>
                </div>
              </section>

              <div className="stats-main-grid">
                <section className="stats-card trend-card">
                  <div className="stats-card-heading">
                    <div>
                      <h2>近 30 天采集趋势</h2>
                      <p>对比新增名单和已存在/重复数据。</p>
                    </div>
                  </div>
                  <div className="trend-chart" aria-label="近 30 天采集趋势">
                    {statsTrend.map((item) => (
                      <div className="trend-bar" key={item.key}>
                        <span
                          className="is-collected"
                          style={{
                            height: item.collected
                              ? `${Math.max(4, (item.collected / statsTrendMax) * 100)}%`
                              : "0%",
                          }}
                          title={`${item.label} 新增 ${item.collected}`}
                        />
                        <span
                          className="is-duplicate"
                          style={{
                            height: item.duplicate
                              ? `${Math.max(3, (item.duplicate / statsTrendMax) * 100)}%`
                              : "0%",
                          }}
                          title={`${item.label} 去重 ${item.duplicate}`}
                        />
                      </div>
                    ))}
                  </div>
                  <div className="chart-legend">
                    <span><i className="is-collected" />新增名单</span>
                    <span><i className="is-duplicate" />已存在/重复</span>
                  </div>
                </section>

                <section className="stats-card quality-card">
                  <div className="stats-card-heading">
                    <div>
                      <h2>结果质量分布</h2>
                      <p>帮助判断名单是否适合导出和跟进。</p>
                    </div>
                  </div>
                  <div className="quality-list">
                    {statsQualityRows.map((row) => (
                      <div className="quality-row" data-tone={row.tone} key={row.label}>
                        <span>{row.label}</span>
                        <div aria-hidden="true">
                          <i style={{ width: `${row.value}%` }} />
                        </div>
                        <strong>{row.count}</strong>
                      </div>
                    ))}
                  </div>
                </section>
              </div>

              <div className="stats-bottom-grid">
                <section className="stats-card">
                  <div className="stats-card-heading">
                    <div>
                      <h2>关键词表现</h2>
                      <p>按任务产出排序，快速定位高价值词。</p>
                    </div>
                  </div>
                  <div className="rank-list">
                    {statsKeywordRows.length > 0 ? (
                      statsKeywordRows.map((row, index) => (
                        <article key={row.name}>
                          <span>{index + 1}</span>
                          <div>
                            <strong>{row.name}</strong>
                            <p>{row.tasks} 个任务 · 新增 {row.newCount}</p>
                          </div>
                          <b>{row.scraped}</b>
                        </article>
                      ))
                    ) : (
                      <div className="stats-empty">暂无关键词任务数据</div>
                    )}
                  </div>
                </section>

                <section className="stats-card">
                  <div className="stats-card-heading">
                    <div>
                      <h2>地区表现</h2>
                      <p>查看哪些地区采集产出更稳定。</p>
                    </div>
                  </div>
                  <div className="rank-list">
                    {statsRegionRows.length > 0 ? (
                      statsRegionRows.map((row, index) => (
                        <article key={row.name}>
                          <span>{index + 1}</span>
                          <div>
                            <strong>{row.name}</strong>
                            <p>{row.tasks} 个任务 · 去重 {row.existingCount}</p>
                          </div>
                          <b>{row.scraped}</b>
                        </article>
                      ))
                    ) : (
                      <div className="stats-empty">暂无地区任务数据</div>
                    )}
                  </div>
                </section>

                <section className="stats-card">
                  <div className="stats-card-heading">
                    <div>
                      <h2>流水线健康度</h2>
                      <p>最近任务阶段成功率，便于定位异常。</p>
                    </div>
                  </div>
                  <div className="stage-health-list">
                    {statsStageRows.map((row) => (
                      <div key={row.stage}>
                        <span>{row.stage}</span>
                        <div aria-hidden="true">
                          <i style={{ width: `${row.health}%` }} />
                        </div>
                        <strong>{row.total > 0 ? `${row.health}%` : "-"}</strong>
                      </div>
                    ))}
                  </div>
                </section>
              </div>
            </section>
          ) : activeView === "plans" ? (
            <section className="plans-view" aria-label="套餐与额度">
              <div className="quota-overview">
                <section>
                  <span className="section-kicker">授权状态</span>
                  <h2>云端额度尚未连接</h2>
                  <p>
                    当前前端会读取云端额度接口和授权 Token。配置完成后，这里会显示套餐、
                    剩余额度、扣费记录和续费入口。
                  </p>
                  <div className="quota-config">
                    <code>BIZFINDER_QUOTA_ENDPOINT</code>
                    <code>BIZFINDER_AUTH_TOKEN</code>
                  </div>
                </section>
                <aside>
                  <strong>专业版</strong>
                  <span>本地能力可用</span>
                  <p>任务、结果、导出和地图预览都保存在本机。</p>
                </aside>
              </div>

              <div className="plan-grid">
                {planCards.map((plan) => (
                  <article
                    key={plan.name}
                    className={plan.label === "当前版本" ? "plan-card is-current" : "plan-card"}
                  >
                    <div className="plan-head">
                      <span>{plan.label}</span>
                      <h2>{plan.name}</h2>
                      <strong>{plan.price}</strong>
                      <p>{plan.description}</p>
                    </div>
                    <ul>
                      {plan.features.map((feature) => (
                        <li key={feature}>{feature}</li>
                      ))}
                    </ul>
                    <button
                      type="button"
                      className={plan.label === "当前版本" ? "secondary-button" : undefined}
                    >
                      {plan.label === "当前版本" ? "当前套餐" : "查看开通方式"}
                    </button>
                  </article>
                ))}
              </div>
            </section>
          ) : activeView === "settings" ? (
            <section className="settings-view" aria-label="设置">
              <section className="settings-panel">
                <div className="settings-heading">
                  <span className="section-kicker">云端与授权</span>
                  <h2>额度接口</h2>
                  <p>用于预占、确认和释放采集额度。没有配置时，前端会清楚提示缺少授权。</p>
                </div>
                <div className="settings-grid">
                  <label>
                    额度接口地址
                    <input placeholder="https://api.example.com/v1/quota" />
                  </label>
                  <label>
                    授权 Token
                    <input type="password" placeholder="BIZFINDER_AUTH_TOKEN" />
                  </label>
                </div>
              </section>

              <section className="settings-panel">
                <div className="settings-heading">
                  <span className="section-kicker">采集偏好</span>
                  <h2>默认任务参数</h2>
                  <p>减少每次创建任务的重复输入，同时保留启动前手动调整。</p>
                </div>
                <div className="settings-grid three">
                  <label>
                    默认上限
                    <input value="200" readOnly />
                  </label>
                  <label>
                    请求节奏
                    <select defaultValue="balanced">
                      <option value="safe">稳健</option>
                      <option value="balanced">均衡</option>
                      <option value="fast">快速</option>
                    </select>
                  </label>
                  <label className="switch-row">
                    <input type="checkbox" defaultChecked />
                    <span>
                      <strong>启动时显示浏览器</strong>
                      <small>便于验收和调试采集过程</small>
                    </span>
                  </label>
                </div>
              </section>

              <section className="settings-panel">
                <div className="settings-heading">
                  <span className="section-kicker">地图与实景</span>
                  <h2>地图服务</h2>
                  <p>OSM 用于默认地图预览；Google Maps Key 仅用于街景探测和嵌入。</p>
                </div>
                <div className="settings-grid">
                  <label>
                    Google Maps API Key
                    <input type="password" placeholder="可选，用于 Google 街景" />
                  </label>
                  <label>
                    街景兜底
                    <select defaultValue="mapillary">
                      <option value="mapillary">Mapillary 附近影像</option>
                      <option value="none">不打开兜底影像</option>
                    </select>
                  </label>
                </div>
              </section>

              <section className="settings-panel">
                <div className="settings-heading">
                  <span className="section-kicker">导出与数据</span>
                  <h2>本地保存策略</h2>
                  <p>采集结果、进度和日志默认保存在本地数据库，导出时再生成文件。</p>
                </div>
                <div className="settings-grid three">
                  <label>
                    默认导出格式
                    <select defaultValue="xlsx">
                      <option value="xlsx">Excel</option>
                      <option value="csv">CSV</option>
                    </select>
                  </label>
                  <label>
                    导出目录
                    <input value="文档 / BizFinder 导出" readOnly />
                  </label>
                  <label className="switch-row">
                    <input type="checkbox" defaultChecked />
                    <span>
                      <strong>保留运行日志</strong>
                      <small>用于排查采集失败和额度争议</small>
                    </span>
                  </label>
                </div>
              </section>
            </section>
          ) : (
            <section className="account-view" aria-label="用户中心">
              <div className="account-hero">
                <div>
                  <span className="section-kicker">账号</span>
                  <h2>未登录账号</h2>
                  <p>登录后可同步云端套餐、额度、兑换记录和设备授权。</p>
                </div>
                <div className="account-actions">
                  <button type="button">登录账号</button>
                  <button type="button" className="secondary-button">兑换卡密</button>
                </div>
              </div>
              <div className="account-stat-grid">
                {accountStats.map((item) => (
                  <article key={item.label} data-tone={item.tone}>
                    <span>{item.label}</span>
                    <strong>{item.value}</strong>
                  </article>
                ))}
              </div>
              <div className="account-grid">
                <section className="settings-panel">
                  <div className="settings-heading">
                    <span className="section-kicker">设备</span>
                    <h2>本机授权</h2>
                    <p>当前设备用于运行桌面采集任务，账号登录后可绑定到云端授权。</p>
                  </div>
                  <dl className="detail-list">
                    <div>
                      <dt>设备状态</dt>
                      <dd>待绑定</dd>
                    </div>
                    <div>
                      <dt>本地数据库</dt>
                      <dd>启用</dd>
                    </div>
                    <div>
                      <dt>隐私策略</dt>
                      <dd>采集结果默认不上传云端</dd>
                    </div>
                  </dl>
                </section>
                <section className="settings-panel">
                  <div className="settings-heading">
                    <span className="section-kicker">额度</span>
                    <h2>兑换与同步</h2>
                    <p>云端接入后，可以在这里输入卡密或同步购买后的额度。</p>
                  </div>
                  <div className="redeem-box">
                    <input placeholder="输入兑换码" />
                    <button type="button">兑换</button>
                  </div>
                </section>
              </div>
            </section>
          )}
        </section>
      </div>
    </main>
  );
}

function formatTaskTime(value: string): string {
  if (!value) {
    return "-";
  }

  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    return value;
  }

  return date.toLocaleString("zh-CN", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });
}

function formatNumber(value: number): string {
  return new Intl.NumberFormat("zh-CN").format(value);
}

function percentOf(value: number, total: number): number {
  if (total <= 0) {
    return 0;
  }

  return Math.min(100, Math.max(0, Math.round((value / total) * 100)));
}

function getTaskDate(row: JobHistoryRow): Date | null {
  const raw = row.updated_at || row.created_at;
  if (!raw) {
    return null;
  }

  const date = new Date(raw);
  return Number.isNaN(date.getTime()) ? null : date;
}

function filterJobRowsByRange(rows: JobHistoryRow[], range: StatsRange): JobHistoryRow[] {
  if (range === "all") {
    return rows;
  }

  const days = range === "7d" ? 7 : 30;
  const start = new Date();
  start.setHours(0, 0, 0, 0);
  start.setDate(start.getDate() - (days - 1));

  return rows.filter((row) => {
    const date = getTaskDate(row);
    return date ? date >= start : false;
  });
}

function buildTrendBuckets(rows: JobHistoryRow[], currentScraped: number) {
  const today = new Date();
  const buckets = Array.from({ length: 30 }, (_, index) => {
    const date = new Date(today);
    date.setDate(today.getDate() - (29 - index));
    return {
      key: date.toISOString().slice(0, 10),
      label: `${date.getMonth() + 1}/${date.getDate()}`,
      collected: 0,
      duplicate: 0,
    };
  });
  const bucketByKey = new Map(buckets.map((bucket) => [bucket.key, bucket]));

  rows.forEach((row) => {
    const date = getTaskDate(row);
    if (!date) {
      return;
    }

    const key = date.toISOString().slice(0, 10);
    const bucket = bucketByKey.get(key);
    if (!bucket) {
      return;
    }

    bucket.collected += row.new_count || row.scraped_count;
    bucket.duplicate += row.existing_count;
  });

  if (buckets.every((bucket) => bucket.collected + bucket.duplicate === 0) && currentScraped > 0) {
    buckets[buckets.length - 1].collected = currentScraped;
  }

  return buckets;
}

function buildHeatmapCells(rows: JobHistoryRow[], currentScraped: number) {
  const today = new Date();
  const cells = Array.from({ length: 371 }, (_, index) => {
    const date = new Date(today);
    date.setDate(today.getDate() - (370 - index));
    return {
      key: date.toISOString().slice(0, 10),
      label: `${date.getMonth() + 1}/${date.getDate()}`,
      value: 0,
      level: 0,
    };
  });
  const cellByKey = new Map(cells.map((cell) => [cell.key, cell]));

  rows.forEach((row) => {
    const date = getTaskDate(row);
    if (!date) {
      return;
    }

    const cell = cellByKey.get(date.toISOString().slice(0, 10));
    if (cell) {
      cell.value += row.scraped_count;
    }
  });

  if (cells.every((cell) => cell.value === 0) && currentScraped > 0) {
    cells[cells.length - 1].value = currentScraped;
  }

  const maxValue = Math.max(1, ...cells.map((cell) => cell.value));
  return cells.map((cell) => ({
    ...cell,
    level: cell.value === 0 ? 0 : Math.max(1, Math.ceil((cell.value / maxValue) * 4)),
  }));
}

function buildGroupedPerformance(
  rows: JobHistoryRow[],
  key: "keyword" | "region",
) {
  const groups = new Map<
    string,
    {
      name: string;
      tasks: number;
      scraped: number;
      newCount: number;
      existingCount: number;
    }
  >();

  rows.forEach((row) => {
    const name = row[key] || "未命名";
    const current =
      groups.get(name) ??
      {
        name,
        tasks: 0,
        scraped: 0,
        newCount: 0,
        existingCount: 0,
      };

    current.tasks += 1;
    current.scraped += row.scraped_count;
    current.newCount += row.new_count;
    current.existingCount += row.existing_count;
    groups.set(name, current);
  });

  return Array.from(groups.values())
    .sort((first, second) => second.scraped - first.scraped)
    .slice(0, 5);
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
