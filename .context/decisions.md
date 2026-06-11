# 决策记录

> 记录高影响决策，不要只记录结论，要写背景、取舍和后续约束。决策只有利弊，没有绝对对错；不写放弃了什么，就不允许记录。

## ADR 模板

- 编号：ADR-0001
- 标题：示例标题
- 状态：proposed | accepted | superseded
- 日期：YYYY-MM-DD
- 背景（Context）：为什么现在必须决定
- 决策（Decision）：选择什么
- 取舍（利弊，放弃了什么）：获得什么，牺牲什么
- 后果（Consequences）：后续约束和影响
- 取代关系（Supersedes）：无 / ADR-xxxx

## ADR-0003：前端选 React + Tailwind + shadcn/ui

- 编号：ADR-0003
- 标题：前端选 React + Tailwind + shadcn/ui
- 状态：accepted
- 日期：2026-06-12
- 背景（Context）：新版工程设计文档明确本项目由 AI agent 持续落地，前端需要训练语料丰富、组件生态成熟、适合表格/地图/日志面板的方案。
- 决策（Decision）：前端采用 React + Vite + Tailwind CSS + shadcn/ui；结果表格优先 TanStack Table；地图优先 react-leaflet/Leaflet。
- 取舍（利弊，放弃了什么）：获得 AI 生成稳定性、成熟组件和较少踩坑；放弃 Svelte/Solid 等更轻但语料和生态更小的方案；接受桌面应用中可忽略的包体增加。
- 后果（Consequences）：M4 前端任务应沿用 React 生态，不另起 UI 框架；UI 视觉精修仍应服从业务可观测性、表格和地图联动优先级。
- 取代关系（Supersedes）：无

## ADR-0004：保留 Rust + chromiumoxide，用 BrowserDriver 接口隔离可替换性

- 编号：ADR-0004
- 标题：保留 Rust + chromiumoxide，不做语言级重构
- 状态：accepted
- 日期：2026-06-12
- 背景（Context）：项目已推进到 M3，Rust 学习是明确目标；真正的稳定性风险来自反爬、DOM 变化和 CDP 库成熟度，而不是 Rust 语言本身。
- 决策（Decision）：继续使用 Rust + chromiumoxide 作为默认实现，不重写为 Playwright/Node；将浏览器驱动抽象为 `BrowserDriver` 或等价 trait，核心流水线只依赖接口。
- 取舍（利弊，放弃了什么）：保留现有成果、Rust 学习目标和运行时稳定性；牺牲 Playwright/Node 在 AI 语料和开发速度上的便利；增加一层驱动适配代码。
- 后果（Consequences）：M3 新增 `抽象 BrowserDriver 接口 + 评估 chaser-oxide stealth 替换` 任务；任何驱动替换必须先保证现有流水线契约和测试不变，再评估是否切默认实现。
- 取代关系（Supersedes）：无

## ADR-0005：暂不切换 chaser-oxide，先以 BrowserDriver 边界承接替换可能

- 编号：ADR-0005
- 标题：暂不引入 chaser-oxide stealth 替换
- 状态：accepted
- 日期：2026-06-12
- 背景（Context）：P1 看板要求抽象 BrowserDriver 接口并评估 chaser-oxide stealth 替换；当前项目已在 chromiumoxide 上完成导航、诊断订阅、列表、详情、限速、验证码暂停恢复等行为，直接替换驱动会影响整个采集链路。公开检索 `chaser-oxide` / `chaser oxide Rust browser` 未找到稳定、可采信的 crates.io 或 GitHub 项目结果。
- 决策（Decision）：本阶段不新增 chaser-oxide 依赖，不切默认驱动；先落地 `BrowserDriver` 公共边界，chromiumoxide 继续作为默认实现；反指纹能力先通过 `BrowserStealthOptions` 注入 Chrome 启动参数。
- 取舍（利弊，放弃了什么）：获得现有功能稳定性、测试连续性和低风险替换边界；放弃立刻尝试未知 stealth driver 的潜在收益；接受后续若出现可信 chaser-oxide 项目时需要再做一轮适配 spike。
- 后果（Consequences）：后续替换浏览器驱动时，必须先实现 `BrowserDriver`，并补齐结果列表与详情面板阶段 driver；新驱动只有在真实 Google smoke、验证码归因、consent/区域重定向和诊断日志能力全部通过后，才能设为默认。
- 取代关系（Supersedes）：无
