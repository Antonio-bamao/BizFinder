# 当前状态

- 当前阶段：M6 测试验收与打包
- 已完成：看板 M1 已补齐；M2 已完成 `StageError + Business 核心契约`、`selectors.rs 适配层集中 DOM 选择器`、`阶段1：构造检索 URL + 输入校验`、`阶段2：加载页面（chromiumoxide 启动 + 导航）`、`阶段3：结果列表滚动到底`、`阶段4：点击单个结果，等待详情面板（含批量编排中单条失败跳过继续）`、`阶段5：提取详情字段（含电话 E.164 字符串规整、phone_raw 保留、lat/lng 坐标解析）`、`阶段6：输出/保存单条 Business（Duplicate/Ignore 去重口径）`、`可见模式开关（headless:false 显示浏览器窗口）`、`CDP 订阅浏览器 console / page error 写入日志` 十张卡；1-3 条真实 Google 页面小烟测已跑通；M3 已完成 `任务状态机 pending→running→paused/done/failed`、`限速 + 随机延迟（点击/翻页 2-6 秒随机）`、`导航失败指数退避重试 + consent/区域重定向处理`、`验证码检测 → 暂停 → 用户手动验证后 resume`、`断点续抓（last_cursor 恢复）`、`反自动化指纹（UA / 关闭 AutomationControlled）+ 可选代理` 启动参数；M4 已完成 `搜索表单 + 开始/暂停/继续`、`实时进度 + 日志面板`、`最小采集 runner + 持久浏览器会话`、`结果表格（排序/筛选）`、`Leaflet + OSM 地图标记点 + 表格联动高亮`、`街景/实景查看（Google 街景 Embed + getPanorama 探测，Mapillary 兜底）`；M5 已完成 `CSV 导出（UTF-8 带 BOM）`、`任务历史列表 + 去重统计（新增 vs 已存在）`、`Excel 导出（.xlsx 表头+自动列宽）+ 按任务/全部/筛选导出`、`云端授权 / 额度客户端集成`；M5.5 已完成 `任务编排闭环（暂停/继续/断点续抓/额度释放补偿）`。
- 计划同步：已按新版《Google 地图采集工具 · 工程设计文档 (v1)》和开发任务看板 `711dc1dfce70828cb0fb8112158cc7ac` 更新 `.context`；新增后续任务包括 `抽象 BrowserDriver 接口 + 评估 chaser-oxide stealth 替换`、`街景/实景查看`、`云端授权 / 额度客户端集成`、M4/M5/M6 前端导出测试打包任务；ADR-003/ADR-004 已记录。
- 进行中：M6 首卡 `单元测试（字段解析/URL构造/电话规整/去重）+ 集成测试（mock 页面）`，先补离线 parser/mock 集成覆盖，不依赖真实 Google 网络。
- 下一步：按 `docs/superpowers/plans/2026-06-14-m6-testing-packaging.md` 执行 M6 Task 2，先写字段解析/坐标/电话规整的失败测试，再最小实现。
- 阻塞项：无。
- 当前活跃日志分片：work-log.md
