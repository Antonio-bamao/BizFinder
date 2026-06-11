# 当前状态

- 当前阶段：M3 稳定性
- 已完成：看板 M1 已补齐；M2 已完成 `StageError + Business 核心契约`、`selectors.rs 适配层集中 DOM 选择器`、`阶段1：构造检索 URL + 输入校验`、`阶段2：加载页面（chromiumoxide 启动 + 导航）`、`阶段3：结果列表滚动到底`、`阶段4：点击单个结果，等待详情面板（含批量编排中单条失败跳过继续）`、`阶段5：提取详情字段（含电话 E.164 字符串规整、phone_raw 保留、lat/lng 坐标解析）`、`阶段6：输出/保存单条 Business（Duplicate/Ignore 去重口径）`、`可见模式开关（headless:false 显示浏览器窗口）`、`CDP 订阅浏览器 console / page error 写入日志` 十张卡；1-3 条真实 Google 页面小烟测已跑通；M3 已完成 `任务状态机 pending→running→paused/done/failed`、`限速 + 随机延迟（点击/翻页 2-6 秒随机）`、`导航失败指数退避重试 + consent/区域重定向处理`、`验证码检测 → 暂停 → 用户手动验证后 resume`、`断点续抓（last_cursor 恢复）`、`反自动化指纹（UA / 关闭 AutomationControlled）+ 可选代理` 启动参数。
- 计划同步：已按新版《Google 地图采集工具 · 工程设计文档 (v1)》和开发任务看板 `711dc1dfce70828cb0fb8112158cc7ac` 更新 `.context`；新增后续任务包括 `抽象 BrowserDriver 接口 + 评估 chaser-oxide stealth 替换`、`街景/实景查看`、`云端授权 / 额度客户端集成`、M4/M5/M6 前端导出测试打包任务；ADR-003/ADR-004 已记录。
- 进行中：无。
- 下一步：继续 M3 `抽象 BrowserDriver 接口 + 评估 chaser-oxide stealth 替换`，或先接前端暂停弹窗/继续按钮。
- 阻塞项：无。
- 当前活跃日志分片：work-log.md
