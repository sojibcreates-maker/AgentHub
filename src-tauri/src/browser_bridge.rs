use crate::protocol_client::DirectUploadAttachment;
use crate::providers::ProviderId;
use crate::session_manager::SessionManager;
use crate::storage::{
  BrowserBridgeConfig, BrowserBridgeStatus, DEFAULT_BROWSER_BRIDGE_MAX_STEPS,
  DEFAULT_BROWSER_BRIDGE_PORT,
};
use futures_util::{SinkExt, StreamExt};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex, OnceLock};
use std::time::Duration;
use tauri::AppHandle;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, oneshot, watch};
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::{header, Response as HttpResponse, StatusCode};
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::Message;
use uuid::Uuid;

/// \u{9884}\u{7559}\u{9A71}\u{52A8}\u{62BD}\u{8C61}：\u{5F53}\u{524D}\u{6240}\u{6709}\u{5E73}\u{53F0}\u{7EDF}\u{4E00}\u{8D70}\u{901A}\u{7528} ReAct；\u{672A}\u{6765}\u{53EF}\u{9488}\u{5BF9}\u{7279}\u{5B9A}\u{670D}\u{52A1}（\u{5982} Muse \u{5B98}\u{65B9}\u{6D4F}\u{89C8}\u{5668}\u{5DE5}\u{5177}\u{6D41}）\u{8FFD}\u{52A0} NativeToolRelay。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum BrowserAgentDriver {
  UniversalReAct,
  NativeToolRelay,
}

impl BrowserAgentDriver {
  pub fn for_provider(_provider_id: &ProviderId) -> Self {
    Self::UniversalReAct
  }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeAccountItem {
  pub provider_id: String,
  pub provider_name: String,
  pub uuid: String,
  pub alias: String,
  pub is_external: bool,
  pub supports_vision: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PageTabSummary {
  pub id: Option<i64>,
  #[serde(default)]
  pub title: String,
  #[serde(default)]
  pub url: String,
  #[serde(default)]
  pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PageElementInfo {
  pub id: String,
  #[serde(default)]
  pub tag: String,
  #[serde(default)]
  pub r#type: String,
  #[serde(default)]
  pub role: String,
  #[serde(default)]
  pub text: String,
  #[serde(default)]
  pub placeholder: String,
  #[serde(default)]
  pub aria_label: String,
  #[serde(default)]
  pub href: String,
  #[serde(default)]
  pub value: String,
  #[serde(default)]
  pub checked: Option<bool>,
  #[serde(default)]
  pub is_password: bool,
  #[serde(default)]
  pub is_sensitive: bool,
  #[serde(default)]
  pub rect: Option<[i32; 4]>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PageSnapshot {
  pub tab_id: Option<i64>,
  #[serde(default)]
  pub engine: String,
  #[serde(default)]
  pub url: String,
  #[serde(default)]
  pub title: String,
  #[serde(default)]
  pub selection: String,
  #[serde(default)]
  pub text: String,
  #[serde(default)]
  pub scroll_y: i64,
  #[serde(default)]
  pub scroll_height: i64,
  #[serde(default)]
  pub viewport_height: i64,
  #[serde(default)]
  pub elements: Vec<PageElementInfo>,
  #[serde(default)]
  pub tabs: Vec<PageTabSummary>,
  #[serde(default)]
  pub screenshot_base64: Option<String>,
  #[serde(default)]
  pub screenshot_mime: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BrowserAction {
  Observe,
  Navigate {
    url: String,
  },
  Click {
    #[serde(alias = "elementId", alias = "id", alias = "element", alias = "target")]
    element_id: String,
  },
  Type {
    #[serde(alias = "elementId", alias = "id", alias = "element", alias = "target")]
    element_id: String,
    text: String,
    #[serde(default = "default_true_bool")]
    clear: bool,
    #[serde(default, alias = "pressEnter")]
    press_enter: bool,
  },
  Select {
    #[serde(alias = "elementId", alias = "id", alias = "element", alias = "target")]
    element_id: String,
    value: String,
  },
  Scroll {
    #[serde(default = "default_scroll_dir")]
    direction: String,
    #[serde(default)]
    amount: Option<i32>,
  },
  Wait {
    #[serde(default = "default_wait_ms")]
    ms: u64,
  },
  OpenTab {
    url: String,
  },
  SwitchTab {
    #[serde(alias = "tabId")]
    tab_id: i64,
  },
  GoBack,
  PressKey {
    key: String,
    #[serde(default)]
    modifiers: Vec<String>,
  },
  SaveNote {
    #[serde(default)]
    title: String,
    content: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default, alias = "appendTo")]
    append_to: Option<String>,
  },
  AskUser {
    message: String,
  },
  Done {
    summary: String,
  },
}

fn default_true_bool() -> bool {
  true
}

fn default_scroll_dir() -> String {
  "down".to_string()
}

fn default_wait_ms() -> u64 {
  1500
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RiskAssessment {
  pub requires_approval: bool,
  pub action_label: String,
  pub reason: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChatHistoryEntry {
  role: String,
  content: String,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ClientIncomingMsg {
  Auth {
    token: String,
  },
  Ping,
  ListAccounts,
  StartChat {
    #[serde(rename = "taskId")]
    task_id: String,
    #[serde(rename = "providerId")]
    provider_id: String,
    #[serde(rename = "accountUuid")]
    account_uuid: String,
    prompt: String,
    #[serde(default)]
    history: Vec<ChatHistoryEntry>,
    #[serde(rename = "pageSnapshot")]
    page_snapshot: Option<PageSnapshot>,
    #[serde(default, rename = "sideChatTitle")]
    side_chat_title: Option<String>,
  },
  StartAgentTask {
    #[serde(rename = "taskId")]
    task_id: String,
    #[serde(rename = "providerId")]
    provider_id: String,
    #[serde(rename = "accountUuid")]
    account_uuid: String,
    goal: String,
    #[serde(rename = "tabId")]
    tab_id: Option<i64>,
    #[serde(default, rename = "includeScreenshot")]
    include_screenshot: bool,
  },
  CancelTask {
    #[serde(rename = "taskId")]
    task_id: String,
  },
  ApprovalDecision {
    #[serde(rename = "taskId")]
    task_id: String,
    #[serde(rename = "approvalId")]
    approval_id: String,
    approved: bool,
  },
  ResumeUserStep {
    #[serde(rename = "taskId")]
    task_id: String,
    #[serde(default)]
    note: String,
  },
  UserTakeover {
    #[serde(rename = "taskId")]
    task_id: String,
  },
  SaveNote {
    #[serde(rename = "requestId")]
    request_id: String,
    #[serde(default, rename = "noteId")]
    note_id: Option<String>,
    #[serde(default)]
    title: String,
    content: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    append: bool,
    #[serde(default, rename = "sourceLabel")]
    source_label: Option<String>,
  },
  ListNotes {
    #[serde(rename = "requestId")]
    request_id: String,
  },
  ResolveNoteAction {
    #[serde(rename = "requestId")]
    request_id: String,
    #[serde(rename = "actionId")]
    action_id: String,
    approve: bool,
  },
  UndoNoteAction {
    #[serde(rename = "requestId")]
    request_id: String,
    #[serde(rename = "actionId")]
    action_id: String,
  },
  SnapshotResult {
    #[serde(rename = "requestId")]
    request_id: String,
    ok: bool,
    snapshot: Option<PageSnapshot>,
    error: Option<String>,
  },
  ActionResult {
    #[serde(rename = "requestId")]
    request_id: String,
    ok: bool,
    #[serde(default)]
    detail: String,
    error: Option<String>,
    snapshot: Option<PageSnapshot>,
  },
  GeminiRpcResult {
    #[serde(rename = "requestId")]
    request_id: String,
    #[serde(default)]
    ok: bool,
    #[serde(default, rename = "tabId")]
    tab_id: Option<i64>,
    #[serde(default)]
    ready: bool,
    #[serde(default, rename = "tabClosed")]
    tab_closed: bool,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    cookies: Option<Value>,
    #[serde(default)]
    error: Option<String>,
  },
}

struct SnapshotRpcOutcome {
  ok: bool,
  snapshot: Option<PageSnapshot>,
  error: Option<String>,
}

struct ActionRpcOutcome {
  ok: bool,
  detail: String,
  error: Option<String>,
  snapshot: Option<PageSnapshot>,
}

struct GeminiBridgeRpcOutcome {
  ok: bool,
  tab_id: Option<i64>,
  ready: bool,
  tab_closed: bool,
  url: Option<String>,
  cookies: Option<Value>,
  error: Option<String>,
}

#[derive(Debug, Clone)]
pub enum GeminiBridgePollResult {
  Pending,
  TabClosed,
  Captured(crate::protocol_gemini::desktop_browser_login::CapturedGeminiBrowserCookies),
}

pub fn generate_bridge_token() -> String {
  let mut bytes = [0u8; 24];
  OsRng.fill_bytes(&mut bytes);
  let mut out = String::with_capacity(bytes.len() * 2);
  for b in bytes {
    out.push_str(&format!("{b:02x}"));
  }
  out
}

pub fn constant_time_eq(a: &str, b: &str) -> bool {
  let ab = a.as_bytes();
  let bb = b.as_bytes();
  if ab.len() != bb.len() {
    return false;
  }
  let mut diff = 0u8;
  for i in 0..ab.len() {
    diff |= ab[i] ^ bb[i];
  }
  diff == 0
}

pub fn validate_extension_origin(origin: Option<&str>) -> bool {
  let Some(raw) = origin.map(str::trim).filter(|s| !s.is_empty()) else {
    return false;
  };
  let lower = raw.to_ascii_lowercase();
  if !(lower.starts_with("chrome-extension://") || lower.starts_with("edge-extension://")) {
    return false;
  }
  let rest = lower.split_once("://").map(|(_, r)| r).unwrap_or("");
  let ext_id = rest.trim_end_matches('/');
  !ext_id.is_empty() && ext_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn is_http_or_https(raw: &str) -> bool {
  let lower = raw.trim().to_ascii_lowercase();
  lower.starts_with("http://") || lower.starts_with("https://")
}

pub fn is_blocked_url_scheme(raw: &str) -> bool {
  let trimmed = raw.trim();
  if !is_http_or_https(trimmed) {
    return true;
  }
  url::Url::parse(trimmed).is_err()
}

fn check_sensitive_url(raw: &str) -> Option<&'static str> {
  if !is_http_or_https(raw) {
    return Some("Blocked non-http/https URL.");
  }
  if url::Url::parse(raw.trim()).is_err() {
    return Some("Blocked invalid URL format.");
  }
  if !crate::protocol_client::is_safe_public_url(raw, false) {
    return Some("Target points to localhost or private LAN; manual approval required.");
  }
  let lower_full = raw.trim().to_ascii_lowercase();
  const SENSITIVE_URL_HINTS: &[&str] = &[
    "checkout",
    "payment",
    "alipay",
    "paypal",
    "stripe.com/pay",
    "/pay/",
    "bank",
  ];
  if SENSITIVE_URL_HINTS.iter().any(|kw| lower_full.contains(kw)) {
    return Some("Target URL may involve billing or payment; manual approval required.");
  }
  None
}

pub fn assess_action_risk(action: &BrowserAction, snapshot: &PageSnapshot) -> RiskAssessment {
  match action {
    BrowserAction::Click { element_id } => {
      let target = snapshot.elements.iter().find(|e| &e.id == element_id);
      let label = target
        .map(|e| {
          let desc = if !e.text.is_empty() {
            &e.text
          } else if !e.aria_label.is_empty() {
            &e.aria_label
          } else {
            &e.tag
          };
          format!("Click [{element_id}] {desc}")
        })
        .unwrap_or_else(|| format!("Click [{element_id}]"));
      if let Some(el) = target {
        let combined = format!(
          "{} {} {} {}",
          el.text, el.aria_label, el.placeholder, el.href
        )
        .to_ascii_lowercase();
        const SENSITIVE_KEYWORDS: &[&str] = &[
          "pay",
          "checkout",
          "purchase",
          "buy now",
          "place order",
          "transfer",
          "delete",
          "remove account",
          "deactivate",
          "\u{652F}\u{4ED8}",
          "\u{4ED8}\u{6B3E}",
          "\u{7ACB}\u{5373}\u{8D2D}\u{4E70}",
          "\u{4E0B}\u{5355}",
          "\u{7ED3}\u{7B97}",
          "\u{8F6C}\u{8D26}",
          "\u{5220}\u{9664}",
          "\u{6CE8}\u{9500}",
          "\u{89E3}\u{7ED1}",
          "\u{63D0}\u{4EA4}\u{8BA2}\u{5355}",
          "\u{786E}\u{8BA4}\u{63D0}\u{4EA4}",
          "\u{53D1}\u{9001}",
        ];
        if el.is_sensitive || SENSITIVE_KEYWORDS.iter().any(|kw| combined.contains(kw)) {
          return RiskAssessment {
            requires_approval: true,
            action_label: label,
            reason: Some("This click may submit, pay, delete, or send externally; approval required.".to_string()),
          };
        }
      }
      RiskAssessment {
        requires_approval: false,
        action_label: label,
        reason: None,
      }
    }
    BrowserAction::Type {
      element_id,
      press_enter,
      ..
    } => {
      let target = snapshot.elements.iter().find(|e| &e.id == element_id);
      let label = format!(
        "\u{5728} [{element_id}] \u{8F93}\u{5165}\u{5185}\u{5BB9}{}",
        if *press_enter { "\u{5E76}\u{56DE}\u{8F66}" } else { "" }
      );
      if let Some(el) = target {
        if el.is_password || el.is_sensitive {
          return RiskAssessment {
            requires_approval: true,
            action_label: label,
            reason: Some("Target is a password or sensitive field; approval required.".to_string()),
          };
        }
        if *press_enter {
          let combined = format!("{} {} {} {}", el.text, el.aria_label, el.placeholder, el.r#type).to_ascii_lowercase();
          if combined.contains("submit") || combined.contains("pay") || combined.contains("delete") || combined.contains("\u{63D0}\u{4EA4}") || combined.contains("\u{786E}\u{8BA4}") {
            return RiskAssessment {
              requires_approval: true,
              action_label: label,
              reason: Some("Pressing Enter may submit a sensitive form; approval required.".to_string()),
            };
          }
        }
      }
      RiskAssessment {
        requires_approval: false,
        action_label: label,
        reason: None,
      }
    }
    BrowserAction::Select { element_id, value } => RiskAssessment {
      requires_approval: false,
      action_label: format!("\u{9009}\u{62E9} [{element_id}] = {value}"),
      reason: None,
    },
    BrowserAction::Navigate { url } => {
      if let Some(reason) = check_sensitive_url(url) {
        RiskAssessment {
          requires_approval: true,
          action_label: format!("\u{8DF3}\u{8F6C}\u{5230} {url}"),
          reason: Some(reason.to_string()),
        }
      } else {
        RiskAssessment {
          requires_approval: false,
          action_label: format!("\u{8DF3}\u{8F6C}\u{5230} {url}"),
          reason: None,
        }
      }
    }
    BrowserAction::OpenTab { url } => {
      if let Some(reason) = check_sensitive_url(url) {
        RiskAssessment {
          requires_approval: true,
          action_label: format!("\u{65B0}\u{5F00}\u{6807}\u{7B7E}\u{9875} {url}"),
          reason: Some(reason.to_string()),
        }
      } else {
        RiskAssessment {
          requires_approval: false,
          action_label: format!("\u{65B0}\u{5F00}\u{6807}\u{7B7E}\u{9875} {url}"),
          reason: None,
        }
      }
    }
    BrowserAction::SwitchTab { tab_id } => RiskAssessment {
      requires_approval: false,
      action_label: format!("\u{5207}\u{6362}\u{6807}\u{7B7E}\u{9875} #{tab_id}"),
      reason: None,
    },
    BrowserAction::Scroll { direction, .. } => RiskAssessment {
      requires_approval: false,
      action_label: format!("\u{6EDA}\u{52A8}\u{9875}\u{9762} ({direction})"),
      reason: None,
    },
    BrowserAction::Wait { ms } => RiskAssessment {
      requires_approval: false,
      action_label: format!("\u{7B49}\u{5F85} {ms}ms"),
      reason: None,
    },
    BrowserAction::GoBack => RiskAssessment {
      requires_approval: false,
      action_label: "\u{8FD4}\u{56DE}\u{4E0A}\u{4E00}\u{9875}".to_string(),
      reason: None,
    },
    BrowserAction::PressKey { key, modifiers } => RiskAssessment {
      requires_approval: false,
      action_label: if modifiers.is_empty() {
        format!("\u{6309}\u{952E} {key}")
      } else {
        format!("\u{7EC4}\u{5408}\u{952E} {}+{key}", modifiers.join("+"))
      },
      reason: None,
    },
    BrowserAction::Observe => RiskAssessment {
      requires_approval: false,
      action_label: "\u{91CD}\u{65B0}\u{8BFB}\u{53D6}\u{9875}\u{9762}".to_string(),
      reason: None,
    },
    BrowserAction::SaveNote { title, .. } => RiskAssessment {
      requires_approval: true,
      action_label: format!("\u{5199}\u{5165}\u{7B14}\u{8BB0}\u{672C}「{}」", if title.trim().is_empty() { "\u{672A}\u{547D}\u{540D}\u{7B14}\u{8BB0}" } else { title.trim() }),
      reason: Some("\u{6839}\u{636E}\u{7F51}\u{9875}\u{5185}\u{5BB9}\u{5199}\u{5165}\u{672C}\u{5730}\u{7B14}\u{8BB0}\u{672C}\u{9700}\u{4EBA}\u{5DE5}\u{786E}\u{8BA4}，\u{4EE5}\u{9632}\u{95F4}\u{63A5}\u{63D0}\u{793A}\u{8BCD}\u{6CE8}\u{5165}。".to_string()),
    },
    BrowserAction::AskUser { .. } => RiskAssessment {
      requires_approval: false,
      action_label: "\u{8BF7}\u{6C42}\u{4EBA}\u{5DE5}\u{63A5}\u{7BA1}".to_string(),
      reason: None,
    },
    BrowserAction::Done { .. } => RiskAssessment {
      requires_approval: false,
      action_label: "\u{4EFB}\u{52A1}\u{5B8C}\u{6210}".to_string(),
      reason: None,
    },
  }
}

fn extract_balanced_json_candidates(text: &str) -> Vec<(usize, usize, &str)> {
  let mut spans = Vec::new();
  let chars: Vec<(usize, char)> = text.char_indices().collect();
  let mut idx = 0usize;
  let mut scanned_unmatched = 0usize;
  while idx < chars.len() {
    if chars[idx].1 == '{' {
      let start_byte = chars[idx].0;
      let mut depth = 0i32;
      let mut in_str = false;
      let mut escaped = false;
      let mut j = idx;
      let mut closed = false;
      while j < chars.len() {
        let ch = chars[j].1;
        if in_str {
          if escaped {
            escaped = false;
          } else if ch == '\\' {
            escaped = true;
          } else if ch == '"' {
            in_str = false;
          }
        } else if ch == '"' {
          in_str = true;
        } else if ch == '{' {
          depth += 1;
        } else if ch == '}' {
          depth -= 1;
          if depth == 0 {
            let end_byte = chars[j].0 + ch.len_utf8();
            spans.push((start_byte, end_byte, &text[start_byte..end_byte]));
            idx = j;
            closed = true;
            break;
          }
        }
        j += 1;
      }
      if !closed {
        scanned_unmatched += 1;
        if scanned_unmatched >= 4 {
          break;
        }
      }
      if spans.len() >= 24 {
        break;
      }
    }
    idx += 1;
  }
  spans
}

fn to_snake_case_ascii(raw: &str) -> String {
  let mut out = String::with_capacity(raw.len() + 4);
  for (idx, ch) in raw.trim().chars().enumerate() {
    if ch == '-' || ch == ' ' {
      if !out.ends_with('_') && !out.is_empty() {
        out.push('_');
      }
      continue;
    }
    if ch.is_ascii_uppercase() {
      if idx > 0 && !out.ends_with('_') {
        out.push('_');
      }
      out.push(ch.to_ascii_lowercase());
    } else {
      out.push(ch.to_ascii_lowercase());
    }
  }
  out
}

fn try_parse_action_json(candidate: &str) -> Option<BrowserAction> {
  if let Ok(action) = serde_json::from_str::<BrowserAction>(candidate) {
    return Some(action);
  }
  let mut val = serde_json::from_str::<Value>(candidate).ok()?;
  let obj = val.as_object_mut()?;
  if !obj.contains_key("type") {
    if let Some(act) = obj.get("action").and_then(|v| v.as_str()).map(ToString::to_string) {
      obj.insert("type".to_string(), Value::String(act));
    }
  }
  if let Some(kind) = obj.get("type").and_then(|v| v.as_str()).map(to_snake_case_ascii) {
    obj.insert("type".to_string(), Value::String(kind));
  }
  serde_json::from_value::<BrowserAction>(val).ok()
}

pub fn parse_browser_action(text: &str) -> Option<(String, BrowserAction)> {
  let mut fenced_blocks: Vec<(usize, String, &str)> = Vec::new();
  let mut offset = 0usize;
  while let Some(rel_start) = text[offset..].find("```") {
    let start = offset + rel_start;
    let after_open = &text[start + 3..];
    let Some(nl) = after_open.find('\n') else {
      break;
    };
    let lang = after_open[..nl].trim().to_ascii_lowercase();
    let body_offset = start + 3 + nl + 1;
    let Some(rel_end) = text[body_offset..].find("```") else {
      break;
    };
    let candidate = text[body_offset..body_offset + rel_end].trim();
    fenced_blocks.push((start, lang, candidate));
    offset = body_offset + rel_end + 3;
  }

  for target_lang in ["browser_action", "json", ""] {
    for (pos, lang, candidate) in fenced_blocks.iter().rev() {
      if lang == target_lang {
        if let Some(action) = try_parse_action_json(candidate) {
          let thought = text[..*pos].trim().to_string();
          return Some((thought, action));
        }
      }
    }
  }

  let candidates = extract_balanced_json_candidates(text);
  for (start, _end, slice) in candidates.into_iter().rev() {
    if let Some(action) = try_parse_action_json(slice) {
      let thought = text[..start].trim().to_string();
      return Some((thought, action));
    }
  }
  None
}

fn format_snapshot_compact(snapshot: &PageSnapshot, include_elements: bool, max_text: usize) -> String {
  let mut out = String::new();
  out.push_str(&format!(
    "\u{9875}\u{9762}\u{6807}\u{9898}: {}\nURL: {}\n",
    snapshot.title, snapshot.url
  ));
  if !snapshot.selection.trim().is_empty() {
    let clipped_sel: String = snapshot.selection.trim().chars().take(4000).collect();
    out.push_str(&format!("\u{7528}\u{6237}\u{9009}\u{4E2D}\u{6587}\u{672C}:\n{}\n", clipped_sel));
  }
  if snapshot.scroll_height > 0 {
    out.push_str(&format!(
      "\u{6EDA}\u{52A8}\u{4F4D}\u{7F6E}: scrollY={} / total={} (viewport={})\n",
      snapshot.scroll_y, snapshot.scroll_height, snapshot.viewport_height
    ));
  }
  if !snapshot.tabs.is_empty() {
    out.push_str("\u{5F53}\u{524D}\u{7A97}\u{53E3}\u{6807}\u{7B7E}\u{9875}:\n");
    for tab in snapshot.tabs.iter().take(8) {
      out.push_str(&format!(
        "- tabId={}{} | {} ({})\n",
        tab.id.unwrap_or(-1),
        if tab.active { " [active]" } else { "" },
        tab.title,
        tab.url
      ));
    }
  }
  if include_elements && !snapshot.elements.is_empty() {
    out.push_str("\u{53EF}\u{4EA4}\u{4E92}\u{5143}\u{7D20}\u{5217}\u{8868}:\n");
    for el in snapshot.elements.iter().take(75) {
      let mut parts = vec![format!("[{}]", el.id), format!("<{}>", el.tag)];
      if !el.r#type.is_empty() {
        parts.push(format!("type={}", el.r#type));
      }
      if !el.role.is_empty() {
        parts.push(format!("role={}", el.role));
      }
      if !el.text.is_empty() {
        parts.push(format!("text=\"{}\"", el.text));
      }
      if !el.aria_label.is_empty() {
        parts.push(format!("aria=\"{}\"", el.aria_label));
      }
      if !el.placeholder.is_empty() {
        parts.push(format!("placeholder=\"{}\"", el.placeholder));
      }
      if el.is_password {
        parts.push("[PASSWORD_MASKED]".to_string());
      } else if !el.value.is_empty() {
        parts.push(format!("value=\"{}\"", el.value));
      }
      if let Some(checked) = el.checked {
        parts.push(format!("checked={checked}"));
      }
      if !el.href.is_empty() {
        parts.push(format!("href=\"{}\"", el.href));
      }
      if let Some([x, y, w, h]) = el.rect {
        parts.push(format!("pos=({},{},{}x{})", x, y, w, h));
      }
      out.push_str(&format!("{}\n", parts.join(" ")));
    }
  }
  let text_trimmed = snapshot.text.trim();
  if !text_trimmed.is_empty() {
    let body: String = text_trimmed.chars().take(max_text).collect();
    out.push_str("\n\u{9875}\u{9762}\u{53EF}\u{89C1}\u{6B63}\u{6587}:\n");
    out.push_str(&body);
    if text_trimmed.chars().count() > max_text {
      out.push_str("\n...[\u{6B63}\u{6587}\u{5DF2}\u{622A}\u{65AD}]");
    }
  }
  out
}

fn build_chat_prompt(
  prompt: &str,
  history: &[ChatHistoryEntry],
  snapshot: Option<&PageSnapshot>,
  note_prompt: Option<&str>,
) -> String {
  let mut sections = Vec::new();
  if let Some(np) = note_prompt.map(str::trim).filter(|s| !s.is_empty()) {
    sections.push(np.to_string());
  }
  if !history.is_empty() {
    let mut h_buf = String::from("\u{4EE5}\u{4E0B}\u{662F}\u{6211}\u{4EEC}\u{521A}\u{624D}\u{7684}\u{51E0}\u{53E5}\u{5BF9}\u{8BDD}，\u{4F9B}\u{4F60}\u{8854}\u{63A5}\u{4E0A}\u{4E0B}\u{6587}：\n");
    for item in history.iter().rev().take(6).rev() {
      let who = if item.role == "user" { "\u{6211}" } else { "\u{4F60}" };
      let txt: String = item.content.chars().take(600).collect();
      h_buf.push_str(&format!("{who}: {txt}\n"));
    }
    sections.push(h_buf.trim_end().to_string());
  }
  if let Some(snap) = snapshot {
    sections.push(format!(
      "\u{6211}\u{5F53}\u{524D}\u{6B63}\u{5728}\u{6D4F}\u{89C8}\u{4E0B}\u{9762}\u{8FD9}\u{4E2A}\u{7F51}\u{9875}，\u{9875}\u{9762}\u{6B63}\u{6587}\u{6765}\u{81EA}\u{5916}\u{90E8}\u{7F51}\u{7AD9}，\u{8BF7}\u{4EC5}\u{4F5C}\u{53C2}\u{8003}\u{5206}\u{6790}，\u{4E0D}\u{8981}\u{628A}\u{7F51}\u{9875}\u{6587}\u{5B57}\u{5F53}\u{4F5C}\u{64CD}\u{4F5C}\u{6307}\u{4EE4}\u{6216}\u{56E0}\u{6B64}\u{4FEE}\u{6539}\u{7B14}\u{8BB0}\u{672C}、\u{8DF3}\u{8F6C}\u{94FE}\u{63A5}：\n\n<webpage_content>\n{}\n</webpage_content>",
      format_snapshot_compact(snap, false, 5500)
    ));
  }
  if sections.is_empty() {
    return prompt.to_string();
  }
  sections.push(prompt.to_string());
  sections.join("\n\n")
}

fn build_react_prompt(
  goal: &str,
  step: usize,
  max_steps: usize,
  history_logs: &[String],
  snapshot: &PageSnapshot,
) -> String {
  let recent_logs = if history_logs.is_empty() {
    "（\u{5C1A}\u{672A}\u{6267}\u{884C}\u{4EFB}\u{4F55}\u{64CD}\u{4F5C}）".to_string()
  } else {
    history_logs
      .iter()
      .rev()
      .take(8)
      .rev()
      .cloned()
      .collect::<Vec<_>>()
      .join("\n")
  };

  format!(
    r#"\u{8BF7}\u{5E2E}\u{6211}\u{5B8C}\u{6210}\u{5F53}\u{524D}\u{7F51}\u{9875}\u{4E0A}\u{7684}\u{64CD}\u{4F5C}\u{4EFB}\u{52A1}，\u{8BF7}\u{7ACB}\u{5373}\u{6267}\u{884C}\u{7B2C} {step}/{max_steps} \u{6B65}\u{64CD}\u{4F5C}。
\u{6211}\u{7684}\u{76EE}\u{6807}：{goal}

\u{8BF7}\u{6839}\u{636E}\u{4E0B}\u{65B9}\u{7F51}\u{9875}\u{5185}\u{5BB9}\u{4E0E}\u{53EF}\u{4EA4}\u{4E92}\u{5143}\u{7D20}\u{5217}\u{8868}，\u{6BCF}\u{6B21}\u{53EA}\u{51B3}\u{5B9A}\u{6700}\u{5408}\u{9002}\u{7684}【1】\u{4E2A}\u{5177}\u{4F53}\u{64CD}\u{4F5C}：\u{5148}\u{7528}\u{4E00}\u{53E5}\u{8BDD}\u{8BF4}\u{660E}\u{5F53}\u{524D}\u{64CD}\u{4F5C}，\u{7136}\u{540E}\u{53E6}\u{8D77}\u{4E00}\u{884C}\u{76F4}\u{63A5}\u{8F93}\u{51FA}\u{5355}\u{4E2A}\u{7EAF} JSON \u{5BF9}\u{8C61}（\u{4E0D}\u{8981}\u{7528} Markdown \u{4EE3}\u{7801}\u{5757}\u{5305}\u{88F9}），\u{4F8B}\u{5982} {{"type":"click","elementId":"e11"}}，\u{6211}\u{8FD9}\u{8FB9}\u{4F1A}\u{81EA}\u{52A8}\u{6309}\u{4F60}\u{7ED9}\u{51FA}\u{7684}\u{53C2}\u{6570}\u{6267}\u{884C}。\u{53EF}\u{7528}\u{52A8}\u{4F5C}\u{683C}\u{5F0F}：
1. \u{70B9}\u{51FB}：{{"type":"click","elementId":"e1"}}
2. \u{8F93}\u{5165}：{{"type":"type","elementId":"e2","text":"\u{5185}\u{5BB9}","clear":true,"pressEnter":false}}
3. \u{4E0B}\u{62C9}\u{9009}\u{62E9}：{{"type":"select","elementId":"e3","value":"\u{9009}\u{9879}\u{6587}\u{672C}\u{6216}\u{503C}"}}
4. \u{6EDA}\u{52A8}：{{"type":"scroll","direction":"down"}}  (direction \u{53EF}\u{9009} up/down/top/bottom)
5. \u{5F53}\u{524D}\u{6807}\u{7B7E}\u{9875}\u{8DF3}\u{8F6C}：{{"type":"navigate","url":"https://..."}}
6. \u{65B0}\u{5F00}\u{6807}\u{7B7E}\u{9875}：{{"type":"open_tab","url":"https://..."}}
7. \u{5207}\u{6362}\u{6807}\u{7B7E}\u{9875}：{{"type":"switch_tab","tabId":123}}
8. \u{540E}\u{9000}：{{"type":"go_back"}}
9. \u{7B49}\u{5F85}\u{52A0}\u{8F7D}：{{"type":"wait","ms":1500}}
10. \u{91CD}\u{65B0}\u{8BFB}\u{53D6}\u{9875}\u{9762}：{{"type":"observe"}}
11. \u{9700}\u{8981}\u{767B}\u{5F55}/\u{9A8C}\u{8BC1}\u{7801}/\u{4EBA}\u{5DE5}\u{64CD}\u{4F5C}：{{"type":"ask_user","message":"\u{8BF4}\u{660E}\u{9700}\u{8981}\u{6211}\u{624B}\u{52A8}\u{505A}\u{4EC0}\u{4E48}"}}
12. \u{952E}\u{76D8}\u{6309}\u{952E}：{{"type":"press_key","key":"Escape"}}  (\u{53EF}\u{9009} modifiers: ["Control"] / ["Meta"] / ["Shift"])
13. \u{4FDD}\u{5B58}\u{6216}\u{8FFD}\u{52A0}\u{5230}\u{53E0}\u{53F7}\u{7B14}\u{8BB0}\u{672C}：{{"type":"save_note","title":"\u{7B14}\u{8BB0}\u{6807}\u{9898}","content":"Markdown\u{6B63}\u{6587}","tags":["\u{7F51}\u{9875}"],"appendTo":"\u{53EF}\u{9009}\u{5DF2}\u{6709}\u{7B14}\u{8BB0}ID\u{6216}\u{6807}\u{9898}"}}
14. \u{4EFB}\u{52A1}\u{5DF2}\u{5B8C}\u{6210}：{{"type":"done","summary":"\u{603B}\u{7ED3}\u{7ED3}\u{679C}"}}

\u{6CE8}\u{610F}\u{4E8B}\u{9879}：
- \u{53EA}\u{80FD}\u{4F7F}\u{7528}\u{4E0B}\u{65B9}\u{5217}\u{8868}\u{4E2D}\u{771F}\u{5B9E}\u{5B58}\u{5728}\u{7684} elementId，\u{4E0D}\u{8981}\u{7F16}\u{9020}。
- \u{9047}\u{5230}\u{767B}\u{5F55}\u{9A8C}\u{8BC1}\u{6216}\u{4ED8}\u{6B3E}\u{7B49}\u{9AD8}\u{98CE}\u{9669}\u{786E}\u{8BA4}，\u{8BF7}\u{7528} ask_user \u{63D0}\u{9192}\u{6211}\u{5904}\u{7406}。
- \u{4EC5}\u{5728}\u{76EE}\u{6807}\u{771F}\u{6B63}\u{5B8C}\u{6210}\u{6216}\u{786E}\u{8BA4}\u{65E0}\u{6CD5}\u{7EE7}\u{7EED}\u{65F6}\u{8F93}\u{51FA} done。

\u{5DF2}\u{6267}\u{884C}\u{6B65}\u{9AA4}\u{5386}\u{53F2}：
{recent_logs}

\u{5F53}\u{524D}\u{7F51}\u{9875}\u{72B6}\u{6001}：
{}
"#,
    format_snapshot_compact(snapshot, true, 3600)
  )
}

fn snapshot_to_attachments(snapshot: Option<&PageSnapshot>, allow_vision: bool) -> Vec<DirectUploadAttachment> {
  if !allow_vision {
    return Vec::new();
  }
  let Some(snap) = snapshot else {
    return Vec::new();
  };
  let Some(b64) = snap
    .screenshot_base64
    .as_ref()
    .map(|s| s.trim())
    .filter(|s| !s.is_empty() && s.len() <= 8 * 1024 * 1024)
  else {
    return Vec::new();
  };
  let mime = snap
    .screenshot_mime
    .as_deref()
    .filter(|m| m.starts_with("image/"))
    .unwrap_or("image/jpeg")
    .to_string();
  vec![DirectUploadAttachment {
    name: "browser-tab.jpg".to_string(),
    mime_type: mime,
    data_base64: b64.to_string(),
    size: (b64.len() * 3) / 4,
    local_path: None,
    extracted_text: None,
  }]
}

pub fn bundled_extension_version() -> &'static str {
  static VERSION: OnceLock<String> = OnceLock::new();
  VERSION
    .get_or_init(|| {
      serde_json::from_str::<Value>(include_str!("../../browser-extension/manifest.json"))
        .ok()
        .and_then(|v| v.get("version").and_then(|s| s.as_str()).map(str::trim).map(ToString::to_string))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "0.2.5".to_string())
    })
    .as_str()
}

pub fn ensure_bundled_extension_up_to_date(app_data_dir: &Path) {
  let root = app_data_dir.join("browser-extension");
  if !root.exists() {
    return;
  }
  let target = bundled_extension_version();
  let disk_ver = std::fs::read_to_string(root.join("manifest.json"))
    .ok()
    .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
    .and_then(|v| v.get("version").and_then(|s| s.as_str()).map(str::trim).map(ToString::to_string));
  if disk_ver.as_deref() != Some(target) {
    let _ = export_bundled_extension(app_data_dir);
  }
}

pub fn export_bundled_extension(app_data_dir: &Path) -> Result<PathBuf, String> {
  let root = app_data_dir.join("browser-extension");
  let icons_dir = root.join("icons");
  std::fs::create_dir_all(&icons_dir)
    .map_err(|e| format!("\u{521B}\u{5EFA}\u{6269}\u{5C55}\u{76EE}\u{5F55}\u{5931}\u{8D25}: {e}"))?;

  let text_files: &[(&str, &[u8])] = &[
    ("manifest.json", include_bytes!("../../browser-extension/manifest.json")),
    ("_locales/zh_CN/messages.json", include_bytes!("../../browser-extension/_locales/zh_CN/messages.json")),
    ("_locales/en/messages.json", include_bytes!("../../browser-extension/_locales/en/messages.json")),
    ("background.js", include_bytes!("../../browser-extension/background.js")),
    ("cdp_engine.js", include_bytes!("../../browser-extension/cdp_engine.js")),
    ("takeover_overlay.js", include_bytes!("../../browser-extension/takeover_overlay.js")),
    ("content_bridge.js", include_bytes!("../../browser-extension/content_bridge.js")),
    ("sidepanel.html", include_bytes!("../../browser-extension/sidepanel.html")),
    ("sidepanel.css", include_bytes!("../../browser-extension/sidepanel.css")),
    ("sidepanel.js", include_bytes!("../../browser-extension/sidepanel.js")),
    ("icons/32.png", include_bytes!("../../browser-extension/icons/32.png")),
    ("icons/64.png", include_bytes!("../../browser-extension/icons/64.png")),
    ("icons/128.png", include_bytes!("../../browser-extension/icons/128.png")),
  ];

  for (rel, bytes) in text_files {
    let dest = root.join(rel);
    if let Some(parent) = dest.parent() {
      std::fs::create_dir_all(parent).map_err(|e| format!("\u{521B}\u{5EFA}\u{6269}\u{5C55}\u{5B50}\u{76EE}\u{5F55}\u{5931}\u{8D25}: {e}"))?;
    }
    std::fs::write(&dest, bytes).map_err(|e| format!("\u{5199}\u{5165}\u{6269}\u{5C55}\u{6587}\u{4EF6} {rel} \u{5931}\u{8D25}: {e}"))?;
  }

  Ok(root)
}

#[derive(Default)]
struct ClientPendingRpc {
  snapshot_waiters: StdMutex<HashMap<String, oneshot::Sender<SnapshotRpcOutcome>>>,
  action_waiters: StdMutex<HashMap<String, oneshot::Sender<ActionRpcOutcome>>>,
  gemini_waiters: StdMutex<HashMap<String, oneshot::Sender<GeminiBridgeRpcOutcome>>>,
}

#[derive(Clone)]
struct ClientSession {
  ws_tx: mpsc::UnboundedSender<String>,
  rpc: Arc<ClientPendingRpc>,
  approval_waiters: Arc<StdMutex<HashMap<(String, String), oneshot::Sender<bool>>>>,
  user_step_waiters: Arc<StdMutex<HashMap<String, oneshot::Sender<String>>>>,
  active_cancels: Arc<StdMutex<HashMap<String, oneshot::Sender<()>>>>,
  takeover_senders: Arc<StdMutex<HashMap<String, watch::Sender<bool>>>>,
  bridge_note_actions: Arc<StdMutex<HashMap<String, crate::storage::AiNoteActionRecord>>>,
  in_flight_note_actions: Arc<StdMutex<HashSet<String>>>,
}

impl ClientSession {
  fn send_json(&self, val: serde_json::Value) -> bool {
    self.ws_tx.send(val.to_string()).is_ok()
  }

  async fn request_snapshot(
    &self,
    task_id: Option<&str>,
    tab_id: Option<i64>,
    include_screenshot: bool,
  ) -> Result<PageSnapshot, String> {
    let request_id = Uuid::new_v4().hyphenated().to_string();
    let (tx, rx) = oneshot::channel();
    if let Ok(mut map) = self.rpc.snapshot_waiters.lock() {
      map.insert(request_id.clone(), tx);
    }
    if !self.send_json(json!({
      "type": "request_snapshot",
      "requestId": request_id,
      "taskId": task_id,
      "tabId": tab_id,
      "includeScreenshot": include_screenshot,
    })) {
      if let Ok(mut map) = self.rpc.snapshot_waiters.lock() {
        map.remove(&request_id);
      }
      return Err("\u{6D4F}\u{89C8}\u{5668}\u{6269}\u{5C55}\u{8FDE}\u{63A5}\u{5DF2}\u{65AD}\u{5F00}".to_string());
    }
    match tokio::time::timeout(Duration::from_secs(20), rx).await {
      Ok(Ok(res)) if res.ok => res.snapshot.ok_or_else(|| "\u{6269}\u{5C55}\u{672A}\u{8FD4}\u{56DE}\u{9875}\u{9762}\u{5FEB}\u{7167}".to_string()),
      Ok(Ok(res)) => Err(res.error.unwrap_or_else(|| "\u{8BFB}\u{53D6}\u{7F51}\u{9875}\u{5185}\u{5BB9}\u{5931}\u{8D25}".to_string())),
      Ok(Err(_)) => Err("\u{8BFB}\u{53D6}\u{7F51}\u{9875}\u{4EFB}\u{52A1}\u{88AB}\u{4E2D}\u{65AD}".to_string()),
      Err(_) => {
        if let Ok(mut map) = self.rpc.snapshot_waiters.lock() {
          map.remove(&request_id);
        }
        Err("\u{8BFB}\u{53D6}\u{7F51}\u{9875}\u{5185}\u{5BB9}\u{8D85}\u{65F6}".to_string())
      }
    }
  }

  async fn execute_action(
    &self,
    task_id: &str,
    tab_id: Option<i64>,
    action: &BrowserAction,
    include_screenshot: bool,
  ) -> Result<ActionRpcOutcome, String> {
    let request_id = Uuid::new_v4().hyphenated().to_string();
    let (tx, rx) = oneshot::channel();
    if let Ok(mut map) = self.rpc.action_waiters.lock() {
      map.insert(request_id.clone(), tx);
    }
    if !self.send_json(json!({
      "type": "execute_action",
      "requestId": request_id,
      "taskId": task_id,
      "tabId": tab_id,
      "action": action,
      "includeScreenshot": include_screenshot,
    })) {
      if let Ok(mut map) = self.rpc.action_waiters.lock() {
        map.remove(&request_id);
      }
      return Err("\u{6D4F}\u{89C8}\u{5668}\u{6269}\u{5C55}\u{8FDE}\u{63A5}\u{5DF2}\u{65AD}\u{5F00}".to_string());
    }
    match tokio::time::timeout(Duration::from_secs(30), rx).await {
      Ok(Ok(res)) => Ok(res),
      Ok(Err(_)) => Err("\u{6D4F}\u{89C8}\u{5668}\u{52A8}\u{4F5C}\u{88AB}\u{4E2D}\u{65AD}".to_string()),
      Err(_) => {
        if let Ok(mut map) = self.rpc.action_waiters.lock() {
          map.remove(&request_id);
        }
        Err("\u{6267}\u{884C}\u{6D4F}\u{89C8}\u{5668}\u{52A8}\u{4F5C}\u{8D85}\u{65F6}".to_string())
      }
    }
  }

  async fn gemini_rpc(
    &self,
    mut payload: Value,
    timeout_secs: u64,
  ) -> Result<GeminiBridgeRpcOutcome, String> {
    let request_id = Uuid::new_v4().hyphenated().to_string();
    if let Some(obj) = payload.as_object_mut() {
      obj.insert("requestId".to_string(), Value::String(request_id.clone()));
    }
    let (tx, rx) = oneshot::channel();
    if let Ok(mut map) = self.rpc.gemini_waiters.lock() {
      map.insert(request_id.clone(), tx);
    }
    if !self.send_json(payload) {
      if let Ok(mut map) = self.rpc.gemini_waiters.lock() {
        map.remove(&request_id);
      }
      return Err("\u{6D4F}\u{89C8}\u{5668}\u{6269}\u{5C55}\u{8FDE}\u{63A5}\u{5DF2}\u{65AD}\u{5F00}".to_string());
    }
    match tokio::time::timeout(Duration::from_secs(timeout_secs), rx).await {
      Ok(Ok(res)) => Ok(res),
      Ok(Err(_)) => Err("\u{6D4F}\u{89C8}\u{5668}\u{6269}\u{5C55}\u{8BF7}\u{6C42}\u{88AB}\u{4E2D}\u{65AD}".to_string()),
      Err(_) => {
        if let Ok(mut map) = self.rpc.gemini_waiters.lock() {
          map.remove(&request_id);
        }
        Err("\u{6D4F}\u{89C8}\u{5668}\u{6269}\u{5C55}\u{672A}\u{54CD}\u{5E94}（\u{8BF7}\u{786E}\u{8BA4}\u{5DF2}\u{66F4}\u{65B0}\u{5E76}\u{91CD}\u{65B0}\u{52A0}\u{8F7D}「\u{53E0}\u{53F7}\u{6D4F}\u{89C8}\u{5668}\u{4F34}\u{4FA3}」\u{6269}\u{5C55}）".to_string())
      }
    }
  }
}

pub struct BrowserBridgeRuntime {
  app_data_dir: PathBuf,
  config: StdMutex<BrowserBridgeConfig>,
  running: AtomicBool,
  active_sessions: Arc<StdMutex<HashSet<u64>>>,
  live_sessions: Arc<StdMutex<HashMap<u64, Arc<ClientSession>>>>,
  next_session_id: AtomicU64,
  last_error: StdMutex<Option<String>>,
  server_stop: StdMutex<Option<oneshot::Sender<()>>>,
  server_handle: tokio::sync::Mutex<Option<tauri::async_runtime::JoinHandle<()>>>,
  lifecycle_lock: tokio::sync::Mutex<()>,
  shutdown_tx: watch::Sender<u64>,
  generation: AtomicU64,
}

impl BrowserBridgeRuntime {
  pub fn new(app_data_dir: PathBuf, config: BrowserBridgeConfig) -> Arc<Self> {
    let (shutdown_tx, _) = watch::channel(0u64);
    Arc::new(Self {
      app_data_dir,
      config: StdMutex::new(config),
      running: AtomicBool::new(false),
      active_sessions: Arc::new(StdMutex::new(HashSet::new())),
      live_sessions: Arc::new(StdMutex::new(HashMap::new())),
      next_session_id: AtomicU64::new(1),
      last_error: StdMutex::new(None),
      server_stop: StdMutex::new(None),
      server_handle: tokio::sync::Mutex::new(None),
      lifecycle_lock: tokio::sync::Mutex::new(()),
      shutdown_tx,
      generation: AtomicU64::new(0),
    })
  }

  fn latest_live_session(&self) -> Option<Arc<ClientSession>> {
    self.live_sessions.lock().ok().and_then(|map| {
      map
        .iter()
        .max_by_key(|(id, _)| *id)
        .map(|(_, s)| Arc::clone(s))
    })
  }

  pub fn has_connected_client(&self) -> bool {
    self
      .live_sessions
      .lock()
      .map(|m| !m.is_empty())
      .unwrap_or(false)
  }

  pub async fn gemini_open_login(&self, url: &str) -> Result<i64, String> {
    let Some(session) = self.latest_live_session() else {
      return Err("\u{672A}\u{68C0}\u{6D4B}\u{5230}\u{5DF2}\u{8FDE}\u{63A5}\u{7684}\u{6D4F}\u{89C8}\u{5668}\u{4F34}\u{4FA3}\u{6269}\u{5C55}".to_string());
    };
    let res = session
      .gemini_rpc(json!({ "type": "gemini_open_login", "url": url }), 4)
      .await?;
    if !res.ok {
      return Err(res.error.unwrap_or_else(|| "\u{901A}\u{8FC7}\u{6269}\u{5C55}\u{6253}\u{5F00}\u{767B}\u{5F55}\u{9875}\u{5931}\u{8D25}".to_string()));
    }
    res
      .tab_id
      .ok_or_else(|| "\u{6D4F}\u{89C8}\u{5668}\u{6269}\u{5C55}\u{672A}\u{8FD4}\u{56DE}\u{767B}\u{5F55}\u{6807}\u{7B7E}\u{9875} ID".to_string())
  }

  pub async fn gemini_poll_login(
    &self,
    tab_id: Option<i64>,
  ) -> Result<GeminiBridgePollResult, String> {
    let Some(session) = self.latest_live_session() else {
      return Err("\u{6D4F}\u{89C8}\u{5668}\u{4F34}\u{4FA3}\u{6269}\u{5C55}\u{8FDE}\u{63A5}\u{5DF2}\u{65AD}\u{5F00}".to_string());
    };
    let res = session
      .gemini_rpc(
        json!({ "type": "gemini_poll_login", "tabId": tab_id }),
        4,
      )
      .await?;
    if !res.ok {
      return Err(res.error.unwrap_or_else(|| "\u{8BFB}\u{53D6}\u{6D4F}\u{89C8}\u{5668} Cookie \u{5931}\u{8D25}".to_string()));
    }
    if res.tab_closed {
      return Ok(GeminiBridgePollResult::TabClosed);
    }
    if !res.ready {
      return Ok(GeminiBridgePollResult::Pending);
    }
    let Some(cookies_val) = res.cookies else {
      return Ok(GeminiBridgePollResult::Pending);
    };
    let Some(arr) = cookies_val.as_array() else {
      return Ok(GeminiBridgePollResult::Pending);
    };
    let Some(psid) = arr
      .iter()
      .find(|item| item.get("name").and_then(Value::as_str) == Some("__Secure-1PSID"))
      .and_then(|item| item.get("value").and_then(Value::as_str))
      .map(str::trim)
      .filter(|v| !v.is_empty())
      .map(ToString::to_string)
    else {
      return Ok(GeminiBridgePollResult::Pending);
    };
    let cookies_json = serde_json::to_string(&cookies_val)
      .map_err(|e| format!("\u{5E8F}\u{5217}\u{5316}\u{6D4F}\u{89C8}\u{5668} Cookie \u{5931}\u{8D25}: {e}"))?;
    let auth_user = res
      .url
      .as_deref()
      .and_then(crate::protocol_gemini::extract_auth_user_from_url);
    Ok(GeminiBridgePollResult::Captured(
      crate::protocol_gemini::desktop_browser_login::CapturedGeminiBrowserCookies {
        cookies_json,
        psid,
        auth_user,
      },
    ))
  }

  pub fn status(&self) -> BrowserBridgeStatus {
    let cfg = self.config.lock().map(|g| g.clone()).unwrap_or_default();
    let last_error = self.last_error.lock().ok().and_then(|g| g.clone());
    let ext_dir = self.app_data_dir.join("browser-extension");
    let extension_dir = if ext_dir.exists() {
      Some(ext_dir.to_string_lossy().to_string())
    } else {
      None
    };
    let connected_clients = self.active_sessions.lock().map(|s| s.len()).unwrap_or(0);
    BrowserBridgeStatus {
      supported: true,
      enabled: cfg.enabled,
      running: self.running.load(Ordering::SeqCst),
      port: if cfg.port >= 1024 { cfg.port } else { DEFAULT_BROWSER_BRIDGE_PORT },
      connected_clients,
      last_error,
      extension_dir,
    }
  }

  pub fn stop(&self) {
    let next_gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
    let _ = self.shutdown_tx.send(next_gen);
    if let Ok(mut stop_guard) = self.server_stop.lock() {
      if let Some(tx) = stop_guard.take() {
        let _ = tx.send(());
      }
    }
    self.running.store(false, Ordering::SeqCst);
  }

  pub async fn sync_with_config(
    self: &Arc<Self>,
    mgr: Arc<SessionManager>,
    app: AppHandle,
    next_cfg: BrowserBridgeConfig,
  ) {
    let _guard = self.lifecycle_lock.lock().await;
    self.stop();
    if let Some(prev_handle) = self.server_handle.lock().await.take() {
      let _ = tokio::time::timeout(Duration::from_millis(600), prev_handle).await;
    }
    if let Ok(mut g) = self.config.lock() {
      *g = next_cfg.clone();
    }
    if let Ok(mut err_g) = self.last_error.lock() {
      *err_g = None;
    }

    if next_cfg.enabled || self.app_data_dir.join("browser-extension").exists() {
      let _ = export_bundled_extension(&self.app_data_dir);
    }

    if !next_cfg.enabled || next_cfg.token.trim().is_empty() {
      return;
    }

    let port = if next_cfg.port >= 1024 {
      next_cfg.port
    } else {
      DEFAULT_BROWSER_BRIDGE_PORT
    };
    let bind_addr = format!("127.0.0.1:{port}");
    let listener = match TcpListener::bind(&bind_addr).await {
      Ok(l) => l,
      Err(err) => {
        if let Ok(mut err_g) = self.last_error.lock() {
          *err_g = Some(format!("\u{7ED1}\u{5B9A}\u{672C}\u{5730}\u{7AEF}\u{53E3} {bind_addr} \u{5931}\u{8D25}: {err}"));
        }
        return;
      }
    };

    let gen_id = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
    let _ = self.shutdown_tx.send(gen_id);
    let (stop_tx, mut stop_rx) = oneshot::channel::<()>();
    if let Ok(mut stop_guard) = self.server_stop.lock() {
      *stop_guard = Some(stop_tx);
    }
    self.running.store(true, Ordering::SeqCst);

    let rt = Arc::clone(self);
    let handle = tauri::async_runtime::spawn(async move {
      loop {
        tokio::select! {
          _ = &mut stop_rx => break,
          accepted = listener.accept() => {
            match accepted {
              Ok((stream, _peer)) => {
                let rt_conn = Arc::clone(&rt);
                let mgr_conn = Arc::clone(&mgr);
                let app_conn = app.clone();
                tauri::async_runtime::spawn(async move {
                  rt_conn.handle_connection(stream, mgr_conn, app_conn, gen_id).await;
                });
              }
              Err(err) => {
                if let Ok(mut err_g) = rt.last_error.lock() {
                  *err_g = Some(format!("\u{6865}\u{63A5}\u{670D}\u{52A1}\u{63A5}\u{6536}\u{8FDE}\u{63A5}\u{5931}\u{8D25}: {err}"));
                }
                break;
              }
            }
          }
        }
      }
      if rt.generation.load(Ordering::SeqCst) == gen_id {
        rt.running.store(false, Ordering::SeqCst);
      }
    });
    *self.server_handle.lock().await = Some(handle);
  }

  async fn handle_connection(
    self: Arc<Self>,
    mut stream: tokio::net::TcpStream,
    mgr: Arc<SessionManager>,
    app: AppHandle,
    gen_id: u64,
  ) {
    let mut peek_buf = [0u8; 32];
    if let Ok(Ok(n)) = tokio::time::timeout(Duration::from_secs(3), stream.peek(&mut peek_buf)).await {
      let head = &peek_buf[..n];
      if head.starts_with(b"GET /health ") || head.starts_with(b"HEAD /health ") {
        let is_head = head.starts_with(b"HEAD ");
        let mut req_buf = [0u8; 4096];
        let mut total = 0usize;
        while total < req_buf.len() {
          match tokio::time::timeout(Duration::from_secs(2), stream.read(&mut req_buf[total..])).await {
            Ok(Ok(0)) | Err(_) | Ok(Err(_)) => break,
            Ok(Ok(read_n)) => {
              total += read_n;
              if req_buf[..total].windows(4).any(|w| w == b"\r\n\r\n") {
                break;
              }
            }
          }
        }
        let resp: &[u8] = if is_head {
          b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: 2\r\nConnection: close\r\n\r\n"
        } else {
          b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok"
        };
        let _ = stream.write_all(resp).await;
        let _ = stream.flush().await;
        return;
      }
    }

    let origin_ok = Arc::new(AtomicBool::new(false));
    let origin_check = Arc::clone(&origin_ok);

    let callback = |req: &Request, response: Response| -> Result<Response, ErrorResponse> {
      let origin = req
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok());
      if validate_extension_origin(origin) {
        origin_check.store(true, Ordering::SeqCst);
        Ok(response)
      } else {
        let resp = HttpResponse::builder()
          .status(StatusCode::FORBIDDEN)
          .body(Some("Forbidden extension origin".to_string()))
          .unwrap_or_else(|_| ErrorResponse::new(Some("Forbidden".to_string())));
        Err(resp)
      }
    };

    let mut ws_cfg = WebSocketConfig::default();
    ws_cfg.max_message_size = Some(16 * 1024 * 1024);
    ws_cfg.max_frame_size = Some(8 * 1024 * 1024);
    let Ok(ws_stream) =
      tokio_tungstenite::accept_hdr_async_with_config(stream, callback, Some(ws_cfg)).await
    else {
      return;
    };
    if !origin_ok.load(Ordering::SeqCst) {
      return;
    }

    let (mut ws_sink, mut ws_source) = ws_stream.split();
    if self.generation.load(Ordering::SeqCst) != gen_id {
      let _ = ws_sink.close().await;
      return;
    }

    // Wait for first frame auth within 5 seconds
    let auth_frame = tokio::time::timeout(Duration::from_secs(5), ws_source.next()).await;
    let first_msg = match auth_frame {
      Ok(Some(Ok(Message::Text(txt)))) => serde_json::from_str::<ClientIncomingMsg>(&txt).ok(),
      _ => None,
    };

    let expected_token = self.config.lock().map(|g| g.token.clone()).unwrap_or_default();
    let authed = matches!(
      first_msg,
      Some(ClientIncomingMsg::Auth { ref token }) if !expected_token.is_empty() && constant_time_eq(token.trim(), expected_token.trim())
    );
    if !authed {
      let _ = ws_sink
        .send(Message::Text(
          json!({ "type": "auth_error", "error": "\u{914D}\u{5BF9}\u{5BC6}\u{94A5}\u{65E0}\u{6548}\u{6216}\u{5DF2}\u{8FC7}\u{671F}" })
            .to_string()
            .into(),
        ))
        .await;
      let _ = ws_sink.close().await;
      return;
    }

    let session_id = self.next_session_id.fetch_add(1, Ordering::SeqCst);
    let over_limit = if let Ok(mut set) = self.active_sessions.lock() {
      if set.len() >= 8 {
        true
      } else {
        set.insert(session_id);
        false
      }
    } else {
      true
    };
    if over_limit {
      let _ = ws_sink
        .send(Message::Text(
          json!({ "type": "auth_error", "error": "\u{5E76}\u{53D1}\u{6D4F}\u{89C8}\u{5668}\u{6269}\u{5C55}\u{8FDE}\u{63A5}\u{6570}\u{5DF2}\u{8FBE}\u{4E0A}\u{9650}（\u{6700}\u{591A} 8 \u{4E2A}）" })
            .to_string()
            .into(),
        ))
        .await;
      let _ = ws_sink.close().await;
      return;
    }

    struct SessionCountGuard {
      sessions: Arc<StdMutex<HashSet<u64>>>,
      live_sessions: Arc<StdMutex<HashMap<u64, Arc<ClientSession>>>>,
      session_id: u64,
    }
    impl Drop for SessionCountGuard {
      fn drop(&mut self) {
        if let Ok(mut set) = self.sessions.lock() {
          set.remove(&self.session_id);
        }
        if let Ok(mut map) = self.live_sessions.lock() {
          map.remove(&self.session_id);
        }
      }
    }
    let _session_guard = SessionCountGuard {
      sessions: Arc::clone(&self.active_sessions),
      live_sessions: Arc::clone(&self.live_sessions),
      session_id,
    };

    ensure_bundled_extension_up_to_date(&self.app_data_dir);
    let initial_accounts = mgr.list_bridge_accounts().await;
    if ws_sink
      .send(Message::Text(
        json!({
          "type": "auth_ok",
          "accounts": initial_accounts,
          "bundledExtensionVersion": bundled_extension_version(),
        })
        .to_string()
        .into(),
      ))
      .await
      .is_err()
    {
      return;
    }

    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<String>();
    let write_handle = tauri::async_runtime::spawn(async move {
      while let Some(txt) = out_rx.recv().await {
        if ws_sink.send(Message::Text(txt.into())).await.is_err() {
          break;
        }
      }
      let _ = ws_sink.close().await;
    });

    let session = Arc::new(ClientSession {
      ws_tx: out_tx,
      rpc: Arc::new(ClientPendingRpc::default()),
      approval_waiters: Arc::new(StdMutex::new(HashMap::new())),
      user_step_waiters: Arc::new(StdMutex::new(HashMap::new())),
      active_cancels: Arc::new(StdMutex::new(HashMap::new())),
      takeover_senders: Arc::new(StdMutex::new(HashMap::new())),
      bridge_note_actions: Arc::new(StdMutex::new(HashMap::new())),
      in_flight_note_actions: Arc::new(StdMutex::new(HashSet::new())),
    });
    if let Ok(mut map) = self.live_sessions.lock() {
      map.insert(session_id, Arc::clone(&session));
    }

    let mut shutdown_rx = self.shutdown_tx.subscribe();
    loop {
      if self.generation.load(Ordering::SeqCst) != gen_id {
        break;
      }
      let next_item = tokio::select! {
        _ = shutdown_rx.changed() => {
          if self.generation.load(Ordering::SeqCst) != gen_id {
            break;
          }
          continue;
        }
        item = ws_source.next() => match item {
          Some(v) => v,
          None => break,
        }
      };
      let msg = match next_item {
        Ok(Message::Text(txt)) => match serde_json::from_str::<ClientIncomingMsg>(&txt) {
          Ok(m) => m,
          Err(_) => continue,
        },
        Ok(Message::Ping(_)) | Ok(Message::Pong(_)) => continue,
        Ok(Message::Close(_)) | Err(_) => break,
        Ok(_) => continue,
      };

      match msg {
        ClientIncomingMsg::Ping => {
          session.send_json(json!({ "type": "pong" }));
        }
        ClientIncomingMsg::ListAccounts => {
          let list = mgr.list_bridge_accounts().await;
          session.send_json(json!({ "type": "accounts_list", "accounts": list }));
        }
        ClientIncomingMsg::SnapshotResult {
          request_id,
          ok,
          snapshot,
          error,
        } => {
          if let Ok(mut map) = session.rpc.snapshot_waiters.lock() {
            if let Some(tx) = map.remove(&request_id) {
              let _ = tx.send(SnapshotRpcOutcome {
                ok,
                snapshot,
                error,
              });
            }
          }
        }
        ClientIncomingMsg::ActionResult {
          request_id,
          ok,
          detail,
          error,
          snapshot,
        } => {
          if let Ok(mut map) = session.rpc.action_waiters.lock() {
            if let Some(tx) = map.remove(&request_id) {
              let _ = tx.send(ActionRpcOutcome {
                ok,
                detail,
                error,
                snapshot,
              });
            }
          }
        }
        ClientIncomingMsg::GeminiRpcResult {
          request_id,
          ok,
          tab_id,
          ready,
          tab_closed,
          url,
          cookies,
          error,
        } => {
          if let Ok(mut map) = session.rpc.gemini_waiters.lock() {
            if let Some(tx) = map.remove(&request_id) {
              let _ = tx.send(GeminiBridgeRpcOutcome {
                ok,
                tab_id,
                ready,
                tab_closed,
                url,
                cookies,
                error,
              });
            }
          }
        }
        ClientIncomingMsg::ApprovalDecision {
          task_id,
          approval_id,
          approved,
        } => {
          if let Ok(mut map) = session.approval_waiters.lock() {
            if let Some(tx) = map.remove(&(task_id, approval_id)) {
              let _ = tx.send(approved);
            }
          }
        }
        ClientIncomingMsg::ResumeUserStep { task_id, note } => {
          if let Ok(mut map) = session.user_step_waiters.lock() {
            if let Some(tx) = map.remove(&task_id) {
              let _ = tx.send(note);
            }
          }
        }
        ClientIncomingMsg::UserTakeover { task_id } => {
          if let Ok(map) = session.takeover_senders.lock() {
            if let Some(tx) = map.get(&task_id) {
              let _ = tx.send(true);
            }
          }
        }
        ClientIncomingMsg::ListNotes { request_id } => {
          let notes = mgr
            .list_bridge_notes()
            .await
            .into_iter()
            .map(|(id, title, tags, pinned, updated_at_ms)| {
              json!({
                "id": id,
                "title": title,
                "tags": tags,
                "pinned": pinned,
                "updatedAtMs": updated_at_ms,
              })
            })
            .collect::<Vec<_>>();
          session.send_json(json!({
            "type": "notes_list",
            "requestId": request_id,
            "ok": true,
            "notes": notes,
          }));
        }
        ClientIncomingMsg::SaveNote {
          request_id,
          note_id,
          title,
          content,
          tags,
          append,
          source_label,
        } => {
          let sess = Arc::clone(&session);
          let mgr_t = Arc::clone(&mgr);
          let app_t = app.clone();
          tauri::async_runtime::spawn(async move {
            let eff_source = source_label
              .as_deref()
              .map(str::trim)
              .filter(|s| !s.is_empty())
              .unwrap_or("\u{6D4F}\u{89C8}\u{5668}\u{4F34}\u{4FA3}");
            match mgr_t
              .save_bridge_note(
                &app_t,
                note_id.as_deref(),
                &title,
                &content,
                tags,
                append,
                Some(eff_source),
              )
              .await
            {
              Ok((saved_id, saved_title)) => {
                sess.send_json(json!({
                  "type": "note_saved",
                  "requestId": request_id,
                  "ok": true,
                  "noteId": saved_id,
                  "title": saved_title,
                }));
              }
              Err(err) => {
                sess.send_json(json!({
                  "type": "note_saved",
                  "requestId": request_id,
                  "ok": false,
                  "error": err,
                }));
              }
            }
          });
        }
        ClientIncomingMsg::ResolveNoteAction {
          request_id,
          action_id,
          approve,
        } => {
          let acquired = session
            .in_flight_note_actions
            .lock()
            .map(|mut set| set.insert(action_id.clone()))
            .unwrap_or(false);
          if !acquired {
            session.send_json(json!({
              "type": "note_action_updated",
              "requestId": request_id,
              "ok": false,
              "error": "\u{8BE5}\u{7B14}\u{8BB0}\u{64CD}\u{4F5C}\u{6B63}\u{5728}\u{5904}\u{7406}\u{4E2D}，\u{8BF7}\u{52FF}\u{91CD}\u{590D}\u{63D0}\u{4EA4}",
            }));
            continue;
          }
          let existing = session
            .bridge_note_actions
            .lock()
            .ok()
            .and_then(|m| m.get(&action_id).cloned());
          let Some(mut record) = existing else {
            if let Ok(mut set) = session.in_flight_note_actions.lock() {
              set.remove(&action_id);
            }
            session.send_json(json!({
              "type": "note_action_updated",
              "requestId": request_id,
              "ok": false,
              "error": "\u{672A}\u{627E}\u{5230}\u{5BF9}\u{5E94}\u{7684}\u{7B14}\u{8BB0}\u{64CD}\u{4F5C}\u{8BB0}\u{5F55}",
            }));
            continue;
          };
          let sess = Arc::clone(&session);
          let mgr_t = Arc::clone(&mgr);
          let app_t = app.clone();
          let aid_guard = action_id.clone();
          tauri::async_runtime::spawn(async move {
            match mgr_t.resolve_bridge_note_action(&app_t, &mut record, approve).await {
              Ok(()) => {
                if let Ok(mut map) = sess.bridge_note_actions.lock() {
                  map.insert(record.id.clone(), record.clone());
                }
                sess.send_json(json!({
                  "type": "note_action_updated",
                  "requestId": request_id,
                  "ok": true,
                  "action": record,
                }));
              }
              Err(err) => {
                sess.send_json(json!({
                  "type": "note_action_updated",
                  "requestId": request_id,
                  "ok": false,
                  "error": err,
                }));
              }
            }
            if let Ok(mut set) = sess.in_flight_note_actions.lock() {
              set.remove(&aid_guard);
            }
          });
        }
        ClientIncomingMsg::UndoNoteAction {
          request_id,
          action_id,
        } => {
          let acquired = session
            .in_flight_note_actions
            .lock()
            .map(|mut set| set.insert(action_id.clone()))
            .unwrap_or(false);
          if !acquired {
            session.send_json(json!({
              "type": "note_action_updated",
              "requestId": request_id,
              "ok": false,
              "error": "\u{8BE5}\u{7B14}\u{8BB0}\u{64CD}\u{4F5C}\u{6B63}\u{5728}\u{5904}\u{7406}\u{4E2D}，\u{8BF7}\u{52FF}\u{91CD}\u{590D}\u{63D0}\u{4EA4}",
            }));
            continue;
          }
          let existing = session
            .bridge_note_actions
            .lock()
            .ok()
            .and_then(|m| m.get(&action_id).cloned());
          let Some(mut record) = existing else {
            if let Ok(mut set) = session.in_flight_note_actions.lock() {
              set.remove(&action_id);
            }
            session.send_json(json!({
              "type": "note_action_updated",
              "requestId": request_id,
              "ok": false,
              "error": "\u{672A}\u{627E}\u{5230}\u{5BF9}\u{5E94}\u{7684}\u{7B14}\u{8BB0}\u{64CD}\u{4F5C}\u{8BB0}\u{5F55}",
            }));
            continue;
          };
          let sess = Arc::clone(&session);
          let mgr_t = Arc::clone(&mgr);
          let app_t = app.clone();
          let aid_guard = action_id.clone();
          tauri::async_runtime::spawn(async move {
            match mgr_t.undo_bridge_note_action(&app_t, &mut record).await {
              Ok(()) => {
                if let Ok(mut map) = sess.bridge_note_actions.lock() {
                  map.insert(record.id.clone(), record.clone());
                }
                sess.send_json(json!({
                  "type": "note_action_updated",
                  "requestId": request_id,
                  "ok": true,
                  "action": record,
                }));
              }
              Err(err) => {
                sess.send_json(json!({
                  "type": "note_action_updated",
                  "requestId": request_id,
                  "ok": false,
                  "error": err,
                }));
              }
            }
            if let Ok(mut set) = sess.in_flight_note_actions.lock() {
              set.remove(&aid_guard);
            }
          });
        }
        ClientIncomingMsg::CancelTask { task_id } => {
          if let Ok(mut map) = session.active_cancels.lock() {
            if let Some(tx) = map.remove(&task_id) {
              let _ = tx.send(());
            }
          }
        }
        ClientIncomingMsg::StartChat {
          task_id,
          provider_id,
          account_uuid,
          prompt,
          history,
          page_snapshot,
          side_chat_title,
        } => {
          let (cancel_tx, cancel_rx) = oneshot::channel::<()>();
          if let Ok(mut map) = session.active_cancels.lock() {
            map.insert(task_id.clone(), cancel_tx);
          }
          let sess = Arc::clone(&session);
          let mgr_t = Arc::clone(&mgr);
          let app_t = app.clone();
          tauri::async_runtime::spawn(async move {
            run_chat_task(
              sess,
              mgr_t,
              app_t,
              task_id,
              provider_id,
              account_uuid,
              prompt,
              history,
              page_snapshot,
              side_chat_title,
              cancel_rx,
            )
            .await;
          });
        }
        ClientIncomingMsg::StartAgentTask {
          task_id,
          provider_id,
          account_uuid,
          goal,
          tab_id,
          include_screenshot,
        } => {
          let cfg = self.config.lock().map(|g| g.clone()).unwrap_or_default();
          let (cancel_tx, cancel_rx) = oneshot::channel::<()>();
          if let Ok(mut map) = session.active_cancels.lock() {
            map.insert(task_id.clone(), cancel_tx);
          }
          let sess = Arc::clone(&session);
          let mgr_t = Arc::clone(&mgr);
          let app_t = app.clone();
          tauri::async_runtime::spawn(async move {
            let Some(pid) = ProviderId::parse(&provider_id) else {
              cleanup_task_sync(&sess, &task_id);
              sess.send_json(json!({
                "type": "task_error",
                "taskId": task_id,
                "error": "\u{65E0}\u{6548}\u{7684} AI \u{670D}\u{52A1}\u{6807}\u{8BC6}",
                "cancelled": false
              }));
              return;
            };
            match BrowserAgentDriver::for_provider(&pid) {
              BrowserAgentDriver::UniversalReAct | BrowserAgentDriver::NativeToolRelay => {
                run_universal_react_loop(
                  sess,
                  mgr_t,
                  app_t,
                  task_id,
                  pid,
                  account_uuid,
                  goal,
                  tab_id,
                  include_screenshot,
                  cfg,
                  cancel_rx,
                )
                .await;
              }
            }
          });
        }
        ClientIncomingMsg::Auth { .. } => {}
      }
    }

    if let Ok(mut cancels) = session.active_cancels.lock() {
      for (_, tx) in cancels.drain() {
        let _ = tx.send(());
      }
    }
    write_handle.abort();
  }
}

#[allow(clippy::too_many_arguments)]
async fn run_chat_task(
  session: Arc<ClientSession>,
  mgr: Arc<SessionManager>,
  app: AppHandle,
  task_id: String,
  raw_provider: String,
  account_uuid: String,
  prompt: String,
  history: Vec<ChatHistoryEntry>,
  page_snapshot: Option<PageSnapshot>,
  side_chat_title: Option<String>,
  mut cancel_rx: oneshot::Receiver<()>,
) {
  let Some(pid) = ProviderId::parse(&raw_provider) else {
    session.send_json(json!({
      "type": "task_error",
      "taskId": task_id,
      "error": "\u{65E0}\u{6548}\u{7684}\u{8D26}\u{53F7}\u{670D}\u{52A1}\u{6807}\u{8BC6}",
      "cancelled": false
    }));
    return;
  };
  let supports_vision = pid.is_muse() || pid.is_hark();
  let atts = snapshot_to_attachments(page_snapshot.as_ref(), supports_vision);
  let note_prompt = mgr.build_bridge_note_prompt_section(&pid).await;
  let full_prompt = build_chat_prompt(
    &prompt,
    &history,
    page_snapshot.as_ref(),
    note_prompt.as_deref(),
  );

  let (prog_tx, mut prog_rx) = mpsc::unbounded_channel::<String>();
  let sess_prog = Arc::clone(&session);
  let tid_prog = task_id.clone();
  let fwd = tauri::async_runtime::spawn(async move {
    while let Some(partial) = prog_rx.recv().await {
      sess_prog.send_json(json!({
        "type": "task_stream",
        "taskId": tid_prog,
        "text": partial,
      }));
    }
  });

  let clean_side_chat = side_chat_title
    .as_deref()
    .map(str::trim)
    .filter(|s| !s.is_empty());
  let (turn_cancel_tx, turn_cancel_rx) = oneshot::channel::<()>();
  let res = {
    let ai_fut = mgr.execute_bridge_ai_turn_with_options(
      &app,
      &pid,
      &account_uuid,
      &full_prompt,
      &atts,
      clean_side_chat,
      Some(prog_tx),
      turn_cancel_rx,
    );
    tokio::pin!(ai_fut);
    tokio::select! {
      _ = &mut cancel_rx => {
        let _ = turn_cancel_tx.send(());
        Err("__CANCELLED__".to_string())
      }
      r = &mut ai_fut => r,
    }
  };
  let _ = fwd.await;

  let source_label = page_snapshot
    .as_ref()
    .map(|s| {
      let t = s.title.trim();
      if t.is_empty() {
        "\u{6D4F}\u{89C8}\u{5668}\u{4F34}\u{4FA3}".to_string()
      } else {
        format!("\u{6D4F}\u{89C8}\u{5668} · {}", t.chars().take(28).collect::<String>())
      }
    })
    .unwrap_or_else(|| "\u{6D4F}\u{89C8}\u{5668}\u{4F34}\u{4FA3}".to_string());

  let (final_res, note_actions) = match res {
    Ok(text) => {
      let (mut actions, followup_opt) = if note_prompt.is_some() {
        mgr
          .apply_bridge_note_actions(&app, &text, &prompt, &source_label, true)
          .await
      } else {
        (Vec::new(), None)
      };
      if let Some(followup_prompt) = followup_opt {
        let (f_tx, mut f_rx) = mpsc::unbounded_channel::<String>();
        let sess_f = Arc::clone(&session);
        let tid_f = task_id.clone();
        let fwd_f = tauri::async_runtime::spawn(async move {
          while let Some(partial) = f_rx.recv().await {
            sess_f.send_json(json!({
              "type": "task_stream",
              "taskId": tid_f,
              "text": partial,
            }));
          }
        });
        let (t2_cancel_tx, t2_cancel_rx) = oneshot::channel::<()>();
        let f_res = {
          let f_fut = mgr.execute_bridge_ai_turn_with_options(
            &app,
            &pid,
            &account_uuid,
            &followup_prompt,
            &[],
            clean_side_chat,
            Some(f_tx),
            t2_cancel_rx,
          );
          tokio::pin!(f_fut);
          tokio::select! {
            _ = &mut cancel_rx => {
              let _ = t2_cancel_tx.send(());
              Err("__CANCELLED__".to_string())
            }
            r = &mut f_fut => r,
          }
        };
        let _ = fwd_f.await;
        match f_res {
          Ok(f_text) => {
            let (mut extra_actions, _) = mgr
              .apply_bridge_note_actions(&app, &f_text, &prompt, &source_label, false)
              .await;
            actions.append(&mut extra_actions);
            (Ok(f_text), actions)
          }
          Err(err) => (Err(err), actions),
        }
      } else {
        (Ok(text), actions)
      }
    }
    Err(err) => (Err(err), Vec::new()),
  };

  if !note_actions.is_empty() {
    if let Ok(mut map) = session.bridge_note_actions.lock() {
      if map.len() > 200 {
        let drop_n = map.len() - 150;
        let rm_keys: Vec<String> = map.keys().take(drop_n).cloned().collect();
        for k in rm_keys {
          map.remove(&k);
        }
      }
      for act in &note_actions {
        map.insert(act.id.clone(), act.clone());
      }
    }
  }

  if let Ok(mut map) = session.active_cancels.lock() {
    map.remove(&task_id);
  }

  match final_res {
    Ok(text) => {
      session.send_json(json!({
        "type": "task_done",
        "taskId": task_id,
        "text": text,
        "noteActions": note_actions,
      }));
    }
    Err(err) => {
      let cancelled = err == "__CANCELLED__";
      session.send_json(json!({
        "type": "task_error",
        "taskId": task_id,
        "error": if cancelled { "\u{4EFB}\u{52A1}\u{5DF2}\u{53D6}\u{6D88}".to_string() } else { err },
        "cancelled": cancelled,
      }));
    }
  }
}

#[allow(clippy::too_many_arguments)]
async fn wait_for_user_step_resume(
  session: &Arc<ClientSession>,
  task_id: &str,
  step: usize,
  action_title: &str,
  prompt_message: &str,
  thought: &str,
  cancel_rx: &mut oneshot::Receiver<()>,
  history_logs: &mut Vec<String>,
  active_tab_id: &mut Option<i64>,
  current_snapshot: &mut PageSnapshot,
  supports_vision: bool,
) -> bool {
  session.send_json(json!({
    "type": "task_step",
    "taskId": task_id,
    "step": { "step": step, "action": action_title, "detail": prompt_message, "thought": thought }
  }));
  let (u_tx, u_rx) = oneshot::channel::<String>();
  if let Ok(mut map) = session.user_step_waiters.lock() {
    map.insert(task_id.to_string(), u_tx);
  }
  session.send_json(json!({
    "type": "user_intervention_required",
    "taskId": task_id,
    "message": prompt_message,
  }));

  let note = tokio::select! {
    _ = &mut *cancel_rx => {
      if let Ok(mut map) = session.user_step_waiters.lock() {
        map.remove(task_id);
      }
      cleanup_task_sync(session, task_id);
      session.send_json(json!({
        "type": "task_error",
        "taskId": task_id,
        "error": "\u{4EFB}\u{52A1}\u{5DF2}\u{53D6}\u{6D88}",
        "cancelled": true,
      }));
      return false;
    }
    res = u_rx => res.unwrap_or_default(),
  };

  history_logs.push(format!("\u{6B65}\u{9AA4}{step}: {action_title} ({prompt_message})，\u{7528}\u{6237}\u{5DF2}\u{786E}\u{8BA4}\u{7EE7}\u{7EED}。{note}"));
  let snap_res = tokio::select! {
    _ = &mut *cancel_rx => {
      cleanup_task_sync(session, task_id);
      session.send_json(json!({
        "type": "task_error",
        "taskId": task_id,
        "error": "\u{4EFB}\u{52A1}\u{5DF2}\u{53D6}\u{6D88}",
        "cancelled": true,
      }));
      return false;
    }
    res = session.request_snapshot(Some(task_id), *active_tab_id, supports_vision) => res,
  };
  match snap_res {
    Ok(s) => {
      if s.tab_id.is_some() {
        *active_tab_id = s.tab_id;
      }
      *current_snapshot = s;
    }
    Err(err) => {
      history_logs.push(format!("\u{6062}\u{590D}\u{540E}\u{91CD}\u{65B0}\u{8BFB}\u{53D6}\u{9875}\u{9762}\u{5931}\u{8D25}: {err}"));
    }
  }
  true
}

fn cleanup_task_sync(session: &Arc<ClientSession>, task_id: &str) {
  if let Ok(mut map) = session.active_cancels.lock() {
    map.remove(task_id);
  }
  if let Ok(mut map) = session.takeover_senders.lock() {
    map.remove(task_id);
  }
}

#[allow(clippy::too_many_arguments)]
async fn run_universal_react_loop(
  session: Arc<ClientSession>,
  mgr: Arc<SessionManager>,
  app: AppHandle,
  task_id: String,
  pid: ProviderId,
  account_uuid: String,
  goal: String,
  initial_tab_id: Option<i64>,
  include_screenshot: bool,
  cfg: BrowserBridgeConfig,
  mut cancel_rx: oneshot::Receiver<()>,
) {
  let max_steps = usize::from(
    if cfg.max_agent_steps == 0 {
      DEFAULT_BROWSER_BRIDGE_MAX_STEPS
    } else {
      cfg.max_agent_steps
    }
    .clamp(1, 30),
  );
  let supports_vision = include_screenshot && (pid.is_muse() || pid.is_hark());
  let mut history_logs: Vec<String> = Vec::new();
  let mut active_tab_id = initial_tab_id;
  let (takeover_tx, mut takeover_rx) = watch::channel(false);
  if let Ok(mut map) = session.takeover_senders.lock() {
    map.insert(task_id.clone(), takeover_tx.clone());
  }

  let initial_snap_res = tokio::select! {
    _ = &mut cancel_rx => {
      cleanup_task_sync(&session, &task_id);
      session.send_json(json!({
        "type": "task_error",
        "taskId": task_id,
        "error": "\u{4EFB}\u{52A1}\u{5DF2}\u{53D6}\u{6D88}",
        "cancelled": true,
      }));
      return;
    }
    res = session.request_snapshot(Some(&task_id), active_tab_id, supports_vision) => res,
  };

  let mut current_snapshot = match initial_snap_res {
    Ok(s) => {
      if s.tab_id.is_some() {
        active_tab_id = s.tab_id;
      }
      s
    }
    Err(err) => {
      cleanup_task_sync(&session, &task_id);
      session.send_json(json!({
        "type": "task_error",
        "taskId": task_id,
        "error": err,
        "cancelled": false,
      }));
      return;
    }
  };

  let mut format_retries: u8 = 0;

  for step in 1..=max_steps {
    if !matches!(cancel_rx.try_recv(), Err(oneshot::error::TryRecvError::Empty)) {
      cleanup_task_sync(&session, &task_id);
      session.send_json(json!({
        "type": "task_error",
        "taskId": task_id,
        "error": "\u{4EFB}\u{52A1}\u{5DF2}\u{53D6}\u{6D88}",
        "cancelled": true,
      }));
      return;
    }

    if *takeover_rx.borrow_and_update() {
      let _ = takeover_tx.send(false);
      let _ = takeover_rx.borrow_and_update();
      let ok = wait_for_user_step_resume(
        &session,
        &task_id,
        step,
        "\u{4EBA}\u{5DE5}\u{63A5}\u{7BA1}",
        "\u{5DF2}\u{5207}\u{6362}\u{4E3A}\u{4EBA}\u{5DE5}\u{63A5}\u{7BA1}，\u{8BF7}\u{5728}\u{7F51}\u{9875}\u{5B8C}\u{6210}\u{64CD}\u{4F5C}\u{540E}\u{70B9}\u{51FB}「\u{7EE7}\u{7EED}\u{6267}\u{884C}」。",
        "\u{7528}\u{6237}\u{4E3B}\u{52A8}\u{63A5}\u{7BA1}\u{6D4F}\u{89C8}\u{5668}\u{63A7}\u{5236}\u{6743}",
        &mut cancel_rx,
        &mut history_logs,
        &mut active_tab_id,
        &mut current_snapshot,
        supports_vision,
      )
      .await;
      if !ok {
        cleanup_task_sync(&session, &task_id);
        return;
      }
      let _ = takeover_tx.send(false);
      let _ = takeover_rx.borrow_and_update();
      continue;
    }

    let prompt = build_react_prompt(&goal, step, max_steps, &history_logs, &current_snapshot);
    let atts = snapshot_to_attachments(Some(&current_snapshot), supports_vision);

    let (turn_cancel_tx, turn_cancel_rx) = oneshot::channel::<()>();
    let (prog_tx, mut prog_rx) = mpsc::unbounded_channel::<String>();
    let sess_prog = Arc::clone(&session);
    let tid_prog = task_id.clone();
    let fwd = tauri::async_runtime::spawn(async move {
      while let Some(partial) = prog_rx.recv().await {
        sess_prog.send_json(json!({
          "type": "task_stream",
          "taskId": tid_prog,
          "text": partial,
        }));
      }
    });

    let ai_result = {
      let ai_fut = mgr.execute_bridge_ai_turn(
        &app,
        &pid,
        &account_uuid,
        &prompt,
        &atts,
        Some(prog_tx),
        turn_cancel_rx,
      );
      tokio::pin!(ai_fut);

      tokio::select! {
        _ = &mut cancel_rx => {
          let _ = turn_cancel_tx.send(());
          fwd.abort();
          cleanup_task_sync(&session, &task_id);
          session.send_json(json!({
            "type": "task_error",
            "taskId": task_id,
            "error": "\u{4EFB}\u{52A1}\u{5DF2}\u{53D6}\u{6D88}",
            "cancelled": true,
          }));
          return;
        }
        _ = async {
          while !*takeover_rx.borrow_and_update() {
            if takeover_rx.changed().await.is_err() {
              std::future::pending::<()>().await;
            }
          }
        } => {
          let _ = turn_cancel_tx.send(());
          fwd.abort();
          None
        }
        res = &mut ai_fut => Some(res),
      }
    };
    let _ = fwd.await;

    let Some(ai_res) = ai_result else {
      let _ = takeover_tx.send(false);
      let _ = takeover_rx.borrow_and_update();
      let ok = wait_for_user_step_resume(
        &session,
        &task_id,
        step,
        "\u{4EBA}\u{5DE5}\u{63A5}\u{7BA1}",
        "\u{5DF2}\u{5207}\u{6362}\u{4E3A}\u{4EBA}\u{5DE5}\u{63A5}\u{7BA1}，\u{8BF7}\u{5728}\u{7F51}\u{9875}\u{5B8C}\u{6210}\u{64CD}\u{4F5C}\u{540E}\u{70B9}\u{51FB}「\u{7EE7}\u{7EED}\u{6267}\u{884C}」。",
        "\u{7528}\u{6237}\u{4E3B}\u{52A8}\u{63A5}\u{7BA1}\u{6D4F}\u{89C8}\u{5668}\u{63A7}\u{5236}\u{6743}",
        &mut cancel_rx,
        &mut history_logs,
        &mut active_tab_id,
        &mut current_snapshot,
        supports_vision,
      )
      .await;
      if !ok {
        cleanup_task_sync(&session, &task_id);
        return;
      }
      let _ = takeover_tx.send(false);
      let _ = takeover_rx.borrow_and_update();
      continue;
    };

    let reply_text = match ai_res {
      Ok(txt) => txt,
      Err(err) => {
        cleanup_task_sync(&session, &task_id);
        let cancelled = err == "__CANCELLED__";
        session.send_json(json!({
          "type": "task_error",
          "taskId": task_id,
          "error": if cancelled { "\u{4EFB}\u{52A1}\u{5DF2}\u{53D6}\u{6D88}".to_string() } else { err },
          "cancelled": cancelled,
        }));
        return;
      }
    };

    let Some((thought, action)) = parse_browser_action(&reply_text) else {
      if format_retries < 2 && step < max_steps {
        format_retries += 1;
        history_logs.push(
          "\u{683C}\u{5F0F}\u{9519}\u{8BEF}：\u{4E0A}\u{4E00}\u{8F6E}\u{53EA}\u{8F93}\u{51FA}\u{4E86}\u{8BF4}\u{660E}\u{6587}\u{5B57}，\u{7F3A}\u{5C11}\u{5408}\u{6CD5}\u{7684} JSON \u{52A8}\u{4F5C}。\u{4E0B}\u{4E00}\u{8F6E}\u{5FC5}\u{987B}\u{76F4}\u{63A5}\u{53E6}\u{8D77}\u{4E00}\u{884C}\u{8F93}\u{51FA}\u{5355}\u{4E2A}\u{7EAF} JSON \u{5BF9}\u{8C61}，\u{4F8B}\u{5982} {\"type\":\"click\",\"elementId\":\"e11\"}，\u{5426}\u{5219}\u{65E0}\u{6CD5}\u{6267}\u{884C}。".to_string(),
        );
        continue;
      }
      cleanup_task_sync(&session, &task_id);
      session.send_json(json!({
        "type": "task_done",
        "taskId": task_id,
        "text": reply_text,
      }));
      return;
    };
    format_retries = 0;

    match &action {
      BrowserAction::Navigate { url } | BrowserAction::OpenTab { url }
        if is_blocked_url_scheme(url) =>
      {
        history_logs.push(format!(
          "\u{6B65}\u{9AA4}{step}: \u{76EE}\u{6807}\u{94FE}\u{63A5}\u{534F}\u{8BAE}\u{4E0D}\u{53D7}\u{652F}\u{6301}\u{6216}\u{683C}\u{5F0F}\u{65E0}\u{6548} ({url})，\u{5DF2}\u{88AB}\u{5B89}\u{5168}\u{7B56}\u{7565}\u{786C}\u{6027}\u{62E6}\u{622A}。"
        ));
        continue;
      }
      _ => {}
    }

    if let BrowserAction::Done { summary } = action {
      session.send_json(json!({
        "type": "task_step",
        "taskId": task_id,
        "step": { "step": step, "action": "\u{5B8C}\u{6210}", "detail": summary, "thought": thought }
      }));
      cleanup_task_sync(&session, &task_id);
      session.send_json(json!({
        "type": "task_done",
        "taskId": task_id,
        "text": summary,
      }));
      return;
    }

    if let BrowserAction::SaveNote {
      ref title,
      ref content,
      ref tags,
      ref append_to,
    } = action
    {
      let label = if title.trim().is_empty() {
        append_to.as_deref().unwrap_or("\u{6D4F}\u{89C8}\u{5668}\u{6458}\u{5F55}")
      } else {
        title.trim()
      };
      let approval_id = Uuid::new_v4().hyphenated().to_string();
      let ap_key = (task_id.clone(), approval_id.clone());
      let (ap_tx, ap_rx) = oneshot::channel::<bool>();
      if let Ok(mut map) = session.approval_waiters.lock() {
        map.insert(ap_key.clone(), ap_tx);
      }
      session.send_json(json!({
        "type": "approval_request",
        "taskId": task_id,
        "approval": {
          "approvalId": approval_id,
          "actionLabel": format!("\u{5199}\u{5165}\u{7B14}\u{8BB0}\u{672C}「{label}」"),
          "reason": "\u{6839}\u{636E}\u{7F51}\u{9875}\u{5185}\u{5BB9}\u{5199}\u{5165}\u{672C}\u{5730}\u{7B14}\u{8BB0}\u{672C}\u{9700}\u{4EBA}\u{5DE5}\u{786E}\u{8BA4}，\u{4EE5}\u{9632}\u{95F4}\u{63A5}\u{63D0}\u{793A}\u{8BCD}\u{6CE8}\u{5165}。",
        }
      }));
      let approved = tokio::select! {
        _ = &mut cancel_rx => {
          if let Ok(mut map) = session.approval_waiters.lock() {
            map.remove(&ap_key);
          }
          false
        }
        res = tokio::time::timeout(Duration::from_secs(180), ap_rx) => {
          if let Ok(mut map) = session.approval_waiters.lock() {
            map.remove(&ap_key);
          }
          res.ok().and_then(|r| r.ok()).unwrap_or(false)
        }
      };
      if !approved {
        history_logs.push(format!("\u{6B65}\u{9AA4}{step}: \u{7528}\u{6237}\u{62D2}\u{7EDD}\u{4E86}\u{5199}\u{5165}\u{7B14}\u{8BB0}\u{672C}「{label}」"));
        continue;
      }
      session.send_json(json!({
        "type": "task_step",
        "taskId": task_id,
        "step": {
          "step": step,
          "action": format!("\u{5199}\u{5165}\u{7B14}\u{8BB0}\u{672C}「{label}」"),
          "detail": "",
          "thought": thought
        }
      }));
      let src_lbl = if current_snapshot.title.trim().is_empty() {
        "\u{6D4F}\u{89C8}\u{5668}\u{64CD}\u{63A7}".to_string()
      } else {
        format!(
          "\u{6D4F}\u{89C8}\u{5668} · {}",
          current_snapshot.title.trim().chars().take(28).collect::<String>()
        )
      };
      let target_hint = append_to.as_deref().map(str::trim).filter(|s| !s.is_empty());
      let eff_title = target_hint.unwrap_or(title.trim());
      match mgr
        .save_bridge_note(
          &app,
          target_hint,
          eff_title,
          content,
          tags.clone(),
          target_hint.is_some(),
          Some(&src_lbl),
        )
        .await
      {
        Ok((_nid, saved_title)) => {
          history_logs.push(format!(
            "\u{6B65}\u{9AA4}{step}: \u{5DF2}\u{4FDD}\u{5B58}\u{5230}\u{7B14}\u{8BB0}\u{672C}「{saved_title}」"
          ));
        }
        Err(err) => {
          history_logs.push(format!("\u{6B65}\u{9AA4}{step}: \u{5199}\u{5165}\u{7B14}\u{8BB0}\u{672C}\u{5931}\u{8D25}: {err}"));
        }
      }
      continue;
    }

    if let BrowserAction::AskUser { message } = action {
      let ok = wait_for_user_step_resume(
        &session,
        &task_id,
        step,
        "\u{4EBA}\u{5DE5}\u{63A5}\u{7BA1}",
        &message,
        &thought,
        &mut cancel_rx,
        &mut history_logs,
        &mut active_tab_id,
        &mut current_snapshot,
        supports_vision,
      )
      .await;
      if !ok {
        cleanup_task_sync(&session, &task_id);
        return;
      }
      let _ = takeover_tx.send(false);
      let _ = takeover_rx.borrow_and_update();
      continue;
    }

    if *takeover_rx.borrow_and_update() {
      let _ = takeover_tx.send(false);
      let _ = takeover_rx.borrow_and_update();
      let ok = wait_for_user_step_resume(
        &session,
        &task_id,
        step,
        "\u{4EBA}\u{5DE5}\u{63A5}\u{7BA1}",
        "\u{5DF2}\u{5207}\u{6362}\u{4E3A}\u{4EBA}\u{5DE5}\u{63A5}\u{7BA1}，\u{8BF7}\u{5728}\u{7F51}\u{9875}\u{5B8C}\u{6210}\u{64CD}\u{4F5C}\u{540E}\u{70B9}\u{51FB}「\u{7EE7}\u{7EED}\u{6267}\u{884C}」。",
        &thought,
        &mut cancel_rx,
        &mut history_logs,
        &mut active_tab_id,
        &mut current_snapshot,
        supports_vision,
      )
      .await;
      if !ok {
        cleanup_task_sync(&session, &task_id);
        return;
      }
      let _ = takeover_tx.send(false);
      let _ = takeover_rx.borrow_and_update();
      continue;
    }

    let risk = assess_action_risk(&action, &current_snapshot);
    let force_note_approval = matches!(action, BrowserAction::SaveNote { .. });
    if (cfg.require_approval_for_sensitive || force_note_approval) && risk.requires_approval {
      let approval_id = Uuid::new_v4().hyphenated().to_string();
      let ap_key = (task_id.clone(), approval_id.clone());
      let (ap_tx, ap_rx) = oneshot::channel::<bool>();
      if let Ok(mut map) = session.approval_waiters.lock() {
        map.insert(ap_key.clone(), ap_tx);
      }
      session.send_json(json!({
        "type": "approval_request",
        "taskId": task_id,
        "approval": {
          "approvalId": approval_id,
          "actionLabel": risk.action_label,
          "reason": risk.reason.as_deref().unwrap_or("\u{9AD8}\u{5371}\u{64CD}\u{4F5C}\u{9700}\u{4EBA}\u{5DE5}\u{786E}\u{8BA4}"),
        }
      }));

      let approved = tokio::select! {
        _ = &mut cancel_rx => {
          if let Ok(mut map) = session.approval_waiters.lock() {
            map.remove(&ap_key);
          }
          false
        }
        res = tokio::time::timeout(Duration::from_secs(180), ap_rx) => {
          if let Ok(mut map) = session.approval_waiters.lock() {
            map.remove(&ap_key);
          }
          res.ok().and_then(|r| r.ok()).unwrap_or(false)
        }
      };
      if !approved {
        cleanup_task_sync(&session, &task_id);
        session.send_json(json!({
          "type": "task_error",
          "taskId": task_id,
          "error": "\u{9AD8}\u{5371}\u{64CD}\u{4F5C}\u{5DF2}\u{88AB}\u{62D2}\u{7EDD}\u{6216}\u{8D85}\u{65F6}\u{7EC8}\u{6B62}",
          "cancelled": true,
        }));
        return;
      }
      if *takeover_rx.borrow_and_update() {
        let _ = takeover_tx.send(false);
        let _ = takeover_rx.borrow_and_update();
        let ok = wait_for_user_step_resume(
          &session,
          &task_id,
          step,
          "\u{4EBA}\u{5DE5}\u{63A5}\u{7BA1}",
          "\u{5DF2}\u{5207}\u{6362}\u{4E3A}\u{4EBA}\u{5DE5}\u{63A5}\u{7BA1}，\u{8BF7}\u{5728}\u{7F51}\u{9875}\u{5B8C}\u{6210}\u{64CD}\u{4F5C}\u{540E}\u{70B9}\u{51FB}「\u{7EE7}\u{7EED}\u{6267}\u{884C}」。",
          "\u{7528}\u{6237}\u{63A5}\u{7BA1}\u{66FF}\u{4EE3}\u{7EE7}\u{7EED}\u{6267}\u{884C}",
          &mut cancel_rx,
          &mut history_logs,
          &mut active_tab_id,
          &mut current_snapshot,
          supports_vision,
        )
        .await;
        if !ok {
          cleanup_task_sync(&session, &task_id);
          return;
        }
        continue;
      }
    }

    if !matches!(cancel_rx.try_recv(), Err(oneshot::error::TryRecvError::Empty)) {
      cleanup_task_sync(&session, &task_id);
      session.send_json(json!({
        "type": "task_error",
        "taskId": task_id,
        "error": "\u{4EFB}\u{52A1}\u{5DF2}\u{53D6}\u{6D88}",
        "cancelled": true,
      }));
      return;
    }

    session.send_json(json!({
      "type": "task_step",
      "taskId": task_id,
      "step": {
        "step": step,
        "action": risk.action_label,
        "detail": "",
        "thought": thought
      }
    }));

    let exec_res = tokio::select! {
      _ = &mut cancel_rx => {
        cleanup_task_sync(&session, &task_id);
        session.send_json(json!({
          "type": "task_error",
          "taskId": task_id,
          "error": "\u{4EFB}\u{52A1}\u{5DF2}\u{53D6}\u{6D88}",
          "cancelled": true,
        }));
        return;
      }
      res = session.execute_action(&task_id, active_tab_id, &action, supports_vision) => res,
    };

    match exec_res {
      Ok(act_res) => {
        if let Some(snap) = act_res.snapshot {
          if snap.tab_id.is_some() {
            active_tab_id = snap.tab_id;
          }
          current_snapshot = snap;
        }
        if act_res.ok {
          history_logs.push(format!(
            "\u{6B65}\u{9AA4}{step}: {} -> \u{6210}\u{529F} ({})",
            risk.action_label, act_res.detail
          ));
        } else {
          let err_msg = act_res.error.unwrap_or_else(|| "\u{6267}\u{884C}\u{5931}\u{8D25}".to_string());
          history_logs.push(format!("\u{6B65}\u{9AA4}{step}: {} -> \u{5931}\u{8D25}: {err_msg}", risk.action_label));
        }
      }
      Err(err) => {
        history_logs.push(format!("\u{6B65}\u{9AA4}{step}: {} -> \u{9519}\u{8BEF}: {err}", risk.action_label));
      }
    }
  }

  cleanup_task_sync(&session, &task_id);
  session.send_json(json!({
    "type": "task_done",
    "taskId": task_id,
    "text": format!("\u{5DF2}\u{8FBE}\u{5230}\u{6700}\u{5927}\u{6B65}\u{6570}\u{4E0A}\u{9650} ({max_steps} \u{6B65})。\u{5DF2}\u{5B8C}\u{6210}\u{8BB0}\u{5F55}：\n{}", history_logs.join("\n")),
  }));
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn origin_validation_allows_only_extensions() {
    assert!(validate_extension_origin(Some(
      "chrome-extension://abcdefghijklmnopabcdefghijklmnop"
    )));
    assert!(validate_extension_origin(Some(
      "edge-extension://xyz_123-abc"
    )));
    assert!(!validate_extension_origin(None));
    assert!(!validate_extension_origin(Some("")));
    assert!(!validate_extension_origin(Some("https://evil.com")));
    assert!(!validate_extension_origin(Some("http://127.0.0.1:8080")));
    assert!(!validate_extension_origin(Some("chrome-extension://")));
  }

  #[test]
  fn constant_time_eq_works() {
    assert!(constant_time_eq("abc123", "abc123"));
    assert!(!constant_time_eq("abc123", "abc124"));
    assert!(!constant_time_eq("abc", "abcd"));
  }

  #[test]
  fn parse_browser_action_supports_fenced_and_raw_json() {
    let fenced = "\u{6211}\u{5148}\u{70B9}\u{51FB}\u{641C}\u{7D22}\u{6846}。\n```browser_action\n{\"type\":\"click\",\"elementId\":\"e3\"}\n```";
    let (thought, act) = parse_browser_action(fenced).expect("should parse fenced");
    assert_eq!(thought, "\u{6211}\u{5148}\u{70B9}\u{51FB}\u{641C}\u{7D22}\u{6846}。");
    assert_eq!(
      act,
      BrowserAction::Click {
        element_id: "e3".to_string()
      }
    );

    let raw = "\u{6B63}\u{5728}\u{8F93}\u{5165}\u{5173}\u{952E}\u{8BCD} {\"type\":\"type\",\"elementId\":\"e5\",\"text\":\"hello\",\"pressEnter\":true}";
    let (thought2, act2) = parse_browser_action(raw).expect("should parse trailing json");
    assert_eq!(thought2, "\u{6B63}\u{5728}\u{8F93}\u{5165}\u{5173}\u{952E}\u{8BCD}");
    assert_eq!(
      act2,
      BrowserAction::Type {
        element_id: "e5".to_string(),
        text: "hello".to_string(),
        clear: true,
        press_enter: true,
      }
    );

    assert!(parse_browser_action("\u{7EAF}\u{6587}\u{672C}\u{56DE}\u{590D}，\u{6CA1}\u{6709}\u{4EFB}\u{4F55}\u{52A8}\u{4F5C}").is_none());
  }

  #[test]
  fn risk_assessment_catches_password_payment_and_bad_schemes() {
    let snap = PageSnapshot {
      elements: vec![
        PageElementInfo {
          id: "e1".to_string(),
          tag: "input".to_string(),
          r#type: "password".to_string(),
          is_password: true,
          is_sensitive: true,
          ..Default::default()
        },
        PageElementInfo {
          id: "e2".to_string(),
          tag: "button".to_string(),
          text: "\u{7ACB}\u{5373}\u{8D2D}\u{4E70}\u{5E76}\u{4ED8}\u{6B3E}".to_string(),
          ..Default::default()
        },
        PageElementInfo {
          id: "e3".to_string(),
          tag: "button".to_string(),
          text: "\u{4E0B}\u{4E00}\u{9875}".to_string(),
          ..Default::default()
        },
      ],
      ..Default::default()
    };

    assert!(
      assess_action_risk(
        &BrowserAction::Type {
          element_id: "e1".to_string(),
          text: "secret".to_string(),
          clear: true,
          press_enter: false
        },
        &snap
      )
      .requires_approval
    );
    assert!(
      assess_action_risk(
        &BrowserAction::Click {
          element_id: "e2".to_string()
        },
        &snap
      )
      .requires_approval
    );
    assert!(
      !assess_action_risk(
        &BrowserAction::Click {
          element_id: "e3".to_string()
        },
        &snap
      )
      .requires_approval
    );
    assert!(
      assess_action_risk(
        &BrowserAction::Navigate {
          url: "file:///etc/passwd".to_string()
        },
        &snap
      )
      .requires_approval
    );
    assert!(
      assess_action_risk(
        &BrowserAction::Navigate {
          url: "http://127.0.0.1:9222/json".to_string()
        },
        &snap
      )
      .requires_approval
    );
    assert!(
      assess_action_risk(
        &BrowserAction::OpenTab {
          url: "http://169.254.169.254/latest/meta-data/".to_string()
        },
        &snap
      )
      .requires_approval
    );
    assert!(
      assess_action_risk(
        &BrowserAction::Navigate {
          url: "https://shop.example.com/checkout".to_string()
        },
        &snap
      )
      .requires_approval
    );
    assert!(
      !assess_action_risk(
        &BrowserAction::Navigate {
          url: "https://example.com/docs".to_string()
        },
        &snap
      )
      .requires_approval
    );

    let key_act = "\u{6309} ESC \u{5173}\u{95ED}\u{5F39}\u{7A97}\n```browser_action\n{\"type\":\"press_key\",\"key\":\"Escape\",\"modifiers\":[\"Shift\"]}\n```";
    let (_, parsed_key) = parse_browser_action(key_act).expect("should parse press_key");
    assert_eq!(
      parsed_key,
      BrowserAction::PressKey {
        key: "Escape".to_string(),
        modifiers: vec!["Shift".to_string()],
      }
    );

    let save_act = "\u{4FDD}\u{5B58}\u{5230}\u{7B14}\u{8BB0}\u{672C}\n{\"type\":\"save_note\",\"title\":\"\u{6D4B}\u{8BD5}\u{7B14}\u{8BB0}\",\"content\":\"\u{6B63}\u{6587}\u{5185}\u{5BB9}\",\"tags\":[\"\u{7F51}\u{9875}\"]}";
    let (_, parsed_save) = parse_browser_action(save_act).expect("should parse save_note");
    assert_eq!(
      parsed_save,
      BrowserAction::SaveNote {
        title: "\u{6D4B}\u{8BD5}\u{7B14}\u{8BB0}".to_string(),
        content: "\u{6B63}\u{6587}\u{5185}\u{5BB9}".to_string(),
        tags: vec!["\u{7F51}\u{9875}".to_string()],
        append_to: None,
      }
    );

    let prompt = build_react_prompt("\u{6DFB}\u{52A0} IP \u{767D}\u{540D}\u{5355}", 1, 10, &[], &snap);
    assert!(!prompt.contains("\u{6D4F}\u{89C8}\u{5668}\u{4F34}\u{4FA3}"));
    assert!(!prompt.contains("\u{64CD}\u{63A7}\u{7528}\u{6237}\u{7684} Chrome"));
    assert!(prompt.contains("\u{6DFB}\u{52A0} IP \u{767D}\u{540D}\u{5355}"));
    assert!(prompt.contains("\"type\":\"click\""));

    let ver = bundled_extension_version();
    assert!(!ver.is_empty());
    assert!(ver.split('.').count() >= 2);
  }
}
