<div align="center">
  <img src="src-tauri/icons/icon.png" width="88" height="88" alt="MuxMail Logo" />
  <h1>MuxMail</h1>
  <p><b>面向 Cloudflare 自建邮局生态的轻量级二合一原生桌面邮箱客户端</b></p>
  <p>
    <a href="https://github.com/0000068/muxmail/releases/latest"><b>下载 Windows x64 安装包（~4 MB）</b></a> ·
    <a href="README.en.md">English</a> ·
    <a href="#能力矩阵与边界说明">能力边界</a> ·
    <a href="#如何从零开始搭建自建域名邮箱">自建与共存路由</a> ·
    <a href="#安全与联网透明声明">安全声明</a>
  </p>
  <p>
    <img src="https://img.shields.io/badge/Windows-x64%20(WebView2)-0078D6?logo=windows&logoColor=white" alt="Windows x64" />
    <img src="https://img.shields.io/badge/Tauri-v2-24C8D8?logo=tauri&logoColor=white" alt="Tauri v2" />
    <img src="https://img.shields.io/badge/Vue-3-4FC08D?logo=vuedotjs&logoColor=white" alt="Vue 3" />
    <img src="https://img.shields.io/badge/Rust-Async%20Core-orange?logo=rust&logoColor=white" alt="Rust" />
    <img src="https://img.shields.io/badge/License-MIT-blue" alt="MIT License" />
  </p>
  <p><sub>~4 MB 安装包（依赖 Windows 10/11 内置 WebView2 Runtime） · 纯本地直连 · Windows DPAPI 凭证加密 · 零遥测</sub></p>
</div>

<br />

<p align="center">
  <img src="docs/screenshots/light.png" alt="MuxMail 浅色模式主界面（已脱敏演示数据）" width="100%" />
</p>
<details>
  <summary>查看深色模式界面截图（Soft Obsidian-Slate）</summary>
  <br />
  <img src="docs/screenshots/dark.png" alt="MuxMail 深色模式主界面（已脱敏演示数据）" width="100%" />
</details>

---

## 为什么做 MuxMail？

很多人用 Cloudflare 免费套餐同时搭建了两个极佳的开源域名邮局：
- **[maillab/cloud-mail](https://github.com/maillab/cloud-mail)** —— 适合日常长期通信、多别名收发信的「主力邮局」；
- **[dreamhunter2333/cloudflare_temp_email](https://github.com/dreamhunter2333/cloudflare_temp_email)** —— 适合注册接码、随机二级子域防风控、用完即毁的「临时邮箱」。

**MuxMail** 将两套完全独立的自建邮局整合进一个轻量原生 Windows 桌面客户端：按本方别名严格隔离会话、列表直取验证码、支持对话/文档双阅读模式，并坚持**纯本地运行、零遥测、绝不中转任何用户数据**。

---

## 能力矩阵与边界说明

| 能力项 | 主力邮局 (`cloud-mail`) | 临时邮箱 (`cloudflare_temp_email`) |
| :--- | :--- | :--- |
| **收信与同步** | Rust 原生 `WSS /realtime` 实时推送（代理阻断时自动降级 20s 增量轮询） | 可配 `15s / 30s / 60s / 关闭` 后台轮询，单临时箱拉取最近 **30 封** |
| **写信与回复** | 支持新写信、转发、抄送/密送、底部快捷回复（严格锁定当前封别名、主题与草稿） | 仅收不发（保护主域名发信信誉） |
| **附件处理** | 支持发附件（最多 10 个 / 总计 10 MB）与客户端一键下载 | 列表显示附件元信息，点击跳转自建网页端打开 |
| **建号与接码** | 同步全部本方别名，独立未读角标与按别名隔离的往来对话 | 一键生成/随机二级子域/自定义前缀/导入 JWT；若站点开启 **Turnstile 人机验证**，可在网页端创建后粘贴 JWT 导入 |
| **验证码复制** | 列表与正文固定点击区一键安全复制（不写入 Windows 剪贴板历史） | 同左，悬停管理操作不遮挡验证码芯片 |
| **销毁与移除** | 支持单封与批量删除 | 区分「服务端销毁」与「仅从本机移除」；401 鉴权失败保留本地 JWT 绝不误删 |
| **离线缓存** | 按实例与登录身份隔离缓存（上限 200 封） | 默认**仅本次会话缓存**（退出不落盘验证码，可在设置中关闭） |

---

## 核心特性

- **经典三栏布局 + 双阅读模式**：左侧可折叠导航栏（窄窗自动收起保底阅读区，支持手动展开），中栏固定三行扫读顺序（发件人+时间 / 主题+固定验证码芯片 / 通道芯片+摘要），右栏支持 **Telegram 式双向对话流** 与 **顶对齐单封文档视图** 一键切换。
- **零串线回复与独立草稿**：按本方别名严格切分往来会话，选中邮件即锁定发件账号、父邮件 ID 与主题；快捷回复与完整写信共用同一回复上下文，切换邮件独立保存草稿，账号无法唯一匹配时要求人工选择；发信超时保留草稿并提示先检查「已发送」。
- **高效批量管理 & 右键菜单**：顶栏批量模式或 `Ctrl / Shift` 多选（`Ctrl+A` 全选），支持批量已读、批量删除、收藏夹（`S`）、未读筛选（`U`）与正倒序排序；开启「仅未读」后自动已读不会踢出正在阅读的正文。
- **三层邮件安全沙箱**：DOMPurify 清洗（完整保留 `<section>`/`<article>` 等结构容器内的账单与回执文本，清洗结果为空时自动回退纯文本）+ `<iframe sandbox>` + 默认拦截远程追踪图片。
- **隐私优先的桌面集成**：Windows 原生 Toast 通知默认仅提示来源与数量（不泄露发件人、主题与验证码，可在设置中开启详情）、勿扰模式联动、托盘常驻与全局 `Alt+M` 唤起。

---

## 安全与联网透明声明

### 全部联网行为（仅 3 项，无任何隐藏外联）
1. **主力邮局实例**：仅向用户自行配置的 `cloud-mail` HTTPS/WSS 源发起登录、收发信与实时同步；
2. **临时邮局实例**：仅向用户自行配置的 `cloudflare_temp_email` HTTPS 源发起探测、建号、收信与销毁；
3. **手动检查更新**：绝不在启动时静默联网；仅当用户主动点击「设置 → 数据与更新 → 检查更新」时访问 `api.github.com/repos/0000068/muxmail/releases/latest` 与对应 Release 资产。

### 本地安全加固
- **Windows DPAPI 当前用户加密**：`config.json` 中的主力登录令牌、临时邮局站点密码与所有临时邮箱 JWT 均通过 Windows `CryptProtectData`（当前用户作用域）加密后落盘，升级时自动无损迁移并验证回读。
- **敏感剪贴板保护**：复制验证码与导出临时邮箱 JWT 均调用安全剪贴板接口（`write_secret`），避免写入 Windows 剪贴板历史与云同步，且 JWT 导出收进二级菜单防止误触。
- **更新包双重校验与不可变发布**：发布工作流禁止覆盖已发布的 Release 资产；下载安装前强制校验 `SHA256SUMS.txt`，内置发布者公钥时同时强制校验独立 Ed25519 / Minisign 签名（`SHA256SUMS.txt.sig`）。
- **最小权限 WebView ACL**：`withGlobalTauri: false`，所有原生能力仅通过 25 条经类型与静态契约校验的 Tauri IPC 命令暴露。

---

## 安装与自建指南

### 1. 下载 Windows 安装包
前往 [GitHub Releases](https://github.com/0000068/muxmail/releases/latest) 下载 `MuxMail_*_x64-setup.exe`（NSIS 安装包，支持简体中文/英文，约 4 MB）或 `.msi` 安装包。安装后可在「左下角设置 → 数据与更新」中手动检查并一键原地升级。

### 2. 如何从零开始搭建自建域名邮箱？

> 应用内顶栏右上角内置了交互式《使用与自建域名邮箱指南》，也可参考以下步骤：

1. **准备域名并托管至 Cloudflare**：将个人域名接入 [Cloudflare](https://dash.cloudflare.com) 免费套餐并开启 **Email Routing（电子邮件路由）**。
2. **部署上游开源后端（可只部署其一或两套共存）**：
   - **主力邮局**：[maillab/cloud-mail](https://github.com/maillab/cloud-mail)（[官方文档](https://doc.skymail.ink)），推荐搭配免费 [Resend](https://resend.com) 配置 SPF/DKIM/DMARC 发信；
   - **临时邮箱**：[dreamhunter2333/cloudflare_temp_email](https://github.com/dreamhunter2333/cloudflare_temp_email)（[官方中文文档](https://temp-mail-docs.awsl.uk/zh/)），推荐设置 `PASSWORDS`，可选配置通配 `*` MX 与 `RANDOM_SUBDOMAIN_DOMAINS`。
3. **同域名双邮局共存路由规则示例**：
   - **自定义精确规则**（例如 `me@yourdomain.com`、`work@yourdomain.com`）→ 发送到 `cloud-mail` Worker；
   - **Catch-All 兜底规则** → 发送到 `cloudflare_temp_email` Worker（或给临时邮箱单独使用子域/独立域名）。
4. **连接与首信验证**：在 MuxMail 填入你的域名（自动补全 `https://`）并测试连接，随后用外部邮箱向自己发一封测试信（主力邮局 WSS 实时到达；临时邮箱按轮询间隔拉取，默认 30 秒，也可随时点刷新按钮立即检查）。

---

## 已验证的上游兼容版本

| 上游项目 | 已验证版本 | 依赖的关键接口 |
| :--- | :--- | :--- |
| [maillab/cloud-mail](https://github.com/maillab/cloud-mail) | `v3.6.0` | `/api/login`、`/api/account/list`、`/api/email/list`、`/api/email/latest`、`/api/email/send`、`/api/email/read`、`/api/email/delete`、`/realtime` |
| [dreamhunter2333/cloudflare_temp_email](https://github.com/dreamhunter2333/cloudflare_temp_email) | `v1.14.0` | `/open_api/settings`、`/api/new_address`、`/api/settings`、`/api/parsed_mails`、`/api/mails/{id}/read`、`/api/mails/{id}`、`/api/delete_address` |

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
| `Ctrl + R` | 立即手动刷新当前视图 |
| `Alt + M` | 全局随时唤起或隐藏主窗口（可在设置关闭） |
| `Esc` | 依次关闭弹窗 / 退出批量模式 / 清空搜索 / 隐藏到系统托盘 |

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

- 视觉交互深受现代原生桌面工具与 [Moriafly/SaltUI](https://github.com/Moriafly/SaltUI) 细节质感启发；
- 感谢上游开源项目 [maillab/cloud-mail](https://github.com/maillab/cloud-mail) 与 [dreamhunter2333/cloudflare_temp_email](https://github.com/dreamhunter2333/cloudflare_temp_email)；
- 本项目以 **[MIT License](LICENSE)** 开源。
