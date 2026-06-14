# Bug / 工程异常记录

> 所有会影响推进、质量、节奏或判断的异常都要记录，包括代码、环境、依赖、测试、打包和设计误判。

## 真实 Google smoke 暴露 handler 与详情等待问题
- 现象：真实 Google smoke 首次在 new_page 返回 oneshot canceled；修复后又提取到 Results/結果 这种搜索页标题而不是真实商家名。
- 触发条件：运行 m2_google_smoke ignored 测试访问 Google Maps Barcelona/camisetas de futbol。
- 影响：如果不修复，真实浏览器会因为新版 Chrome CDP 未识别事件导致控制通道提前结束；阶段4/5 会误判搜索结果页为详情页，产出假 Business。
- 根因：chromiumoxide handler 对单条无法反序列化的 CDP 消息返回 Err，原代码遇 Err 就 break；详情等待只判断 [role=main] h1 存在，Google 搜索页本身也有通用 h1。
- 解决方案：handler 遇到事件解析错误改为 warn 后继续轮询；结果列表只保留 /maps/place/ 链接；详情等待要求非通用 h1 且 URL 为 /maps/place/ 或存在详情动作按钮。
- 预防措施：保留 ignored 真实 Google smoke 测试，断言商家名不能是 Results/結果/搜索结果，并定期用可见模式验证 DOM 变化。
- 状态：resolved

## 空白电话被原样写入 SQLite
- 现象：额度决策会把仅含空白的电话视为空电话并释放额度，但 businesses.phone 仍保存空白字符串。
- 触发条件：M6 边界测试让 fake pipeline 返回 phone=Some(空白字符串)，随后查询 SQLite。
- 影响：导出和结果表可能把无效空白电话当作有值字段，数据语义与额度判定不一致。
- 根因：runner 在额度判断时 trim 电话，但 db::insert_business 直接绑定原始 Business.phone，存储边界缺少同样的空值归一化。
- 解决方案：在 insert_business 中对 phone trim，并把空字符串转换为 NULL 后再绑定 SQLite。
- 预防措施：保留 collection_runner_normalizes_whitespace_phone_to_null_and_releases_quota 回归测试，要求存储和额度判定对空电话保持一致。
- 状态：resolved

## 验证码错误被 runner 统一标记为 failed
- 现象：CollectionPipeline 在 load_page 返回 CaptchaDetected 后，runner 返回正确错误但 jobs.status 被写成 failed。
- 触发条件：M6 故障注入测试从 load_page 注入 StageError::CaptchaDetected，并预置 last_cursor 后检查持久化状态。
- 影响：用户无法从暂停态执行人工验证后继续，已有断点游标虽然保留但任务语义错误。
- 根因：五个 public runner 包装器对任何 Err 都直接调用 fail_collection_job，没有复用已存在的 pause_job_for_captcha_with_pool 契约。
- 解决方案：新增集中 finalize_collection_job_error；CaptchaDetected 调用 pause_job_for_captcha_with_pool 并保留游标，其他错误继续调用 fail_collection_job。
- 预防措施：保留 collection_runner_pauses_on_captcha_and_preserves_cursor 回归测试，并要求新增 runner 入口统一经过验证码感知的错误收口。
- 状态：resolved

## snapshot 直传越界坐标未校验
- 现象：extract_detail_with_driver 对 driver 直接返回的 lat/lng 直接写入 Business，只有 URL fallback 坐标会经过范围校验。
- 触发条件：M6 parser 边界测试让 BusinessDetailSnapshot 返回 lat=120/lng=200。
- 影响：真实浏览器 DOM 提取如果产生越界坐标，结果表和地图可能保存不可用坐标。
- 根因：坐标校验只挂在 parse_coordinates_from_maps_url 后，snapshot.lat.zip(snapshot.lng) 路径绕过 valid_coordinate。
- 解决方案：对 snapshot 坐标先执行 valid_coordinate；无效时回退解析 source_url，source_url 也无效则保持 None。
- 预防措施：保留 snapshot 越界、URL 越界以及 snapshot 越界但 URL 有效回退三组回归测试。
- 状态：resolved

## 可跳过 Navigation 分类过宽会吞浏览器级故障
- 现象：runner 对 per-place Navigation 一律 continue，cdp disconnected 这类浏览器/会话级错误会被吞掉并可能把任务标记为 done。
- 触发条件：Task 3 质量审查后新增 cdp disconnected 注入测试。
- 影响：真实采集时浏览器连接断开可能静默丢失结果，日志有错误但任务状态误导用户。
- 根因：复用了 detail 层批量打开的宽泛 skippable 分类，把所有 Navigation 都当作单条结果可跳过错误。
- 解决方案：收窄 Navigation 可跳过条件，仅允许明确的 `result item at index ... was not found`，Timeout/SelectorMissing/Parse 保持可跳过，其他 Navigation 继续失败任务。
- 预防措施：保留 collection_runner_keeps_browser_navigation_failure_fatal 回归测试，并在 runner 审查中区分 per-place DOM 缺失与浏览器/session 级故障。
- 状态：resolved

## 真实采集只落库第一条后任务完成
- 现象：用户可见模式采集 200 条时，任务显示 done，但 `scraped_count=1`、`last_cursor=place_index:0`；浏览器随后关闭。
- 触发条件：真实 Google Maps 采集 `西班牙 Barcelona Barcelona / Camiseta de fútbol`，打开第 0 条详情后继续处理后续结果。
- 影响：结果表和地图只显示第一家商家；后续结果因 `open_detail` 找不到 `[role='feed']` 被当作单条可跳过失败，用户误以为浏览器采集一个就退出。
- 根因：`ChromiumoxideDetailPanelDriver::click_result` 已有 `PlaceRef.detail_url`，但仍每次从当前 DOM 查找结果列表 feed 并按 index 点击；进入第一条详情后 Google Maps 移除/隐藏 feed，后续 index 全部无法点击。
- 解决方案：Chrome detail driver 优先对有效 http(s) `PlaceRef.detail_url` 执行 `page.goto`，仅在 detail_url 缺失时回退旧的 feed 点击路径。
- 预防措施：新增 `direct_detail_url` 单测；真实验收时关注 `open_detail` 的 selector_missing 聚集错误和 `scraped_count`/`last_cursor` 是否明显不匹配。
- 状态：resolved

## 真实采集进入滚动前结果列表未就绪
- 现象：用户复测 job #2/#3 时，任务在 `scroll_results` 阶段直接失败，`scraped_count=0`，错误为 `selector missing: [role='feed']`。
- 触发条件：真实 Google Maps 可见模式启动后，URL 已进入 Maps 搜索页，但 React 结果列表尚未渲染完成。
- 影响：任务尚未进入详情点击阶段就失败，并释放所有预占额度；UI 显示 0% 失败。
- 根因：持久会话 `navigate_session_page` 只判断导航 outcome 为 Maps ready，没有等待结果列表 feed 实际出现在 DOM 中。
- 解决方案：在 `navigate_session_page` ready 后增加条件等待，最多等待 `navigation_timeout_secs` 秒直到 `[role='feed']` 出现；等待期间继续检测验证码。
- 预防措施：真实可见模式验收时将 `scroll_results` 的首个 selector_missing 作为页面未就绪问题优先排查，不再归因到详情点击。
- 状态：resolved
