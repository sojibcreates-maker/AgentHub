<div align="center">
  <img src="public/logos/app-logo.svg" alt="AgentHub Logo" width="96" height="96" />
  <h1>AgentHub</h1>
  <p><b>Modern Multi-Agent AI Workspace & Built-In Privacy Browser for Android</b></p>

  <p>
    <a href="https://github.com/sojibcreates-maker/AgentHub/releases/latest">
      <img src="https://img.shields.io/github/v/release/sojibcreates-maker/AgentHub?style=flat-square&color=6366f1&label=Latest%20APK" alt="Latest Release" />
    </a>
    <img src="https://img.shields.io/badge/Platform-Android%20(Tauri%20v2)-22d3ee?style=flat-square" alt="Android" />
    <img src="https://img.shields.io/badge/Language-100%25%20English-10b981?style=flat-square" alt="Language" />
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/License-Apache--2.0-blue?style=flat-square" alt="License" />
    </a>
  </p>
</div>

---

## Overview

**AgentHub** is a redesigned, Android-first multi-agent AI workspace built with **Tauri v2**, **Rust**, **TypeScript**, and native **Android WebView** controls. It brings all your AI accounts, multi-agent group chats, creative Studio workflows, encrypted sync, a powerful **Built-In Privacy Browser**, and **one-tap GitHub Auto-Updates** together into a clean Obsidian Dark & Alabaster Light experience.

---

## Key Features

### 1. Built-In Privacy Browser
A full native toolbar embedded directly inside AgentHub's isolated WebView activity:
- **Omnibar & Google Search** — Type any domain/URL or search query directly from the header bar with HTTPS lock indicator and real-time progress bar.
- **Ad & Tracker Shield** — Built-in domain blocker with a live blocked-tracker badge count and quick toggle.
- **Bookmarks, Quick AI Sites & History** — Save favorite URLs (`SharedPreferences`), inspect recent browsing history, or jump directly to AI sites in one tap.
- **Night Reader Mode** — Inject dark-mode CSS onto bright web pages cleanly.
- **Find in Page** — Highlight and step through matches (`Previous` / `Next`) on any loaded page.
- **Desktop / Mobile UA Toggle & Privacy Wipe** — Switch between Mobile and Desktop User-Agent strings and clear site cache & cookies at any time.

### 2. Multi-Agent Workspace & Studio
- **Multi-Account Management** — Isolated WebView profiles and proxy routing per AI account (`ChatGPT`, `Claude`, `Gemini`, `DeepSeek`, `Grok`, `Perplexity`, `Qwen`, `Poe`, `Doubao`, and custom sites).
- **Direct & Multi-Agent Group Chats** — Run side-by-side prompts or collaborative `@mention` orchestrations across multiple models.
- **Studio & Quick Command Palette** — Fast access (`Open Built-In Privacy Browser`, `Check for App Updates`, quick notes, workflows, and Studio shortcuts).

### 3. Modern Obsidian Dark Identity
- Custom **Hexagonal Nexus 'A' Prism** app icon, round adaptive launcher icon, dark Material splash/theme, and mobile-first responsive navigation (`Chats`, `Studio`, `Accounts`, `Settings`).
- Clean English interface throughout the UI, Rust core, and native Android controls.

### 4. GitHub Auto-Update & CI Release Pipeline
- **In-App Updater** (`Settings -> App Updates`): Checks `https://github.com/sojibcreates-maker/AgentHub/releases/latest/download/latest.json`, verifies SHA-256 integrity, downloads the APK, and opens the Android system installer automatically.
- **Automated Releases**: Every push to `main` builds, signs, generates `latest.json`, and publishes a new GitHub Release via [`.github/workflows/android-auto-release.yml`](.github/workflows/android-auto-release.yml).

---

## Download & Install

1. Open the [**Releases**](https://github.com/sojibcreates-maker/AgentHub/releases/latest) page and download the signed `.apk`.
2. Install it on your Android device (allow *Install unknown apps* if prompted).
3. Future updates arrive automatically inside **Settings -> App Updates**.

---

## Local Development (Android)

### Prerequisites
- **Node.js 22+**, **Rust (stable)** with `aarch64-linux-android` target
- **Android SDK** (`platforms;android-36`, `build-tools;35.0.0`, `ndk;28.2.13676358`) and **Java 17+**

### Build Commands

```bash
# Install dependencies
npm install

# Initialize & sync Android resources
npm run tauri -- android init --ci
node scripts/sync-android-resources.mjs

# Build universal Android Release APK
npm run tauri -- android build --apk --target aarch64 --ci
```

---

## License

Licensed under the [Apache-2.0 License](LICENSE).
