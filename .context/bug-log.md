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
