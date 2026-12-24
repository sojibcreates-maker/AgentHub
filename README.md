<div align="center">
  <a href="https://github.com/sojibcreates-maker/AgentHub/releases/latest">
    <img src="docs/assets/banner.jpg" alt="AgentHub — Open-Source Multi-Agent AI Workspace & Privacy Browser for Android, Linux, Windows, and macOS" width="100%" />
  </a>

  <h1>AgentHub — Multi-Agent AI Workspace &amp; Privacy Browser</h1>
  <p>
    <strong>Manage multiple AI accounts, run multi-agent group chats, browse privately with a built-in ad shield, and sync across Android, Linux, Windows, and macOS.</strong>
  </p>

  <p>
    <a href="https://github.com/sojibcreates-maker/AgentHub/releases/latest">
      <img src="https://img.shields.io/github/v/release/sojibcreates-maker/AgentHub?style=flat-square&color=6366f1&label=Latest%20Release" alt="Latest Release" />
    </a>
    <a href="https://github.com/sojibcreates-maker/AgentHub/releases">
      <img src="https://img.shields.io/github/downloads/sojibcreates-maker/AgentHub/total?style=flat-square&color=22d3ee&label=Downloads" alt="Total Downloads" />
    </a>
    <a href="https://github.com/sojibcreates-maker/AgentHub/stargazers">
      <img src="https://img.shields.io/github/stars/sojibcreates-maker/AgentHub?style=flat-square&color=f59e0b" alt="GitHub Stars" />
    </a>
    <img src="https://img.shields.io/badge/Platforms-Android%20%7C%20Linux%20%7C%20Windows%20%7C%20macOS-8b5cf6?style=flat-square" alt="Supported Platforms" />
    <img src="https://img.shields.io/badge/Built%20with-Tauri%20v2%20%2B%20Rust-10b981?style=flat-square" alt="Built with Tauri v2 and Rust" />
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/License-Apache--2.0-3b82f6?style=flat-square" alt="Apache-2.0 License" />
    </a>
  </p>

  <p>
    <a href="#-download--install">Download</a> •
    <a href="#-screenshots">Screenshots</a> •
    <a href="#-key-features">Features</a> •
    <a href="#-architecture">Architecture</a> •
    <a href="#-build-from-source">Build</a> •
    <a href="#-faq">FAQ</a>
  </p>
</div>

---

## What is AgentHub?

**AgentHub** is an open-source, cross-platform **multi-agent AI workspace and multi-account manager** engineered with **Tauri v2**, **Rust**, **TypeScript**, and native WebView session isolation.

Instead of juggling dozens of browser tabs, cookies, and logins, AgentHub brings **ChatGPT, Claude, Gemini, DeepSeek, Perplexity, Grok, Qwen, Poe, Muse, Hark, Cue**, and **custom AI agents** into a single fast, privacy-first application — complete with **multi-agent group chats**, **quota health tracking**, an **offline-ready Built-In AI assistant**, an **Ad-Shield Privacy Browser**, **encrypted multi-device sync**, and **one-tap GitHub auto-updates**.

Available natively for **Android (APK)**, **Linux (AppImage &amp; DEB)**, **Windows (NSIS installer)**, and **macOS (DMG)**.

---

## 📥 Download & Install

Grab the latest verified release (**`v1.0.12`**) directly from [GitHub Releases](https://github.com/sojibcreates-maker/AgentHub/releases/tag/v1.0.12):

| Platform | Format | Direct Download | Notes |
| :--- | :--- | :--- | :--- |
| **Android** | `.apk` (arm64) | [AgentHub-v1.0.12-android-release.apk](https://github.com/sojibcreates-maker/AgentHub/releases/download/v1.0.12/AgentHub-v1.0.12-android-release.apk) | Signed release APK (Android 7.0+ / API 24+) |
| **Linux** | `.AppImage` | [AgentHub-v1.0.12-linux-amd64.AppImage](https://github.com/sojibcreates-maker/AgentHub/releases/download/v1.0.12/AgentHub-v1.0.12-linux-amd64.AppImage) | Portable universal x86_64 bundle |
| **Linux** | `.deb` | [AgentHub-v1.0.12-linux-amd64.deb](https://github.com/sojibcreates-maker/AgentHub/releases/download/v1.0.12/AgentHub-v1.0.12-linux-amd64.deb) | Debian / Ubuntu / Linux Mint installer |
| **Windows** | `-setup.exe` | [AgentHub-v1.0.12-windows-setup.exe](https://github.com/sojibcreates-maker/AgentHub/releases/download/v1.0.12/AgentHub-v1.0.12-windows-setup.exe) | NSIS installer for Windows 10/11 |
| **macOS** | `.dmg` | [AgentHub-v1.0.12-macos.dmg](https://github.com/sojibcreates-maker/AgentHub/releases/download/v1.0.12/AgentHub-v1.0.12-macos.dmg) | macOS 14+ (Intel x86_64; runs on Apple Silicon via Rosetta 2) |
| **Auto-Updater** | `latest.json` | [latest.json](https://github.com/sojibcreates-maker/AgentHub/releases/download/v1.0.12/latest.json) | SHA-256 checksums &amp; release metadata |

> **Tip:** Once installed, open **Settings → Check for Updates** to pull new versions directly from GitHub Releases with SHA-256 verification.

---

## 📸 Screenshots

Designed with dual **Obsidian Dark** and **Alabaster Light** themes, glassmorphic navigation, responsive bottom sheets, and live quota visualizations across desktop and mobile.

### Desktop — Windows, Linux &amp; macOS

#### 🪟 Windows (Obsidian Dark — Quota &amp; Sign-In Dashboard)
<p align="center">
  <img src="docs/screenshots/desktop-windows.png" alt="AgentHub Desktop on Windows showing the Quota and Sign-In Dashboard across Muse, Hark, Gemini, and Cue accounts" width="100%" />
</p>

#### 🐧 Linux (Alabaster Light — Built-in Brain &amp; Local/Cloud Models)
<p align="center">
  <img src="docs/screenshots/desktop-linux.png" alt="AgentHub Desktop on Linux in Alabaster Light mode showing Built-in Brain configuration with OpenAI, OpenRouter, DeepSeek, Gemini, and Ollama presets" width="100%" />
</p>

#### 🍎 macOS (Obsidian Dark — Multi-Agent Group Chat &amp; Orchestration)
<p align="center">
  <img src="docs/screenshots/desktop-macos.png" alt="AgentHub Desktop on macOS showing a live multi-agent group chat with Gemini and Hark, Command-K palette, and Parallel/Review/Relay/Commander modes" width="100%" />
</p>

### Mobile (Android) — Chats &amp; Multi-Agent Workspace
<table>
  <tr>
    <th align="center">Chats — Obsidian Dark</th>
    <th align="center">Chats — Alabaster Light</th>
    <th align="center">Accounts &amp; Quota Health</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/screenshots/chats-dark.png" alt="AgentHub Chats screen in Obsidian Dark mode showing quick launch AI accounts and multi-agent group chat" width="260" /></td>
    <td align="center"><img src="docs/screenshots/chats-light.png" alt="AgentHub Chats screen in Alabaster Light mode" width="260" /></td>
    <td align="center"><img src="docs/screenshots/accounts-dark.png" alt="AgentHub Accounts screen showing quota health ring gauge and per-account usage bars" width="260" /></td>
  </tr>
</table>

### Studio, Built-In Privacy Browser &amp; Built-In AI
<table>
  <tr>
    <th align="center">Studio — Obsidian Dark</th>
    <th align="center">Studio — Alabaster Light</th>
    <th align="center">Settings &amp; Sync</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/screenshots/studio-dark.png" alt="AgentHub Studio Command Center with Built-In Privacy Browser and AgentHub Built-In AI in dark mode" width="260" /></td>
    <td align="center"><img src="docs/screenshots/studio-light.png" alt="AgentHub Studio Command Center in light mode" width="260" /></td>
    <td align="center"><img src="docs/screenshots/settings-dark.png" alt="AgentHub Settings screen showing theme toggle, density, performance mode, and encrypted sync" width="260" /></td>
  </tr>
</table>

### Developer Profile &amp; One-Tap GitHub Updater
<table>
  <tr>
    <th align="center">In-App GitHub Updater</th>
    <th align="center">Developer Profile</th>
  </tr>
  <tr>
    <td align="center"><img src="docs/screenshots/updates-modal.png" alt="AgentHub Check for Updates modal syncing directly from GitHub Releases" width="260" /></td>
    <td align="center"><img src="docs/screenshots/developer-modal.png" alt="AgentHub Developer Profile modal for Md Sojib Hossain" width="260" /></td>
  </tr>
</table>

---

## ✨ Key Features

### 🤖 Multi-Account AI Manager &amp; Quota Dashboard
- **Isolated Session Profiles** — Run multiple accounts side-by-side without cookie collisions or forced logouts.
- **Broad AI Provider Support** — Works with **ChatGPT, Claude, Gemini, DeepSeek, Perplexity, Grok, Qwen, Poe, Muse, Hark, Cue**, plus custom web or API/CLI agents.
- **Live Quota Health Ring** — Track remaining usage, reset windows, active alerts, and low-quota warnings across every connected account.
- **Per-Account Proxy Routing** — Assign dedicated proxy pools (`sing-box` sidecar support on desktop) to individual accounts.

### 💬 Multi-Agent Group Chats &amp; Studio Command Center
- **Collaborative Group Orchestration** — Combine multiple AI models in one thread with `@mention` routing, broadcast prompts, and shared context.
- **Slash Prompt Toolkit** — Reusable prompt shortcuts (`/sum`, `/code`, `/fix`, `/plan`, and custom templates) for faster daily workflows.
- **AgentHub Built-In AI** — Offline-ready assistant trained specifically for AgentHub navigation, workflow setup, proxies, troubleshooting, and diagnostics.

### 🛡️ Built-In Privacy Browser (Ad Shield &amp; Night Reader)
- **Omnibar &amp; Instant Search** — Enter URLs or search queries directly with HTTPS lock indicators and live progress tracking.
- **Ad &amp; Tracker Shield** — Built-in domain blocker with live blocked-tracker counts and one-tap toggle.
- **Night Reader Mode** — Clean CSS dark mode injected onto bright web pages for comfortable late-night reading.
- **Find in Page, Bookmarks &amp; History** — Fast in-page search (`Previous` / `Next`), saved bookmarks, quick AI chips (`Perplexity`, `ChatGPT`, `Google`, `Claude`, `Gemini`), Desktop/Mobile UA toggle, and one-tap cookie/cache wipe.

### 🔄 Encrypted Multi-Device Sync &amp; GitHub Auto-Updates
- **Zero-Lock-In Sync** — Synchronize accounts, prompts, and settings across devices via **LAN QR pairing**, **WebDAV**, or **self-hosted sync servers** (`sync-server/` &amp; `sync-server-cf/`).
- **SHA-256 Verified Auto-Updater** — Automatically fetches `latest.json` from GitHub Releases, validates file integrity, and launches the native installer.
- **Automated 4-Platform CI/CD** — Every release is built natively on GitHub Actions runners for Android, Linux, Windows, and macOS.

---

## 🏗️ Architecture

```mermaid
flowchart LR
    UI["TypeScript + Vite UI\n(Obsidian Dark / Alabaster Light)"] --> IPC["Tauri v2 IPC Bridge"]
    IPC --> Core["Rust Core Engine\n(Accounts, Group Chats, Updater, Built-In AI)"]
    Core --> DB["Local SQLite Storage\n& Encrypted Backup"]
    Core --> Web["Isolated WebViews\n& Built-In Privacy Browser"]
    Core --> Proxy["Proxy Pools / sing-box Sidecar\n(Desktop)"]
    Core --> Sync["LAN QR / WebDAV / Self-Hosted Sync"]
    Core --> GH["GitHub Releases\n(latest.json + SHA-256)"]
```

---

## 🧰 Tech Stack

| Layer | Technologies |
| :--- | :--- |
| **Desktop &amp; Mobile Shell** | [Tauri v2](https://tauri.app/), Native Android WebView &amp; Kotlin/Java bridge |
| **Core Backend** | [Rust](https://www.rust-lang.org/), `tokio`, `reqwest`, `rusqlite`, `serde` |
| **Frontend UI** | TypeScript, Vite, modern CSS design system (Obsidian Dark &amp; Alabaster Light) |
| **Networking &amp; Privacy** | Isolated session cookies, Ad &amp; Tracker Shield, `sing-box` proxy routing |
| **CI/CD &amp; Distribution** | GitHub Actions (`android`, `linux`, `windows`, `macos`), unified `latest.json` |

---

## 🛠️ Build from Source

### Prerequisites
- **Node.js 22+** and `npm`
- **Rust (stable)** via `rustup`
- **Android builds:** Java 17+, Android SDK (`platforms;android-36`, `build-tools;35.0.0`, `ndk;28.2.13676358`), and `aarch64-linux-android` Rust target
- **Linux builds:** `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libssl-dev`, `libxdo-dev`, `libpipewire-0.3-dev`, `patchelf`

### Commands

```bash
# 1. Clone the repository
git clone https://github.com/sojibcreates-maker/AgentHub.git
cd AgentHub

# 2. Install frontend dependencies
npm ci

# 3. Run frontend type-check & production build
npx tsc --noEmit && npm run build

# 4a. Build Android Release APK
npm run tauri -- android init --ci
node scripts/sync-android-resources.mjs
npm run tauri -- android build --apk --target aarch64 --ci

# 4b. Build Linux (.AppImage & .deb)
NO_STRIP=true npm run tauri -- build --bundles appimage,deb --ci

# 4c. Build Windows (NSIS -setup.exe)
npm run tauri -- build --bundles nsis --ci

# 4d. Build macOS (.dmg)
npm run tauri -- build --bundles dmg --ci
```

---

## ❓ FAQ

<details>
<summary><strong>Is AgentHub free and open source?</strong></summary>
Yes. AgentHub is 100% open source and licensed under the <a href="LICENSE">Apache-2.0 License</a>. All source code and automated release builds are publicly verifiable in this repository.
</details>

<details>
<summary><strong>Which AI platforms does AgentHub support?</strong></summary>
AgentHub supports isolated multi-account management for ChatGPT, Claude, Gemini, DeepSeek, Perplexity, Grok, Qwen, Poe, Muse, Hark, Cue, and any custom AI web app or API/CLI agent you add.
</details>

<details>
<summary><strong>How do I update AgentHub to the latest version?</strong></summary>
Open <strong>Settings → Check for Updates</strong> inside the app. AgentHub checks <code>latest.json</code> on GitHub Releases, verifies the SHA-256 checksum, downloads the matching package for your OS, and launches the installer.
</details>

<details>
<summary><strong>Does the macOS build work on Apple Silicon (M1/M2/M3/M4)?</strong></summary>
Yes. The published <code>.dmg</code> is built for Intel x86_64 macOS 14+ and runs smoothly on Apple Silicon Macs using Rosetta 2.
</details>

<details>
<summary><strong>How is my data stored and synced?</strong></summary>
All account sessions, prompt templates, and notes are stored locally on your device. Cross-device sync is completely optional and supports encrypted LAN QR pairing, WebDAV, or your own self-hosted sync server.
</details>

<details>
<summary><strong>How does the Built-In Privacy Browser protect privacy?</strong></summary>
It runs inside an isolated WebView session with a built-in Ad &amp; Tracker Shield, HTTPS indicators, Desktop/Mobile User-Agent switching, Night Reader Mode, and one-tap cookie and cache wiping.
</details>

---

## 👤 Developer

**Md Sojib Hossain** — App Developer &amp; Creator
- GitHub: [@sojibcreates-maker](https://github.com/sojibcreates-maker)
- Repository: [sojibcreates-maker/AgentHub](https://github.com/sojibcreates-maker/AgentHub)
- Releases: [AgentHub Releases](https://github.com/sojibcreates-maker/AgentHub/releases)

---

## 🤝 Contributing &amp; Security

- Found a bug or want a feature? Open an issue or check [CONTRIBUTING.md](CONTRIBUTING.md).
- To report a security vulnerability privately, please review [SECURITY.md](SECURITY.md).

## 📄 License

Licensed under the [Apache License 2.0](LICENSE).

---

<div align="center">
  <sub>If AgentHub saves you time, please consider giving the repository a ⭐ on GitHub!</sub>
</div>
