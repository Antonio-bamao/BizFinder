const pipelineStages = [
  "构造检索",
  "加载页面",
  "滚动加载",
  "点击详情",
  "解析字段",
  "落库",
];

export default function App() {
  return (
    <main className="app-shell">
      <section className="toolbar" aria-label="搜索条件">
        <div>
          <h1>BizFinder</h1>
          <p>本地优先的 Google Maps 商家采集客户端</p>
        </div>
        <form className="search-form">
          <label>
            地区
            <input placeholder="Barcelona" maxLength={100} />
          </label>
          <label>
            关键词
            <input placeholder="camisetas de fútbol" maxLength={100} />
          </label>
          <label>
            上限
            <input type="number" min={1} max={1000} defaultValue={200} />
          </label>
          <button type="button">开始</button>
        </form>
      </section>

      <section className="workspace">
        <div className="map-panel">
          <div className="map-placeholder">Leaflet 地图区域</div>
        </div>
        <div className="side-panel">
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
