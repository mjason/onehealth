## v0.4.0

### OneHealth Bridge

- 数据中心新增独立的 iPhone 配对入口，支持扫码、粘贴配对链接、查看同步状态和撤销设备。
- 新增 [iOS 17+ 原生客户端源码](https://github.com/mjason/onehealth/tree/v0.4.0/Bridge)。可选择 37 种数值指标、睡眠分期和手表训练摘要。首次同步最近 7 天，可按需补齐更早的历史。
- 服务器按样本标识去重，支持分批上传、断点续传和删除同步。锁屏无法读取时保留进度，后台刷新由 iOS 调度。

### 从 v0.3.2 更新

备份资料库，保留 Compose 配置和数据卷。固定镜像版本时改用 `ghcr.io/mjason/onehealth:v0.4.0`，执行 `docker compose pull` 和 `docker compose up -d`。已有快捷指令可继续使用。

使用 Bridge 还需将 `/apple/bridge` 和 `/apple/bridge-pair` 转发到上传端口（默认 8732）。iPhone 端需自行用 Xcode 签名安装。本次仅在模拟器验证客户端，未提供签名 IPA。详见 [配置说明](https://github.com/mjason/onehealth/blob/v0.4.0/README.md)。

### 安装

OneHealth Web 自托管个人健康资料库，支持 Apple 健康导入、快捷指令配对、高驰同步、训练分析、MCP 和可选 DeepSeek 助理。

在线部署可使用 [GitHub Packages](https://github.com/mjason/onehealth/pkgs/container/onehealth) 的多架构镜像和仓库的 [compose.yaml](https://raw.githubusercontent.com/mjason/onehealth/main/compose.yaml)。

```sh
docker pull ghcr.io/mjason/onehealth:v0.4.0
```

离线部署请下载对应平台的 Docker 镜像和 compose.yaml。Intel / AMD 选 amd64，Apple Silicon 和 ARM 服务器选 arm64。可使用 SHA256SUMS 校验。

```sh
docker load -i onehealth-linux-amd64.tar.gz
docker compose up -d
```

打开 http://127.0.0.1:8731 。默认仅发布到本机，未设置 OH_WEB_TOKEN 时不要求登录，请勿公开服务。可在运行环境中设置 DEEPSEEK_API_KEY，留空即可关闭助理。详见 [部署说明](https://github.com/mjason/onehealth#docker)。
