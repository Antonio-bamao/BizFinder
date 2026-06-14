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
- 输出：详情面板可见时返回 `Ok(())`；结果项缺失返回 `StageError::Navigation`；详情面板未及时出现返回 `StageError::Timeout`；关键 selector 缺失返回 `StageError::SelectorMissing`；批量编排返回 opened/skipped 报告。
- DoD（可自检的完成定义）：新增阶段4测试先红后绿；点击后必须等待 detail panel + business name selector；批量编排中单条 Navigation/Timeout/SelectorMissing/Parse 失败记录 skipped 并继续下一条，Captcha/ManualIntervention 等全局阻断不吞；真实 chromiumoxide 适配器只通过 `selectors.rs` 获取可变 DOM selector；`cargo test` 全量通过。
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

- 目标：把阶段5产出的单条 `Business` 按 job 写入本地 SQLite，并用稳定结果类型表达插入或重复忽略。
- 输入：`job_id`、合法 `Business`、SQLite 连接池或默认本地数据库路径。
- 输出：`UpsertOutcome::Inserted` 或 `UpsertOutcome::Duplicate`；同名同地址重复商家忽略且不覆盖首条数据；数据库连接、外键、SQL 执行失败返回 `StageError::Storage`。
- DoD（可自检的完成定义）：新增阶段6测试先红后绿；首次写入保存所有核心字段；同名同地址再次写入返回 Duplicate 并保持首条记录不变且不重复插入；存储错误映射为 `StageError::Storage`；`cargo test` 全量通过。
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

### 任务卡：限速 + 随机延迟（点击/翻页 2-6s 随机）

- 目标：在真实 Google Maps 采集的高风险交互前加入 2 到 6 秒随机等待，降低点击结果和滚动翻页过于机械的风险，同时保持单元测试快速可控。
- 输入：点击结果动作、结果列表滚动/翻页动作、默认 2 到 6 秒随机延迟策略，测试可注入无等待或记录型 delayer。
- 输出：默认真实 `open_detail_with_driver` 与 `scroll_results_with_driver` 在点击/翻页前等待；测试路径可显式传入 `NoInteractionDelayer`；延迟范围由 `InteractionRateLimit::two_to_six_seconds` 固定。
- DoD（可自检的完成定义）：新增测试先红后绿；点击前先触发 `InteractionAction::Click` 延迟；每次滚动/翻页前先触发 `InteractionAction::PageTurn` 延迟；默认采样值始终在 2 到 6 秒内；`cargo test` 全量通过。
- 明确不做：不实现导航失败指数退避重试、不处理 consent/区域重定向、不做验证码暂停恢复、不接前端配置项、不引入代理或 UA 指纹处理。
- 规模（S·M·L）：S

### 任务卡：导航失败指数退避重试 + consent/区域重定向处理

- 目标：让页面加载阶段能从短暂导航失败中恢复，并把 Google consent 页、区域域名重定向等非目标页面单独识别归因；最终在识别基础上自动处理 consent/区域重定向，自动处理失败时降级到暂停交由用户手动。
- 输入：合法 `http/https` Maps URL、`BrowserLaunchOptions`、导航重试配置、最终页面 URL、Google consent/区域重定向判定规则。
- 输出：默认导航最多 3 次尝试，失败间隔指数退避；成功导航后返回或读取最终 URL；落到 consent 页返回独立 `google_consent` 归因并尝试自动点击同意/写 consent cookie 后回到 Maps；落到区域 Google Maps 域名返回独立 `google_regional_redirect` 归因并按已跟随重定向处理；自动处理失败返回 `manual_intervention_required`，上层可暂停 job 并保留原因。
- DoD（可自检的完成定义）：新增测试先红后绿；导航失败会按指数退避重试并可恢复；重试耗尽返回 `StageError::Navigation`；非法 URL/profile 创建失败不进入重试；consent/区域重定向不混入 timeout、selector missing 或普通 navigation timeout；consent 自动处理成功后重新检查 Maps URL；区域重定向可被跟随接受；自动处理失败时返回 `StageError::ManualInterventionRequired`；running job 可因人工介入暂停并记录 `last_cursor`/`error_summary`；`cargo test` 全量通过。
- 明确不做：不做验证码自动化，不接前端暂停弹窗，不实现完整任务编排 resume，不引入代理或 UA 指纹处理。
- 后续拆分：验证码检测 → 暂停弹窗 → 用户过验证 → resume；断点续抓（last_cursor 恢复）。
- 规模（S·M·L）：M

### 任务卡：验证码检测 → 暂停弹窗 → 用户过验证 → resume

- 目标：在加载页或采集过程中识别 Google 人机验证，暂停当前任务并把控制权交给用户手动处理，用户完成后可从原游标继续。
- 输入：当前页面 URL、验证码特征 DOM/文本、`job_id`、当前 `last_cursor`、前端暂停/继续操作。
- 输出：命中验证码时返回 `StageError::CaptchaDetected` 或 `ManualInterventionRequired`，任务状态迁移到 `paused` 并保留 `last_cursor`；用户点击继续后从 `paused→running`，不重复已完成条目。
- DoD（可自检的完成定义）：验证码 URL/DOM 特征可测；running job 可因验证码暂停；暂停原因进入 `error_summary`；resume 后保留游标继续；前端可显示具体原因而非笼统失败；`cargo test` 通过。
- 实现备注：已新增 `detect_captcha_challenge`、导航层 `google.com/sorry` → `StageError::CaptchaDetected`、`pause_job_for_captcha_with_pool` 与 `resume_job_with_pool`；`last_cursor` 使用 `place_index:{n}` 表示最后已完成 PlaceRef index。
- 明确不做：不自动绕过验证码，不要求用户登录 Google 账号，不接代理池，不做多任务并发。
- 规模（S·M·L）：M

### 任务卡：断点续抓（last_cursor 恢复）

- 目标：任务中断、暂停或进程重启后能从 `last_cursor` 恢复，避免从头采集和重复扣费。
- 输入：`job_id`、持久化 `last_cursor`、已落库 businesses、目标数量、状态机。
- 输出：resume 时跳过已处理索引，从下一个待处理 `PlaceRef` 继续；重复商家由 `UNIQUE(name,address)` 和 upsert 兜底。
- DoD（可自检的完成定义）：新增测试覆盖 paused resume、进程中断模拟、已存在商家不重复入库；`last_cursor` 更新时机明确；`cargo test` 通过。
- 实现备注：已新增 `places_after_last_cursor` 与 `job_last_cursor_with_pool`；进程重启后可从 SQLite 读取 `last_cursor` 并过滤剩余 PlaceRef，重复商家由阶段6 Duplicate/Ignore 兜底。
- 明确不做：不实现多任务队列，不实现云端同步进度。
- 规模（S·M·L）：M

### 任务卡：反自动化指纹（UA / 关闭 AutomationControlled）+ 可选代理

- 目标：在不改变核心流水线的前提下，降低浏览器自动化指纹暴露，并为后续代理配置预留边界。
- 输入：浏览器启动配置、可选 UA、可选代理地址、反自动化启动参数。
- 输出：Browser launch options 可配置 UA、关闭 `AutomationControlled` 等常见指纹；代理配置缺失时默认直连；配置错误返回明确 `StageError::Navigation`。
- DoD（可自检的完成定义）：启动参数传递可测；默认行为不变；代理/UA 配置错误有明确错误；`cargo test` 通过。
- 实现备注：已新增 `BrowserStealthOptions` 和 `browser_launch_args`；默认 `stealth=None` 不改变行为；启用后可传 `--user-agent=...`、`--disable-blink-features=AutomationControlled`、`--proxy-server=...`；空 UA/代理配置返回 `StageError::Navigation`。
- 明确不做：不保证绕过所有反爬，不做代理池调度，不自动绕验证码。
- 规模（S·M·L）：S

### 任务卡：抽象 BrowserDriver 接口 + 评估 chaser-oxide stealth 替换

- 目标：落实 ADR-004，把易变的浏览器控制边界抽象出来，使核心流水线不直接绑定 chromiumoxide，后续可评估 chaser-oxide/stealth 类替换而不重写业务逻辑。
- 输入：现有 `PageLoader`、结果列表 driver、详情面板 driver、诊断订阅能力、浏览器启动配置。
- 输出：稳定 `BrowserDriver` 或等价 trait 边界，chromiumoxide 作为默认实现；评估 chaser-oxide stealth 的替换成本、收益与风险。
- DoD（可自检的完成定义）：核心流水线只依赖 trait；chromiumoxide 适配器行为保持；评估结论记录到 decisions；`cargo test` 通过。
- 实现备注：已新增 `BrowserDriver` 公共 trait，`ChromiumoxidePageLoader` 为默认实现；阶段级 DOM 操作继续由 `ResultListDriver`、`DetailPanelDriver`、`BusinessDetailDriver` 隔离；ADR-0005 记录 chaser-oxide 评估：公开检索未找到可靠项目来源，本阶段不引入依赖。
- 明确不做：不推倒重写为 Playwright/Node，不在未验证前切换默认驱动。
- 规模（S·M·L）：M

## 里程碑 4：前端 + 地图

### 任务卡：搜索表单（地区+关键词+配额）+ 开始/暂停/继续

- 目标：让用户在桌面界面创建采集任务，并能控制运行、暂停和继续。
- 输入：地区、关键词、目标数量、可见模式、任务状态。
- 输出：Tauri 命令调用、表单校验错误、开始/暂停/继续按钮状态。
- DoD（可自检的完成定义）：空输入和超限输入前端可提示；按钮状态与 job 状态一致；基础 UI build 通过。
- 明确不做：不做视觉精修，不接云端额度真实 API。
- 规模（S·M·L）：M

### 任务卡：结果表格（排序/筛选）

- 目标：展示本地 SQLite 中的采集结果，并支持按字段排序、筛选和扫描。
- 输入：businesses 查询结果、任务筛选条件。
- 输出：表格行、排序/筛选状态、空状态和加载状态。
- DoD（可自检的完成定义）：名称、电话、地址、网站、来源 URL 可见；排序/筛选可用；几百到上千行不卡顿。
- 明确不做：不做导出，不做云端同步。
- 规模（S·M·L）：M

### 任务卡：Leaflet + OSM 地图标记点 + 表格联动高亮

- 目标：在地图上展示有坐标的商家，并与表格选择联动。
- 输入：businesses 中的 lat/lng、表格选中行。
- 输出：OSM 底图、商家 marker、选中联动高亮。
- DoD（可自检的完成定义）：无坐标商家不崩溃；点击表格行能高亮地图点；点击 marker 能定位表格行。
- 实现备注：已接入 `leaflet` / `react-leaflet`，结果表格消费同一份 `BusinessResultRow` 数据；`getBusinessMapPoints` 过滤无效/缺失坐标；表格行与 marker 共享 `selectedBusinessId`，点击任一侧都会高亮选中状态，marker 点击还会把对应表格行滚动到可见区域并让地图定位到对应坐标。
- 明确不做：不使用 Google Maps JS API，不要求街景能力。
- 规模（S·M·L）：M

### 任务卡：实时进度 + 日志面板（显示具体 StageError 类型）

- 目标：让用户实时看到采集阶段、进度、失败原因和可恢复状态。
- 输入：阶段事件、浏览器诊断事件、job 状态。
- 输出：进度条/计数、日志列表、具体错误类型提示。
- DoD（可自检的完成定义）：不显示笼统“采集失败”；能区分 navigation、captcha、selector_missing、timeout、manual_intervention_required。
- 明确不做：不实现完整日志搜索和远程上报。
- 规模（S·M·L）：M

### 任务卡：街景/实景查看（Google 街景 Embed + getPanorama 探测，Mapillary 兜底）

- 目标：为有坐标商家提供可选实景查看能力，优先使用免费/低成本嵌入方案。
- 输入：商家坐标、Google Maps Embed API Key 配置、Mapillary/Panoramax 兜底配置。
- 输出：可嵌入实景视图；无可用街景时给出明确空状态。
- DoD（可自检的完成定义）：先用免费 `getPanorama()` 探测街景可用性；Embed 配置缺失时不影响主流程；Mapillary/Panoramax 兜底只作为可选路径。
- 实现备注：已新增前端实景面板；选中有坐标商家后读取 `VITE_GOOGLE_MAPS_EMBED_API_KEY` 或 `VITE_GOOGLE_MAPS_API_KEY`，有 key 时动态加载 Google Maps JS 并用 `StreetViewService.getPanorama()` 探测，探测成功才渲染 Google Street View Embed；缺 key、无街景或脚本失败时显示明确状态，并提供 Mapillary 附近影像兜底链接。
- 明确不做：不使用付费 Dynamic/Static Street View，不把街景作为采集必需条件。
- 规模（S·M·L）：S

## 里程碑 5：导出 + 任务管理 + 云端额度客户端

### 任务卡：CSV 导出（UTF-8 带 BOM）

- 目标：把任务结果导出为 Excel 友好的 CSV。
- 输入：任务范围、筛选条件、businesses 查询结果。
- 输出：UTF-8 BOM CSV 文件。
- DoD（可自检的完成定义）：中文/西班牙文在 Excel 中正常显示；字段顺序符合设计；空字段保留空列。
- 实现备注：已新增 `export_business_results_csv` Tauri command，按 job_id 和当前筛选条件导出到本地 `exports/bizfinder-job-{id}.csv`；文件以 UTF-8 BOM 开头，字段顺序为 `name,phone,address,lat,lng,website,source_url,scraped_at`，逗号/引号/换行按 CSV 规则转义；前端结果面板提供 `导出 CSV` 按钮并显示导出路径。
- 明确不做：不生成 xlsx，不做云端上传。
- 规模（S·M·L）：S

### 任务卡：Excel 导出（.xlsx 表头+自动列宽）+ 按任务/全部/筛选导出

- 目标：提供 `.xlsx` 导出，支持按任务、全部、当前筛选三种范围。
- 输入：任务范围、筛选条件、businesses 查询结果。
- 输出：带表头和合理列宽的 Excel 文件。
- DoD（可自检的完成定义）：表头完整；列宽可读；导出范围正确；导出失败有明确错误。
- 实现备注：已新增 `export_business_results_xlsx` Tauri command，使用 `rust_xlsxwriter` 生成真实 `.xlsx` 工作簿；支持 `task` 当前任务、`filter` 当前筛选、`all` 全部结果三种范围；表头为 `name,phone,address,lat,lng,website,source_url,scraped_at`，首行加粗高亮并冻结，lat/lng 使用小数格式，列宽按表头和数据内容估算并限制最大宽度；前端结果面板提供 `Excel 任务`、`Excel 筛选`、`Excel 全部` 三个导出入口并显示导出路径。
- 明确不做：不做复杂报表和图表。
- 规模（S·M·L）：M

### 任务卡：任务历史列表 + 去重统计（新增 vs 已存在）

- 目标：展示历史任务、成功数量、失败数量、新增与已存在统计，帮助用户管理采集结果。
- 输入：jobs、businesses、upsert outcome 统计。
- 输出：任务历史列表、去重统计、任务详情入口。
- DoD（可自检的完成定义）：可查看历史任务状态；新增/更新/重复数量可区分；删除或隐藏任务需二次确认。
- 实现备注：已新增 `list_job_history` Tauri command，按 `updated_at desc, id desc` 返回最近任务；新增数按当前任务 `businesses.job_id` 计数，未新增数按 `scraped_count - 新增数` 且下限为 0 统计；前端侧栏新增任务历史面板，显示新增/未新增/已处理统计，并可点击 `查看` 切换到历史任务详情。
- 明确不做：不做云端同步任务历史。
- 规模（S·M·L）：M

### 任务卡：云端授权 / 额度客户端集成：采集前校验并预占 → 成功落库确认扣除 → 失败/空电话释放

- 目标：接入复用 Add WhatsApp 后端的 gmaps 产品额度接口，保证只对成功有效结果扣额度。
- 输入：用户 token、product=`gmaps`、任务目标数量、单条落库结果、失败/空电话结果。
- 输出：采集前预占额度、成功落库确认扣除、失败/空电话释放预占、余额刷新。
- DoD（可自检的完成定义）：离线或授权失败不可开始新任务；预占/确认/释放都有可测客户端接口；本地不作为权威余额；错误可归因到云端授权/额度。
- 实现备注：已新增 `quota` 客户端契约，产品码固定为 `gmaps`；生产启动读取 `BIZFINDER_QUOTA_ENDPOINT` 与 `BIZFINDER_AUTH_TOKEN`，先调用云端预占，预占失败时不创建本地 job；采集 runner 使用同一个 reservation，`Inserted + 有电话` 调 `confirm`，重复、空电话或阶段失败调 `release`；额度阶段写入日志并在前端显示中文阶段名，云端错误归类为 `cloud_quota`。
- 闭环备注：已补 M5.5 编排闭环；job 持久化 quota reservation，resume 会重建采集输入并重新启动 runner；runner 按 `last_cursor` 跳过已处理结果，循环前检查 paused 状态；任务级失败、滚动失败、少于预占数量和单条失败都会释放未结算额度；confirm 失败会写入本地 `quota_decisions` pending 记录用于后续补偿。
- 明确不做：不在本客户端实现后端账号、支付、卡密表；不把采集数据上传云端。
- 规模（S·M·L）：L

## 里程碑 6：测试验收 + 打包

### 任务卡：单元测试（字段解析/URL构造/电话规整/去重）+ 集成测试（mock 页面）

- 目标：补齐字段解析、URL、电话规整、去重和 mock HTML 流水线测试。
- 输入：保存的 mock Maps HTML、解析规则、数据库 fixture。
- 输出：稳定测试集，覆盖核心失败模式。
- DoD（可自检的完成定义）：每种关键 parser/URL/去重行为有测试；mock 页面集成测试不依赖真实网络。
- 实现备注：新增短电话 5 位拒绝与 6 位接受边界、snapshot 越界坐标校验与有效 URL 回退；新增 `dom_query` dev fixture 测试，使用生产 `GOOGLE_MAPS_SELECTORS` 从静态详情 HTML 生成 snapshot 后复用 `extract_detail_with_driver`；runner 对单条 Timeout/SelectorMissing/Parse/明确结果项缺失可跳过并继续，浏览器级 navigation 仍失败。
- 明确不做：不替代真实手动验收。
- 规模（S·M·L）：M

### 任务卡：注入失败场景测试（断网/代理失效/验证码/选择器失效）

- 目标：验证 FMEA 中的高风险失败模式能被正确识别并兜底。
- 输入：断网/代理失效/验证码/选择器失效的 fake driver 或 mock 页面。
- 输出：对应 `StageError` 和状态迁移。
- DoD（可自检的完成定义）：每种失败都能识别为对应错误类型；不崩溃、不静默丢数据。
- 实现备注：通过 `PageLoader` 离线脚本验证断网和坏代理均按指数退避重试并保留最终 Chromium 错误；通过 `CollectionPipeline` 注入验证导航失败任务为 `failed`、验证码任务为 `paused` 且保留游标、结果选择器失效为 `selector_missing`，同时检查 JSONL 错误事件和未处理额度释放。
- 明确不做：不自动绕过验证码。
- 规模（S·M·L）：M

### 任务卡：边界测试（超长路径/磁盘满/空电话/重复去重）+ 断点续抓验证

- 目标：验证 Windows 路径、磁盘、空电话、重复数据和中断恢复边界。
- 输入：环境 probe fixture、SQLite fixture、任务游标。
- 输出：边界行为测试结果。
- DoD（可自检的完成定义）：超长路径/磁盘不足启动前失败；空电话不扣额度；重复商家不重复入库；kill/重启可续抓。
- 实现备注：新增可注入 `browser_options_for_runner_with_probe`，分别验证超长托管路径和零可用磁盘在浏览器启动前返回 `StageError::Navigation`；空白电话在 SQLite 写入边界归一化为 `NULL` 且额度释放；跨任务无地址商家保持 Duplicate/Ignore；用同一 SQLite job + reservation 两次运行模拟进程重启，确认从 `last_cursor` 继续、不重新确认已完成条目、最终 `scraped_count` 与游标正确。
- 明确不做：不覆盖真实云端扣费。
- 规模（S·M·L）：M

### 任务卡：真实巴塞罗那「球衣店」场景端到端验收

- 目标：用真实场景验证端到端价值。
- 输入：Barcelona Spain + tienda camisetas futbol，目标数量和可见/隐藏模式。
- 输出：可在表格、地图展示并导出的结果。
- DoD（可自检的完成定义）：≥80% 有公开电话商家可采集；日志能解释失败条目；导出可用。
- 实现备注：原 `Barcelona + camisetas de futbol` 查询在 2026-06-14 headless 验收中漂到洛杉矶 `Sports`，因此 smoke 首组查询收紧为 `Barcelona Spain + tienda camisetas futbol` 并增加巴塞罗那坐标范围断言；headless 与 visible 单样本均抓到 `Futbol Emotion Barcelona Diagonal Mar`，坐标 `41.4096335,2.2156867`。
- 明确不做：不承诺所有商家都有电话。
- 规模（S·M·L）：M

### 任务卡：cargo tauri build 打 Win/Mac 包 + GDPR/ToS 合规风险确认

- 目标：生成可安装包，并在发布前确认合规提示与风险边界。
- 输入：Tauri build 配置、图标、版本号、合规文案。
- 输出：Windows/Mac 安装包、发布检查清单。
- DoD（可自检的完成定义）：Win/Mac 打包成功；界面无明显错位；产品文案提示合法自用、Google Maps ToS/GDPR 风险。
- 明确不做：不做应用商店上架。
- 规模（S·M·L）：M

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
