# OneHealth Web

用 Rust 和 React 构建的自托管个人健康资料库。整合 Apple Watch 健康记录和高驰训练数据，支持跑步分圈、睡眠趋势、iPhone 原生与快捷指令增量同步、MCP 和可选的 DeepSeek 助理。

**使用范围**　单用户、可信网络。未启用认证时，能访问服务的人可读写整个资料库。请勿将端口直接发布到互联网。恢复和预测结果仅供个人观察。

## Docker

[GitHub Packages](https://github.com/mjason/onehealth/pkgs/container/onehealth) 提供 linux/amd64 和 linux/arm64 镜像。Docker 根据平台自动选择架构。公开镜像可直接拉取，无需登录。

```sh
docker pull ghcr.io/mjason/onehealth:latest
```

### 使用 Docker Compose

在新目录下载配置并启动。已克隆本仓库的用户可直接在项目目录运行最后两行。

```sh
curl -fsSLo compose.yaml https://raw.githubusercontent.com/mjason/onehealth/main/compose.yaml
docker compose pull
docker compose up -d
```

打开 <http://127.0.0.1:8731>。升级时先备份数据卷，在原目录重新执行 pull 和 up 命令。默认跟随 latest。要固定版本，在 .env 中设置 `ONEHEALTH_IMAGE=ghcr.io/mjason/onehealth:v0.4.0`。

从旧版离线部署切换时，保留原 .env 和 health 卷，在原目录将旧 compose.yaml 备份后换成仓库版本。自定义过端口或挂载时先合并更改。

### 离线安装

1. 从 [GitHub Releases](https://github.com/mjason/onehealth/releases/latest) 下载 `compose.yaml`、`SHA256SUMS` 和一个适配 CPU 的镜像包。Intel / AMD 选 amd64，Apple Silicon 与 ARM64 服务器选 arm64。需要运行 Linux 容器。
2. 在同一目录校验并载入镜像。ARM 用户将命令中的 amd64 替换为 arm64。macOS 可用 `shasum -a 256` 对照 SHA256SUMS。

```sh
sha256sum --check --ignore-missing SHA256SUMS
docker load -i onehealth-linux-amd64.tar.gz
docker compose up -d
```

3. 打开 <http://127.0.0.1:8731>，进入数据中心。如果从源码构建，可在项目根目录执行 `docker build -t onehealth:v0.4.0 .` 代替下载和载入镜像。

### 可选配置

将发行附件 `env.example`（源码中的 `.env.example`）复制为与 compose.yaml 同目录的 `.env` 并限制文件权限。也可直接设置 shell 环境变量。启动时 Compose 将值注入容器。密钥只用于服务端请求，留空可使用全部非 AI 功能。请勿把包含密钥的环境变量、容器检查输出或 Compose 展开配置贴到 Issue。

```dotenv
DEEPSEEK_API_KEY=
TZ=Asia/Shanghai
ONEHEALTH_IP=127.0.0.1
OH_UPLOAD_URL=http://127.0.0.1:8732/apple
```

修改后执行 `docker compose up -d --force-recreate`。跨设备时将 ONEHEALTH_IP 换成宿主机的可信 VPN 地址，并将 OH_UPLOAD_URL 改为手机能访问的完整地址。Web 和快捷指令分别使用 8731 和 8732 端口。Docker 内部使用通配监听，宿主机只发布到指定地址。使用自建反向代理时参阅下方配置。

容器以 UID 10001 运行，命名卷 health 挂在 /data，包含 library 资料库、会话及高驰授权。升级前停服备份整个卷。不要使用 `docker compose down -v`，它会删除数据卷。离线升级时下载新版 compose.yaml 和镜像，在原目录载入并执行 `docker compose up -d`。

## 构建与启动

在仓库根目录使用 Rust 1.98 或更高版本和平台编译工具构建。Cargo 会拉取锁定版本的 crates，使用 Rust 编写的 Oxc 编译 React TSX，将页面和快捷指令嵌入程序。修改页面后重复构建即可。无需 Node、npm、Swift 或外部解压程序。

```sh
cargo build --release --locked
./target/release/onehealth-web
```

程序在前台运行，打开 <http://127.0.0.1:8731>。关闭进程后同步和上传停止。服务时区需与手机一致。只有一个实例可写同一资料库。仓库内的 build.sh 和 start.sh 是可选的命令快捷方式。

OH_DATA 指定私有目录，macOS 默认 ~/Library/Application Support/OneHealthWeb，Linux 默认 ~/.local/share/onehealth-web。目录内是明文数据，包含导入原件、汇总、进度与授权范围。限制目录权限，使用磁盘加密并停服备份。不要把它作为网站静态目录。迁移旧 Mac 时，先停旧应用，将完整下载的 apple、imports、coros 目录复制到空目录，指定 OH_DATA 并启动。原目录不会自动跟随更新。MCP 授权需重新选择。

## 页面地址

健康概览使用 /，健康指标使用 /metrics，训练记录使用 /workouts，单次训练详情使用 /workouts/detail，个人助理使用 /assistant，数据中心使用 /data。左侧「代码与记忆」的代码库入口为 /assistant/code。临时计算保留在对应的对话中。长期记忆与自动摘要分开展示。监控、记忆、研究面板分别使用 /assistant/monitors、/assistant/memory、/assistant/research。

页面支持直接访问、刷新和浏览器前进后退。日期、指标、趋势天数、运动类型和所选训练的起始时间按需写入查询参数。地址会出现在浏览历史及可能的代理日志中，分享链接前请检查这些信息。

## 数据中心

- 首次推荐在 iPhone 健康 App 头像菜单导出所有健康数据，在网页选原始 ZIP。也可上传 XML、TCX、OneHealth 批量 JSON。上传上限 JSON 32 MiB，其他 4 GiB。相同内容和扩展名只处理一次。导入过程中等待服务解析完成。
- 打开高驰训练详情时，服务端按需调用 `downloadActivityFitFiles`，消耗高驰的每日 FIT 下载额度。解析后的时间序列和相对起点的轨迹保存在 `coros/tracks`，再次查看会读取缓存。原始 FIT 和绝对经纬度不写入该缓存。轨迹形状仍可能暴露运动地点，请妥善保护资料库。页面不请求第三方地图，轨迹不会加入 MCP 训练摘要。没有 GPS 的训练仅展示可用指标。
- 高驰用于运动和负荷。点「登录高驰」，打开授权链接并返回确认。自动同步开启后，启动时检查、每 6 小时更新，分批拉取训练详情和分圈。高驰缺少记录时可以手动归档，之后恢复重试。避免在旧版同时开自动同步。Rust 直接连接高驰 MCP，沿用当前用户 ~/.coros-mcp-skill-gateway-ts 下的授权缓存。新机器重新登录即可。若有多个地区，可设置 OH_COROS_REGION 为 cn、eu、us 或 global。
- MCP 默认关闭。选择指标、天数及训练范围后才生成 report.json。stdio 客户端运行 `/绝对路径/onehealth-web --mcp`，OH_DATA 与 Web 服务使用相同目录。HTTP 模式在启动 Web 时提供 OH_MCP_IP（回环、RFC1918 或 100.64.0.0/10 的具体 IPv4）及 ONEHEALTH_TOKEN（至少 32 字符独立随机值），客户端向 http://该地址:8765/mcp 发送 Bearer 令牌。仅在受保护网络内使用。停止共享会删除报告，已读取内容不能收回。

## OneHealth Bridge（iOS 17 及以上）

可选的 Swift 客户端，只读用户授权的 Apple Watch 来源样本，直接上传到自己的服务器。使用 Bridge 不需要安装快捷指令。原有快捷指令和授权可以保留，确认新客户端同步正常后可停用旧自动化。

1. 使用 v0.4.0 或更新的服务器。将 OH_UPLOAD_URL 设置为手机能访问的上传地址，例如 https://health.example.org/apple 。反向代理需将 /apple/bridge 和 /apple/bridge-pair 原样转发至上传服务（默认 8732），保留 Authorization 请求头，允许 4 MiB 请求体，关闭缓存和敏感日志。推荐使用 HTTPS。明文 HTTP 仅用于可信网络中的本机或内网 IP，仍受系统网络策略限制。
2. Docker 镜像仅运行服务端。用 Xcode 打开 [OneHealthBridge 工程](Bridge/OneHealthBridge.xcodeproj)，选择 OneHealthBridge 方案。真机使用需选择支持 HealthKit 的签名团队和唯一的 Bundle ID，保留 HealthKit、Background Delivery 和后台刷新能力。本版本提供源码，未分发签名 IPA。
3. 在网页「数据中心」选择「配对 Bridge」，5 分钟内用 App 扫码或粘贴完整配对链接，核对服务器地址。配对链接仅使用一次，请勿分享。一个服务端仅关联一台 Bridge，重新配对生效后替换旧设备。可在网页独立撤销 Bridge，不影响快捷指令。
4. 在手机上选择项目并允许读取。支持 37 种数值指标和睡眠分期，手表训练摘要默认关闭，方便继续用高驰记录训练。首次读取最近 7 个自然日，之后按项目保存进度。需要更早记录时选择「补传全部历史」，建议首次保持解锁并接入电源。
5. App 通过 HealthKit 变化通知、系统后台刷新和回到前台尝试同步。iOS 决定唤醒时机，无法保证固定间隔。锁屏无法读取时保留进度，下次可读时重试。模拟器可验证界面和传输，后台投递及真实手表数据需要真机验证。

原始样本按月存放在资料库的 bridge 目录，备份时请包含整个资料库。按 HealthKit UUID 去重，服务器确认接收后手机才推进进度。HealthKit 返回的删除记录只移除对应的 Bridge 样本，其他来源独立导入的记录仍可能显示。关闭项目或撤销配对不会清除历史资料。

## iPhone 直传（快捷指令）

1. 默认仅本机可访问。在自己的 VPN 上可运行 `OH_BIND=100.64.0.10:8731 ./start.sh`，将示例地址换成服务器实际地址。HTTP 指定具体 IP 时，上传服务默认使用同一 IP 的 8732 端口。也可单独指定 OH_UPLOAD_BIND。使用通配监听、证书模式或设置 OH_UPLOAD_URL 时，未明确指定上传监听地址则上传仍绑定本机。自建 HTTPS 代理时转发 /apple/install、/apple/OneHealth.shortcut、/apple/daily、/apple/history 至上传端口，设置 OH_UPLOAD_URL 为手机能访问的地址，例如 https://health.example.org/apple。保留 Authorization 和 X-OH-Time，关闭缓存和敏感请求日志。
2. 数据中心选择「扫码配对 iPhone」。二维码在本机生成，请勿分享。5 分钟内扫码并领取一次，复制整段配置，下载后在「文件」打开签名指令并粘贴一次。未出现提示时编辑第一个文本。15 分钟内首次查询日常进度时启用新令牌，原令牌随即失效。刷新二维码会废弃待配对配置，隐藏仅关闭显示。也可手动下载和生成配置，手动重置立即生效。撤销会清除现有和待配对令牌。服务重启清除待配对状态，已生效令牌保留摘要。
3. 解锁运行一次并授权。遇到健康项目过多提示，在设置 → App → 快捷指令 → 高级中允许共享大量数据。确认页面的日常同步时间更新，再把手机原有自动化换成 OneHealth Web。已有旧版时请重新扫码，下载并替换指令，粘贴新配置后保持解锁完成一次同步。
4. [设备锁定时无法查询健康数据](https://developer.apple.com/documentation/healthkit/hkerror/errordatabaseinaccessible)。新版使用「获取设备的详细信息 → 设备已锁定」检查锁屏状态，检测到锁屏时停止，不提交当前批次。若在某个健康操作执行期间锁屏，该操作仍可能被系统中断。已保存的日常批次不受后续历史回填中断影响。
5. 建议在 iPhone「快捷指令 → 自动化 → ＋ → App」选一个每天会用的 App，选「打开时 → 立即运行 → OneHealth Web」。[个人自动化需要在 iPhone 设置](https://support.apple.com/zh-cn/guide/shortcuts/apd690170742/ios)。解锁本身不会补传，每次打开所选 App 都会尝试同步。可保留每天 08、12、18、23 点的定时任务。若设备不支持锁屏检查，可用原版指令搭配打开 App 自动化并停用定时任务。
6. 智能同步版在解锁后先询问服务器。日常批次保存成功或确认内容相同后，2 小时内跳过日常读取，服务器时间决定间隔。若历史回填中断，下一次触发可只重试未完成的历史批次。需要提前更新时，在数据中心点「跳过本次等待」，再在 iPhone 上运行指令。该按钮不能远程唤醒手机。
7. 采集后先发送日常批次的 SHA-256，与上一次已保存批次完全相同时省去正文上传，保持日常进度不变。失败、空样本或网络中断不会推进当前批次的进度，下次触发再试。系统授权、网络或锁屏错误仍可能由 iOS 显示。旧版指令继续使用原有接口，需要替换一次才能使用智能同步。
8. 每日首次回看 48 小时，当天后续重叠 30 分钟。每次另回填 15 天睡眠、静息心率、HRV、最大摄氧量、体重、体脂，回填至 2014 年。日常与历史进度独立，服务确认后推进。断连超过两天可能漏掉部分高频数据，使用完整导出包补齐。快捷指令不负责导出所有运动记录。

## 个人助理

在服务的工作目录创建 `.env`（使用 start.sh 时为仓库根目录），设置 `DEEPSEEK_API_KEY`。可从 `.env.example` 复制模板。文件权限建议为 600，请勿分享或提交。程序在启动时读取，修改后重启生效。进程环境变量优先，显式设置空值会禁用助理。也可用 `./start.sh --assistant` 临时输入密钥。

个人助理为单一连续会话，地址为 /assistant。旧书签 /#assistant 会自动切换到新地址。Enter 发送，Shift + Enter 换行。所有已完成的问答、计算代码和返回结果以明文写入 OH_DATA/conversation.json，同一资料库的设备共享。旧版仅在网页内存中的对话无法自动恢复。

- 以「记住：」开头写入一条明确的长期记忆，例如「记住：我的目标是秋季半马」。可存 32 条，每条最多 240 字。用「查看记忆」检查，或「忘记：秋季半马」按文本匹配移除。移除后也会重置摘要并停止引用此前的问答，原文仍可回看。不要在聊天里输入密钥。
- 下次提问前按当前分支整理上下文。未压缩的普通问答达到 8 轮时保留最近 4 轮，跨当地日期或检测到本轮定位与历史天气城市不同时会提前整理。历史原文仍可查看，已压缩的回答不会按关键词重新插入。DeepSeek 从用户原话与旧摘要中提炼长期目标、偏好、限制和未完事项，过滤临时地点和天气。摘要请求失败时只在本地保留筛选过的用户片段和旧摘要。长期记忆单独保存。
- 助理使用 weather 查询天气，用 code_eval 处理个人数据。Rust 用同一程序的独立子进程运行 Boa，提供日指标、分期、运动和分圈等派生数据副本。执行时清空环境变量，模块加载仅限资料库中已发布的代码，不提供主机文件或命令接口。交互计算单次 12 秒，堆分配限额 256 MiB，输出上限 8192 字节，每轮最多 4 次。此功能与对外 MCP 共享范围独立。
- 交互式 `code_eval` 在同一上下文开放 `data`、`Date` 和 `await fetch(url, options)`。**模型生成的代码可以向外部站点发送健康数据。** 工具调用会显示访问的站点和代码。停止生成不能撤销已发出的请求。不会自动附带浏览器 Cookie、服务器密钥或系统代理设置。
- 支持公网 HTTP(S) 请求、方法、请求头、文本请求体、JSON 和文本响应。单次请求限 9 秒、响应限 2 MiB，最多 5 次重定向。内网、回环和链路本地地址不可访问。使用合成地址的 VPN 网络请用 HTTPS 域名。监控、研究的批量回测保持离线。
- 监控保存在 OH_DATA/monitors.json。首次有数据时预设 7 天睡眠均值和总跑量，可随时停止。要求助理持续跟踪某个指标时，助理可用 code_eval 的 monitor 参数提交新算法，支持 1 到 180 天日指标、跑量和跑步时长的均值、中位数、总和、最小、最大和线性趋势。最多 12 个。每个候选算法需在 6 组合成输入和 4 个真实时间窗口上与 Rust 参考值一致。无数据为缺失。数值验证不代表医疗准确性。
- 启动、同步、导入和跨日重新汇总后本地重算。验证失败时优先回退，无法回退则暂停使用。服务每分钟检查待修复项目，配置密钥后，同一工具每天最多一轮自动修复，每轮最多 2 次模型请求。只提交数学操作和模拟测试反馈，不提交真实健康样本。通过验证后重新启用，可查看版本和源码。自动改进范围限于分析算法，不改模型参数、健康记录、权限或训练计划。

## Web 令牌登录

从 v0.2.0 起，镜像支持令牌登录。新版 compose.yaml 会传递已设置的 OH_WEB_TOKEN。旧版 Compose 文件需要同步更新。要强制要求令牌，请将 environment 中的 OH_WEB_TOKEN 行替换为以下配置，避免未设置令牌时启动。

```yaml
OH_WEB_TOKEN: "${OH_WEB_TOKEN:?Web token required}"
```

生成独立随机令牌（例如 openssl rand -hex 32），将 OH_WEB_TOKEN 写入权限为 600 的 Compose .env。直接运行二进制时需设置进程环境变量。未设置此变量时保持原有免登录行为。不要把它与 DeepSeek、MCP 或快捷指令令牌混用。

通过 HTTPS 打开页面。令牌登录后，浏览器以 Secure、HttpOnly、SameSite=Strict Cookie 保持 30 天会话；可在数据中心退出。轮换令牌并重建容器后，旧会话失效。反向代理应保留同源检查，Web 与上传端口只绑定回环地址，上传路径保持独立鉴权。

## VPN 上使用个人设备证书

HTTP 支持跨设备访问，未启用令牌时，能连到 Web 端口的人可以读写资料库、配对手机和使用助理额度。请使用受控网络，勿暴露到公网。默认接受监听 IP 形式的 Host。使用自定义域名时设置 OH_WEB_HOST 为浏览器访问的主机名及非默认端口，例如 health.internal:8731。

需要证书认证时，可由部署者自行管理 HTTPS 和客户端证书，Rust 内置 TLS 终止，不需要云端登录或用户密码。给每台设备单独签发客户端身份，使用专用私有客户端 CA。服务信任这套 CA 签发的所有有效客户端证书，拥有证书和私钥的用户都能读取整个个人资料库、修改数据、管理授权及使用助理额度。服务尚未实现单证书撤销，建议短期证书，设备丢失时更换信任根并重启。

1. 为服务准备匹配 VPN DNS 名或 IP 的服务端证书，客户端需信任其签发链。使用 PEM 文件 server.pem（服务器证书和中间链）、server-key.pem（仅服务进程可读的私钥）、client-ca.pem（专用客户端 CA 公钥证书）。CA 签发私钥不要放在服务器上。
2. 将每台设备的客户端证书及私钥以受保护的 PKCS#12 导入对应系统或浏览器，证书用途为 TLS 客户端认证。
3. 仅绑定 VPN 的具体地址，限制防火墙入口。示例地址请换成自己的。

```sh
OH_BIND=100.64.0.10:8731 OH_CERT_DIR=/private/onehealth/certs \
OH_DATA=/private/onehealth ./onehealth-web
```

在浏览器用 https 访问证书匹配的 VPN 主机和端口，选择客户端身份。没有有效客户端证书时握手失败。VPN 只负责网络可达性，浏览器证书验证依赖 TLS。证书轮换后重启。不要公开整个资料库目录。

## 助理与检查

助理支持流式 Markdown、列表、表格与代码块。反向代理应关闭对 `/api/assistant` 的响应缓冲，以便逐段显示。生成时按 Esc 或点击方形按钮可停止，服务端保存已收到的片段，后续推理排除未完成的回答。修改旧问题或重新回答会保留原版本，用提问下的箭头切换。版本共享长期记忆和已执行的操作，切换版本不会撤销高驰写入。

助理可以在 `code_eval` 中发布可复用的 JavaScript 模块。例如，告诉助理「把分秒配速计算保存为模块，测试零距离和进位」，后续可以直接要求「调用上次的配速模块分析最近三次跑步」。代码库显示源码、版本、测试和引用次数。每次成功的交互计算中加载的每个模块计一次，包含间接导入，发布测试不计入。

发布时提交 `module` 和空的 `code`。例如以下请求会创建一个模块。

```json
{
  "module": {
    "name": "pace",
    "description": "secondsPerKm(km, seconds) 返回每公里秒数，距离无效时返回 null",
    "source": "export function secondsPerKm(km, seconds) {return km > 0 ? seconds / km : null}",
    "test": "return lib.secondsPerKm(5, 1500) === 300 && lib.secondsPerKm(0, 20) === null"
  },
  "code": ""
}
```

在交互代码里也可以通过 `export default library.save({name, description, source, test})` 提交相同的模块。服务端验证并写入后，聊天里会显示可点击的入库回执。需要恢复已有模块时，可以向已登录的 `POST /api/assistant/modules` 提交上例中 `module` 对象的内容，携带与其他 Web API 一致的 `X-OneHealth: 1` 请求头。该接口执行相同的测试和版本检查，不调用模型。

测试在无真实健康数据的离线环境中执行，必须调用导出函数并返回 `true`。测试由助理编写，不能保证算法的准确性。更新时需传入现有的 `module.version`，保留原有函数名。完成对话后，模块随 `conversation.json` 持久化，所有对话分支共用一份。取消生成不会提交本轮对模块的改动。

交互式 `code_eval` 使用 ES 模块，支持顶层静态 `import` 和 `await`。用 `export default` 输出一个可序列化为 JSON 的结果。旧脚本仍可用顶层 `return`，同一段代码中只选一种结果写法。模块测试、监控和研究回测继续用 `return` 函数体。

助理统一从自动生成的 `index.js` 查找模块，索引包含名称、版本、用途、导出函数和源码里的 JSDoc。每次执行都从当前版本生成索引，读取目录不会运行模块代码。示例使用原生 JavaScript 正则筛选条目。

```js
import { modules } from "./index.js";
const entry = modules.find(m => /配速|secondsPerKm/i.test(JSON.stringify(m)));
const lib = await entry?.load();
export default lib?.secondsPerKm(5, 1500) ?? null;
```

交互式 `code_eval` 提供只读的 Node.js 风格 `fs`，支持 `import fs from "node:fs"` 和 `import { readFile } from "node:fs/promises"`。兼容省略 `node:` 前缀的写法和旧脚本对这两个模块的 `require` 调用。使用 `fs.readdirSync(".")` 列目录，使用 `fs.readFileSync("index.js", "utf8")` 或 `await fs.promises.readFile("./pace.js", "utf8")` 读取文本。支持同步、回调和 Promise 形式的 readFile、readdir、stat，以及 existsSync。省略编码返回带 UTF-8 toString 的 Uint8Array。此接口仅提供内存中的代码库快照，路径相对于库根目录，禁止绝对路径和上级目录。没有写入或删除方法。模块变更仍通过发布测试。旧的 `import("lib/pace")` 继续可用。后台监控和研究回测使用各自的独立代码。

打开已配置的助理时，浏览器默认请求定位，首次需用户授权。需要 HTTPS 或 localhost。经纬度在浏览器端取至小数点后一位，再由 Rust 服务经 HTTPS 查询 [Open-Meteo](https://open-meteo.com/) 的当前天气和 8 小时逐小时预报。服务端以内存缓存天气，20 分钟后失效。助理页在前台约每 15 分钟自动更新，提问默认附上天气引用和浏览器的 UTC 偏移，服务端据此计算当前当地日期与时间。拒绝定位或天气超时仍可使用对话。定位失败时使用当前浏览器上次成功定位的粗略坐标重新查询，并标记来源。点击天气按钮可输入城市或含城市名的地址，固定城市后一直使用它，直到切换回自动定位。关闭自动天气会清除保存的位置和城市。在提问中直接写城市或含市名的地址即可按城市查询。定位成功时，服务端使用内置的 [GeoNames 城市表](https://www.geonames.org/export/)（cities15000，已筛选、取整和本地化，[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)）显示 35 公里内最近的收录城市，仅作位置提示。未匹配到城市仍按定位点查询。模型可按需调用 weather 工具，明确指定的地点优先。浏览器定位坐标不会传给模型，写进提问的地址会随问题发送。工具返回的天气随对话保存。每轮用户消息附带浏览器所在时区的当地日期和时间，精确到分钟。助理用 `code_eval` 中原生的 JavaScript `Date` 读取当前时间、计算日期和星期。使用本轮浏览器的 UTC 偏移，跨夏令时的历史时刻不自动换算。工具面板展示有缓存统计的已保存回答中，缓存命中输入词元占已统计输入词元的比例。部署时请遵循 [Open-Meteo 使用条款](https://open-meteo.com/en/terms)。

助理使用 [DeepSeek Responses API](https://api-docs.deepseek.com/guides/responses_api/) 的 deepseek-flash。提问会发送问题、部分对话、长期记忆、摘要、监控名称和所调用工具的结果，结果可能包含健康数据。可在消息下展开计算详情。对话摘要、工具调用和自动修复可能产生额外 API 费用。

```sh
cargo test --locked
```

可选外部验证脚本在 tests 目录。签名模板已嵌入，重新制作时才使用仓库 Shortcuts 目录的开发工具。

## 今日训练

在个人助理中直接询问今天如何训练，可补充今天的体感和可用时间，发送后助理读取最近 28 天内最多 3 次跑步复盘、此前 28 天的睡眠、静息心率与 HRV 中位数（至少 14 天有效记录才作为基线，否则仅提供有效天数和样本中位数供参考），以及近 7 天的睡眠、HRV、静息心率、恢复估算、已完成训练和高驰当天日历。这些查询结果会发送给 DeepSeek。即使界面正在查看历史日期，训练草案也只针对服务器时区的今天，请让服务器与高驰账户使用相同时区。数据缺失时可补充个人感受。建议休息时无需写入。

助理使用 code_eval 提交单次跑步、骑行或越野跑草案。可在对话中查看课程、分段、强度和理由。点击「检查今日日历」后核对已有安排，在 5 分钟内确认才会通过高驰 MCP 的 createScheduledWorkout 新增今天的课程。不会修改已有训练、创建多周计划或直接操作手表。高驰接收日期、运动类型、名称、说明和分段。

新草案替换先前待确认草案。跨日或相关记录变化后需重新生成，确认前日历或账号变化需重新核对。每天最多提交一次，连接中断或回执不明确时请直接在高驰核对，不会自动重发。服务使用已有高驰登录权限。未启用认证时，任何能访问 Web 端口的人都可以发起并确认写入，请限制访问范围。

## 预测工具研究

「个人助理 → 研究」显示下一次高驰跑步配速（秒/公里）和下一次 Apple Watch 睡眠时长（小时）的预测。按服务器本地时间排除当天及未来日期。跑步每天取 3 至 15 公里范围中最长一次，排除每公里少于 120 秒或超过 1200 秒的记录。预测不区分路线或训练意图，不能当作训练目标或医疗判断。

- 每分钟在本机检查数据。初始基准为最近 5 次中位数。积累 14 个有效日期后显示预测，38 个后可提交研究。对话中用 code_eval 工具提交 research.target 和 research.hypothesis，顶层 code 只收到过去 14 次的 data.values 和基准 data.base。一般查询可将 data.research 中已启用的结果与 data.monitors 组合。
- Rust 检查合成输入、重复计算、范围和资源限制。每个样本用独立进程预测。按时间先比较 16 条开发样本，达标后才打开末 8 条留出样本。两段平均绝对误差都需比现用算法和基准降低超过 5%。打开留出集后须满 8 个新日期再试。门槛属于工程选择，样本少，且对话可能看过历史记录，不能据此断言未来有效。
- 升级后每 8 个新增日期复核一次，误差比旧版与基准中较好的高出 10% 以上或运行失败时回退。研究页可查看最近 30 条实验和源码、手动回退上一版。启用和自动回退消息进入原对话。OH_DATA/research.json 为明文，请一并保护。
- 每周自动研究默认关闭。启用后，服务运行、有密钥且样本充足时，每 7 个自然日最多发起一次 DeepSeek 请求，包括首次检查和失败请求。发送预测任务、现用代码和最近最多 3 个候选代码及开发集误差，无原始样本表。代码可能包含模型写入的个人信息。对话提问及已有的监控修复独立计费。关闭开关不取消已经发出的请求。


## 许可

OneHealth 项目代码使用 [MIT 许可证](LICENSE)。随附 React 发行文件保留[原始许可证](ui/react/LICENSE)。Apple、COROS 和 DeepSeek 为各自权利人的产品，本项目由社区独立开发。

### 心率和逐点训练数据

已导入的 Apple 健康 ZIP、XML 和快捷指令 JSON 会在首次升级时于后台建立心率索引。新导入自动追加，按服务端本地日组织，同一毫秒的样本去重。只有来自 Apple Watch 的心率会进入索引。旧资料库若只保留日均数据，需要重新导入原始导出包。登录 Web 后可通过 `GET /api/heart-rate/YYYY-MM-DD` 读取该日的 Unix 毫秒时间戳和 bpm，需附带 `X-OneHealth: 1`。

内置助理通过 `code_eval` 查询健康和运动数据，通过 `weather` 查询天气。传入 `heartRateDay` 可查询 `data.heartRate`，传入高驰训练的 `trackStart` 可查询 `data.track.points` 和 `data.track.columns`。两项均按 offset 分页，每页最多 12000 个点。首次获取 FIT 可能消耗高驰下载额度。工具在本地计算，返回结果会传给 DeepSeek 并进入对话历史。没有采样的时间段不能当作零值。

外部 MCP 需在数据中心独立勾选明细权限。原有共享设置不自动获得明细访问权限。新增工具包括 `heart_rate`、`sleep_stages`、`training_load` 和 `workout_samples`。前三个传入本地日期 day，最后一个传入 workouts 返回的 start 原值，只读本地分圈和已缓存的 FIT。心率和 FIT 点可用 offset、limit 分页，默认 200 个点，最多 500 个点，samples.next 为下一页偏移。GPS 相对轨迹另行授权，未授权时移除东西和南北位置两列。共享期限按本地日期执行，训练按开始日、睡眠按所属日计算。

### 跑后复盘

每次同步时在本机为跑步生成一句话复盘，显示在训练记录和详情页。可比跑步取此前 90 天、同来源和同类型、平均心率相差不超过 5 bpm、距离相差不超过 25% 的记录，至少 3 次才比较配速中位数。分段优先用已缓存的 FIT 速度和心率，前后半程各要求至少 75% 的同时有效时长。缺少 FIT 时可比较完整公里圈。恢复背景使用跑前 7 个完整日和更早的 28 天，复盘为描述性提示，不代表诊断或训练能力评级。

助理通过 `data.recaps[训练.start]` 按需读取复盘。详情页「结合复盘问助理」预填问题，发送后才会请求 DeepSeek。普通建议不写入高驰。
