# 工作日志

> 每完成一个明确步骤就追加一条记录，不写流水账。

## 2026-06-11 04:02｜初始化独立客户端仓库骨架
- 目标：初始化独立客户端仓库骨架
- 动作：根据工程设计文档填充 vision/design/master-plan/task-breakdown/risk-register/current-status，并创建 README、Tauri/React/Rust 初始结构、SQLite migration、StageError 与 selectors 适配层占位。
- 结果：M1 仓库骨架已落盘，后续可从 M2 抓取流水线骨架继续。
- 验证：待运行 validate_context.py、格式检查和 git 状态检查。
- 下一步：运行上下文校验，修复发现的问题后初始化 git。

## 2026-06-11 05:06｜完成 M1 初始仓库验证
- 目标：完成 M1 初始仓库验证
- 动作：运行 validate_context.py、cargo fmt --check，初始化 git 仓库并确认 main 分支与待提交文件。
- 结果：上下文设计门有效，Rust 格式检查通过，git 仓库初始化成功。
- 验证：validate_context.py 输出 context is valid；cargo fmt --check 退出码 0；git status 显示初始文件待提交。
- 下一步：git add 并创建初始提交，然后进入 M2 抓取流水线骨架。

## 2026-06-11 06:31｜补齐看板 M1 脚手架
- 目标：补齐看板 M1 脚手架
- 动作：按 TDD 添加 M1 foundation 测试，补齐 Tauri icon、AppPaths 短路径目录、JSONL StageEvent 日志、启动环境检查（路径长度/磁盘空间/Chrome 探测），安装前端依赖并验证 build。
- 结果：看板 M1 四项已收口：日志骨架、SQLite 建表、Tauri 骨架、启动环境检查均有代码和验证。
- 验证：cargo test 全量通过；npm run build 通过；validate_context.py 通过；cargo fmt 已应用。
- 下一步：创建 M1 完成提交，然后进入 M2 抓取流水线骨架。

## 2026-06-11 06:48｜完成 M2 核心契约与 selectors 适配层
- 目标：完成 M2 核心契约与 selectors 适配层
- 动作：按 TDD 添加 m2_contracts 测试；为 Business 增加 from_scraped 必填字段校验；为 StageError 增加 kind 稳定分类；为 selectors.rs 增加元信息、SelectorKey、Selector 清单、get/all 命名访问。
- 结果：看板 M2 的 StageError + Business 核心契约、selectors.rs 适配层两张 P0 卡已完成。
- 验证：m2_contracts 先因缺失 API 红灯，补实现后 5 个测试通过。
- 下一步：继续 M2 阶段1：构造检索 URL + 输入校验。

## 2026-06-11 06:52｜完成 M2 阶段1 构造检索 URL
- 目标：完成 M2 阶段1 构造检索 URL
- 动作：按 TDD 添加 m2_stage1_search_url 测试，覆盖 trim、UTF-8 percent encoding、保留字符编码、空输入和超过 100 字符校验；实现 build_search_url 的输入门和编码函数。
- 结果：看板 M2 阶段1：构造检索 URL + 输入校验 已完成。
- 验证：m2_stage1_search_url 先红灯，补实现后 4 个测试通过。
- 下一步：继续 M2 阶段2：chromiumoxide 启动 + 导航。

## 2026-06-11 07:02｜完成 M2 阶段2 加载页面
- 目标：完成 M2 阶段2 加载页面
- 动作：按 TDD 添加 m2_stage2_load_page 测试；新增 BrowserLaunchOptions、PageLoader、load_page_with_driver；创建独立 browser profile 目录；接入 ChromiumoxidePageLoader；load_page 使用启动检查得到 Chrome 路径并映射导航失败。
- 结果：看板 M2 阶段2：加载页面（chromiumoxide 启动 + 导航）已完成可测边界与生产适配器。
- 验证：m2_stage2_load_page 先因缺少 browser 模块红灯，补实现后 3 个测试通过且输出无警告。
- 下一步：继续 M2 阶段3：结果列表滚动到底，或先补 CDP console/page error 订阅日志。

## 2026-06-11 07:15｜完成 M2 阶段3 结果列表滚动到底
- 目标：完成 M2 阶段3：结果列表滚动到底。
- 动作：按 TDD 添加 m2_stage3_scroll_results 测试；新增 ResultListDriver、ResultListSnapshot、ScrollResultsOptions 和 scroll_results_with_driver；用 feed `scrollHeight` 连续稳定判定到底；补 ChromiumoxideResultListDriver，通过集中 selectors 读取 feed 和 result item 并滚动到底。
- 结果：阶段3 已具备可测停止条件和真实 DOM 适配器边界，后续阶段4 可在 PlaceRef 基础上点击单个结果进入详情面板。
- 验证：m2_stage3_scroll_results 先因缺少 results 模块红灯，补实现并切换到高度稳定逻辑后 3 个测试通过。
- 下一步：运行全量验证并提交阶段3，然后继续 M2 阶段4：点击单个结果，等待详情面板。

## 2026-06-11 07:25｜完成 M2 阶段4 点击结果等待详情面板
- 目标：完成 M2 阶段4：点击单个结果，等待详情面板。
- 动作：按 TDD 添加 m2_stage4_open_detail 测试；新增 DetailPanelDriver、OpenDetailOptions、open_detail_with_driver；补 ChromiumoxideDetailPanelDriver，点击指定 result item 并轮询 detail panel + business name selector。
- 结果：阶段4 已具备可测边界和真实 DOM 适配器，后续阶段5 可在已打开的详情面板上提取 Business 字段。
- 验证：m2_stage4_open_detail 先因缺少 detail 模块红灯，补实现后 3 个测试通过。
- 下一步：运行全量验证并提交阶段4，然后继续 M2 阶段5：提取详情字段。

## 2026-06-11 22:53｜完成 M2 阶段5 提取详情字段
- 目标：完成 M2 阶段5：提取详情字段。
- 动作：按 TDD 添加 m2_stage5_extract_detail 测试；新增 BusinessDetailSnapshot、BusinessDetailDriver、extract_detail_with_driver；复用 ChromiumoxideDetailPanelDriver 读取 detail panel 中的名称、电话、地址、网站和来源 URL，并通过 Business::from_scraped 校验必填字段。
- 结果：阶段5 已具备可测 Business 组装边界和真实 DOM 适配器，后续阶段6 可处理单条 Business 的输出/保存。
- 验证：m2_stage5_extract_detail 先因缺少提取 API 红灯，补实现后 4 个测试通过。
- 下一步：运行全量验证并提交阶段5，然后继续 M2 阶段6：输出/保存单条 Business。

## 2026-06-11 23:12｜完成 M2 阶段6 输出/保存单条 Business
- 目标：完成 M2 阶段6：输出/保存单条 Business。
- 动作：按 TDD 添加 m2_stage6_save_business 测试；实现 upsert_business_with_pool 和默认本地 upsert_business；首次插入保存 Business 核心字段，同名同地址再次写入更新现有记录；SQLite 错误映射为 StageError::Storage。
- 结果：M2 六阶段抓取流水线的函数边界已具备，单条 Business 可进入 SQLite；仍未做真实 Google 页面小烟测和 CDP console/page error 日志订阅。
- 验证：m2_stage6_save_business 先因缺少 upsert_business_with_pool 红灯，补实现后 3 个测试通过。
- 下一步：运行全量验证并提交阶段6，然后按看板顺序补可见模式开关，之后再补 CDP console/page error 订阅日志。

## 2026-06-11 23:25｜完成 M2 可见模式开关
- 目标：完成看板 `可见模式开关（headless:false 显示浏览器窗口）`。
- 动作：按 TDD 在 m2_stage2_load_page 中增加高层可见模式传递测试；新增 load_page_with_visibility_and_driver 和 load_page_visible；默认 load_page 保持 visible=false。
- 结果：visible=true 已能从高层加载入口传递到 BrowserLaunchOptions，ChromiumoxidePageLoader 继续通过 with_head() 启动有界面浏览器。
- 验证：m2_stage2_load_page 先因缺少 load_page_with_visibility_and_driver 红灯，补实现后 4 个测试通过。
- 下一步：运行全量验证并提交可见模式开关，然后继续 CDP 订阅浏览器 console / page error 写入日志。

## 2026-06-11 23:36｜完成看板 CDP 订阅浏览器 console / page error 写入日志
- 目标：完成看板 CDP 订阅浏览器 console / page error 写入日志
- 动作：按 TDD 添加 m2_cdp_diagnostics 测试；新增 BrowserDiagnosticEvent/Source/Level 和 JSONL 写入；为 BrowserLaunchOptions 增加 BrowserDiagnosticsConfig；在 ChromiumoxidePageLoader 导航前订阅 Runtime.consoleAPICalled 与 Runtime.exceptionThrown，并把 console/page error 转换为诊断事件落盘。
- 结果：M2 CDP 诊断日志卡已完成；日志写入失败只记录 tracing warn，不阻断主导航；默认 load_page 路径 diagnostics=None，保持原有隐藏/可见模式行为。
- 验证：m2_cdp_diagnostics 2 个测试通过；m2_stage2_load_page 4 个测试通过。
- 下一步：按看板继续做 1-3 条真实 Google 页面小烟测。

## 2026-06-11 23:58｜完成 1-3 条真实 Google 页面小烟测并启动 M3 任务状态机
- 目标：完成 1-3 条真实 Google 页面小烟测并启动 M3 任务状态机
- 动作：新增 ignored 真实 Google smoke 测试，运行 1 条 headless、1 条 visible 和 3 条 headless 样本；修复 chromiumoxide handler 单条 CDP 解析错误导致通道退出的问题；收紧结果列表和详情等待；按 TDD 添加 m3_job_state_machine 测试并实现 JobStatus 与 job 状态迁移持久化。
- 结果：真实 Google smoke 已能提取真实商家；M3 任务状态机 pending/running/paused/done/failed 已具备最小契约。
- 验证：m2_google_smoke COUNT=3 headless 通过；m2_google_smoke visible COUNT=1 通过；m3_job_state_machine 4 个测试通过。
- 下一步：按看板继续 M3 限速 + 随机延迟（点击/翻页 2-6 秒随机）。
