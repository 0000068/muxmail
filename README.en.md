<div align="center">
  <img src="src-tauri/icons/icon.png" width="96" height="96" alt="MuxMail Logo" />
  <h1>MuxMail</h1>
  <p><b>Lightweight, local-first, zero-telemetry desktop mail client for self-hosted Cloudflare mail servers</b></p>
  <p>
    <a href="README.md">简体中文</a> ·
    <a href="https://github.com/0000068/muxmail/releases">Download</a> ·
    <a href="#self-hosting-quick-start">Self-Hosting Guide</a> ·
    <a href="#security--zero-telemetry">Security</a>
  </p>
</div>

---

## Overview

**MuxMail** unifies two popular self-hosted Cloudflare Workers email backends into a single **~4 MB native Windows installer** (built with Tauri v2, Rust async networking, and a calm, editorial 3-column desktop mail interface):

- **[maillab/cloud-mail](https://github.com/maillab/cloud-mail)** — primary multi-alias custom-domain mail server (inbox, sent, quick-reply, forward, compose with attachments, real-time WSS push).
- **[dreamhunter2333/cloudflare_temp_email](https://github.com/dreamhunter2333/cloudflare_temp_email)** — disposable temporary inbox (1-click random subdomain mailboxes, server-side WASM parsed mails, inline OTP copy, instant destroy).

You can connect **either one or both**, with bare-domain `https://` auto-completion and zero backend modifications required.

---

## Key Features

- **3-Column Layout + Telegram-Style Two-Way Chat Reader**: Permanent collapsible left navigation rail (Compose, All Inbox, Starred, Sent, per-account unread badges, 1-click temp mailbox generator & vault), focused full-height mail list, and a **Telegram-style two-way conversation canvas** (chronological incoming/outgoing bubbles grouped by contact & date pills, compact chat bubbles for short replies, auto-expanded rich HTML cards for newsletters/OTP mails, instant switch between Chat / Single view, and sleek bottom composer).
- **Batch Management & Context Menus**: Toggle batch mode or use `Ctrl+Click` / `Shift+Click` (`Ctrl+A` select all) for batch mark-read and batch delete across both backends; 1-click mark-all-read, clear-all temp mailboxes, sort order toggle, and frosted right-click context menus.
- **Starred Emails & 1-Click Inline OTP Copy**: Star any primary or temporary email (`S`) into your local Starred view; copy detected verification codes directly from the list row without even opening the email, and filter unread (`U`).
- **Quick-Reply, Forward & Emoji Picker**: Bottom quick-reply bar locks to the incoming `accountId` (`Ctrl+Enter` to send); includes a built-in lightweight Emoji picker in both Quick-Reply and `ComposeModal` (`Ctrl+N`), plus Forward, Copy Body, Copy Verification Link, CC/BCC, and up to 10 attachments (10 MB).
- **Real-Time Background Sync + Proxy Fallback**: Native Rust `tokio-tungstenite` connects to `WSS /realtime` with matching `Origin` & `Authorization` headers, automatically falling back to 20s incremental polling if a proxy blocks WebSocket tunnels; configurable `15s / 30s / 60s / off` polling for temporary mailboxes.
- **Native Desktop Integration**: Deduplicated Windows Toast notifications, system tray unread tooltip, Do-Not-Disturb sync, global `Alt+M` show/hide hotkey, and silent autostart.
- **Instant Offline Cache & Lossless In-App Updates**: Bounded 200-mail local cache renders immediately on startup; 2-column Settings includes opt-in GitHub Releases check with **SHA-256 verification** and automatic passive in-place updates (`/P /UPDATE /R`) that preserve all local config, caches, and autostart entries.

---

## Self-Hosting Quick Start

MuxMail is a local client and does not host email accounts. To get started (an interactive 3-tab guide is also built right into the app's top-right guide icon):

1. Point a personal domain to a free [Cloudflare](https://dash.cloudflare.com) account and enable **Email Routing**.
2. Deploy one or both upstream open-source backends:
   - **Primary Mail**: [maillab/cloud-mail](https://github.com/maillab/cloud-mail) ([Docs](https://doc.skymail.ink)) — pair with free [Resend](https://resend.com) for outbound sending.
   - **Temp Mail**: [dreamhunter2333/cloudflare_temp_email](https://github.com/dreamhunter2333/cloudflare_temp_email) ([Docs](https://temp-mail-docs.awsl.uk)) — set `PASSWORDS` to protect your instance and optionally enable `RANDOM_SUBDOMAIN_DOMAINS`.
3. Download MuxMail from [GitHub Releases](https://github.com/0000068/muxmail/releases), enter your instance domain(s) (`https://` auto-completed), and connect.

---

## Security & Zero-Telemetry

- **Zero Telemetry / Zero Relay**: All mail traffic goes directly from your machine to the HTTPS origin(s) you configure, enforced by a Rust origin allowlist.
- **Opt-In Updates Only**: MuxMail never phones home on startup. GitHub Releases is contacted only when you explicitly click **Check for Updates**, and downloaded installers must pass strict `SHA-256` verification against `SHA256SUMS.txt`.
- **Sandboxed HTML Reading**: DOMPurify sanitization + restricted `<iframe sandbox>` + remote tracking image blocker enabled by default.

---

## Development

```bash
npm install
npm run typecheck
npm run build
node scripts/review-rust.mjs
npx tauri dev
```

Licensed under the **[MIT License](LICENSE)**.
