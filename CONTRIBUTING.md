# Contributing to AgentHub

Thank you for your interest in improving **AgentHub**! Contributions, bug reports, UI polish, and documentation updates are always welcome.

## Reporting Bugs & Requesting Features

1. Search [existing issues](https://github.com/sojibcreates-maker/AgentHub/issues) first to avoid duplicates.
2. Include your **AgentHub version** (e.g. `v1.0.12`), **platform** (Android / Linux / Windows / macOS), steps to reproduce, and screenshots if relevant.
3. Never paste private API keys, cookies, or session tokens into public issues.

## Pull Request Workflow

1. Fork this repository and create a branch from `main` (e.g. `fix/quota-bar-overflow`).
2. Keep changes focused and verify the frontend build before pushing:
   ```bash
   npm ci
   npx tsc --noEmit && npm run build
   ```
3. For Rust changes under `src-tauri/`, ensure changes stay cross-platform compatible (`android`, `linux`, `windows`, `macos`).
4. Open a Pull Request describing *what* changed and *why*.

## Code Guidelines

- Keep all user-facing strings, comments, and error messages in clear **English**.
- Respect both **Obsidian Dark** and **Alabaster Light** themes for any UI changes.
- Preserve existing `tauri.conf.json` identifier (`com.ldjx.accountmanager`) so in-place Android upgrades remain seamless.
- Never rename `.github/workflows/android-auto-release.yml` (preserves monotonic release version numbering).

## License

By contributing, you agree that your contributions will be licensed under the [Apache-2.0 License](LICENSE).
