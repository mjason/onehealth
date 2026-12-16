## v0.3.0

### 助理与代码库

- 新增「代码与记忆」页面。可以查看长期记忆、监控、研究和可复用的 JavaScript 模块，包括源码、测试、版本和引用次数。
- 助理可以创建和更新模块，经过离线测试后保存。自动生成的 `index.js` 汇集 JSDoc 和导出信息，支持正则检索和按需加载。
- 交互式 `code_eval` 支持 ES 模块、静态 `import`、顶层 `await` 和 `export default`，兼容旧脚本的 `return`。只读 `node:fs` 和 `node:fs/promises` 仅能访问代码库快照。

### 对话体验

- 支持停止生成、编辑提问、重新回答、切换回答版本和复制回答。停止后保留已收到的文字。
- 每轮提问自动带上当地时间。支持按城市或地址查天气，定位失败时可沿用上次的粗略位置，也可手动更换城市。
- 改进流式 Markdown、中文标点、加粗内的行内代码、嵌套列表和表格。代码块支持语法高亮、复制和自动换行。
- 修复指标页和对话滚动问题，优化移动端布局与高驰训练卡片的中文提示。

### 升级提示

- 请先备份资料库并保留原有数据卷。使用固定镜像标签时，把 `ONEHEALTH_IMAGE` 更新为 `ghcr.io/mjason/onehealth:v0.3.0` 再拉取镜像。旧版 Compose 请确认仍传入 `OH_WEB_TOKEN`。
- **启用助理前请了解联网能力。** 交互式脚本可同时使用健康数据和 `fetch`，有将记录发送给外部站点的能力。可在工具调用详情检查访问站点和代码。停止或编辑对话无法撤销已经发出的请求和已完成的高驰写入。留空 `DEEPSEEK_API_KEY` 可关闭助理。

### 安装

OneHealth Web 自托管个人健康资料库，支持 Apple 健康导入、快捷指令配对、高驰同步、训练分析、MCP 和可选 DeepSeek 助理。

在线部署可使用 [GitHub Packages](https://github.com/mjason/onehealth/pkgs/container/onehealth) 的多架构镜像和仓库的 [compose.yaml](https://raw.githubusercontent.com/mjason/onehealth/main/compose.yaml)。

```sh
docker pull ghcr.io/mjason/onehealth:v0.3.0
```

离线部署请下载对应平台的 Docker 镜像和 compose.yaml。Intel / AMD 选 amd64，Apple Silicon 和 ARM 服务器选 arm64。可使用 SHA256SUMS 校验。

```sh
docker load -i onehealth-linux-amd64.tar.gz
docker compose up -d
```

打开 http://127.0.0.1:8731 。默认仅发布到本机，未设置 OH_WEB_TOKEN 时不要求登录，请勿公开服务。可在运行环境中设置 DEEPSEEK_API_KEY，留空即可关闭助理。详见 [部署说明](https://github.com/mjason/onehealth#docker)。
