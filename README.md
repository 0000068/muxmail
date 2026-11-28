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

**MuxMail** 将两套完全独立的自建邮局整合进一个 **~9 MB 的真·原生 Windows 桌面客户端**（支持深/浅双模式纯正中性灰阶 SaltUI Desktop 设计语言 + Telegram Desktop 经典双栏交互），**纯本地运行、零遥测、绝不中转任何用户数据**。

---

## 核心特性

- **双邮局合一，按需单连或双连**：聚合所有主力邮箱别名与本地管理的多个临时邮箱，也可只连接其中任意一套。
- **Telegram 风格快捷回复 & 完整写信**：阅读主力邮件时底栏自动锁定**原收件账号**，按 `Ctrl+Enter` 秒回不回错人；`Ctrl+N` 呼出完整写信窗口，支持多收件人、抄送/密送与多附件（最多 10 个 / 10 MB）。
- **2 步极速临时邮箱接码**：左下角一键新建并自动复制临时地址，下拉菜单支持随机二级子域创建、自定义前缀与粘贴 JWT 导入；自动高亮提取验证码与验证链接，一键复制。
- **后台双引擎实时同步 + 原生桌面通知**：
  - 主力邮局由 Rust `tokio-tungstenite` 后台直连 `WSS /realtime`（严格携带匹配 `Origin` 头防 `4401` 断连），遇到系统代理阻断时自动无缝降级为 20s 增量轮询；
  - 临时邮箱支持 `15s / 30s / 60s / 关闭` 四档后台轮询；
  - 托盘常驻自动弹出 Windows 原生 Toast 通知（内置去重、多封折叠、勿扰模式全端联动）。
- **本地离线缓存秒开**：启动零等待加载本地缓存列表（上限 200 封），断网时仍可顺畅阅读历史邮件。
- **App 内置向导与一键更新**：内置 3 标签交互式《自建域名邮箱指南》；设置页支持手动点击检查 GitHub Releases，并经 **SHA-256 完整性校验** 后一键下载安装更新。
- **三层邮件安全沙箱**：DOMPurify 清洗 + 受限 `<iframe sandbox>` + 默认拦截远程追踪图片（单封可按需放行），暗色模式自动智能适配正文背景不刺眼。

---

## 安装与使用

### 1. 下载桌面安装包
前往 [GitHub Releases](https://github.com/0000068/muxmail/releases) 下载最新的 `MuxMail_*_x64-setup.exe`（NSIS 安装程序）或 `.msi` 安装包，双击安装即可。

### 2. 如何从零开始搭建自建域名邮箱？

> MuxMail 是纯本地客户端，不包含托管邮箱服务。如果你还没有自建域名邮局，可参考以下 3 步免费搭建（应用内也内置了交互式指南，点击引导页或抽屉中的 **「使用与自建邮局指南」** 即可随时查看）：

1. **准备个人域名与 Cloudflare 免费账号**：将任意个人域名托管至 [Cloudflare](https://dash.cloudflare.com)（免费套餐即可，免绑卡），开启域名的 **Email Routing（电子邮件路由）**。
2. **按需部署 1 或 2 套开源邮局后端**：
   - **主力邮局**（日常收发 + 快捷回复）：部署 [maillab/cloud-mail](https://github.com/maillab/cloud-mail)（[官方文档](https://doc.skymail.ink)），推荐搭配免费的 [Resend](https://resend.com) 配置 SPF/DKIM/DMARC 实现可靠发信。
   - **临时邮箱**（注册接码 + 随机子域）：部署 [dreamhunter2333/cloudflare_temp_email](https://github.com/dreamhunter2333/cloudflare_temp_email)（[官方中文文档](https://temp-mail-docs.awsl.uk/zh/)），推荐设置环境变量 `PASSWORDS` 防止被滥用，可选配置通配 `*` MX 与 `RANDOM_SUBDOMAIN_DOMAINS` 开启随机子域。
3. **在 MuxMail 填入实例地址连接**：打开 MuxMail，按引导填入你的 `https://mail.yourdomain.com` / `https://temp.yourdomain.com` 与账号凭证，验证通过后即可使用。

---

## 桌面快捷键一览

| 快捷键 | 功能 |
| :--- | :--- |
| `Ctrl + K` | 聚焦搜索框（搜索发件人、地址、主题与验证码，回车搜主力历史） |
| `Ctrl + N` | 撰写新邮件（主力邮局） |
| `Ctrl + Enter` | 在快捷回复栏或写信弹窗中直接发送 |
| `Ctrl + 1 / 2 / 3` | 切换 全部 / 主力 / 临时 视图 |
| `↑ / ↓` 或 `j / k` | 上下切换邮件 |
| `m` / `Delete` | 标记已读 / 删除当前邮件 |
| `Ctrl + R` | 立即手动刷新收件箱 |
| `Alt + M` | 全局随时唤起或隐藏主窗口（可在设置关闭） |
| `Esc` | 依次关闭弹窗/清空搜索/隐藏到系统托盘 |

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
npm run typecheck      # Vue + TypeScript 严格类型检查
npm run build          # 构建前端静态资源
node scripts/review-rust.mjs  # 校验 25 条 Rust ↔ TS IPC 契约一致性
npx tauri dev          # 本地热重载开发
npx tauri build        # 构建生产安装包
```

---

## 致谢与开源协议

- 视觉设计深受 [Moriafly/SaltUI](https://github.com/Moriafly/SaltUI) 桌面端质感与 Telegram Desktop 双栏工作流启发；
- 感谢优秀的上游开源项目 [maillab/cloud-mail](https://github.com/maillab/cloud-mail) 与 [dreamhunter2333/cloudflare_temp_email](https://github.com/dreamhunter2333/cloudflare_temp_email)。
- 本项目以 **[MIT License](LICENSE)** 开源。
