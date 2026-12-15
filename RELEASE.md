## v0.2.1

- 助理默认使用提问时的当地日期、时间和 UTC 偏移。切换查询日期不会改变当前时间。
- 打开助理时自动请求浏览器定位，授权后查询当前天气和未来 8 小时预报。助理页在前台约每 15 分钟自动刷新。
- 可在输入框的天气菜单关闭自动天气。拒绝定位或查询超时时仍可正常提问。

### v0.2.0 主要功能

- 训练详情新增 GPS 轨迹、配速、心率、步频、分圈和跑后复盘。助理可结合历史训练及恢复数据生成当天的高驰训练草案，由你确认后写入。
- 对话支持流式 Markdown、表格和代码块。输入框整合日期、工具和天气，优化手机布局与长对话滚动。
- 定位获准后，按约 0.1° 精度查询 Open-Meteo 的当前天气和逐小时预报。
- iPhone 快捷指令改用 JSON 上传，数据中心显示配对和接收状态。
- 支持通过 OH_WEB_TOKEN 启用 Web 登录。

### 升级提示

升级前请备份资料库并保留原有数据卷。使用旧版 Compose 的用户请合并新版配置。开启登录时请通过 HTTPS 访问。使用旧快捷指令的用户请在数据中心重新配对并安装 JSON 上传版，检查 iPhone 个人自动化指向的指令。

### 安装

OneHealth Web 自托管个人健康资料库，支持 Apple 健康导入、快捷指令配对、高驰同步、训练分析、MCP 和可选 DeepSeek 助理。

在线部署可使用 [GitHub Packages](https://github.com/mjason/onehealth/pkgs/container/onehealth) 的多架构镜像和仓库的 [compose.yaml](https://raw.githubusercontent.com/mjason/onehealth/main/compose.yaml)。

```sh
docker pull ghcr.io/mjason/onehealth:v0.2.1
```

离线部署请下载对应平台的 Docker 镜像和 compose.yaml。Intel / AMD 选 amd64，Apple Silicon 和 ARM 服务器选 arm64。可使用 SHA256SUMS 校验。

```sh
docker load -i onehealth-linux-amd64.tar.gz
docker compose up -d
```

打开 http://127.0.0.1:8731 。默认仅发布到本机，未设置 OH_WEB_TOKEN 时不要求登录，请勿公开服务。可在运行环境中设置 DEEPSEEK_API_KEY，留空即可关闭助理。详见 [部署说明](https://github.com/mjason/onehealth#docker)。
