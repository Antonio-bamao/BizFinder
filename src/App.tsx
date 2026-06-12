import { FormEvent, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  buildSearchInput,
  getPrimaryTaskAction,
  getTaskStatusLabel,
  type SearchFormDraft,
  type SearchInputPayload,
  type TaskStatus,
} from "./taskControls";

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
  const [message, setMessage] = useState("等待输入搜索条件");
  const [isSubmitting, setIsSubmitting] = useState(false);
  const primaryAction = useMemo(() => getPrimaryTaskAction(status), [status]);

  const updateDraft = <Key extends keyof SearchFormDraft>(
    key: Key,
    value: SearchFormDraft[Key],
  ) => {
    setDraft((current) => ({ ...current, [key]: value }));
  };

  const handleSubmit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();

    if (primaryAction.action === "pause") {
      setStatus("paused");
      setMessage("任务已暂停，当前条件保留");
      return;
    }

    if (primaryAction.action === "resume") {
      setStatus("running");
      setMessage("任务已继续");
      return;
    }

    setIsSubmitting(true);
    setMessage("正在校验搜索条件");

    try {
      const input = buildSearchInput(draft);
      const validated = await invoke<SearchInputPayload>("validate_search_input", {
        input,
      });
      setLastInput(validated);
      setStatus("running");
      setMessage("搜索条件已通过校验，等待接入采集编排");
    } catch (error) {
      setStatus("failed");
      setMessage(stageErrorMessage(error));
    } finally {
      setIsSubmitting(false);
    }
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
          <div className="map-placeholder">Leaflet 地图区域</div>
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
              </dl>
            ) : null}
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
          <section className="panel">
            <h2>结果</h2>
            <div className="empty-state">等待任务开始后填充商家表格</div>
          </section>
        </div>
      </section>
    </main>
  );
}
