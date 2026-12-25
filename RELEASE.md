## v0.5.0

### 自适应 AI 教练、NSCA-CSCS 指南库与个人档案表

- **个人健康与训练档案表（`/assistant/profile` + `coach_profile` 工具）**：按 ACSM 健康筛查与 NSCA-CSCS 周期评估标准持久化存储基础档案、**弹性本周刺激配额预算（不绑死星期几）**、**每日五维动态定课确认记录**、伤病疼痛交通灯跟踪、NSCA 基准测试与教练日志；跨天压缩不丢失，完成打卡自动推进对应周配额（支持对称回退与重置新一周）。
- **内置 8 份 NSCA-CSCS & ACSM 专业指南库**：编译期嵌入并在 `code_eval` 沙箱通过 `guides/*.md` 与 `./guides.js`（`readGuide` / `searchGuides` / `exerciseDemos`）按需查阅，覆盖生物能学、耐力极化周期、抗阻 7 步设计与 2-for-2 法则、动作技术与 RAMP/PNF、测试顺序与评估、负荷恢复与热病警示、伤病复训与转介边界、定量运动营养与水合。
- **实时 YouTube 动作示范搜索（`youtube_search` + `/api/youtube` + `/api/exercises`）**：支持单次批量并发检索最多 6 个动作的真实 YouTube 教学视频（带 24h 缓存与英文生物力学词库映射，无需 API Key），档案页同步提供动作示范胶囊直达。
- **沉淀代码模块高命中复用**：每轮上下文自动注入紧凑模块目录与 `oxc` 提取的导出函数签名，重构 Prompt 与工具说明，单轮工具上限扩至 6 次，`coros=today` 支持附带执行模块计算并返回 `codeResult`。

### 从 v0.4.0 更新

备份资料库，保留 Compose 配置和数据卷。固定镜像版本时改用 `ghcr.io/mjason/onehealth:v0.5.0`，执行 `docker compose pull` 和 `docker compose up -d`。原有健康记录、对话历史与已沉淀代码模块无缝保留。

### 安装

OneHealth Web 自托管个人健康资料库，支持 Apple 健康导入、OneHealth Bridge、快捷指令配对、高驰同步、训练分析、MCP 和可选 DeepSeek 自适应教练助理。

在线部署可使用 [GitHub Packages](https://github.com/mjason/onehealth/pkgs/container/onehealth) 的多架构镜像和仓库的 [compose.yaml](https://raw.githubusercontent.com/mjason/onehealth/main/compose.yaml)。

```sh
docker pull ghcr.io/mjason/onehealth:v0.5.0
```

离线部署请下载对应平台的 Docker 镜像和 compose.yaml。Intel / AMD 选 amd64，Apple Silicon 和 ARM 服务器选 arm64。可使用 SHA256SUMS 校验。

```sh
docker load -i onehealth-linux-amd64.tar.gz
docker compose up -d
```

打开 http://127.0.0.1:8731 。默认仅发布到本机，未设置 OH_WEB_TOKEN 时不要求登录，请勿公开服务。可在运行环境中设置 DEEPSEEK_API_KEY，留空即可关闭助理。详见 [部署说明](https://github.com/mjason/onehealth#docker)。
