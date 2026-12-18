## v0.3.2

### 个人助理的上下文与天气

- 下次提问时自动整理上下文。未压缩的普通问答累计 8 轮后保留最近 4 轮，跨当地日期或检测到天气城市变化时提前整理。
- 删除按关键词把已压缩的旧问答重新插入当前提问的逻辑。长期摘要以用户原话为依据，过滤临时天气和位置。原始聊天记录与手动保存的记忆保留。
- 询问当天跑步条件时优先采用本轮指定地点和最新天气，区分实时定位、手动城市与上次定位。
- 记忆页显示当前对话分支实际已整理的轮数。

### 从 v0.3.1 更新

备份资料库，保留现有 Compose 配置和数据卷。使用固定版本时将镜像改为 `ghcr.io/mjason/onehealth:v0.3.2`，执行 `docker compose pull` 和 `docker compose up -d`。下次向助理提问时会自动整理旧摘要，可能额外调用一次 DeepSeek。无需清空对话或重新安装快捷指令。

### 安装

OneHealth Web 自托管个人健康资料库，支持 Apple 健康导入、快捷指令配对、高驰同步、训练分析、MCP 和可选 DeepSeek 助理。

在线部署可使用 [GitHub Packages](https://github.com/mjason/onehealth/pkgs/container/onehealth) 的多架构镜像和仓库的 [compose.yaml](https://raw.githubusercontent.com/mjason/onehealth/main/compose.yaml)。

```sh
docker pull ghcr.io/mjason/onehealth:v0.3.2
```

离线部署请下载对应平台的 Docker 镜像和 compose.yaml。Intel / AMD 选 amd64，Apple Silicon 和 ARM 服务器选 arm64。可使用 SHA256SUMS 校验。

```sh
docker load -i onehealth-linux-amd64.tar.gz
docker compose up -d
```

打开 http://127.0.0.1:8731 。默认仅发布到本机，未设置 OH_WEB_TOKEN 时不要求登录，请勿公开服务。可在运行环境中设置 DEEPSEEK_API_KEY，留空即可关闭助理。详见 [部署说明](https://github.com/mjason/onehealth#docker)。
