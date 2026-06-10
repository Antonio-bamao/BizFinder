# 任务拆解

## 里程碑 1：Walking Skeleton

### 任务卡：初始化独立客户端仓库

- 目标：把设计文档和看板 M1 转成可继续开发的独立 git 仓库骨架，先锁定上下文、技术栈、目录结构、核心契约、日志和启动环境边界。
- 输入：Google 地图采集工具工程设计文档 v1；项目根目录 `H:\项目\BizFinder`。
- 输出：`.context` 工程记忆、README、Tauri/React/Rust 初始文件、SQLite migration、领域模型、选择器适配层占位、结构化阶段日志、短路径目录规划和启动环境检查。
- DoD（可自检的完成定义）：`validate_context.py` 通过；Rust 测试通过；前端 build 通过；首个提交记录初始化结果；后续可从 M2 继续实现真实流水线。
- 明确不做：不连接真实 Google Maps、不实现完整云端额度接口、不生成安装包。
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
