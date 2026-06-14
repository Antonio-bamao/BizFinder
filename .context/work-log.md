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

## 2026-06-12 00:14｜完成 M3 限速 + 随机延迟
- 目标：完成 M3 限速 + 随机延迟
- 动作：按 TDD 添加点击前延迟、滚动/翻页前延迟和默认 2-6 秒采样范围测试；新增 pipeline::rate_limit；默认真实 with_driver 入口使用 RandomInteractionDelayer，单元测试显式注入 NoInteractionDelayer。
- 结果：M3 限速随机延迟卡已完成，真实点击和翻页入口默认在交互前等待 2-6 秒随机时长，未触碰重试、验证码、resume 或前端配置。
- 验证：先看到 focused tests 因缺少 rate_limit 和限速入口红灯；实现后 cargo test --test m2_stage3_scroll_results --test m2_stage4_open_detail --test m3_rate_limit 通过；cargo test 全量通过。
- 下一步：按看板继续 M3 导航失败指数退避重试 + consent/区域重定向处理。

## 2026-06-12 01:58｜完成 M3 导航失败重试与 consent/区域重定向识别归因
- 目标：完成 M3 导航失败重试与 consent/区域重定向识别归因
- 动作：按用户确认的节奏先实现第 1 步识别+归因；为 load_page 增加 NavigationOutcome、NavigationRetryOptions、NavigationRetryDelayer 和 load_page_with_retry_and_driver；默认导航最多 3 次尝试并指数退避；成功后根据最终 URL 归因 google_consent 与 google_regional_redirect；补 m2_stage2_load_page 红绿测试。
- 结果：页面加载阶段已具备导航失败指数退避重试，以及 consent/区域重定向单独归因基础；本轮未实现自动点击 consent、写 cookie、hl/gl 固定或 paused 手动恢复。
- 验证：cargo test --test m2_stage2_load_page 先红后绿，8 个测试通过；cargo test 全量通过，ignored 真实 Google smoke 未运行。
- 下一步：继续本卡自动处理阶段：consent 自动点同意 / 写 consent cookie，区域重定向跟随或 URL 固定 hl/gl，失败降级到 paused + 用户手动恢复。

## 2026-06-12 02:06｜完成 M3 consent/区域重定向自动处理与失败暂停降级
- 目标：完成 M3 consent/区域重定向自动处理与失败暂停降级
- 动作：按 TDD 补自动处理阶段测试；新增 NavigationInterruption/NavigationInterruptionKind、NavigationOutcome::handled_interruption、PageLoader::resolve_interruption；ChromiumoxidePageLoader 在 consent 页尝试点击同意/写 CONSENT cookie 后回到原始 Maps URL；区域 Google Maps 域名按已跟随重定向接受；新增 StageError::ManualInterventionRequired；新增 pause_job_for_manual_intervention_with_pool 并让 paused 保留 error_summary。
- 结果：导航失败指数退避重试 + consent/区域重定向处理卡已完成：可自动处理 consent/区域重定向，自动处理失败时返回 manual_intervention_required，并可把 running job 暂停且记录 last_cursor/error_summary。
- 验证：cargo test --test m2_stage2_load_page --test m3_job_state_machine 通过；cargo test 全量通过。
- 下一步：按看板继续 M3 验证码检测 → 暂停弹窗 → 用户过验证 → resume。

## 2026-06-12 02:20｜同步新版落地计划和任务看板
- 目标：同步新版落地计划和任务看板
- 动作：读取新版工程设计文档 v1 与开发任务看板 711dc1dfce70828cb0fb8112158cc7ac；对比当前 .context；补齐 task-breakdown 中 M3 BrowserDriver/stealth、M4 前端地图实景、M5 导出任务管理与云端额度客户端、M6 测试验收打包任务；更新 master-plan 阶段说明；更新 design 的 BrowserDriver、实景查看、云端额度边界；记录 ADR-003 与 ADR-004；刷新 current-status 的计划同步说明。
- 结果：项目日志和上下文已对齐新版落地计划/任务看板；当前实现进度保持不变，下一步仍是 M3 验证码检测 → 暂停弹窗 → 用户过验证 → resume。
- 验证：待运行 validate_context.py 校验上下文结构。
- 下一步：运行上下文校验；通过后继续 M3 验证码检测与暂停恢复卡。

## 2026-06-12 02:38｜补齐 M2 阶段5 坐标解析与电话 E.164
- 目标：补齐 M2 阶段5 坐标解析与电话 E.164
- 动作：按 TDD 为 m2_stage5_extract_detail 增加 E.164 字符串电话、避免科学计数法、snapshot 坐标和 Google Maps URL 坐标兜底测试；扩展 BusinessDetailSnapshot/DOM snapshot lat,lng；实现电话文本规整（不做数字转换）和 !3d/!4d、/@lat,lng URL 坐标解析。
- 结果：阶段5 已能输出 phone_raw 原始文本、phone E.164 字符串、lat/lng 坐标；电话全程作为 String 处理，不会进入科学计数法。
- 验证：cargo test --test m2_stage5_extract_detail 先红后绿，6 个测试通过；cargo test 全量通过。
- 下一步：继续补前置缺口：阶段4 单条失败跳过继续，或先确认阶段6 去重口径（Duplicate/Ignore vs Updated）。

## 2026-06-12 02:51｜补齐 M2 阶段4 批量编排单条失败跳过继续
- 目标：补齐阶段4/编排缺口：单条详情打开失败时跳过当前 PlaceRef 并继续下一条。
- 动作：按 TDD 为 m2_stage4_open_detail 增加批量编排测试；新增 OpenDetailBatchReport/SkippedPlace 和 open_detail_batch_with_rate_limit_and_driver；Navigation/Timeout/SelectorMissing/Parse 归为单条可跳过失败，Captcha/ManualIntervention/Storage/Validation/NotImplemented 保持全局阻断。
- 结果：批量打开详情时会记录 opened/skipped，单条 timeout 不再打断后续 PlaceRef；验证码仍会暂停整个任务，不被误归为 skipped。
- 验证：cargo test --test m2_stage4_open_detail 先红后绿，6 个测试通过。
- 下一步：运行全量验证并提交阶段4小结；之后确认阶段6 去重口径（Duplicate/Ignore vs Updated）或继续 M3 验证码检测/暂停/resume。

## 2026-06-12 03:07｜确认并调整 M2 阶段6 Duplicate/Ignore 去重口径
- 目标：确认阶段6 去重口径，必要时从 Updated 改成 Duplicate/Ignore。
- 动作：检查当前 db.rs 与 m2_stage6_save_business，确认原实现为同名同地址第二次保存时更新现有记录；按 TDD 将阶段6测试改为期望 UpsertOutcome::Duplicate 且保留首条 phone/website；修改 upsert_business_with_pool，已存在时直接返回 Duplicate，不再覆盖。
- 结果：阶段6 与新版计划对齐为 Duplicate/Ignore：`UNIQUE(name,address)` 语义下重复商家不新增、不覆盖，后续任务历史可统计新增 vs 已存在。
- 验证：cargo test --test m2_stage6_save_business 先红后绿，3 个测试通过。
- 下一步：运行全量验证并提交阶段6去重口径小结；之后继续 M3 验证码检测 → 暂停弹窗 → 用户过验证 → resume。

## 2026-06-12 03:24｜完成 M3 验证码暂停恢复与断点续抓
- 目标：继续 M3：验证码暂停恢复、断点续抓。
- 动作：按 TDD 新增 m3_captcha_resume；实现 `detect_captcha_challenge`、`place_cursor`、`places_after_last_cursor`；导航分类将 Google sorry 页归因为 `StageError::CaptchaDetected`；新增 `pause_job_for_captcha_with_pool`、`resume_job_with_pool`、`job_last_cursor_with_pool`。
- 结果：验证码 URL/页面文本可测；running job 可因验证码暂停并写入 `captcha_detected: user verification required`；用户手动验证后可 `paused→running`；进程重启后可从 SQLite 读取 `place_index:{n}` 并跳过已完成 PlaceRef。
- 验证：cargo test --test m3_captcha_resume 先红后绿，5 个测试通过；新增 load_page sorry 页定向测试先红后绿。
- 下一步：运行全量验证并提交本小结；之后按看板继续 M3 反自动化指纹（UA / 关闭 AutomationControlled）+ 可选代理，或接前端暂停弹窗/继续按钮。

## 2026-06-12 03:42｜完成 M3 反自动化指纹启动参数
- 目标：完成 P1 反自动化指纹（UA / 关闭 AutomationControlled）+ 可选代理。
- 动作：按 TDD 新增 m3_browser_stealth；为 BrowserLaunchOptions 增加 BrowserStealthOptions；实现 browser_launch_args 并在 ChromiumoxidePageLoader 两处 launch 前注入参数；空 UA/代理配置映射为 StageError::Navigation。
- 结果：默认 stealth=None 不改变现有行为；启用后可传 user-agent、`--disable-blink-features=AutomationControlled` 和 `--proxy-server`；本功能只降低机械指纹，不承诺绕过验证码。
- 验证：cargo test --test m3_browser_stealth 先红后绿，3 个测试通过；cargo test --test m2_stage2_load_page 12 个测试通过。
- 下一步：运行验证并提交本小结；然后继续抽象 BrowserDriver 接口 + 评估 chaser-oxide stealth 替换。

## 2026-06-12 03:55｜完成 M3 BrowserDriver 抽象与 chaser-oxide 评估
- 目标：完成 P1 `抽象 BrowserDriver 接口 + 评估 chaser-oxide stealth 替换`。
- 动作：按 TDD 扩展 m3_browser_stealth，要求 ChromiumoxidePageLoader 实现 BrowserDriver；新增 BrowserDriver 公共 trait，加载入口改依赖 BrowserDriver；RecordingPageLoader 测试驱动补 driver_name；公开检索 chaser-oxide 未找到可靠 crates.io/GitHub 结果，写入 ADR-0005。
- 结果：导航/启动层已有 BrowserDriver 替换边界；chromiumoxide 保持默认实现；结果列表/详情解析仍由现有阶段 traits 隔离；本阶段不引入 chaser-oxide 未知依赖。
- 验证：cargo test --test m3_browser_stealth 先红后绿，4 个测试通过；cargo test --test m2_stage2_load_page 12 个测试通过。
- 下一步：运行全量验证并提交本小结；之后可进入 M4 前端搜索表单、实时进度和暂停/继续 UI。

## 2026-06-12 22:26｜修复 Tauri dev 窗口 localhost 拒绝连接
- 目标：修复 Tauri 窗口打开后显示 `localhost 拒绝连接 / ERR_CONNECTION_REFUSED`。
- 动作：确认 Vite 只监听 `[::1]:1420` 而 WebView 访问 `localhost` 可能走 IPv4；将 Vite server host 固定为 `127.0.0.1`，并将 Tauri devUrl 改为 `http://127.0.0.1:1420`；新增 `npm start` 别名指向 `tauri dev`。
- 结果：`http://127.0.0.1:1420` 返回 200，Tauri dev 不再因 localhost IPv4/IPv6 不一致加载失败。
- 验证：Invoke-WebRequest `http://127.0.0.1:1420` 返回 200；待运行 npm build 和上下文校验后提交。
- 下一步：提交修复后继续 M4 前端界面。

## 2026-06-12 23:18｜完成 M4 第一步搜索表单与任务控制入口
- 目标：完成 M4 第一步：搜索表单（地区 + 关键词 + 配额）+ 开始/暂停/继续。
- 动作：按 TDD 新增前端 taskControls model 测试；把 App 静态表单改为受控表单；开始时构造 SearchInput 并调用 Tauri `validate_search_input`；运行态主按钮切到暂停，暂停态切到继续；新增任务状态摘要区和 `npm test` 前端测试脚本。
- 结果：M4 前端已具备搜索条件输入、配额 1-1000 前置校验、显示浏览器开关、任务状态展示和开始/暂停/继续基础交互；真实采集编排命令仍留到后续 M4 步骤接入。
- 验证：taskControls 测试先因缺少模块红灯，补实现后 `npm test` 通过；`npm run build` 通过；Browser 桌面/移动宽度检查无横向溢出，控制台无应用错误。
- 下一步：继续 M4 后续编排：把开始/暂停/继续接入真实 job 创建、运行、暂停、恢复命令，并显示实时进度/日志。

## 2026-06-13 00:04｜完成 M4 任务编排命令接入
- 目标：把开始/暂停/继续接入真实 job 创建、运行、暂停、恢复命令。
- 动作：按 TDD 新增 m4_job_commands；公开 commands 模块；新增 JobControlState 和 `start_collection_job` / `pause_collection_job` / `resume_collection_job` Tauri commands；命令使用本地 SQLite schema，开始时创建 job 并切 running，暂停时写 paused 与可选 `place_index:{n}` 断点，继续时恢复 running 并返回 last_cursor；前端按钮改为调用这些命令并展示 job_id/断点。
- 结果：M4 搜索表单已从纯前端状态切换升级为真实 job 控制入口；仍未启动完整抓取流水线，也未做结果表格/实时日志。
- 验证：m4_job_commands 先红后绿，3 个测试通过；`npm test` 4 个测试通过；`npm run build` 通过。
- 下一步：继续 M4 实时进度 + 日志面板，或先接最小采集流水线 runner。

## 2026-06-13 00:37｜完成 M4 实时进度与日志面板
- 目标：完成 M4 实时进度 + 日志面板，显示具体 StageError 类型。
- 动作：按 TDD 扩展 m4_job_commands；新增 `get_job_progress` 与 `list_recent_stage_events` Tauri commands；进度从 SQLite jobs 读取 status、target_count、scraped_count、last_cursor、error_summary；日志从 `logs/pipeline.jsonl` 读取并按 job_id 过滤最近 StageEvent；前端 active job 后每 2 秒轮询进度与日志，新增进度条、指标、错误摘要和日志列表。
- 结果：UI 已能展示真实 job 进度与阶段日志，不再只显示笼统“采集中”；当前仍未接完整采集 runner，因此日志需要后续流水线写入 `pipeline.jsonl` 才会增长。
- 验证：m4_job_commands 先红后绿，5 个测试通过；`npm test` 6 个测试通过；`npm run build` 通过。
- 下一步：接最小采集 runner，让阶段日志和 scraped_count 随真实流水线推进，或进入结果表格排序/筛选。

## 2026-06-13 01:06｜完成 M4 最小采集 runner
- 目标：接最小采集 runner，让进度和日志随着流水线推进。
- 动作：按 TDD 新增 m4_collection_runner；新增 `pipeline::runner` 与 `CollectionPipeline` 可注入边界；runner 按 build_search_url → load_page → scroll_results → open_detail → extract_detail → save_business 推进，每个阶段写 StageEvent；成功保存后更新 scraped_count 与 last_cursor；阶段失败时写 error 日志并把 job 切 failed + error_summary；Tauri `start_collection_job` 创建 running job 后后台启动 runner。
- 结果：第 25 行进度/日志面板已有真实事件来源；当前生产 runner 先接现有高层阶段，后续仍需把持久 Browser/Page driver 接到 scroll/open/extract，避免在未连接 DOM driver 的阶段停在 NotImplemented。
- 验证：m4_collection_runner 先红后绿，2 个测试通过；m4_job_commands 5 个测试通过；`npm test` 6 个测试通过；`npm run build` 通过。
- 下一步：补持久浏览器会话，把 load → scroll → open → extract 接在同一个 page 上，或先做结果表格排序/筛选。

## 2026-06-13 01:31｜完成 M4 持久浏览器会话
- 目标：先补持久浏览器会话，让真实采集流水线不再每阶段重新打开浏览器。
- 动作：按 TDD 扩展 m4_collection_runner；新增 `PersistentCollectionPipeline` 与 `ChromiumoxideMapsSession`；生产 `run_collection_job` 改为创建一次 chromiumoxide Browser/Page，随后用同一个 page 执行滚动结果、打开详情、解析详情和保存；session 打开阶段沿用 consent 自动处理、区域重定向识别/跟随、CDP 诊断日志。
- 结果：最小采集 runner 已从“分段高层调用”升级为持久浏览器会话；`load_page → scroll_results → open_detail → extract_detail` 共用同一个浏览器 session，后续结果表格可以直接消费 SQLite businesses 数据。
- 验证：cargo test --test m4_collection_runner 3 个测试通过；cargo test --test m2_stage2_load_page 12 个测试通过。
- 下一步：做 M4 结果表格（排序/筛选），读取真实 businesses 并按任务展示。

## 2026-06-13 01:54｜完成 M4 结果表格排序/筛选
- 目标：完成结果表格（排序/筛选），展示当前任务采集到的真实商家数据。
- 动作：按 TDD 扩展 m4_job_commands 与 taskControls；新增 `list_business_results` Tauri command，按 job_id 读取 SQLite businesses，支持名称/电话/地址/采集时间白名单排序和名称/电话/地址/网站过滤；前端结果面板新增筛选输入、可排序表头、官网/来源链接和空/加载状态，并在任务轮询时刷新结果。
- 结果：M4 右侧结果面板已从占位文案升级为真实数据表；电话字段仍按字符串展示，不做数字转换，避免科学计数法。
- 验证：cargo test --test m4_job_commands 7 个测试通过；npm test 8 个测试通过；npm run build 通过；Browser 检查桌面/手机视口无横向溢出且控制台无 error/warning。
- 下一步：继续把结果表与 Leaflet/OSM 标记联动，或补 Excel/CSV 导出。

## 2026-06-13 19:48｜完成 M4 Leaflet 地图与表格联动
- 目标：完成 Leaflet + OSM 地图标记点 + 表格联动高亮。
- 动作：按 TDD 为前端结果模型新增坐标过滤、默认选中与表格定位 helper；安装 `leaflet`、`react-leaflet` 和类型依赖；将左侧地图占位替换为 OSM 底图、自定义商家 marker、地图状态条；表格行与 marker 共享选中状态，点击任一侧会高亮，marker 点击会把对应表格行滚动到可见区域并定位地图；同步 current-status 与 task-breakdown。
- 结果：M4 地图卡已完成；无坐标/无效坐标商家会被过滤，不影响表格；OSM marker 与结果表格已能双向联动。
- 验证：新增 taskControls 测试先红后绿；`npm test` 11 个测试通过；`npm run build` 通过；Browser 桌面和 390px 移动视口均确认 Leaflet 容器与 OSM tiles 加载，控制台无 error/warning，无横向溢出。
- 下一步：按看板继续 M4 街景/实景查看，或进入 M5 CSV/Excel 导出。

## 2026-06-13 19:56｜完成 M4 街景/实景查看
- 目标：完成街景/实景查看（Google 街景 Embed + getPanorama 探测，Mapillary 兜底）。
- 动作：按 TDD 为街景目标、Google API key 选择、Street View Embed URL 和 Mapillary fallback URL 增加 helper 测试；新增实景面板，选中有坐标商家后先用 Google Maps JS `StreetViewService.getPanorama()` 探测，成功后渲染 Street View Embed；缺 key、无街景或脚本失败时展示明确状态和 Mapillary 附近影像入口；补 Vite env 类型声明。
- 结果：第 26 行已完成为可选增强能力；Google Embed 配置缺失不会影响采集、表格或地图主流程；Mapillary 作为外部兜底路径保留。
- 验证：新增 taskControls 测试先红后绿；`npm test` 14 个测试通过；`npm run build` 通过。
- 下一步：按看板进入 M5 CSV 导出，或继续补 Excel 导出与任务历史。

## 2026-06-13 20:02｜补街景配置检查脚本
- 目标：在进入下一步前补一个可独立运行的街景配置检查脚本。
- 动作：按 TDD 新增 `scripts/street-view-check.test.mjs`；新增 `scripts/street-view-check.mjs`，支持 `--lat`、`--lng`、`--name`、`--json` 参数，读取 `VITE_GOOGLE_MAPS_EMBED_API_KEY` 或 `VITE_GOOGLE_MAPS_API_KEY`，输出 Google Street View Embed URL 和 Mapillary fallback URL；新增 npm script `check:street-view`。
- 结果：开发者可不启动前端即可确认街景 key 配置和兜底链接；未配置 Google key 时脚本正常输出缺配置状态，不阻塞主流程。
- 验证：脚本测试先红后绿；`npm run check:street-view` 可输出巴塞罗那样例坐标的 Mapillary 兜底链接。
- 下一步：开始 M5 CSV 导出。

## 2026-06-13 20:12｜完成 M5 CSV 导出
- 目标：完成 CSV 导出（UTF-8 带 BOM）。
- 动作：按 TDD 为 m4_job_commands 增加 CSV 导出测试，覆盖 UTF-8 BOM、固定表头、筛选范围和 CSV 转义；新增 `export_business_results_csv` Tauri command，按 job_id 和当前筛选导出到本地 exports 目录；前端结果面板新增 `导出 CSV` 按钮，导出成功后显示路径。
- 结果：当前任务结果可导出为 Excel 友好的 CSV；中文/西班牙文内容使用 UTF-8 BOM，空字段保留空列，逗号和引号正确转义。
- 验证：`cargo test --manifest-path .\src-tauri\Cargo.toml --test m4_job_commands` 8 个测试通过；`npm test` 前端 15 个测试与脚本 4 个测试通过；`npm run build` 通过。
- 下一步：继续 M5 任务历史列表 + 去重统计，或 Excel 导出。

## 2026-06-13 20:23｜完成 M5 任务历史与去重统计
- 目标：完成任务历史列表 + 去重统计（新增 vs 已存在）。
- 动作：按 TDD 为 m4_job_commands 增加任务历史统计测试；新增 `list_job_history` Tauri command，返回最近任务状态、目标数、已处理数、新增数、已存在数、游标和错误摘要；前端侧栏新增任务历史面板，展示新增/已存在/已处理统计，并提供 `查看` 入口切换到历史任务详情。
- 结果：用户可在界面查看最近任务和每个任务的处理统计；统计口径为 `新增 = businesses.job_id 当前任务数量`，`未新增 = max(scraped_count - 新增, 0)`，避免把空电话/释放等处理结果误标为“已存在”。
- 验证：`cargo test --manifest-path .\src-tauri\Cargo.toml --test m4_job_commands` 9 个测试通过；`npm test` 前端 16 个测试与脚本 4 个测试通过；`npm run build` 通过。
- 下一步：继续 M5 Excel 导出，或云端授权/额度客户端集成。

## 2026-06-13 20:40｜完成 M5 Excel 导出
- 目标：完成 Excel 导出（.xlsx 表头+自动列宽）+ 按任务/全部/筛选导出。
- 动作：按 TDD 为 `m4_job_commands` 增加 xlsx 导出测试，覆盖当前筛选、当前任务、全部结果三种范围；新增 `export_business_results_xlsx` Tauri command，使用 `rust_xlsxwriter` 生成工作簿；前端结果面板新增 `Excel 任务`、`Excel 筛选`、`Excel 全部` 三个入口并显示导出结果。
- 结果：用户可导出真实 `.xlsx` 文件；表头完整、首行冻结，列宽按内容自动估算，数值坐标保留小数格式；任务导出、筛选导出、全部导出使用不同文件名避免误覆盖。
- 验证：`cargo test --manifest-path .\src-tauri\Cargo.toml --test m4_job_commands xlsx_export` 通过；`npm test` 前端 17 个测试与脚本 4 个测试通过；`npm run build` 通过。
- 下一步：继续 M5 云端授权 / 额度客户端集成，或进入后续导出/测试验收任务。

## 2026-06-13 21:10｜完成 M5 云端授权与额度客户端
- 目标：完成云端授权 / 额度客户端集成：采集前校验并预占 → 成功落库确认扣除 → 失败/空电话释放。
- 动作：按 TDD 新增启动层 quota 失败测试和 runner 额度决策测试；新增 `quota` 模块、`CloudQuotaClient` HTTP 契约、`StageError::CloudQuota`；`start_collection_job` 改为先预占再创建/启动 job；runner 对每条结果按 `Inserted + 有电话` 确认扣除，对重复、空电话和阶段失败释放预占；前端补云端额度错误文案和额度阶段中文日志名。
- 结果：离线或缺少 `BIZFINDER_QUOTA_ENDPOINT` / `BIZFINDER_AUTH_TOKEN` 时不可开始新任务；本地只保存采集结果和进度，不做云端账本；扣费由云端 reservation/confirm/release 接口决定。
- 验证：新增 Rust 目标测试先红后绿；`npm test` 前端 19 个测试与脚本 4 个测试通过。
- 下一步：进入 M6 测试验收 + 打包，或补后端真实环境联调说明。

## 2026-06-13 21:42｜完成 M5.5 任务编排闭环
- 目标：在进入 M6 前修复 M1-M5 模块串联风险，确保暂停/继续、断点续抓和额度释放不是孤立模块。
- 动作：按审计结论补 TDD 测试；job 表持久化 `quota_reservation_id` / `quota_reserved_count`；新增 `quota_decisions` 表记录 confirm pending；resume 命令从 job 重建 `SearchInput` 和 reservation 并重新 spawn runner；runner 使用 `places_after_last_cursor` 跳过已处理结果，循环前检查 paused 状态；任务级失败、滚动失败、少于预占数量和单条失败释放未结算额度；预占后本地启动失败会尽力释放整笔 reservation。
- 结果：暂停会让 runner 在下一条前干净退出且不标 done；继续会真正重启 runner 并沿用原 reservation；confirm 失败不会静默丢失，会留下 pending 补偿记录；额度预占挂住风险收敛。
- 验证：新增 runner/command 编排测试先红后绿；`cargo test --manifest-path .\src-tauri\Cargo.toml` 全套通过；`npm test` 前端 19 个测试与脚本 4 个测试通过。
- 下一步：进入 M6 测试验收 + 打包。

## 2026-06-14 19:38｜进入 M6 测试验收与打包
- 目标：进入 M6 测试验收与打包
- 动作：推送 M1-M5.5 本地提交后读取 .context，确认 M6 阶段任务和首卡边界，创建 M6 执行计划，并将 current-status 切换到 M6。
- 结果：M6 入口已明确：先补离线 parser/mock 集成测试，再做失败注入、边界、真实巴塞罗那验收和打包。
- 验证：git push origin main 已成功；已读取 master-plan/current-status/task-breakdown/design/work-log；M6 计划已写入 docs/superpowers/plans/2026-06-14-m6-testing-packaging.md。
- 下一步：执行 M6 首卡：单元测试 + mock 页面集成测试。

## 2026-06-14 19:56｜完成 M6 边界测试与断点续抓验证
- 目标：完成 M6 边界测试与断点续抓验证
- 动作：在隔离 worktree 中按 TDD 新增 runner 启动环境可注入边界，覆盖超长路径和零可用磁盘；新增空白电话额度释放与 SQLite NULL 验证；补跨任务无地址重复去重；用两次 runner 调用模拟进程重启并验证 last_cursor 续抓。
- 结果：超长路径和磁盘不足会在浏览器启动前返回 navigation；空白电话不扣额度且不再以空白字符串落库；重复商家不跨任务重复插入；重启后只处理游标之后的条目。
- 验证：新测试先因缺少可注入启动边界、空白电话原样落库而红灯；修复后 `cargo fmt --check`、Rust 全量 `cargo test`、`.context` 校验和 `git diff --check` 均通过；真实 Google ignored smoke 未运行。
- 下一步：提交 M6 边界测试分支，再进入失败注入或 mock HTML 集成覆盖。

## 2026-06-14 20:14｜完成 M6 断网、代理失效、验证码和选择器失效注入测试
- 目标：完成 M6 断网、代理失效、验证码和选择器失效注入测试
- 动作：按离线故障矩阵扩展 PageLoader 与 CollectionPipeline fake；新增断网和坏代理重试分类测试；新增 runner 导航失败、验证码暂停、选择器失效的状态、日志和额度释放断言；用 RED 证实验证码被统一标 failed，并增加 captcha-aware 错误收口。
- 结果：断网与坏代理保持 navigation 并在重试耗尽后失败；验证码任务改为 paused 且保留 last_cursor；选择器失效保持 selector_missing/failed；所有场景记录 JSONL 错误并释放未处理额度。
- 验证：验证码测试先得到 failed 而红灯，最小修复后目标测试通过；cargo fmt --check、Rust 全量 cargo test 和 git diff --check 通过，真实 Google ignored smoke 未运行。
- 下一步：完成 context 校验与提交，然后继续 M6 mock HTML 集成测试或真实巴塞罗那场景验收。

## 2026-06-14 21:36｜完成 M6 单元测试与 mock 页面集成测试
- 目标：完成单元测试（字段解析/URL 构造/电话规整/去重）+ 集成测试（mock 页面）。
- 动作：按子代理分任务补齐字段、电话、坐标边界；新增 `dom_query` 静态 Google Maps 详情页 fixture，复用生产 CSS selector 和 `extract_detail_with_driver` 归一化路径；扩展 runner 单条可跳过失败继续处理下一条，并通过复审收窄 Navigation 可跳过条件；最终审阅后补齐 SelectorMissing、Parse、结果项缺失 Navigation 的 runner 级继续处理测试。
- 结果：URL 构造、字段解析、电话规整、去重、mock 页面解析、单条 Timeout/SelectorMissing/Parse/结果项缺失 Navigation 失败继续、致命浏览器 Navigation 失败保持终止均已有离线覆盖。
- 验证：`cargo fmt --manifest-path .\src-tauri\Cargo.toml --check` 通过；`cargo test --manifest-path .\src-tauri\Cargo.toml -j 1` 使用临时 `CARGO_TARGET_DIR` 全量通过；`python C:\Users\m1591\.codex\skills\project-context-os\scripts\validate_context.py --project-root .` 通过；`git diff --check` 通过；真实 Google smoke 仍为 ignored 未运行。
- 下一步：执行 M6 真实巴塞罗那「球衣店」场景端到端验收，先跑 ignored headless smoke，再按结果决定是否进入可见模式确认。

## 2026-06-14 22:08｜完成 M6 真实巴塞罗那「球衣店」端到端验收
- 目标：验证真实 Google Maps 场景下能抓取巴塞罗那球衣/足球用品店详情。
- 动作：先运行原 ignored smoke，发现 `Barcelona + camisetas de futbol` 第一结果漂到洛杉矶 `Sports`；随后将 smoke 首组查询收紧为 `Barcelona Spain + tienda camisetas futbol`，并增加巴塞罗那坐标范围断言，避免非目标城市被误判通过。
- 结果：headless 与 visible 单样本均抓到 `Futbol Emotion Barcelona Diagonal Mar`，详情 URL 可提取，坐标 `41.4096335,2.2156867` 落在巴塞罗那范围内；未遇到验证码或网络阻断。
- 验证：`cargo fmt --manifest-path .\src-tauri\Cargo.toml --check` 通过；`BIZFINDER_GOOGLE_SMOKE_COUNT=1 cargo test --manifest-path .\src-tauri\Cargo.toml --test m2_google_smoke -- --ignored --nocapture` 通过；`BIZFINDER_GOOGLE_SMOKE_COUNT=1 BIZFINDER_GOOGLE_SMOKE_VISIBLE=1 cargo test --manifest-path .\src-tauri\Cargo.toml --test m2_google_smoke -- --ignored --nocapture` 通过。
- 下一步：执行 M6 打包与 GDPR/Google Maps ToS 合规风险确认。

## 2026-06-14 23:38｜修复真实采集只保存第一条
- 目标：修复用户可见模式实测中采集 200 条却只落库 1 条、浏览器随后退出的问题。
- 动作：读取 SQLite job/businesses/quota_decisions 与 `pipeline.jsonl`，确认 runner 已预占并释放 200 个名额，但第 1-11 条均在 `open_detail` 报 `selector missing: [role='feed']`；将 Chrome detail driver 改为优先按 `PlaceRef.detail_url` 直接导航详情页，缺 URL 时才回退旧的 feed 点击。
- 结果：打开第 0 条详情后不再依赖当前 DOM 里仍有结果 feed，后续结果可按已缓存 URL 独立打开；用户侧 debug app 已重新启动供复测。
- 验证：`cargo fmt --manifest-path .\src-tauri\Cargo.toml --check` 通过；`cargo test --manifest-path .\src-tauri\Cargo.toml direct_detail_url` 通过；`cargo test --manifest-path .\src-tauri\Cargo.toml --test m2_stage4_open_detail` 6 个测试通过；`cargo test --manifest-path .\src-tauri\Cargo.toml --test m4_collection_runner` 19 个测试通过。
- 下一步：用户复测真实采集；若仍少量失败，优先看 `open_detail`/`extract_detail` 聚合错误，而不是只看 `scraped_count`。

## 2026-06-14 23:52｜修复滚动前结果列表未就绪失败
- 目标：修复用户复测 job #2/#3 在 `scroll_results` 阶段 0 条失败的问题。
- 动作：读取 SQLite 与 `pipeline.jsonl`，确认失败点已从 `open_detail` 前移到 `scroll_results`，错误为 `selector missing: [role='feed']`；在持久浏览器会话导航 ready 后增加 `[role='feed']` 条件等待，并保留验证码检测。
- 结果：导航到 Maps 搜索页后不再立即滚动，而是等真实结果列表 DOM 出现；已用临时 target 编译并启动修复版 BizFinder 供用户复测。
- 验证：`cargo fmt --manifest-path .\src-tauri\Cargo.toml --check` 通过；`cargo test --manifest-path .\src-tauri\Cargo.toml --test m2_stage2_load_page` 14 个测试通过；`cargo test --manifest-path .\src-tauri\Cargo.toml --test m4_collection_runner` 19 个测试通过。
- 下一步：用户复测真实采集，重点观察是否进入 `open_detail`/`extract_detail` 阶段并逐步增加落库数。
