# BizFinder

BizFinder 是一个本地优先的 Google Maps 商家采集桌面客户端。目标是让用户输入地区和商家关键词后，在本机完成采集、进度持久化、地图/表格展示和 CSV/Excel 导出；云端只负责账号、额度、套餐与支付。

## 技术栈

- 桌面框架：Tauri
- 前端：React + Vite + Tailwind CSS，后续接 shadcn/ui、TanStack Table、react-leaflet
- 核心：Rust + tokio
- 抓取：chromiumoxide/CDP
- 本地存储：SQLite + sqlx
- 日志：tracing + tracing-subscriber
- 导出：csv + rust_xlsxwriter

## 当前仓库状态

这是根据工程设计文档 v1 初始化并补齐的 M1 仓库骨架。当前包含项目结构、上下文、核心契约、数据库 migration、结构化阶段日志、短路径应用目录和启动环境检查，不包含真实 Google Maps 抓取实现。

## 目录

- `.context/`：项目上下文、设计门、任务拆解、风险和工作日志
- `src/`：React/Vite 前端入口
- `src-tauri/`：Tauri/Rust 客户端核心
- `src-tauri/migrations/`：SQLite migration
- `docs/`：设计摘要和后续工程文档

## M1 已具备

- SQLite `jobs` / `businesses` 建表、索引和 `UNIQUE(name, address)` 去重约束。
- `StageError`、`Business`、`PlaceRef`、`UpsertOutcome` 核心契约。
- JSONL 阶段事件日志，字段包含 `job_id`、`stage`、`place_index`、`outcome`、`error`。
- `AppData\Local\BizFinder` 风格的短路径目录规划，包含 logs、data、browser-profile、exports。
- 启动环境检查：路径长度、磁盘空间、Chrome 可执行路径探测。
- M2 契约切片：`Business::from_scraped` 必填校验、`StageError::kind` 稳定错误分类、`SelectorKey` 命名选择器访问。
- M2 阶段 1：构造 Google Maps search URL，输入 trim + 1-100 字符校验，UTF-8 percent encoding。
- M2 阶段 2：通过 `PageLoader` 边界封装 chromiumoxide 启动与导航，使用独立 browser profile，并把失败映射为 `StageError::Navigation`。
- M2 阶段 3：通过 `ResultListDriver` 边界滚动 Google Maps 结果 feed，按 `scrollHeight` 连续稳定判定到底，并返回 `PlaceRef` 列表。
- M2 阶段 4：通过 `DetailPanelDriver` 点击指定列表结果，等待详情面板和商家名称 selector 进入可解析状态。
- M2 阶段 5：通过 `BusinessDetailDriver` 读取详情面板字段，组装并校验 `Business`。
- M2 阶段 6：通过 SQLite upsert 保存单条 `Business`，同名同地址更新现有记录，存储失败映射为 `StageError::Storage`。
- M2 可见模式：`load_page_visible` / `visible=true` 会传到 `BrowserLaunchOptions`，chromiumoxide 以有界面窗口启动。
- M2 CDP 诊断日志：可通过 `BrowserDiagnosticsConfig` 订阅浏览器 console 和 page error，并写入本地 JSONL。
- M2 真实 Google smoke：`m2_google_smoke` ignored 测试可验证 1-3 条真实 Maps 页面，包含 headless 和 visible 模式。
- M3 状态机：`JobStatus` 约束 `pending/running/paused/done/failed`，SQLite jobs 状态迁移受控并保留暂停/失败游标。

## 验证

```powershell
cargo test --manifest-path .\src-tauri\Cargo.toml
cargo fmt --manifest-path .\src-tauri\Cargo.toml --check
npm run build
python C:\Users\m1591\.codex\skills\project-context-os\scripts\validate_context.py --project-root .
```

## 下一步

1. 运行 Tauri 开发环境。
2. 补 M3：限速 + 随机延迟（点击/翻页 2-6 秒随机）。
3. 将真实浏览器 profile、截图和 DOM dump 接入短路径目录。

## 设计边界

- 商家结果、任务进度和日志只存本地。
- 账号、额度、支付和卡密兑换复用 Add WhatsApp 云端后端，本仓库只保留客户端接口边界。
- 首版任务严格串行，不做定时采集、多平台混采和验证码自动绕过。
- DOM 选择器必须集中在 `src-tauri/src/pipeline/selectors.rs`。
