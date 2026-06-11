# BizFinder 设计说明

## 0 问题一句话

设计一个本地优先的 Tauri 桌面应用骨架，让 Google Maps 商家采集、SQLite 结果存储、实时可观测性、地图表格展示与导出能力按阶段落地，并把账号额度支付限定在云端边界。

## 1 领域模型（核心实体与关系）

- `SearchInput`：用户输入的 `region`、`keyword`、`target_count` 与可见模式、限速等配置。
- `Job`：一次采集任务，拥有状态、目标数量、已采数量、断点游标、错误摘要与时间戳。
- `Business`：商家结果，归属一个 `Job`，包含名称、电话、地址、坐标、网站、社交链接与来源 URL。
- `PlaceRef`：Maps 列表页上的详情引用，是滚动列表和详情解析之间的短生命周期对象。
- `StageError`：流水线阶段错误，禁止用空值或模糊字符串表达失败。
- `QuotaReservation`：采集前云端预占额度、成功落库后确认扣除、失败或空电话释放预占。
- `last_cursor`：断点续抓游标，当前采用 `place_index:{n}` 表示最后已完成的 `PlaceRef.index`；resume 时跳过 `index <= n` 的条目，从下一条继续。
- 示例结构（保留 JSON 花括号用于模板引擎回归）：{"example": "value"}

所有商家结果、任务进度和日志属于本地桌面客户端；账号、额度、支付和卡密兑换属于复用的 Add WhatsApp 云端后端，并通过产品维度区分 `gmaps`。

## 2 可预见的变化轴

| 维度 | 当前形态 | 未来可能 | 本次是否预留 | 理由 |
| --- | --- | --- | --- | --- |
| 数据源 | Google Maps DOM 抓取 | Google Places API | 是 | 文档明确给出合规升级路线，流水线契约应允许替换数据源 |
| DOM 选择器 | 本地 `selectors.rs` | 云端选择器热更新 | 是 | Maps DOM 易变，集中适配层是首要防变更边界 |
| 浏览器驱动 | chromiumoxide/CDP | chaser-oxide stealth 或其它驱动 | 是 | ADR-004 明确不做语言级重写，但要用接口隔离浏览器实现 |
| 计费 | 桌面端调用云端额度服务 | 卡密、支付、套餐扩展 | 是 | 额度服务不在本仓库实现，但客户端需要稳定接口边界 |
| 任务并发 | 严格串行 1 个任务 | 队列或多任务 | 否 | 首版明确并发任务数为 1，避免复杂调度 |
| 采集字段 | 名称、地址/坐标、电话、网站/社交 | 评论、评分、营业时间 | 否 | 字段已冻结，新增字段需变更评审 |
| 数据同步 | 本地 SQLite | 云端同步 | 否 | 明确非目标，结果与进度只存在本地 |
| 实景查看 | Leaflet/OSM 为主 | Google 街景 Embed、Mapillary/Panoramax | 是 | 实景是展示增强，不得成为采集主流程依赖 |

### 防耦合规则

- 只为“确定会来”的变化预留扩展点，其余一律 YAGNI。
- 预留前先判断：这是本质复杂度，还是附加复杂度？
- DOM 选择器只能出现在适配层，业务流水线不得散落选择器字符串。
- 浏览器驱动能力通过 trait/接口暴露，核心流水线不得直接依赖 chromiumoxide 专有 API。
- 云端额度只通过接口契约接入，桌面端不得把本地余额作为权威账本。

## 3 模块拆分与接口契约

| 模块 | 输入 | 输出 | 不变量 |
| --- | --- | --- | --- |
| 前端 Tauri Webview | 搜索表单、任务操作、导出操作 | 表格、地图标记、日志面板、错误提示 | 不含采集业务逻辑，只调用 Tauri 命令 |
| Tauri 命令接口 | `SearchInput`、任务 ID、导出参数 | 结构化 DTO 或明确错误码 | 输入先校验，错误不可吞掉 |
| 任务编排器 | `Job`、`SearchInput`、额度预占结果 | 状态迁移、阶段事件、持久化进度 | `pending/running/paused/done/failed` 状态机不可越级漂移 |
| 抓取流水线 | URL、浏览器上下文、`PlaceRef` | `Business` 或 `StageError` | 六个阶段串行，每阶段独立可观测 |
| 浏览器驱动适配层 | 启动配置、页面导航、DOM 操作、诊断订阅 | 页面状态、最终 URL、DOM 快照、诊断事件 | 默认 chromiumoxide，可评估 stealth 替换；业务流水线只依赖 trait |
| SQLite 仓储 | `Job`、`Business`、游标、日志引用 | 持久化结果与查询模型 | `UNIQUE(name, address)` 去重，进度本地持久 |
| 可观测性 | 阶段事件、浏览器 console、page error | 本地日志与 UI 事件流 | 每条失败必须带 `job_id`、`stage`、`place_index`、错误类型 |
| 导出 | 任务范围、筛选条件 | CSV 或 XLSX 文件 | CSV 带 UTF-8 BOM，Excel 有表头和自动列宽 |
| 云端额度客户端 | 用户 token、产品、预占/确认/释放请求 | 授权结果和余额 | 云端账本权威，离线不可开始新任务 |
| 实景查看 | 坐标、Embed API Key、可选开源街景配置 | 嵌入视图或明确空状态 | 仅展示增强，不影响采集、落库、导出 |

Rust 核心契约以 `StageError`、`Business`、`PlaceRef`、`UpsertOutcome` 和阶段函数签名为中心，保持和设计文档一致。

## 4 技术选型

### 项目真正关心什么约束

- 桌面应用体积小、跨 Windows/Mac，优先本地运行。
- Maps 页面依赖 JS 渲染，需要浏览器级控制和可见模式排障。
- 本地结果需要事务、去重和断点续抓。
- AI 后续写码稳定性优先，前端采用训练语料丰富的 React 生态。
- 首版要把可观测性和失败归因提前放入骨架。

| 选项 | 利 | 弊 | 与约束匹配度 |
| --- | --- | --- | --- |
| Tauri + Rust | 体积小、原生能力强、适合本地文件/进程/SQLite | 生态比 Electron 小 | 高，符合桌面客户端定位 |
| React + Vite + Tailwind + shadcn/ui | AI 生成可靠、组件生态成熟、适合表格地图日志面板 | 包体略大 | 高，桌面应用可接受 |
| chromiumoxide/CDP | 控制粒度细，可订阅 console/page error | DOM 变化和反检测风险高 | 高，Maps 动态页面需要浏览器控制 |
| BrowserDriver trait + chromiumoxide 默认实现 | 保留 Rust 学习目标和现有成果，可为 stealth 替换留边界 | 多一层适配代码 | 高，符合 ADR-004 的“局部隔离而非重写” |
| SQLite + sqlx | 嵌入式、事务、迁移、类型化查询 | 并发写能力有限 | 高，单用户本地串行任务足够 |
| Leaflet + OpenStreetMap | 免费无需 Google Maps JS API Key | 底图与 Google 原始地图不同 | 高，展示结果足够 |
| Google 街景 Embed + getPanorama 探测 | 可作为实景增强，成本可控 | 需要 API Key 配置，不能替代主地图 | 中，排到 M4 可选增强 |
| Mapillary/Panoramax 兜底 | 开源街景补充，降低 Google 依赖 | 覆盖远弱于 Google | 低到中，仅作兜底 |
| PostgreSQL 云端后端 | 强事务，适合额度账本 | 不属于本客户端仓库 | 高，通过 Add WhatsApp 后端复用 |

### 反造火箭自检

- 是否在用火箭解决直升机的问题：否。首仓只建立已定技术栈的最小骨架，不自研 UI 框架、数据库层或浏览器驱动。

## 5 非功能需求（NFR）

- 可靠性：单条详情 15 秒默认超时，导航失败可指数退避重试，磁盘满立即停止。
- 可观测性：所有阶段进出都记录结构化日志，浏览器 console 和 page error 必须进入日志。
- 可维护性：选择器集中在 `selectors.rs`，字段解析和业务编排解耦。
- 安全与计费：离线不可开始新任务；额度预占、确认扣除、释放都以云端为准。
- 商业化边界：桌面端只接入 `gmaps` 产品维度的授权/额度 API；账号、微信支付、卡密、额度账本、套餐和风控属于 Add WhatsApp 后端/云端仓库。
- 兼容性：Windows 路径长度风险优先处理，SQLite、profile、导出目录放短路径。
- 数据隐私：采集结果和任务进度不上传云端。
- 合规提示：产品应提示 Google Maps 抓取和 GDPR 风险，仅供合法自用。

## 6 Walking Skeleton

首个可运行切片：

1. Tauri + React/Vite 项目能启动空壳界面。
2. 前端能提交地区、关键词和目标数量到 Tauri 命令。
3. Rust 端完成输入校验、创建本地 `jobs` 记录、写入结构化日志事件。
4. SQLite migration 创建 `jobs` 和 `businesses` 表。
5. 抓取流水线先以 stub 返回明确的 `StageError::NotImplemented` 或 mock `Business`，但阶段边界和日志格式先固定。
6. 前端能展示任务状态、日志事件和空结果表格。

本切片不连接真实 Google Maps，不扣真实额度，不做完整导出，只验证模块穿透和可观测性。

## 7 最高风险与降险顺序（De-risk first）

| 风险 | 为什么高 | 先验证什么 | 降险动作 |
| --- | --- | --- | --- |
| Maps DOM 与反检测变化 | 会直接导致解析失败或验证码 | 单条可见模式能否进入详情并拿到字段 | M2 前集中 `selectors.rs`，失败截图和 DOM dump |
| 错误症状混叠 | 串行流水线容易多个根因同症状 | 每阶段是否能返回明确 `StageError` | M1 先落日志骨架和阶段事件 |
| Windows 路径与 profile 损坏 | 已有类似项目踩过长路径问题 | AppData Local 短路径策略是否生效 | M1 定义路径工具，M2 接入浏览器 profile |
| 断点续抓失败 | 会造成重复采集和扣费争议 | `last_cursor` 与状态机是否持久 | M1 建表，M3 注入 kill 进程测试 |
| 额度扣费争议 | 直接影响商业信任 | 预占、确认、释放语义是否清晰 | 客户端先定义云端接口，真实接入前用 mock |
| 合规与支付风控 | 产品可能被渠道限制 | 文案、条款、卡密兜底是否准备 | 上线前单独审查，不混入 M1 |
