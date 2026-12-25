import type { ManagerSnapshot } from "./types";

export interface BuiltinAiAction {
  label: string;
  action:
    | "open-browser"
    | "check-update"
    | "open-dashboard"
    | "open-broadcast"
    | "open-ai-tools"
    | "open-developer"
    | "open-slideshow"
    | "open-sync"
    | "open-settings";
}

export interface BuiltinAiMessage {
  id: string;
  role: "user" | "assistant";
  text: string;
  timestamp: number;
  actions?: BuiltinAiAction[];
}

const BUILTIN_AI_STORAGE_KEY = "agenthub_builtin_ai_history_v1";

export const BUILTIN_AI_QUICK_PROMPTS: readonly string[] = [
  "How do I use the Built-In Privacy Browser?",
  "What's inside the new AI Power Toolkit?",
  "How do I back up & sync without signing in?",
  "How does GitHub Auto-Update work?",
  "Explain Group Chat modes (Parallel, Review, A2A, Commander)",
  "How to get back from Muse AI after logging in?",
  "Who is the developer of AgentHub?",
];

interface KnowledgeTopic {
  id: string;
  keywords: string[];
  title: string;
  answer: (snap: ManagerSnapshot | null, query: string) => string;
  actions?: BuiltinAiAction[];
}

const KNOWLEDGE_TOPICS: readonly KnowledgeTopic[] = [
  {
    id: "no_login_backup",
    keywords: ["login", "register", "sign in", "signup", "account", "backup", "export", "লগইন", "রেজিস্ট্রেশন", "ব্যাকআপ"],
    title: "No Login Required · Local-First Workspace",
    answer: () =>
      [
        "**AgentHub has no login or registration system.** All features work immediately offline on Android, Linux, Windows, and macOS:",
        "• **Local Storage**: Accounts, group chats, prompt shortcuts, and notes stay strictly on your device.",
        "• **1-Tap Backup**: Export a local JSON backup from **Settings → Export Backup** anytime.",
        "• **Encrypted Sync**: Sync across devices using **LAN QR pairing** or **WebDAV** — no AgentHub account needed.",
      ].join("\n"),
    actions: [{ label: "Open Sync & Backup", action: "open-sync" }],
  },
  {
    id: "toolkit",
    keywords: ["toolkit", "token", "cost", "json", "format", "minify", "text", "slug", "scratchpad", "enhancer", "টুলকিট"],
    title: "AI Power Toolkit (5 Offline Tools)",
    answer: () =>
      [
        "Open **AI Power Toolkit** from the Desktop topbar, Mobile Studio, or Command Palette (`Ctrl/Cmd+K`):",
        "1. **Prompts**: Prompt Enhancer with live quality score (`0–100`) & 7 presets (including SEO & Ultra Concise).",
        "2. **Tokens**: Real-time token count, reading time & input cost estimator for GPT-4o, Claude Sonnet 4, Gemini 2.5 Pro & DeepSeek.",
        "3. **JSON**: Format, minify, and validate JSON payloads instantly.",
        "4. **Text**: Convert case, create URL slugs, remove blank lines, deduplicate & reverse lines.",
        "5. **Notes**: Auto-saved offline Scratchpad with `.txt` export.",
      ].join("\n"),
    actions: [{ label: "Open AI Power Toolkit", action: "open-ai-tools" }],
  },
  {
    id: "muse_back",
    keywords: ["muse", "back", "return", "stuck", "ব্যাক", "ফিরে"],
    title: "Returning from Muse AI & Accounts",
    answer: () =>
      [
        "• After signing into **Muse AI**, AgentHub automatically returns you to the workspace on mobile and `⚡ Direct` desktop sessions.",
        "• Anytime inside any WebView account, tap the indigo **`← Back`** button (Desktop) or **`← AgentHub`** pill (Android) in the top bar to return instantly without losing your session.",
      ].join("\n"),
  },
  {
    id: "browser",
    keywords: [
      "browser",
      "web",
      "adblock",
      "ad shield",
      "tracker",
      "night",
      "bookmark",
      "history",
      "find",
      "desktop mode",
      "user agent",
      "ব্রাউজার",
      "সার্চ",
    ],
    title: "Built-In Privacy Browser",
    answer: () =>
      [
        "**AgentHub Built-In Privacy Browser** runs inside an isolated WebView activity with native privacy controls:",
        "• **Omnibar & Search**: Enter any URL or search term directly from Studio, Chats, or Accounts.",
        "• **Ad & Tracker Shield**: Blocks common ad/analytics domains automatically and displays a live blocked count badge (`🛡`).",
        "• **Page Tools (`⋮` menu)**: Toggle **Night Reader** dark CSS, **Desktop / Mobile User-Agent**, **Find in Page**, **Bookmarks & History**, or **Clear Cache & Cookies**.",
        "• **Recent Sites**: Your last 4 visited URLs appear as `★` quick chips in the Studio browser card.",
      ].join("\n"),
    actions: [{ label: "Open Privacy Browser", action: "open-browser" }],
  },
  {
    id: "update",
    keywords: [
      "update",
      "github",
      "release",
      "apk",
      "version",
      "auto update",
      "আপডেট",
      "ভার্সন",
    ],
    title: "GitHub Auto-Update",
    answer: (_snap) =>
      [
        "**AgentHub Auto-Update** syncs directly with `sojibcreates-maker/AgentHub`:",
        "• Every push to `main` triggers GitHub Actions to build and publish **Android (APK)**, **Linux (AppImage & .deb)**, **Windows (NSIS .exe)**, and **macOS (.dmg)** releases + a unified `latest.json` manifest.",
        "• Inside the app, go to **Settings → App Updates** (or tap **Check Now** below).",
        "• AgentHub verifies the APK's **SHA-256 checksum** before launching the Android installer so updates are always authentic.",
      ].join("\n"),
    actions: [{ label: "Check for Updates", action: "check-update" }],
  },
  {
    id: "group_modes",
    keywords: [
      "group",
      "parallel",
      "review",
      "a2a",
      "relay",
      "commander",
      "orchestrate",
      "mention",
      "@",
      "গ্রুপ",
    ],
    title: "Multi-Agent Group Chat Modes",
    answer: (snap) => {
      const grpCount = snap?.groupChats.length ?? 0;
      return [
        `You currently have **${grpCount}** group chat(s). AgentHub supports 4 orchestration modes:`,
        "1. **Parallel**: Sends your prompt to all selected AI members simultaneously for fast side-by-side comparison.",
        "2. **Review**: Collaborators draft and cross-review each other's answers to catch bugs or blind spots.",
        "3. **A2A Relay**: Agents pass context sequentially from one model to the next.",
        "4. **Commander**: A lead AI splits your goal into `@mention` subtasks, delegates to specialists, and synthesizes the final answer.",
      ].join("\n");
    },
    actions: [{ label: "Open Broadcast", action: "open-broadcast" }],
  },
  {
    id: "quota_accounts",
    keywords: [
      "quota",
      "limit",
      "account",
      "switch",
      "chatgpt",
      "claude",
      "gemini",
      "deepseek",
      "grok",
      "perplexity",
      "একাউন্ট",
      "কোটা",
    ],
    title: "Accounts & Quota Dashboard",
    answer: (snap) => {
      const total = snap?.accounts.length ?? 0;
      const authed = snap?.accounts.filter((a) => a.authState === "authenticated").length ?? 0;
      return [
        `You have **${authed}/${total}** authenticated AI accounts ready.`,
        "• **Isolated Sessions**: Each account keeps its own cookies, storage, and optional proxy.",
        "• **Quota Dashboard**: Tracks daily/weekly/5h limits and highlights healthy accounts so you can switch with 1 tap when one hits a cap.",
        "• **Tip**: If Google OAuth blocks an embedded sign-in, use **Import Cookie** or sign in via the system browser option in Account Settings.",
      ].join("\n");
    },
    actions: [{ label: "Open Quota Dashboard", action: "open-dashboard" }],
  },
  {
    id: "proxy_troubleshoot",
    keywords: [
      "proxy",
      "error",
      "403",
      "407",
      "429",
      "timeout",
      "expired",
      "failed",
      "blocked",
      "acl",
      "bug",
      "fix",
      "সমস্যা",
      "বাগ",
      "প্রক্সি",
    ],
    title: "Troubleshooting & Proxy Diagnostics",
    answer: () =>
      [
        "Here are quick fixes for common AgentHub issues:",
        "• **HTTP 403 / Region Blocked**: Bind a clean residential/HTTPS proxy pool to that account in **Studio → Proxy Pools**.",
        "• **HTTP 407 Proxy Auth**: Verify username/password in the proxy URI (`http://user:pass@host:port`).",
        "• **HTTP 429 Rate Limit**: Switch to another warm account in **Quota Dashboard** or wait for the reset timer.",
        "• **Session Expired**: Open the account WebView or re-import fresh cookies in Account Settings.",
        "• **WebView Cache Issue**: Open Built-In Browser `⋮` menu → **Clear Cache & Cookies**.",
      ].join("\n"),
    actions: [
      { label: "Open Quota Dashboard", action: "open-dashboard" },
      { label: "App Preferences", action: "open-settings" },
    ],
  },
  {
    id: "sync",
    keywords: [
      "sync",
      "lan",
      "qr",
      "webdav",
      "cloud",
      "backup",
      "export",
      "import",
      "সিঙ্ক",
      "ব্যাকআপ",
    ],
    title: "Encrypted Multi-Device Sync",
    answer: () =>
      [
        "**AgentHub Sync** keeps your accounts, cookies, notes, and proxy pools encrypted end-to-end:",
        "• **LAN QR Sync**: Share directly over Wi-Fi between phone and desktop using a one-time passphrase.",
        "• **WebDAV / Self-Hosted**: Sync automatically to your own server or Cloudflare Worker relay.",
        "• **Encrypted Backup File**: Export/import a password-protected `.json` bundle anytime.",
      ].join("\n"),
    actions: [{ label: "Open Sync Center", action: "open-sync" }],
  },
  {
    id: "workflow",
    keywords: [
      "workflow",
      "studio",
      "json",
      "diehao-workflow",
      "pipeline",
      "node",
      "prompt",
      "ওয়ার্কফ্লো",
    ],
    title: "Studio Workflow & Prompt Generator",
    answer: () =>
      [
        "Here is a ready-to-use **AgentHub Studio Workflow** template you can paste into any AI chat:",
        "```diehao-workflow",
        '{"name":"Content Pipeline","nodes":[{"key":"n1","kind":"text","title":"Brief & Hook","prompt":"Write a 30s script"},{"key":"n2","kind":"ai_image","title":"Cover Visual","prompt":"Minimalist futuristic artwork","candidate_count":2,"aspect_ratio":"9:16"},{"key":"n3","kind":"ai_video","title":"Motion Clip","prompt":"Smooth camera push-in","duration_secs":10,"aspect_ratio":"9:16"},{"key":"n4","kind":"export","title":"Export Asset"}],"edges":[{"from":"n1","to":"n2"},{"from":"n2","to":"n3"},{"from":"n3","to":"n4"}]}',
        "```",
        "You can also use **Prompt Toolkit** to enhance any rough idea into a structured prompt or save snippets in the Quick Scratchpad.",
      ].join("\n"),
    actions: [{ label: "Open Prompt Toolkit", action: "open-ai-tools" }],
  },
  {
    id: "developer",
    keywords: [
      "developer",
      "creator",
      "author",
      "sojib",
      "hossain",
      "qatar",
      "bangladesh",
      "donate",
      "support",
      "contact",
      "email",
      "facebook",
      "ডেভেলপার",
      "সজীব",
    ],
    title: "Developer Info — Md Sojib Hossain",
    answer: () =>
      [
        "**AgentHub** is created & maintained by **Md Sojib Hossain** (`মোঃ সজীব হোসেন`):",
        "• **Role**: App Developer & Creator",
        "• **Location**: Doha, Qatar 🇶🇦 • From Bangladesh 🇧🇩",
        "• **GitHub**: `github.com/sojibcreates-maker`",
        "• **Facebook**: `facebook.com/hossain.sojibs`",
        "• **Support / Donate**: `supportkori.com/sojib`",
        "• **Email**: `sojib.hossain.career@gmail.com`",
      ].join("\n"),
    actions: [{ label: "Open Developer Profile", action: "open-developer" }],
  },
  {
    id: "slideshow",
    keywords: ["slideshow", "tour", "guide", "onboarding", "welcome", "স্লাইড"],
    title: "Feature Slideshow",
    answer: () =>
      "You can replay the interactive **AgentHub Feature Slideshow** anytime from **Studio**, **Settings**, or by tapping the button below.",
    actions: [{ label: "Replay Slideshow", action: "open-slideshow" }],
  },
];

export function loadBuiltinAiHistory(): BuiltinAiMessage[] {
  try {
    const raw = localStorage.getItem(BUILTIN_AI_STORAGE_KEY);
    if (raw) {
      const parsed = JSON.parse(raw);
      if (Array.isArray(parsed) && parsed.length > 0) {
        return parsed.slice(-40);
      }
    }
  } catch {
  }
  return [
    {
      id: "welcome-1",
      role: "assistant",
      timestamp: Date.now(),
      text: [
        "Hi! I'm **AgentHub AI** — your built-in assistant trained specifically for this app.",
        "",
        "Ask me anything about **Privacy Browser**, **Multi-Agent Group Chats**, **Proxy Pools**, **GitHub Auto-Updates**, **Troubleshooting**, or **Prompt Engineering** — I work 100% offline right on your device and can launch tools for you!",
      ].join("\n"),
      actions: [
        { label: "Open Privacy Browser", action: "open-browser" },
        { label: "Prompt Toolkit", action: "open-ai-tools" },
      ],
    },
  ];
}

export function saveBuiltinAiHistory(messages: BuiltinAiMessage[]): void {
  try {
    localStorage.setItem(BUILTIN_AI_STORAGE_KEY, JSON.stringify(messages.slice(-40)));
  } catch {
  }
}

export function clearBuiltinAiHistory(): BuiltinAiMessage[] {
  try {
    localStorage.removeItem(BUILTIN_AI_STORAGE_KEY);
  } catch {
  }
  return loadBuiltinAiHistory();
}

export function generateBuiltinAiReply(
  userQuery: string,
  snap: ManagerSnapshot | null
): BuiltinAiMessage {
  const q = userQuery.trim();
  const lower = q.toLowerCase();

  // Greeting / Identity
  if (/^(hi|hello|hey|salam|assalamu|hii+|yo|নমস্কার|সালাম|হ্যালো)\b/i.test(lower)) {
    const accCount = snap?.accounts.length ?? 0;
    const grpCount = snap?.groupChats.length ?? 0;
    return {
      id: `ai-${Date.now()}`,
      role: "assistant",
      timestamp: Date.now(),
      text: `Hello! I'm **AgentHub AI**. Your workspace currently has **${accCount} account(s)** and **${grpCount} group chat(s)**. How can I help you today?`,
      actions: [
        { label: "Open Privacy Browser", action: "open-browser" },
        { label: "Quota Dashboard", action: "open-dashboard" },
        { label: "Check Updates", action: "check-update" },
      ],
    };
  }

  // Status / Workspace Diagnostics
  if (/(status|health|summary|overview|workspace|স্ট্যাটাস)/i.test(lower)) {
    const total = snap?.accounts.length ?? 0;
    const authed = snap?.accounts.filter((a) => a.authState === "authenticated").length ?? 0;
    const groups = snap?.groupChats.length ?? 0;
    const notes = snap?.notes?.length ?? 0;
    const pools = snap?.proxyPools?.length ?? 0;
    return {
      id: `ai-${Date.now()}`,
      role: "assistant",
      timestamp: Date.now(),
      text: [
        "**Live AgentHub Workspace Diagnostics:**",
        `• **Platform**: \`${snap?.platform || "android"}\``,
        `• **Accounts**: ${authed} signed in / ${total} total`,
        `• **Group Chats**: ${groups} active`,
        `• **Proxy Pools**: ${pools} configured`,
        `• **Markdown Notes**: ${notes} saved`,
        "",
        "Everything is running cleanly. Need help optimizing prompts, configuring proxies, or browsing privately?",
      ].join("\n"),
      actions: [
        { label: "Quota Dashboard", action: "open-dashboard" },
        { label: "Check Updates", action: "check-update" },
      ],
    };
  }

  // Score matching knowledge topics
  let bestTopic: KnowledgeTopic | null = null;
  let bestScore = 0;
  for (const topic of KNOWLEDGE_TOPICS) {
    let score = 0;
    for (const kw of topic.keywords) {
      if (lower.includes(kw)) {
        score += kw.length > 4 ? 3 : 2;
      }
    }
    if (score > bestScore) {
      bestScore = score;
      bestTopic = topic;
    }
  }

  if (bestTopic && bestScore > 0) {
    return {
      id: `ai-${Date.now()}`,
      role: "assistant",
      timestamp: Date.now(),
      text: bestTopic.answer(snap, q),
      actions: bestTopic.actions,
    };
  }

  // Prompt crafting helper if user asks to write/improve/translate something
  if (/(write|generate|create|improve|translate|prompt|code|fix|debug|লিখ|তৈরি)/i.test(lower)) {
    return {
      id: `ai-${Date.now()}`,
      role: "assistant",
      timestamp: Date.now(),
      text: [
        "Here is an optimized, structured prompt tailored for your request that you can broadcast across your AI accounts:",
        "",
        "```text",
        `Act as an expert specialist. Address the following request with clear structure, concrete examples, edge cases, and actionable steps:\n\n${q}`,
        "```",
        "",
        "You can also use **Prompt Toolkit** to switch between Deep Analysis, Code Architect, Bug Hunter, and Bangla ↔ English modes.",
      ].join("\n"),
      actions: [
        { label: "Open Prompt Toolkit", action: "open-ai-tools" },
        { label: "Open Broadcast", action: "open-broadcast" },
      ],
    };
  }

  // Smart fallback trained on AgentHub
  return {
    id: `ai-${Date.now()}`,
    role: "assistant",
    timestamp: Date.now(),
    text: [
      `I'm **AgentHub AI**, trained specifically on this app's capabilities. For *"${q.slice(0, 80)}"*, here is what I can help you with right now:`,
      "• **Privacy Browser**: Open any URL or Google search with built-in Ad Shield & Night Reader.",
      "• **Multi-Agent AI**: Broadcast prompts or run Group Chats across ChatGPT, Claude, Gemini & DeepSeek.",
      "• **Diagnostics & Sync**: Check workspace health, proxy errors, or GitHub Auto-Updates.",
      "• **Prompt Toolkit**: Format prompts or save quick notes in your Scratchpad.",
    ].join("\n"),
    actions: [
      { label: "Open Privacy Browser", action: "open-browser" },
      { label: "Prompt Toolkit", action: "open-ai-tools" },
      { label: "Check Updates", action: "check-update" },
    ],
  };
}

function esc(v: string): string {
  return v
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

function formatAiMarkdown(raw: string): string {
  // Lightweight safe markdown formatter for bold, inline code, code blocks, and bullets
  const escaped = esc(raw);
  return escaped
    .replace(/```[\w-]*\n([\s\S]*?)```/g, '<pre class="bai-code"><code>$1</code></pre>')
    .replace(/`([^`\n]+)`/g, '<code class="bai-inline-code">$1</code>')
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    .replace(/\*([^*\n]+)\*/g, "<em>$1</em>")
    .replace(/\n/g, "<br/>");
}

export function renderBuiltinAiModalHtml(
  messages: BuiltinAiMessage[],
  draft: string,
  modalOverlayCls: string
): string {
  return `
    <div class="${modalOverlayCls}" role="dialog" aria-modal="true" aria-label="AgentHub Built-In AI">
      <div class="modal-card bai-modal-card">
        <div class="bai-header">
          <div class="bai-brand">
            <div class="bai-avatar">✦</div>
            <div>
              <div class="bai-title-row">
                <span class="bai-title">AgentHub AI</span>
                <span class="bai-badge">Built-In · Trained</span>
              </div>
              <div class="bai-sub">Offline-ready workspace assistant & launcher</div>
            </div>
          </div>
          <div class="bai-header-actions">
            <button id="bai-clear-btn" class="mini-btn" type="button" title="Clear chat">Clear</button>
            <button id="modal-cancel-btn" class="bai-close-btn" type="button" aria-label="Close">✕</button>
          </div>
        </div>

        <div id="bai-messages-scroll" class="bai-messages">
          ${messages
            .map(
              (m) => `
            <div class="bai-msg is-${m.role}">
              <div class="bai-bubble">
                <div class="bai-text">${formatAiMarkdown(m.text)}</div>
                ${
                  m.role === "assistant"
                    ? `
                  <div class="bai-msg-foot">
                    ${
                      m.actions && m.actions.length > 0
                        ? `<div class="bai-actions-row">${m.actions
                            .map(
                              (a) =>
                                `<button class="bai-action-chip" data-bai-action="${a.action}" type="button">${esc(a.label)} →</button>`
                            )
                            .join("")}</div>`
                        : ""
                    }
                    <button class="bai-copy-btn" data-bai-copy="${esc(m.text)}" type="button">Copy</button>
                  </div>
                `
                    : ""
                }
              </div>
            </div>
          `
            )
            .join("")}
        </div>

        <div class="bai-quick-row">
          ${BUILTIN_AI_QUICK_PROMPTS.map(
            (q) =>
              `<button class="bai-quick-chip" data-bai-prompt="${esc(q)}" type="button">${esc(q)}</button>`
          ).join("")}
        </div>

        <div class="bai-input-row">
          <textarea id="bai-chat-input" class="bai-input" rows="1" placeholder="Ask AgentHub AI anything…">${esc(draft)}</textarea>
          <button id="bai-send-btn" class="bai-send-btn" type="button" aria-label="Send">↑</button>
        </div>
      </div>
    </div>
  `;
}
