# 任务拆解

## 里程碑 1：Walking Skeleton

### 任务卡：初始化独立客户端仓库

- 目标：把设计文档和看板 M1 转成可继续开发的独立 git 仓库骨架，先锁定上下文、技术栈、目录结构、核心契约、日志和启动环境边界。
- 输入：Google 地图采集工具工程设计文档 v1；项目根目录 `H:\项目\BizFinder`。
- 输出：`.context` 工程记忆、README、Tauri/React/Rust 初始文件、SQLite migration、领域模型、选择器适配层占位、结构化阶段日志、短路径目录规划和启动环境检查。
- DoD（可自检的完成定义）：`validate_context.py` 通过；Rust 测试通过；前端 build 通过；首个提交记录初始化结果；后续可从 M2 继续实现真实流水线。
- 明确不做：不连接真实 Google Maps、不实现完整云端额度接口、不生成安装包。
- 规模（S·M·L）：M

## 里程碑 2：抓取流水线骨架

### 任务卡：核心契约与选择器适配层

- 目标：完成看板 M2 中 `StageError + Business 核心契约` 与 `selectors.rs 适配层`，让后续六阶段流水线只能依赖明确领域契约和集中选择器。
- 输入：工程设计文档第 3.1 节核心契约、ADR-001、看板 M2 两张 P0 卡。
- 输出：`Business::from_scraped` 必填字段校验、`StageError::kind` 稳定错误分类、选择器元信息、`SelectorKey` 命名访问、选择器清单枚举。
- DoD（可自检的完成定义）：新增契约测试先红后绿；`cargo test` 全量通过；选择器只从 `selectors.rs` 暴露命名 key，不把 DOM 字符串散落到流水线其它模块。
- 明确不做：不启动 chromiumoxide，不访问真实 Google Maps，不实现阶段 1-6 的真实抓取。
- 规模（S·M·L）：S

### 任务卡：阶段1 构造检索 URL + 输入校验

- 目标：让抓取流水线第一阶段只接收合法地区和关键词，并输出可直接交给浏览器导航的 Google Maps search URL。
- 输入：`region` 与 `keyword` 文本，均要求 trim 后 1 到 100 字符。
- 输出：`https://www.google.com/maps/search/{encoded query}`，query 使用 UTF-8 percent encoding，空格、斜杠、`&`、重音字符等不得原样污染 URL。
- DoD（可自检的完成定义）：新增阶段 1 测试先红后绿；空输入和超过 100 字符返回 `StageError::Validation`；合法输入 trim 后编码；`cargo test` 全量通过。
- 明确不做：不进入浏览器、不启动 chromiumoxide、不处理导航重试和 consent 页面。
- 规模（S·M·L）：S

### 任务卡：阶段2 加载页面（chromiumoxide 启动 + 导航）

- 目标：通过独立浏览器 profile 启动 chromiumoxide，并把阶段 1 产生的 URL 导航到 Google Maps 页面。
- 输入：合法 `http/https` URL、Chrome 可执行路径、短路径 browser profile、可见模式开关和导航超时。
- 输出：页面加载成功返回 `Ok(())`；启动失败、导航失败、非法 URL、profile 创建失败统一返回 `StageError::Navigation`。
- DoD（可自检的完成定义）：新增阶段 2 测试先红后绿；profile 目录在加载前创建；fake driver 成功/失败路径可测；真实 driver 封装 chromiumoxide；`cargo test` 全量通过。
- 明确不做：不处理 consent/区域重定向、不做指数退避重试、不检测验证码、不订阅 console/page error、不滚动列表。
- 规模（S·M·L）：S

### 任务卡：阶段3 结果列表滚动到底

- 目标：在 Google Maps 结果页内滚动结果 feed，直到目标数量达到，或连续 K 次读取到的 feed 高度不变，判定列表已到底。
- 输入：已加载的结果页、目标数量、最大稳定轮次、最大滚动轮次。
- 输出：按当前列表顺序返回 `PlaceRef` 列表；达到目标数量时截断到目标数量；feed 缺失、浏览器执行失败、解析失败返回对应 `StageError`。
- DoD（可自检的完成定义）：新增阶段 3 测试先红后绿；停止条件按 `scrollHeight` 稳定判断；真实 chromiumoxide 适配器只通过 `selectors.rs` 获取 DOM 选择器；`cargo test` 全量通过。
- 明确不做：不点击结果、不等待详情面板、不解析电话/地址/网站、不处理验证码和 consent 页。
- 规模（S·M·L）：S

### 任务卡：阶段4 点击单个结果，等待详情面板

- 目标：从阶段3返回的 `PlaceRef` 中选择单个结果，点击列表项，并等待 Google Maps 详情面板进入可解析状态。
- 输入：已加载且已滚动的结果页、`PlaceRef`、详情面板等待超时。
- 输出：详情面板可见时返回 `Ok(())`；结果项缺失返回 `StageError::Navigation`；详情面板未及时出现返回 `StageError::Timeout`；关键 selector 缺失返回 `StageError::SelectorMissing`。
- DoD（可自检的完成定义）：新增阶段4测试先红后绿；点击后必须等待 detail panel + business name selector；真实 chromiumoxide 适配器只通过 `selectors.rs` 获取可变 DOM selector；`cargo test` 全量通过。
- 明确不做：不解析详情字段、不落库、不处理新开标签或重定向、不做真实 Google 手动采集。
- 规模（S·M·L）：S

### 任务卡：阶段5 提取详情字段

- 目标：在已打开且可解析的详情面板中读取商家名称、电话、地址、网站和来源 URL，并组装为 `Business`。
- 输入：已打开的详情面板、`PlaceRef` 作为来源 URL 兜底。
- 输出：合法 `Business`；商家名称或来源 URL 缺失返回 `StageError::Parse`；关键 DOM selector 缺失返回 `StageError::SelectorMissing`；浏览器执行失败返回 `StageError::Navigation`。
- DoD（可自检的完成定义）：新增阶段5测试先红后绿；可选字段缺失不阻断；字段 trim 后写入 `Business`；真实 chromiumoxide 适配器只通过 `selectors.rs` 获取可变 DOM selector；`cargo test` 全量通过。
- 明确不做：不做电话号码规范化、不推断社交链接、不解析坐标、不落库、不做真实 Google 手动采集。
- 规模（S·M·L）：S

### 任务卡：阶段6 输出/保存单条 Business

- 目标：把阶段5产出的单条 `Business` 按 job 写入本地 SQLite，并用稳定结果类型表达插入或更新。
- 输入：`job_id`、合法 `Business`、SQLite 连接池或默认本地数据库路径。
- 输出：`UpsertOutcome::Inserted` 或 `UpsertOutcome::Updated`；数据库连接、外键、SQL 执行失败返回 `StageError::Storage`。
- DoD（可自检的完成定义）：新增阶段6测试先红后绿；首次写入保存所有核心字段；同名同地址再次写入更新现有记录且不重复插入；存储错误映射为 `StageError::Storage`；`cargo test` 全量通过。
- 明确不做：不实现批量任务编排、不扣云端额度、不导出 CSV/Excel、不做真实 Google 手动采集。
- 规模（S·M·L）：S

### 任务卡：可见模式开关（headless:false 显示浏览器窗口）

- 目标：让用户选择可见模式时，浏览器以有界面窗口启动，便于观察 Google Maps 加载、验证码、DOM 变化和调试过程。
- 输入：`visible_browser` 或等价布尔开关、加载 URL、启动环境检查结果。
- 输出：`BrowserLaunchOptions.visible = true` 时 chromiumoxide 使用有头模式启动；默认加载仍保持隐藏模式。
- DoD（可自检的完成定义）：新增测试先红后绿；高层加载入口能把 visible 开关传到 `BrowserLaunchOptions`；默认 `load_page` 仍为 `visible=false`；`cargo test` 全量通过。
- 明确不做：不订阅 CDP console/page error、不做真实 Google 手动采集、不实现前端 UI 开关接线。
- 规模（S·M·L）：S

### 任务卡：CDP 订阅浏览器 console / page error 写入日志

- 目标：在真实 chromiumoxide 页面生命周期内订阅浏览器 console 和 page error 事件，并把诊断信息写入本地 JSONL 日志，帮助后续真实 Google 小烟测定位页面加载、脚本和验证码相关问题。
- 输入：`BrowserDiagnosticsConfig`，包含日志文件路径、`job_id`、阶段名和可选 `place_index`。
- 输出：`BrowserDiagnosticEvent` JSONL 记录，字段包含 `job_id`、`stage`、`place_index`、`source`、`level`、`message`、`url`、`line_number`、`column_number`；console 事件映射 level，page error 固定为 error。
- DoD（可自检的完成定义）：新增诊断日志测试先红后绿；chromiumoxide 页面在导航前注册 `Runtime.consoleAPICalled` 和 `Runtime.exceptionThrown` 监听；日志写入失败只记录 tracing warn，不中断主导航；现有可见/隐藏加载路径保持兼容。
- 明确不做：不做真实 Google 手动采集、不解析 network failure、不实现前端日志查看器、不接 UI 开关。
- 规模（S·M·L）：S

### 验收动作：1-3 条真实 Google 页面小烟测

- 目标：用真实 Google Maps 页面验证 M2 的加载、滚动、点击详情、解析字段、可见模式和 CDP 日志在真实 DOM 上能跑通。
- 输入：固定 smoke 查询样本，默认 1 条，可通过 `BIZFINDER_GOOGLE_SMOKE_COUNT=3` 跑满 3 条；可通过 `BIZFINDER_GOOGLE_SMOKE_VISIBLE=1` 验证有界面窗口。
- 输出：每个样本至少提取 1 条真实商家名称和 source_url；通用搜索页标题如 `Results`、`結果`、`搜索结果` 不可算成功。
- DoD（可自检的完成定义）：ignored smoke 测试可手动运行；headless 3 条样本通过；visible 1 条样本通过；真实 smoke 暴露的问题记录到 bug-log。
- 明确不做：不承诺批量稳定性、不处理验证码和 consent、不替代后续 M3 限速/重试/暂停恢复。
- 规模（S·M·L）：S

## 里程碑 3：稳定性

### 任务卡：任务状态机 pending→running→paused/done/failed

- 目标：把本地 `jobs.status` 从自由文本变成受控状态机，避免任务状态越级漂移，并为暂停、失败、恢复保留必要游标。
- 输入：`SearchInput`、`job_id`、目标状态、可选 `last_cursor` 和 `error_summary`。
- 输出：创建 job 时默认 `pending`；允许 `pending→running`、`running→paused/done/failed`、`paused→running/failed`；拒绝 `pending→done` 和终态重启；`paused/failed` 保留 `last_cursor`。
- DoD（可自检的完成定义）：新增状态机测试先红后绿；非法迁移返回 `StageError::Validation`；状态、游标、错误摘要持久化到 SQLite；`cargo test` 全量通过。
- 明确不做：不实现限速随机延迟、不实现失败重试、不实现验证码暂停恢复、不接前端按钮。
- 规模（S·M·L）：S

## 依赖关系

- 必须先完成 `.context` 设计门，再继续任何代码或脚手架实现。
- M2 依赖 M1 的 `StageError`、数据模型、日志约定和目录结构。
- M3 依赖 M2 的阶段化流水线。
- M4 依赖 M1/M2 的 Tauri 命令和事件模型。
- M5 依赖 SQLite 查询模型和结果表。

## 范围外

- Add WhatsApp 云端后端改造、微信支付、卡密兑换真实 API。
- Google Places API 合规替换。
- 多地区批量、多关键词批量和代理池。
- UI 视觉精修、shadcn 组件落库和完整暗色模式。
