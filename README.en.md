<div align="center">
  <img src="src-tauri/icons/icon.png" width="88" height="88" alt="MuxMail Logo" />
  <h1>MuxMail</h1>
  <p><b>Lightweight, local-first, zero-telemetry Windows desktop mail client for self-hosted Cloudflare mail servers</b></p>
  <p>
    <a href="https://github.com/0000068/muxmail/releases/latest"><b>Download Windows x64 (~4 MB)</b></a> ·
    <a href="README.md">简体中文</a> ·
    <a href="#capability-matrix">Capabilities</a> ·
    <a href="#self-hosting--same-domain-routing">Self-Hosting Guide</a> ·
    <a href="#security--network-transparency">Security</a>
  </p>
  <p><sub>~4 MB NSIS/MSI installer (uses built-in Windows WebView2) · Windows DPAPI encrypted credentials · Zero telemetry</sub></p>
</div>

<br />

<p align="center">
  <img src="docs/screenshots/light.png" alt="MuxMail Light Theme Showcase (Synthetic Data)" width="100%" />
</p>
<details>
  <summary>View Dark Theme Screenshot (Soft Obsidian-Slate)</summary>
  <br />
  <img src="docs/screenshots/dark.png" alt="MuxMail Dark Theme Showcase (Synthetic Data)" width="100%" />
</details>

---

## Overview

**MuxMail** unifies two popular self-hosted Cloudflare Workers email backends into a single lightweight Windows desktop client (Tauri v2 + Vue 3 + Rust):

- **[maillab/cloud-mail](https://github.com/maillab/cloud-mail)** — primary multi-alias custom-domain mail server (inbox, sent, quick-reply, forward, compose with attachments, real-time WSS push).
- **[dreamhunter2333/cloudflare_temp_email](https://github.com/dreamhunter2333/cloudflare_temp_email)** — disposable temporary inbox (1-click random subdomain mailboxes, server-side WASM parsed mails, stationary inline OTP copy, safe destroy/local-remove).

You can connect **either one or both**, with bare-domain `https://` auto-completion and zero backend modifications required.

---

## Capability Matrix

| Capability | Primary Mail (`cloud-mail`) | Temp Mail (`cloudflare_temp_email`) |
| :--- | :--- | :--- |
| **Sync & Push** | Native Rust `WSS /realtime` push (auto-falls back to 20s polling with 429 `Retry-After` backoff) | Configurable `15s / 30s / 60s / off` polling, up to **30** recent messages per temp address |
| **Sending & Reply** | Full compose, forward, CC/BCC, and quick-reply strictly locked to the selected alias, parent email ID & subject with isolated per-target drafts | Receive-only (protects custom domain sender reputation) |
| **Attachments** | Send up to 10 files (10 MB total) and download directly in-app | Lists attachment metadata; opens in your self-hosted web app |
| **Address Creation** | Syncs all primary aliases with per-alias unread badges and alias-scoped threads | 1-click random / subdomain / custom prefix / JWT import (if Turnstile is enabled on your server, create in web UI and import the JWT) |
| **OTP & Secrets** | Stationary inline OTP chip (never hidden on hover) using secret clipboard (`write_secret`) | Same; JWT copy is placed in secondary menu and uses secret clipboard |
| **Delete / Destroy** | Single and batch deletion | Distinguishes remote destroy vs. local-only removal; keeps local JWT intact on `401` auth errors |
| **Offline Cache** | Owner-scoped (`origin + email`) bounded 200-mail cache | Session-only by default (does not persist OTPs to disk; toggleable in Settings) |

---

## Security & Network Transparency

### All Outbound Network Actions (Strictly 3, Zero Telemetry)
1. **Your Primary Mail Instance**: Direct HTTPS/WSS calls only to the origin you configured.
2. **Your Temp Mail Instance**: Direct HTTPS calls only to the origin you configured.
3. **Opt-In Update Check**: Never phones home on startup; contacts `api.github.com/repos/0000068/muxmail/releases/latest` only when you manually click **Check for Updates**.

### Hardening Details
- **Windows DPAPI Credential Encryption**: Primary token, temp site password, and every temp mailbox JWT are encrypted on disk via Windows `CryptProtectData` (current-user scope), with automatic round-trip verified migration.
- **Privacy-Safe Notifications**: Desktop Toast notifications hide sender, subject, and OTP details by default (opt-in toggle in Settings).
- **Immutable Releases & Dual Verification**: Release workflow refuses to overwrite existing release assets; updater enforces `SHA256SUMS.txt` integrity and verifies independent Ed25519 / Minisign signatures (`SHA256SUMS.txt.sig`) when a publisher public key is embedded at build time.
- **Sandboxed HTML Rendering**: DOMPurify preserves structural containers (`<section>`, `<article>`, etc.) with plain-text fallback, rendered inside `<iframe sandbox>` with remote image blocking enabled by default.

---

## Self-Hosting & Same-Domain Routing

1. Add your domain to [Cloudflare](https://dash.cloudflare.com) (free plan) and enable **Email Routing**.
2. Deploy one or both upstream projects:
   - **Primary**: [maillab/cloud-mail](https://github.com/maillab/cloud-mail) ([Docs](https://doc.skymail.ink)) — tested with `v3.6.0`.
   - **Temp**: [dreamhunter2333/cloudflare_temp_email](https://github.com/dreamhunter2333/cloudflare_temp_email) ([Docs](https://temp-mail-docs.awsl.uk)) — tested with `v1.14.0`.
3. **Running Both on One Domain**:
   - Route specific named addresses (e.g. `me@yourdomain.com`, `work@yourdomain.com`) via **Custom Address Rules** → `cloud-mail` Worker.
   - Route **Catch-All** → `cloudflare_temp_email` Worker (or assign a dedicated subdomain/domain to temp mail).
4. Connect in MuxMail and send a test email from an external mailbox to verify end-to-end routing.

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
