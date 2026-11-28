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

**MuxMail** unifies two popular self-hosted Cloudflare Workers email backends into a single **~9 MB native Windows desktop app** (built with Tauri v2, Rust async networking, and a pure-neutral SaltUI Desktop × Telegram Desktop dual-pane interface):

- **[maillab/cloud-mail](https://github.com/maillab/cloud-mail)** — primary multi-alias custom-domain mail server (inbox, sent, quick-reply, compose with attachments, real-time WSS push).
- **[dreamhunter2333/cloudflare_temp_email](https://github.com/dreamhunter2333/cloudflare_temp_email)** — disposable temporary inbox (1-click random subdomain mailboxes, server-side WASM parsed mails, OTP extraction, instant destroy).

You can connect **either one or both**. No backend modifications are required.

---

## Key Features

- **Unified Dual-Pane Workspace**: Search across senders, addresses, subjects, and verification codes (`Ctrl+K`), filter by source (`Ctrl+1/2/3`), navigate via keyboard (`↑/↓` or `j/k`).
- **Bidirectional Sending & Quick-Reply**: Bottom Telegram-style quick-reply bar automatically locks to the incoming email's `accountId` (`Ctrl+Enter` to send); full `ComposeModal` (`Ctrl+N`) supports To / CC / BCC and up to 10 attachments (10 MB).
- **Real-Time Background Sync + Proxy Fallback**: Native Rust `tokio-tungstenite` connects to `WSS /realtime` with matching `Origin` & `Authorization` headers, automatically falling back to 20s incremental polling if a local proxy blocks raw WebSocket tunnels; configurable `15s / 30s / 60s / off` background polling for temporary mailboxes.
- **Native Desktop Integration**: Deduplicated Windows Toast notifications (with OTP highlighting and burst collapsing), system tray unread tooltip, Do-Not-Disturb sync, global `Alt+M` show/hide hotkey, and silent autostart.
- **Instant Offline Cache**: Bounded local cache (up to 200 recent emails) renders immediately on launch and stays readable offline.
- **Built-In Setup Guide & SHA-256 Verified In-App Updates**: Interactive 3-tab guide teaches newcomers how to self-host custom domain email on Cloudflare for free; opt-in manual update check verifies `SHA256SUMS.txt` from GitHub Releases before launching the installer.

---

## Self-Hosting Quick Start

MuxMail is a local client and does not host email accounts. To get started:

1. Point a personal domain to a free [Cloudflare](https://dash.cloudflare.com) account and enable **Email Routing**.
2. Deploy one or both upstream open-source backends:
   - **Primary Mail**: [maillab/cloud-mail](https://github.com/maillab/cloud-mail) ([Docs](https://doc.skymail.ink)) — pair with free [Resend](https://resend.com) for outbound sending.
   - **Temp Mail**: [dreamhunter2333/cloudflare_temp_email](https://github.com/dreamhunter2333/cloudflare_temp_email) ([Docs](https://temp-mail-docs.awsl.uk)) — set `PASSWORDS` to protect your instance and optionally enable `RANDOM_SUBDOMAIN_DOMAINS`.
3. Download MuxMail from [GitHub Releases](https://github.com/0000068/muxmail/releases), enter your `https://...` instance URL(s), and connect. (Full interactive guidance is also built right into the app!)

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
