# Security Policy

## Supported Versions

| Version | Supported |
| :--- | :--- |
| `v1.0.12` (Latest) | ✅ Yes |
| Older versions | ❌ Please upgrade via **Settings → Check for Updates** |

## Reporting a Vulnerability

If you discover a security vulnerability in **AgentHub**, please **do not** disclose it in a public GitHub issue.

Instead:
1. Use GitHub's **Private Vulnerability Reporting** feature on the repository's **Security** tab (or contact [@sojibcreates-maker](https://github.com/sojibcreates-maker)).
2. Include a clear description, affected platform/version, reproduction steps, and potential impact.

## Release Integrity

Every official release published by GitHub Actions includes a [`latest.json`](https://github.com/sojibcreates-maker/AgentHub/releases/latest/download/latest.json) manifest containing **SHA-256 checksums** for Android (`.apk`), Linux (`.AppImage`), Windows (`.exe`), and macOS (`.dmg`) artifacts. The built-in updater verifies checksums before launching any installer.
