## v0.3.1

### iPhone 智能同步

- 指令在连接、读取和提交前检查锁屏状态。检测到锁屏就停止本次运行，保留上次成功保存的进度。
- 日常检查成功后，服务器在两小时内跳过重复读取。如果只剩历史批次未完成，下次触发会单独重试该批次。
- 上传前先核对 SHA-256。日常批次与上次完全相同时，跳过正文上传。网络中断或上传失败后，等待下一次触发重试。
- 数据中心显示下次可检查的时间和历史补传状态。如需提前更新，点「跳过本次等待」，再在解锁的 iPhone 上运行指令。

### 从 v0.3.0 更新

1. 备份资料库，保留现有 Compose 配置和数据卷。使用固定标签时将镜像改为 `ghcr.io/mjason/onehealth:v0.3.1`，执行 `docker compose pull` 和 `docker compose up -d`。
2. 已安装智能同步版的用户可继续使用。旧指令仍可上传，但要使用智能同步，需在数据中心重新扫码、替换指令并粘贴新配置，保持解锁完成首次运行。
3. 在 iPhone「快捷指令 → 自动化 → ＋ → App」选择常用 App，选「打开时 → 立即运行 → OneHealth Web」。已有定时自动化可以保留。

解锁本身不会触发同步，服务器也不能远程唤醒 iPhone。若在健康查询期间锁屏或网络不可用，iOS 仍可能提示失败。

### 安装

OneHealth Web 自托管个人健康资料库，支持 Apple 健康导入、快捷指令配对、高驰同步、训练分析、MCP 和可选 DeepSeek 助理。

在线部署可使用 [GitHub Packages](https://github.com/mjason/onehealth/pkgs/container/onehealth) 的多架构镜像和仓库的 [compose.yaml](https://raw.githubusercontent.com/mjason/onehealth/main/compose.yaml)。

```sh
docker pull ghcr.io/mjason/onehealth:v0.3.1
```

离线部署请下载对应平台的 Docker 镜像和 compose.yaml。Intel / AMD 选 amd64，Apple Silicon 和 ARM 服务器选 arm64。可使用 SHA256SUMS 校验。

```sh
docker load -i onehealth-linux-amd64.tar.gz
docker compose up -d
```

打开 http://127.0.0.1:8731 。默认仅发布到本机，未设置 OH_WEB_TOKEN 时不要求登录，请勿公开服务。可在运行环境中设置 DEEPSEEK_API_KEY，留空即可关闭助理。详见 [部署说明](https://github.com/mjason/onehealth#docker)。
