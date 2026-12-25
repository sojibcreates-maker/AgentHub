import type { AccountRecord, ManagerSnapshot } from "./types";

export const ICON_NAV_CHATS = `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M21 11.5a8.38 8.38 0 0 1-.9 3.8 8.5 8.5 0 0 1-7.6 4.7 8.38 8.38 0 0 1-3.8-.9L3 21l1.9-5.7a8.38 8.38 0 0 1-.9-3.8 8.5 8.5 0 0 1 4.7-7.6 8.38 8.38 0 0 1 3.8-.9h.5a8.48 8.48 0 0 1 8 8v.5z"/></svg>`;

export const ICON_NAV_ACCOUNTS = `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="3"/><circle cx="9" cy="10" r="2"/><path d="M15 8h3"/><path d="M15 12h3"/><path d="M7 16c.6-1.4 1.9-2 3-2s2.4.6 3 2"/></svg>`;

export const ICON_NAV_STUDIO = `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="7" height="7" rx="2"/><rect x="14" y="3" width="7" height="7" rx="2"/><rect x="14" y="14" width="7" height="7" rx="2"/><rect x="3" y="14" width="7" height="7" rx="2"/></svg>`;

export const ICON_NAV_SETTINGS = `<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>`;

export const ICON_CMD_SPARK = `<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M13 2L4.09 12.97A1 1 0 0 0 4.86 14.5H11l-1 7.5 8.91-10.97A1 1 0 0 0 18.14 9.5H13l1-7.5z"/></svg>`;

export const ICON_BROADCAST = `<svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="M22 2 11 13"/><path d="M22 2 15 22l-4-9-9-4 20-7z"/></svg>`;

export interface StarterPromptPreset {
  shortcut: string;
  title: string;
  content: string;
}

export const STARTER_PROMPT_PACK: readonly StarterPromptPreset[] = [
  {
    shortcut: "sum",
    title: "Executive Summary",
    content: "Summarize the key points, decisions, and action items below in concise bullet points:",
  },
  {
    shortcut: "code",
    title: "Clean Code Review",
    content: "Review the code below for bugs, edge cases, security issues, and performance improvements. Provide concrete fixes:",
  },
  {
    shortcut: "fix",
    title: "Debug & Root Cause",
    content: "Analyze this error and trace the likely root cause. Give me the minimal safe fix and verification steps:",
  },
  {
    shortcut: "plan",
    title: "Step-by-Step Plan",
    content: "Break this goal down into an actionable, prioritized implementation plan with milestones and potential risks:",
  },
  {
    shortcut: "rewrite",
    title: "Polish & Clarify",
    content: "Rewrite the text below to be clearer, sharper, and professional while preserving the original meaning:",
  },
  {
    shortcut: "explain",
    title: "Clear Breakdown",
    content: "Explain the following concept clearly with an intuitive analogy and a practical example:",
  },
];

export interface MobileAccountHealthSummary {
  total: number;
  healthy: number;
  lowQuota: number;
  needsAttention: number;
  avgRemainingPct: number | null;
}

export function computeMobileAccountHealth(
  state: ManagerSnapshot,
  isLimitedFn: (acc: AccountRecord) => boolean,
  isLowFn: (acc: AccountRecord) => boolean,
  hasErrorFn: (state: ManagerSnapshot, acc: AccountRecord) => boolean
): MobileAccountHealthSummary {
  const enabledIds = new Set(state.providers.filter((p) => p.enabled).map((p) => p.id));
  const accounts = state.accounts.filter((a) => enabledIds.has(a.providerId));
  let healthy = 0;
  let lowQuota = 0;
  let needsAttention = 0;
  let pctSum = 0;
  let pctCount = 0;

  for (const acc of accounts) {
    const loggedOut = acc.authState === "logged_out";
    const err = hasErrorFn(state, acc);
    const limited = isLimitedFn(acc);
    const low = isLowFn(acc);

    if (loggedOut || err || limited) {
      needsAttention += 1;
    } else if (low) {
      lowQuota += 1;
      healthy += 1;
    } else {
      healthy += 1;
    }

    if (acc.authState === "authenticated" && typeof acc.quotaPercent === "number") {
      pctSum += Math.max(0, Math.min(100, acc.quotaPercent));
      pctCount += 1;
    }
  }

  return {
    total: accounts.length,
    healthy,
    lowQuota,
    needsAttention,
    avgRemainingPct: pctCount > 0 ? Math.round(pctSum / pctCount) : null,
  };
}

export function formatMessageMetrics(text: string): string {
  const trimmed = text.trim();
  if (!trimmed) return "";
  const words = trimmed.split(/\s+/).filter(Boolean).length;
  if (words < 8) return "";
  const readSecs = Math.max(1, Math.round(words / 4));
  return `${words}w · ~${readSecs}s`;
}

// ============================================================================
// Developer Profile (Md Sojib Hossain)
// ============================================================================

export const DEVELOPER_PROFILE = {
  name: "Md Sojib Hossain",
  nativeName: "মোঃ সজীব হোসেন",
  role: "App Developer & Creator",
  location: "Doha, Qatar 🇶🇦 • From Bangladesh 🇧🇩",
  avatarPath: "/developer-avatar.png",
  bio: "Passionate about building simple digital solutions for everyday problems, even while living abroad. Crafted AgentHub to unite multi-agent AI accounts, isolated privacy browsing, and seamless mobile productivity in one fast app.",
  supportPrompt: "Love this app? Support the developer with a coffee",
  supportCta: "Support / Donate",
  facebookHandle: "hossain.sojibs",
  facebookUrl: "https://www.facebook.com/hossain.sojibs",
  githubHandle: "sojibcreates-maker",
  githubUrl: "https://github.com/sojibcreates-maker",
  supportHandle: "supportkori.com/sojib",
  supportUrl: "https://supportkori.com/sojib",
  email: "sojib.hossain.career@gmail.com",
  emailUrl: "mailto:sojib.hossain.career@gmail.com",
} as const;

function escAttr(v: string): string {
  return v
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

export function renderDeveloperModalHtml(appVersion: string, modalOverlayCls: string): string {
  const d = DEVELOPER_PROFILE;
  return `
    <div class="${modalOverlayCls}" role="dialog" aria-modal="true" aria-label="Developer Profile">
      <div class="modal-card dev-modal-card">
        <div class="dev-grab" aria-hidden="true"></div>
        <div class="dev-modal-topbar">
          <button id="modal-cancel-btn" class="dev-back-btn" type="button" aria-label="Close">
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M15 18l-6-6 6-6"/></svg>
          </button>
          <span class="dev-topbar-title">Developer</span>
          <span class="dev-version-chip">v${escAttr(appVersion)}</span>
        </div>

        <section class="dev-hero-card">
          <div class="dev-cover"></div>
          <div class="dev-avatar-wrap">
            <img src="${escAttr(d.avatarPath)}" alt="${escAttr(d.name)}" class="dev-avatar-img" draggable="false" />
            <span class="dev-verified-badge" title="Verified developer">
              <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>
            </span>
          </div>
          <div class="dev-hero-body">
            <div class="dev-name">${escAttr(d.name)}</div>
            <div class="dev-native-name">${escAttr(d.nativeName)}</div>
            <div class="dev-role-pill">
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M16 18l6-6-6-6M8 6l-6 6 6 6"/></svg>
              <span>${escAttr(d.role)}</span>
            </div>
            <div class="dev-chips-row">
              <span class="dev-loc-chip">
                <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2"><path d="M12 22s7-6.2 7-12a7 7 0 10-14 0c0 5.8 7 12 7 12z"/><circle cx="12" cy="10" r="2.5"/></svg>
                <span>Doha, Qatar 🇶🇦</span>
              </span>
              <span class="dev-loc-chip">From Bangladesh 🇧🇩</span>
            </div>
          </div>
          <div class="dev-stats-grid">
            <div class="dev-stat-cell"><b>v${escAttr(appVersion)}</b><span>Version</span></div>
            <div class="dev-stat-cell"><b>Apache-2.0</b><span>Open source</span></div>
            <div class="dev-stat-cell"><b>Multi-AI</b><span>Agent hub</span></div>
          </div>
        </section>

        <div class="dev-sec-label">About</div>
        <section class="dev-about-card">
          <span class="dev-about-quote" aria-hidden="true">
            <svg width="14" height="14" viewBox="0 0 24 24" fill="#fff"><path d="M7 7h4v4c0 3-1.5 5-4 6l-1-1.5c1.5-.8 2.3-2 2.4-3.5H7V7zm8 0h4v4c0 3-1.5 5-4 6l-1-1.5c1.5-.8 2.3-2 2.4-3.5H15V7z"/></svg>
          </span>
          <p style="margin:4px 0 0">${escAttr(d.bio)}</p>
          <div class="dev-tags-row">
            <span class="dev-skill-tag">Multi-agent AI</span>
            <span class="dev-skill-tag">Privacy browsing</span>
            <span class="dev-skill-tag">Productivity</span>
          </div>
        </section>

        <section class="dev-support-banner">
          <div class="dev-support-top">
            <div class="dev-support-cup">☕</div>
            <div>
              <h3>Love AgentHub?</h3>
              <p>Buy me a coffee and keep it free &amp; open source.</p>
            </div>
          </div>
          <button class="dev-support-cta" data-dev-open-url="${escAttr(d.supportUrl)}" type="button">
            <svg width="17" height="17" viewBox="0 0 24 24" fill="#EF4444"><path d="M12 21s-7.5-4.6-9.5-9.3C1.1 8.3 3.3 4.5 7 4.5c2 0 3.4 1 5 2.8 1.6-1.8 3-2.8 5-2.8 3.7 0 5.9 3.8 4.5 7.2C19.5 16.4 12 21 12 21z"/></svg>
            <span>${escAttr(d.supportCta)}</span>
          </button>
        </section>

        <div class="dev-sec-label">Find Me Here</div>
        <div class="dev-tiles-grid">
          <button class="dev-tile-btn" data-dev-open-url="${escAttr(d.facebookUrl)}" type="button">
            <span class="mob-ic-sq fb">
              <svg width="20" height="20" viewBox="0 0 24 24" fill="#fff"><path d="M13.5 22v-8h2.7l.4-3.2h-3.1V8.8c0-.9.3-1.6 1.6-1.6h1.7V4.4c-.3 0-1.3-.1-2.5-.1-2.5 0-4.2 1.5-4.2 4.3v2.3H7.4V14h2.7v8h3.4z"/></svg>
            </span>
            <div><b>Facebook</b><small>${escAttr(d.facebookHandle)}</small></div>
          </button>
          <button class="dev-tile-btn" data-dev-open-url="${escAttr(d.githubUrl)}" type="button">
            <span class="mob-ic-sq dark">
              <svg width="20" height="20" viewBox="0 0 24 24" fill="#fff"><path d="M12 .5C5.65.5.5 5.65.5 12c0 5.08 3.29 9.39 7.86 10.91.57.1.78-.25.78-.55 0-.27-.01-1.17-.02-2.12-3.2.7-3.87-1.36-3.87-1.36-.52-1.33-1.28-1.68-1.28-1.68-1.05-.72.08-.7.08-.7 1.16.08 1.77 1.19 1.77 1.19 1.03 1.76 2.7 1.25 3.36.96.1-.75.4-1.25.73-1.54-2.55-.29-5.24-1.28-5.24-5.69 0-1.26.45-2.29 1.19-3.09-.12-.29-.52-1.46.11-3.05 0 0 .97-.31 3.18 1.18a11.05 11.05 0 0 1 5.79 0c2.21-1.49 3.18-1.18 3.18-1.18.63 1.59.23 2.76.11 3.05.74.8 1.19 1.83 1.19 3.09 0 4.42-2.69 5.4-5.26 5.68.41.36.78 1.06.78 2.14 0 1.55-.01 2.79-.01 3.17 0 .31.21.66.79.55A11.51 11.51 0 0 0 23.5 12C23.5 5.65 18.35.5 12 .5Z"/></svg>
            </span>
            <div><b>GitHub</b><small>${escAttr(d.githubHandle)}</small></div>
          </button>
        </div>

        <div class="me-section" style="margin-top:12px">
          <button class="me-cell" data-dev-open-url="${escAttr(d.supportUrl)}" type="button">
            <span class="me-cell-icon dev-ic-accent">♥</span>
            <span class="me-cell-main">
              <span class="me-cell-label">SupportKori</span>
              <span class="me-cell-sub">${escAttr(d.supportHandle)}</span>
            </span>
            <span class="me-cell-arrow">›</span>
          </button>
          <button class="me-cell" data-dev-open-url="${escAttr(d.githubUrl)}/AgentHub" type="button">
            <span class="me-cell-icon dev-ic-accent">★</span>
            <span class="me-cell-main">
              <span class="me-cell-label">Star on GitHub</span>
              <span class="me-cell-sub">Source code &amp; updates</span>
            </span>
            <span class="me-cell-arrow">›</span>
          </button>
          <button class="me-cell" data-dev-open-url="${escAttr(d.emailUrl)}" type="button">
            <span class="me-cell-icon dev-ic-accent">✉</span>
            <span class="me-cell-main">
              <span class="me-cell-label">Email</span>
              <span class="me-cell-sub">${escAttr(d.email)}</span>
            </span>
            <span class="me-cell-arrow">›</span>
          </button>
        </div>

        <div class="dev-app-footer">
          Made with <span style="color:#ef4444">♥</span> in Doha<br>
          AgentHub v${escAttr(appVersion)} · Open Source (Apache-2.0)
        </div>
      </div>
    </div>
  `;
}

// ============================================================================
// Launch Slideshow Overlay
// ============================================================================

export interface SlideshowSlide {
  badge: string;
  title: string;
  subtitle: string;
  bullets: string[];
  accent: "indigo" | "cyan" | "emerald" | "amber" | "rose";
  ctaLabel?: string;
  ctaAction?: "browser" | "studio" | "developer" | "update";
}

export const SLIDESHOW_SLIDES: readonly SlideshowSlide[] = [
  {
    badge: "WELCOME TO AGENTHUB",
    title: "Your All-in-One AI Command Center",
    subtitle: "Includes a trained Built-In AgentHub AI plus isolated ChatGPT, Claude, Gemini, DeepSeek & Grok workspaces.",
    bullets: [
      "Built-In AgentHub AI (works offline & trained for this app)",
      "Isolated multi-account sessions & proxy pools",
      "Obsidian Dark & Alabaster Light adaptive UI",
    ],
    accent: "indigo",
  },
  {
    badge: "BUILT-IN PRIVACY BROWSER",
    title: "Fast Isolated WebView Browser",
    subtitle: "Browse any site or AI tool inside AgentHub with native speed and privacy controls built right into the toolbar.",
    bullets: [
      "Omnibar with instant URL & Google Search",
      "Ad & Tracker Shield with live blocked counter",
      "Night Reader mode, Bookmarks, History & Find in Page",
    ],
    accent: "cyan",
    ctaLabel: "Open Browser Now",
    ctaAction: "browser",
  },
  {
    badge: "STUDIO & AI TOOLS",
    title: "Broadcast, Group Chat & Prompt Enhancer",
    subtitle: "Supercharge productivity with parallel broadcasting, multi-agent orchestration, Quick Scratchpad, and Prompt Enhancer.",
    bullets: [
      "Send one prompt to multiple AIs at once",
      "AI Prompt Enhancer with 5 instant tone templates",
      "Persistent Quick Scratchpad & Markdown Notes",
    ],
    accent: "emerald",
    ctaLabel: "Explore Studio",
    ctaAction: "studio",
  },
  {
    badge: "GITHUB AUTO-UPDATE",
    title: "Always Up to Date Automatically",
    subtitle: "Connected directly to sojibcreates-maker/AgentHub so every new release arrives straight inside Settings.",
    bullets: [
      "1-tap check & SHA-256 verified APK install",
      "Encrypted LAN QR, WebDAV & Cloud Sync",
      "100% clean English interface & native performance",
    ],
    accent: "amber",
    ctaLabel: "Check for Updates",
    ctaAction: "update",
  },
  {
    badge: "MEET THE DEVELOPER",
    title: "Md Sojib Hossain",
    subtitle: "App Developer & Creator · Doha, Qatar 🇶🇦 • From Bangladesh 🇧🇩",
    bullets: [
      "GitHub: github.com/sojibcreates-maker",
      "Facebook: hossain.sojibs",
      "Support: supportkori.com/sojib",
    ],
    accent: "rose",
    ctaLabel: "View Developer Profile",
    ctaAction: "developer",
  },
];

export function renderSlideshowOverlayHtml(
  activeIndex: number,
  autoPlay: boolean,
  dontShowOnStartup: boolean,
  logoSvgHtml: string
): string {
  const total = SLIDESHOW_SLIDES.length;
  const idx = Math.max(0, Math.min(total - 1, activeIndex));
  const slide = SLIDESHOW_SLIDES[idx];
  const isLast = idx === total - 1;

  const visualHtml =
    idx === 4
      ? `<div class="ss-dev-portrait-wrap"><img src="${escAttr(DEVELOPER_PROFILE.avatarPath)}" alt="${escAttr(DEVELOPER_PROFILE.name)}" class="ss-dev-portrait" draggable="false" /></div>`
      : idx === 0
        ? `<div class="ss-hero-logo">${logoSvgHtml}</div>`
        : `<div class="ss-hero-icon is-${slide.accent}">${
            idx === 1
              ? `<svg width="34" height="34" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M2 12h20"/><path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"/></svg>`
              : idx === 2
                ? `<svg width="34" height="34" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M13 2L4.09 12.97A1 1 0 0 0 4.86 14.5H11l-1 7.5 8.91-10.97A1 1 0 0 0 18.14 9.5H13l1-7.5z"/></svg>`
                : `<svg width="34" height="34" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/></svg>`
          }</div>`;

  return `
    <div id="mob-slideshow-overlay" class="ss-overlay is-${slide.accent}" role="dialog" aria-modal="true" aria-label="AgentHub Feature Slideshow">
      <div class="ss-card">
        <div class="ss-top-row">
          <button id="ss-autoplay-btn" class="ss-pill-btn ${autoPlay ? "active" : ""}" type="button" title="Toggle auto-advance">
            ${autoPlay ? "⏸ Auto" : "▶ Auto"}
          </button>
          <span class="ss-counter">${idx + 1} / ${total}</span>
          <button id="ss-skip-btn" class="ss-skip-btn" type="button">Skip</button>
        </div>

        <div class="ss-stage">
          ${visualHtml}
          <div class="ss-badge is-${slide.accent}">${escAttr(slide.badge)}</div>
          <h2 class="ss-title">${escAttr(slide.title)}</h2>
          <p class="ss-subtitle">${escAttr(slide.subtitle)}</p>
          <ul class="ss-bullets">
            ${slide.bullets.map((b) => `<li><span class="ss-check">✓</span><span>${escAttr(b)}</span></li>`).join("")}
          </ul>
          ${
            slide.ctaLabel && slide.ctaAction
              ? `<button class="ss-cta-btn is-${slide.accent}" data-ss-cta="${slide.ctaAction}" type="button">${escAttr(slide.ctaLabel)} →</button>`
              : ""
          }
        </div>

        <div class="ss-dots" role="tablist" aria-label="Slides">
          ${SLIDESHOW_SLIDES.map(
            (_, i) =>
              `<button class="ss-dot ${i === idx ? "active" : ""}" data-ss-dot="${i}" type="button" aria-label="Slide ${i + 1}"></button>`
          ).join("")}
        </div>

        <label class="ss-dont-show-row">
          <input id="ss-dont-show-checkbox" type="checkbox" ${dontShowOnStartup ? "checked" : ""} />
          <span>Hide automatically on startup</span>
        </label>

        <div class="ss-nav-row">
          <button id="ss-prev-btn" class="ss-nav-btn" type="button" ${idx === 0 ? "disabled" : ""}>← Prev</button>
          ${
            isLast
              ? `<button id="ss-finish-btn" class="ss-nav-btn primary" type="button">Get Started ✓</button>`
              : `<button id="ss-next-btn" class="ss-nav-btn primary" type="button">Next →</button>`
          }
        </div>
      </div>
    </div>
  `;
}

// ============================================================================
// Productivity Tools: AI Prompt Enhancer & Quick Scratchpad + Recent URLs
// ============================================================================

const RECENT_URLS_KEY = "agenthub_recent_browser_urls_v1";
const SCRATCHPAD_KEY = "agenthub_quick_scratchpad_v1";

export interface RecentBrowserItem {
  url: string;
  label: string;
}

export function getRecentBrowserUrls(): RecentBrowserItem[] {
  try {
    const raw = localStorage.getItem(RECENT_URLS_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed
      .filter((x) => x && typeof x.url === "string" && typeof x.label === "string")
      .slice(0, 4);
  } catch {
    return [];
  }
}

export function saveRecentBrowserUrl(url: string, label?: string): void {
  try {
    const cleanUrl = url.trim();
    if (!cleanUrl) return;
    let hostLabel = label?.trim() || "";
    if (!hostLabel) {
      try {
        hostLabel = new URL(cleanUrl).hostname.replace(/^www\./, "");
      } catch {
        hostLabel = cleanUrl.slice(0, 22);
      }
    }
    const existing = getRecentBrowserUrls().filter((x) => x.url !== cleanUrl);
    const next = [{ url: cleanUrl, label: hostLabel.slice(0, 24) }, ...existing].slice(0, 4);
    localStorage.setItem(RECENT_URLS_KEY, JSON.stringify(next));
  } catch {
  }
}

export function loadQuickScratchpad(): string {
  try {
    return localStorage.getItem(SCRATCHPAD_KEY) ?? "";
  } catch {
    return "";
  }
}

export function saveQuickScratchpad(text: string): void {
  try {
    localStorage.setItem(SCRATCHPAD_KEY, text);
  } catch {
  }
}

export const PROMPT_ENHANCE_MODES = [
  {
    id: "deep",
    label: "Deep Analysis",
    build: (idea: string) =>
      `Analyze the following topic thoroughly. Break down core principles, edge cases, pros/cons, and provide a concrete step-by-step recommendation:\n\n${idea}`,
  },
  {
    id: "code",
    label: "Code Architect",
    build: (idea: string) =>
      `Design a clean, production-ready technical solution for the requirement below. Include architecture, key edge cases, and well-typed code:\n\n${idea}`,
  },
  {
    id: "summary",
    label: "Executive Brief",
    build: (idea: string) =>
      `Distill the following into a sharp, scannable executive brief with: 1) Key Takeaways, 2) Risks, and 3) Immediate Next Actions:\n\n${idea}`,
  },
  {
    id: "bug",
    label: "Bug Hunter",
    build: (idea: string) =>
      `Diagnose the issue below. Identify the root cause, explain why it happens, provide the minimal safe fix, and list verification checks:\n\n${idea}`,
  },
  {
    id: "translate",
    label: "Bangla ↔ English",
    build: (idea: string) =>
      `Translate the text below naturally between Bengali and English (auto-detect source language). Preserve tone, technical terms, and clarity:\n\n${idea}`,
  },
  {
    id: "seo",
    label: "SEO & Growth",
    build: (idea: string) =>
      `Rewrite and optimize the content below for high search visibility and readability. Provide: 1) Compelling H1 title, 2) Meta description (<155 chars), 3) Keyword-rich structured outline, and 4) Clear call-to-action:\n\n${idea}`,
  },
  {
    id: "concise",
    label: "Ultra Concise",
    build: (idea: string) =>
      `Rewrite the following to be crisp, clear, and under half the length while preserving every key fact and action item:\n\n${idea}`,
  },
] as const;

export type AiToolkitTab = "enhancer" | "tokens" | "json" | "text" | "scratchpad";

export function buildEnhancedPrompt(modeId: string, rawIdea: string): string {
  const idea = rawIdea.trim();
  if (!idea) return "";
  const mode = PROMPT_ENHANCE_MODES.find((m) => m.id === modeId) ?? PROMPT_ENHANCE_MODES[0];
  return mode.build(idea);
}

export function scorePromptQuality(rawIdea: string): { score: number; label: string; tip: string } {
  const text = rawIdea.trim();
  if (!text) return { score: 0, label: "Empty", tip: "Start by typing a goal, question, or draft." };
  let score = 25;
  const words = text.split(/\s+/).filter(Boolean).length;
  if (words >= 6) score += 18;
  if (words >= 18) score += 15;
  if (/\b(list|steps?|table|json|bullet|format|summary|code|compare|explain)\b/i.test(text)) score += 16;
  if (/\b(for|as a|audience|beginner|senior|user|android|desktop|web|tone|style)\b/i.test(text)) score += 14;
  if (/[?:.\n]/.test(text)) score += 12;
  score = Math.min(100, score);
  if (score >= 82) return { score, label: "Sharp", tip: "Great clarity and structure." };
  if (score >= 55) return { score, label: "Good", tip: "Add desired output format or audience for better results." };
  return { score, label: "Basic", tip: "Try adding context, goal, and output format." };
}

export interface TokenEstimateResult {
  chars: number;
  words: number;
  lines: number;
  tokens: number;
  readSecs: number;
  costs: Array<{ model: string; inputCost: string; rate: string }>;
}

export function estimateTokenStats(rawText: string): TokenEstimateResult {
  const chars = rawText.length;
  const trimmed = rawText.trim();
  const words = trimmed ? trimmed.split(/\s+/).filter(Boolean).length : 0;
  const lines = rawText ? rawText.split(/\r?\n/).length : 0;
  const nonAscii = (rawText.match(/[^\x00-\x7F]/g) || []).length;
  const ascii = chars - nonAscii;
  const tokens = chars === 0 ? 0 : Math.max(1, Math.round(ascii / 4 + nonAscii / 1.8));
  const readSecs = words === 0 ? 0 : Math.max(1, Math.round((words / 220) * 60));
  const fmt = (perM: number) => {
    const val = (tokens / 1_000_000) * perM;
    return val === 0 ? "$0.0000" : val < 0.0001 ? "<$0.0001" : `$${val.toFixed(4)}`;
  };
  return {
    chars,
    words,
    lines,
    tokens,
    readSecs,
    costs: [
      { model: "GPT-4o", inputCost: fmt(2.5), rate: "$2.50 / 1M" },
      { model: "Claude Sonnet 4", inputCost: fmt(3.0), rate: "$3.00 / 1M" },
      { model: "Gemini 2.5 Pro", inputCost: fmt(1.25), rate: "$1.25 / 1M" },
      { model: "DeepSeek V3 / R1", inputCost: fmt(0.27), rate: "$0.27 / 1M" },
    ],
  };
}

export function formatJsonTool(
  raw: string,
  mode: "pretty" | "minify"
): { ok: boolean; output: string; message: string } {
  const text = raw.trim();
  if (!text) return { ok: false, output: "", message: "Paste JSON input first." };
  try {
    const parsed = JSON.parse(text);
    const out = mode === "pretty" ? JSON.stringify(parsed, null, 2) : JSON.stringify(parsed);
    const summary = Array.isArray(parsed)
      ? `Valid JSON array · ${parsed.length} item(s)`
      : parsed && typeof parsed === "object"
        ? `Valid JSON object · ${Object.keys(parsed as Record<string, unknown>).length} key(s)`
        : `Valid JSON (${typeof parsed})`;
    return { ok: true, output: out, message: summary };
  } catch (err) {
    return { ok: false, output: "", message: err instanceof Error ? err.message : String(err) };
  }
}

export function transformTextTool(raw: string, mode: string): string {
  switch (mode) {
    case "upper":
      return raw.toUpperCase();
    case "lower":
      return raw.toLowerCase();
    case "title":
      return raw.replace(/\w\S*/g, (w) => w.charAt(0).toUpperCase() + w.slice(1).toLowerCase());
    case "slug":
      return raw
        .toLowerCase()
        .trim()
        .replace(/[^a-z0-9\s-]/g, "")
        .replace(/\s+/g, "-")
        .replace(/-+/g, "-");
    case "trim-empty":
      return raw
        .split(/\r?\n/)
        .map((l) => l.trim())
        .filter(Boolean)
        .join("\n");
    case "dedupe": {
      const seen = new Set<string>();
      const out: string[] = [];
      for (const line of raw.split(/\r?\n/)) {
        if (!seen.has(line)) {
          seen.add(line);
          out.push(line);
        }
      }
      return out.join("\n");
    }
    case "reverse":
      return raw.split(/\r?\n/).reverse().join("\n");
    default:
      return raw;
  }
}

export function renderAiToolsModalHtml(
  tab: AiToolkitTab,
  draft: string,
  preset: string,
  output: string,
  scratchpad: string,
  modalOverlayCls: string,
  toolNote?: string
): string {
  const wordCount = scratchpad.trim() ? scratchpad.trim().split(/\s+/).filter(Boolean).length : 0;
  const charCount = scratchpad.length;
  const quality = scorePromptQuality(draft);
  const stats = estimateTokenStats(draft);
  const readLabel = stats.readSecs >= 60 ? `${Math.round(stats.readSecs / 60)}m read` : `${stats.readSecs}s read`;

  let bodyHtml = "";
  if (tab === "enhancer") {
    bodyHtml = `
      <div class="mob-tools-body">
        <label class="modal-field">
          <div class="toolkit-label-row">
            <span>Your rough idea or draft</span>
            <span class="toolkit-score-pill ${quality.score >= 82 ? "ok" : quality.score >= 55 ? "mid" : ""}">Quality: ${quality.score}/100 · ${quality.label}</span>
          </div>
          <textarea id="mob-enhancer-input" class="modal-textarea" rows="3" placeholder="Type a short task, bug, or text to enhance…">${escAttr(draft)}</textarea>
          <span class="toolkit-tip-inline">${escAttr(quality.tip)}</span>
        </label>
        <div class="mob-tools-presets">
          ${PROMPT_ENHANCE_MODES.map(
            (m) =>
              `<button class="mob-preset-pill ${preset === m.id ? "active" : ""}" data-enhancer-mode="${m.id}" type="button">${escAttr(m.label)}</button>`
          ).join("")}
        </div>
        <label class="modal-field">
          <span>Enhanced prompt</span>
          <textarea id="mob-enhancer-output" class="modal-textarea" rows="4" readonly placeholder="Pick a preset above to generate a structured prompt…">${escAttr(output)}</textarea>
        </label>
        <div class="mob-tools-actions">
          <button id="mob-enhancer-generate-btn" class="btn" type="button">Generate</button>
          <button id="mob-enhancer-copy-btn" class="btn primary" type="button" ${!output.trim() ? "disabled" : ""}>Copy Prompt</button>
        </div>
      </div>
    `;
  } else if (tab === "tokens") {
    bodyHtml = `
      <div class="mob-tools-body">
        <label class="modal-field">
          <span>Paste prompt or document text</span>
          <textarea id="mob-enhancer-input" class="modal-textarea" rows="4" placeholder="Paste any prompt, code, or Bengali/English text to estimate tokens &amp; API cost…">${escAttr(draft)}</textarea>
        </label>
        <div class="toolkit-stats-grid">
          <div class="toolkit-stat-box"><b>${stats.tokens.toLocaleString()}</b><span>Est. Tokens</span></div>
          <div class="toolkit-stat-box"><b>${stats.words.toLocaleString()}</b><span>Words</span></div>
          <div class="toolkit-stat-box"><b>${stats.chars.toLocaleString()}</b><span>Chars</span></div>
          <div class="toolkit-stat-box"><b>${readLabel}</b><span>${stats.lines} line(s)</span></div>
        </div>
        <div class="toolkit-cost-card">
          <div class="toolkit-cost-head"><span>Model</span><span>Input Rate</span><span>Est. Cost</span></div>
          ${stats.costs
            .map(
              (c) =>
                `<div class="toolkit-cost-row"><b>${escAttr(c.model)}</b><span>${escAttr(c.rate)}</span><span class="toolkit-cost-val">${escAttr(c.inputCost)}</span></div>`
            )
            .join("")}
        </div>
      </div>
    `;
  } else if (tab === "json") {
    bodyHtml = `
      <div class="mob-tools-body">
        <label class="modal-field">
          <span>JSON Input</span>
          <textarea id="mob-enhancer-input" class="modal-textarea toolkit-mono" rows="4" placeholder='{"agent":"AgentHub","platforms":["Android","Linux","Windows","macOS"]}'>${escAttr(draft)}</textarea>
        </label>
        <div class="mob-tools-presets">
          <button class="mob-preset-pill active" id="toolkit-json-pretty-btn" type="button">✨ Format (2 spaces)</button>
          <button class="mob-preset-pill" id="toolkit-json-minify-btn" type="button">Compress / Minify</button>
          <button class="mob-preset-pill" id="toolkit-json-clear-btn" type="button">Clear</button>
        </div>
        ${toolNote ? `<div class="toolkit-status-bar ${toolNote.startsWith("Valid") ? "ok" : "err"}">${escAttr(toolNote)}</div>` : ""}
        <label class="modal-field">
          <span>Result</span>
          <textarea id="mob-enhancer-output" class="modal-textarea toolkit-mono" rows="4" readonly placeholder="Formatted or minified JSON appears here…">${escAttr(output)}</textarea>
        </label>
        <div class="mob-tools-actions">
          <button id="mob-enhancer-copy-btn" class="btn primary" type="button" ${!output.trim() ? "disabled" : ""}>Copy JSON</button>
        </div>
      </div>
    `;
  } else if (tab === "text") {
    bodyHtml = `
      <div class="mob-tools-body">
        <label class="modal-field">
          <span>Input text</span>
          <textarea id="mob-enhancer-input" class="modal-textarea" rows="3" placeholder="Enter or paste text to clean, convert, or deduplicate…">${escAttr(draft)}</textarea>
        </label>
        <div class="mob-tools-presets">
          <button class="mob-preset-pill" data-text-transform="upper" type="button">UPPERCASE</button>
          <button class="mob-preset-pill" data-text-transform="lower" type="button">lowercase</button>
          <button class="mob-preset-pill" data-text-transform="title" type="button">Title Case</button>
          <button class="mob-preset-pill" data-text-transform="slug" type="button">url-slug</button>
          <button class="mob-preset-pill" data-text-transform="trim-empty" type="button">Remove Empty Lines</button>
          <button class="mob-preset-pill" data-text-transform="dedupe" type="button">Deduplicate Lines</button>
          <button class="mob-preset-pill" data-text-transform="reverse" type="button">Reverse Lines</button>
        </div>
        <label class="modal-field">
          <span>Transformed text</span>
          <textarea id="mob-enhancer-output" class="modal-textarea" rows="4" readonly placeholder="Choose a transform button above…">${escAttr(output)}</textarea>
        </label>
        <div class="mob-tools-actions">
          <button id="mob-enhancer-copy-btn" class="btn primary" type="button" ${!output.trim() ? "disabled" : ""}>Copy Result</button>
        </div>
      </div>
    `;
  } else {
    bodyHtml = `
      <div class="mob-tools-body">
        <label class="modal-field">
          <span>Quick Scratchpad (auto-saved offline on your device)</span>
          <textarea id="mob-scratchpad-input" class="modal-textarea" rows="7" placeholder="Paste snippets, links, or ideas here — saved automatically with no login required…">${escAttr(scratchpad)}</textarea>
        </label>
        <div class="mob-scratchpad-meta">
          <span>${wordCount} words · ${charCount} chars</span>
          <div class="mob-tools-actions">
            <button id="mob-scratchpad-download-btn" class="btn" type="button" ${!scratchpad ? "disabled" : ""}>Save .txt</button>
            <button id="mob-scratchpad-clear-btn" class="btn" type="button" ${!scratchpad ? "disabled" : ""}>Clear</button>
            <button id="mob-scratchpad-copy-btn" class="btn primary" type="button" ${!scratchpad ? "disabled" : ""}>Copy All</button>
          </div>
        </div>
      </div>
    `;
  }

  return `
    <div class="${modalOverlayCls}" role="dialog" aria-modal="true" aria-label="AI Power Toolkit">
      <div class="modal-card mob-tools-card">
        <div class="modal-title">⚡ AI Power Toolkit</div>
        <div class="modal-desc">Offline utilities for every device — Enhancer, Token Estimator, JSON, Text &amp; Scratchpad.</div>

        <div class="mob-tools-tabs toolkit-scroll-tabs" role="tablist">
          <button class="mob-tools-tab ${tab === "enhancer" ? "active" : ""}" data-tools-tab="enhancer" type="button">Prompts</button>
          <button class="mob-tools-tab ${tab === "tokens" ? "active" : ""}" data-tools-tab="tokens" type="button">Tokens</button>
          <button class="mob-tools-tab ${tab === "json" ? "active" : ""}" data-tools-tab="json" type="button">JSON</button>
          <button class="mob-tools-tab ${tab === "text" ? "active" : ""}" data-tools-tab="text" type="button">Text</button>
          <button class="mob-tools-tab ${tab === "scratchpad" ? "active" : ""}" data-tools-tab="scratchpad" type="button">Notes</button>
        </div>

        ${bodyHtml}

        <div class="modal-footer">
          <button id="modal-cancel-btn" class="btn" type="button">Close</button>
        </div>
      </div>
    </div>
  `;
}
