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
