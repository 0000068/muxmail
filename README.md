<div align="center">
  <img src="src-tauri/icons/icon.png" width="96" height="96" alt="MuxMail Logo" />
  <h1>MuxMail</h1>
  <p><b>面向 Cloudflare 自建邮局生态的轻量级二合一原生桌面邮箱客户端</b></p>
  <p>
    <a href="README.en.md">English</a> ·
    <a href="https://github.com/0000068/muxmail/releases">下载安装包</a> ·
    <a href="#如何从零开始搭建自建域名邮箱">自建邮局指南</a> ·
    <a href="#安全与零遥测架构">安全与隐私</a>
  </p>
  <p>
    <img src="https://img.shields.io/badge/Tauri-v2-24C8D8?logo=tauri&logoColor=white" alt="Tauri v2" />
    <img src="https://img.shields.io/badge/Vue-3-4FC08D?logo=vuedotjs&logoColor=white" alt="Vue 3" />
    <img src="https://img.shields.io/badge/Rust-Async%20Core-orange?logo=rust&logoColor=white" alt="Rust" />
    <img src="https://img.shields.io/badge/License-MIT-blue" alt="MIT License" />
  </p>
</div>

---

## 为什么做 MuxMail？

很多人用 Cloudflare 免费套餐同时搭建了两个极佳的开源域名邮局：
- **[maillab/cloud-mail](https://github.com/maillab/cloud-mail)** —— 适合日常长期通信、多别名收发信的「主力邮局」；
- **[dreamhunter2333/cloudflare_temp_email](https://github.com/dreamhunter2333/cloudflare_temp_email)** —— 适合注册接码、随机二级子域防风控、用完即毁的「临时邮箱」。

**MuxMail** 将两套完全独立的自建邮局整合进一个 **~4 MB 安装包的真·原生 Windows 桌面客户端**（经典三栏可折叠桌面布局 + 温润中性双色盘与 GPU 弹簧微动效），**纯本地运行、零遥测、绝不中转任何用户数据**。

---

## 核心特性

- **经典三栏布局 + Telegram 式双向对话读信**：左侧常驻可折叠导航栏（写邮件、全部收件箱、收藏夹、已发送、各主力地址独立未读角标、临时邮箱一键生成与地址管理），中栏纯粹全高邮件列表，右栏为 **Telegram 风格双向对话流**（自动按联系人归并收发往来、日期分隔胶囊、左收右发气泡、底部极简发信输入栏，支持随时一键切换「对话 / 单封」视图，长 HTML 邮件与验证码自动舒展呈现）。
- **双邮局合一，裸域名自动补全**：可单连主力、单连临时或双连合一；配置实例地址时直接输入域名（如 `mail.example.com`）自动补全 `https://`。
- **高效批量管理 & 右键菜单**：支持顶栏切换批量管理或直接 `Ctrl / Shift` 多选，提供全选（`Ctrl+A`）、批量已读、批量删除、一键全部标已读与一键清空全部临时邮箱；右键任意邮件或临时邮箱即可直达全部常用操作。
- **邮件收藏夹 & 列表直取验证码**：任意主力或临时邮件一键加星收藏（快捷键 `S`）；邮件列表行内直接展示验证码芯片，无需点开邮件即可单击复制，同时支持未读筛选（`U`）与正倒序排序。
- **快捷回复、转发、Emoji 与完整写信**：读信底栏自动锁定**原收件账号**，`Ctrl+Enter` 秒回不回错人；快捷回复栏与完整写信弹窗均内置轻量 Emoji 表情选择器，支持转发、复制正文/验证链接、抄送/密送与多附件（最多 10 个 / 10 MB）。
- **后台双引擎实时同步 + 原生桌面通知**：
  - 主力邮局由 Rust `tokio-tungstenite` 后台直连 `WSS /realtime`（携带匹配 `Origin` 头防 `4401` 断连），遇系统代理阻断自动无缝降级为 20s 增量轮询；
  - 临时邮箱支持 `15s / 30s / 60s / 关闭` 四档后台轮询；
  - 托盘常驻自动弹出 Windows 原生 Toast 通知（去重、折叠、勿扰联动）。
- **本地离线缓存 + 无损一键更新**：启动秒开本地缓存（上限 200 封），断网可读；设置页双栏分类，手动检查更新并通过 **SHA-256 校验** 后，以 `/P /UPDATE /R` 无损原地覆盖并自动重启（完整保留配置、缓存与自启项）。
- **三层邮件安全沙箱**：DOMPurify 清洗 + 受限 `<iframe sandbox>` + 默认拦截远程追踪图片（单封按需放行），暗色模式自动适配阅读背景。

---

## 安装与使用

### 1. 下载桌面安装包
前往 [GitHub Releases](https://github.com/0000068/muxmail/releases) 下载最新的 `MuxMail_*_x64-setup.exe`（简体中文/英文自动适配 NSIS 安装程序）或 `.msi` 安装包；安装后可随时在「左下角设置 → 数据与更新」中一键无损升级。

### 2. 如何从零开始搭建自建域名邮箱？

> MuxMail 是纯本地客户端，不包含托管邮箱服务。应用内顶栏右上角内置了交互式《使用与自建域名邮箱指南》，也可参考以下 3 步免费搭建：

1. **准备个人域名与 Cloudflare 免费账号**：将任意个人域名托管至 [Cloudflare](https://dash.cloudflare.com)（免费套餐免绑卡），开启域名的 **Email Routing（电子邮件路由）**。
2. **按需部署 1 或 2 套开源邮局后端**：
   - **主力邮局**（日常收发 + 快捷回复）：部署 [maillab/cloud-mail](https://github.com/maillab/cloud-mail)（[官方文档](https://doc.skymail.ink)），推荐搭配免费的 [Resend](https://resend.com) 配置 SPF/DKIM/DMARC 实现可靠发信。
   - **临时邮箱**（注册接码 + 随机子域）：部署 [dreamhunter2333/cloudflare_temp_email](https://github.com/dreamhunter2333/cloudflare_temp_email)（[官方中文文档](https://temp-mail-docs.awsl.uk/zh/)），推荐设置 `PASSWORDS` 防滥用，可选配置通配 `*` MX 与 `RANDOM_SUBDOMAIN_DOMAINS` 开启随机子域。
3. **在 MuxMail 填入实例域名连接**：打开 MuxMail，按引导输入你的域名（自动补全 `https://`）与账号凭证，测试通过即可使用。

---

## 桌面快捷键一览

| 快捷键 | 功能 |
| :--- | :--- |
| `Ctrl + K` | 聚焦搜索框（搜索发件人、地址、主题与验证码，回车搜主力历史） |
| `Ctrl + N` | 撰写新邮件（主力邮局） |
| `Ctrl + Enter` | 在快捷回复栏或写信弹窗中直接发送 |
| `Ctrl + 1 / 2 / 3` | 切换 全部 / 主力 / 临时 视图 |
| `↑ / ↓` 或 `j / k` | 上下切换邮件（停留 900ms 自动标已读） |
| `R` / `S` / `U` | 快捷回复 / 收藏或取消收藏 / 仅看未读切换 |
| `m` / `Delete` | 标记已读 / 删除当前邮件 |
| `Ctrl + 点击` / `Shift + 点击` | 进入批量管理多选 / 区间连选（批量态下 `Ctrl + A` 全选） |
| `Ctrl + R` | 立即手动刷新收件箱 |
| `Alt + M` | 全局随时唤起或隐藏主窗口（可在设置关闭） |
| `Esc` | 依次关闭弹窗 / 退出批量模式 / 清空搜索 / 隐藏到系统托盘 |

---

## 安全与零遥测架构

- **无任何统计埋点与第三方中转**：Rust HTTP / WebSocket 内核实施严格的**目标源白名单校验**，日常收发与同步**仅直连用户自己配置的 HTTPS 域名**。
- **更新检查严格由用户主动触发**：绝不在启动时静默外联 GitHub；仅当你手动点击「检查更新」时访问 `api.github.com/repos/0000068/muxmail/releases/latest`，一键更新前强制比对 `SHA256SUMS.txt`。
- **纯本地配置与缓存**：所有配置、令牌与离线缓存均保存在本机应用数据目录，设置页随时可一键清除缓存或彻底清空本机数据。
- **最小权限 WebView ACL**：`withGlobalTauri: false`，所有原生能力仅通过 25 条经类型与静态契约校验的 Tauri IPC 命令暴露。

---

## 本地开发与构建

前置环境：Node.js 24+、Rust Stable、Windows WebView2 Runtime。

```bash
npm install
npm run typecheck             # Vue + TypeScript 严格类型检查
npm run build                 # 构建前端静态资源
node scripts/review-rust.mjs  # 校验 25 条 Rust ↔ TS IPC 契约一致性
npx tauri dev                 # 本地热重载开发
npx tauri build               # 构建生产安装包
```

---

## 致谢与开源协议

- 视觉交互深受 [Moriafly/SaltUI](https://github.com/Moriafly/SaltUI) 桌面端质感与经典原生桌面邮箱工作流启发；
- 感谢优秀的上游开源项目 [maillab/cloud-mail](https://github.com/maillab/cloud-mail) 与 [dreamhunter2333/cloudflare_temp_email](https://github.com/dreamhunter2333/cloudflare_temp_email)。
- 本项目以 **[MIT License](LICENSE)** 开源。
