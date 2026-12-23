use crate::session_manager::SessionManager;
use crate::storage::{
  AccountKey, GroupWorkflowMode, ImChannelConfig, ImChannelKind, ImChannelReplyMode,
  ImChannelRuntimeStatus, ImChannelTargetKind, ImWechatQrPollResult, ImWechatQrStartResult,
  DEFAULT_WECHAT_ILINK_BASE_URL,
};
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine as _;
use futures_util::{SinkExt, StreamExt};
use qrcode::render::svg as qr_svg;
use qrcode::QrCode;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, CONTENT_TYPE};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::AppHandle;
use tokio::sync::{oneshot, watch, Mutex as AsyncMutex, Semaphore};
use tokio_tungstenite::tungstenite::Message as WsMessage;
use uuid::Uuid;

fn clip_err_body(raw: &str) -> String {
  raw.trim().chars().take(240).collect()
}

const QQ_AUTH_URL: &str = "https://bots.qq.com/app/getAppAccessToken";
const QQ_API_PROD: &str = "https://api.sgroup.qq.com";
const QQ_API_SANDBOX: &str = "https://sandbox.api.sgroup.qq.com";
const QQ_INTENT_GROUP_AND_C2C: u64 = 1 << 25; // 33554432

fn current_epoch_ms() -> u64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map(|d| d.as_millis() as u64)
    .unwrap_or(0)
}

fn current_epoch_secs() -> u64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map(|d| d.as_secs())
    .unwrap_or(0)
}

pub fn validate_wechat_base_url(raw: &str) -> Result<String, String> {
  let trimmed = raw.trim().trim_end_matches('/');
  let candidate = if trimmed.is_empty() {
    DEFAULT_WECHAT_ILINK_BASE_URL
  } else {
    trimmed
  };
  if !crate::protocol_client::is_safe_public_url(candidate, true) {
    return Err("WeChat iLink server URL must be a public HTTPS URL".to_string());
  }
  Ok(candidate.to_string())
}

fn normalize_wechat_base_url(raw: &str) -> String {
  let trimmed = raw.trim().trim_end_matches('/');
  if trimmed.is_empty() {
    DEFAULT_WECHAT_ILINK_BASE_URL.to_string()
  } else {
    trimmed.to_string()
  }
}

fn generate_wechat_uin_header() -> String {
  let num: u32 = rand::random();
  BASE64.encode(num.to_string().as_bytes())
}

fn build_wechat_headers(bot_token: Option<&str>) -> HeaderMap {
  let mut headers = HeaderMap::new();
  headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
  if let Ok(uin_val) = HeaderValue::from_str(&generate_wechat_uin_header()) {
    headers.insert(HeaderName::from_static("x-wechat-uin"), uin_val);
  }
  if let Some(tok) = bot_token.map(str::trim).filter(|s| !s.is_empty()) {
    headers.insert(
      HeaderName::from_static("authorizationtype"),
      HeaderValue::from_static("ilink_bot_token"),
    );
    if let Ok(auth_val) = HeaderValue::from_str(&format!("Bearer {tok}")) {
      headers.insert(HeaderName::from_static("authorization"), auth_val);
    }
  }
  headers
}

fn render_qr_svg_data_url(content: &str) -> Result<String, String> {
  let trimmed = content.trim();
  let low = trimmed.to_ascii_lowercase();
  if low.starts_with("data:image/png;base64,")
    || low.starts_with("data:image/jpeg;base64,")
    || low.starts_with("data:image/webp;base64,")
  {
    if trimmed.len() <= 512 * 1024 {
      return Ok(trimmed.to_string());
    }
    return Err("QR image exceeds size limit".to_string());
  }
  if low.starts_with("data:image/") {
    return Err("Unsupported non-raster QR image format".to_string());
  }
  let code =
    QrCode::new(content.as_bytes()).map_err(|e| format!("\u{751F}\u{6210}\u{5FAE}\u{4FE1}\u{767B}\u{5F55}\u{4E8C}\u{7EF4}\u{7801}\u{5931}\u{8D25}: {e}"))?;
  let svg_xml = code
    .render::<qr_svg::Color>()
    .min_dimensions(220, 220)
    .quiet_zone(true)
    .dark_color(qr_svg::Color("#0f172a"))
    .light_color(qr_svg::Color("#ffffff"))
    .build();
  Ok(format!(
    "data:image/svg+xml;base64,{}",
    BASE64.encode(svg_xml.as_bytes())
  ))
}

pub fn strip_note_action_blocks(text: &str) -> String {
  let mut out = String::with_capacity(text.len());
  let mut rest = text;
  while let Some(start) = rest.find("```") {
    out.push_str(&rest[..start]);
    let after_open = &rest[start + 3..];
    let Some(nl_idx) = after_open.find('\n') else {
      out.push_str(&rest[start..]);
      return out.trim().to_string();
    };
    let lang = after_open[..nl_idx].trim().to_ascii_lowercase();
    let body_and_tail = &after_open[nl_idx + 1..];
    let (_close_idx, next_off) =
      if let Some((ls, le)) = crate::note_agent::find_closing_fence_line(body_and_tail) {
        (ls, le)
      } else if let Some(idx) = body_and_tail.find("```") {
        (idx, idx + 3)
      } else {
        out.push_str(&rest[start..]);
        return out.trim().to_string();
      };
    if lang == "note_action" || lang == "note-action" || lang == "noteaction" {
      rest = &body_and_tail[next_off..];
    } else {
      let consumed = 3 + nl_idx + 1 + next_off;
      out.push_str(&rest[start..start + consumed]);
      rest = &body_and_tail[next_off..];
    }
  }
  out.push_str(rest);
  out.trim().to_string()
}

pub fn split_text_chunks(text: &str, max_chars: usize, max_chunks: usize) -> Vec<String> {
  let cleaned = text.trim();
  if cleaned.is_empty() {
    return Vec::new();
  }
  let limit = max_chars.max(200);
  let cap = max_chunks.max(1);
  let chars: Vec<char> = cleaned.chars().collect();
  if chars.len() <= limit {
    return vec![cleaned.to_string()];
  }
  let mut chunks = Vec::new();
  let mut idx = 0usize;
  while idx < chars.len() && chunks.len() < cap {
    let remaining = chars.len() - idx;
    if remaining <= limit {
      chunks.push(chars[idx..].iter().collect());
      break;
    }
    if chunks.len() + 1 == cap {
      let suffix = "\n... (reply truncated; view full message in AgentHub)";
      let take_len = limit.saturating_sub(suffix.chars().count()).max(80);
      let mut s: String = chars[idx..(idx + take_len).min(chars.len())]
        .iter()
        .collect();
      s.push_str(suffix);
      chunks.push(s);
      break;
    }
    let window_end = (idx + limit).min(chars.len());
    let mut split_at = window_end;
    let search_floor = idx + limit / 2;
    for pos in (search_floor..window_end).rev() {
      if chars[pos] == '\n' {
        split_at = pos + 1;
        break;
      }
    }
    chunks.push(chars[idx..split_at].iter().collect::<String>().trim_end().to_string());
    idx = split_at;
    while idx < chars.len() && chars[idx] == '\n' {
      idx += 1;
    }
  }
  chunks
    .into_iter()
    .filter(|c| !c.trim().is_empty())
    .collect()
}

pub fn is_sender_allowed(cfg: &ImChannelConfig, sender_id: &str) -> bool {
  if cfg.allow_all_senders {
    return true;
  }
  let target = sender_id.trim();
  if target.is_empty() {
    return false;
  }
  if cfg.kind == ImChannelKind::WechatIlink
    && !cfg.wechat_user_id.trim().is_empty()
    && cfg.wechat_user_id.trim() == target
  {
    return true;
  }
  cfg
    .allowed_senders
    .iter()
    .any(|allowed| allowed.trim() == target)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboundMessage {
  pub channel_id: String,
  pub channel_name: String,
  pub kind: ImChannelKind,
  pub sender_id: String,
  pub sender_label: String,
  pub peer_id: String,
  pub is_group_peer: bool,
  pub reply_token: String,
  pub text: String,
}

#[derive(Debug, Clone)]
struct QqTokenState {
  access_token: String,
  expires_at_secs: u64,
}

#[derive(Clone)]
pub struct QqTokenCache {
  app_id: String,
  client_secret: String,
  client: reqwest::Client,
  inner: Arc<AsyncMutex<Option<QqTokenState>>>,
}

impl QqTokenCache {
  pub fn new(app_id: String, client_secret: String, client: reqwest::Client) -> Self {
    Self {
      app_id,
      client_secret,
      client,
      inner: Arc::new(AsyncMutex::new(None)),
    }
  }

  pub async fn get_token(&self, force_refresh: bool) -> Result<String, String> {
    let now = current_epoch_secs();
    {
      let guard = self.inner.lock().await;
      if !force_refresh {
        if let Some(ref st) = *guard {
          if st.expires_at_secs > now + 120 {
            return Ok(st.access_token.clone());
          }
        }
      }
    }

    let resp = self
      .client
      .post(QQ_AUTH_URL)
      .json(&json!({
        "appId": self.app_id.trim(),
        "clientSecret": self.client_secret.trim(),
      }))
      .send()
      .await
      .map_err(|e| format!("\u{83B7}\u{53D6} QQ Bot Token \u{5931}\u{8D25}: {e}"))?;
    let status = resp.status();
    let body_text = resp.text().await.unwrap_or_default();
    if !status.is_success() {
      return Err(format!("\u{83B7}\u{53D6} QQ Bot Token \u{5931}\u{8D25} (HTTP {status}): {body_text}"));
    }
    let val: Value = serde_json::from_str(&body_text)
      .map_err(|e| format!("\u{89E3}\u{6790} QQ Bot Token \u{54CD}\u{5E94}\u{5931}\u{8D25}: {e}"))?;
    let token = val
      .get("access_token")
      .and_then(|v| v.as_str())
      .map(str::trim)
      .filter(|s| !s.is_empty())
      .ok_or_else(|| format!("QQ Bot Token \u{54CD}\u{5E94}\u{7F3A}\u{5C11} access_token: {body_text}"))?
      .to_string();
    let expires_in = val
      .get("expires_in")
      .and_then(|v| {
        v.as_u64()
          .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
      })
      .unwrap_or(7200);

    let mut guard = self.inner.lock().await;
    *guard = Some(QqTokenState {
      access_token: token.clone(),
      expires_at_secs: current_epoch_secs().saturating_add(expires_in),
    });
    Ok(token)
  }
}

#[derive(Clone)]
pub enum OutboundSink {
  Wechat {
    client: reqwest::Client,
    base_url: String,
    bot_token: String,
    to_user_id: String,
    context_token: String,
  },
  Qq {
    client: reqwest::Client,
    api_base: String,
    token_cache: QqTokenCache,
    peer_id: String,
    is_group_peer: bool,
    msg_id: String,
  },
}

impl OutboundSink {
  pub async fn send_typing(&self) {
    if let OutboundSink::Wechat {
      client,
      base_url,
      bot_token,
      to_user_id,
      context_token,
    } = self
    {
      let url = format!("{}/ilink/bot/sendtyping", normalize_wechat_base_url(base_url));
      let _ = client
        .post(&url)
        .headers(build_wechat_headers(Some(bot_token)))
        .json(&json!({
          "ilink_user_id": to_user_id,
          "typing_ticket": "",
          "status": 1,
          "context_token": context_token,
          "base_info": { "channel_version": "1.0.3" }
        }))
        .send()
        .await;
    }
  }

  pub async fn send_text(&self, raw_text: &str) -> Result<(), String> {
    let cleaned = strip_note_action_blocks(raw_text);
    let final_text = if cleaned.is_empty() {
      let low = raw_text.to_ascii_lowercase();
      if low.contains("```note_action") || low.contains("```note-action") || low.contains("```noteaction") {
        "Notebook action completed.".to_string()
      } else {
        raw_text.trim().to_string()
      }
    } else {
      cleaned
    };
    if final_text.is_empty() {
      return Ok(());
    }

    match self {
      OutboundSink::Wechat {
        client,
        base_url,
        bot_token,
        to_user_id,
        context_token,
      } => {
        let url = format!("{}/ilink/bot/sendmessage", normalize_wechat_base_url(base_url));
        let chunks = split_text_chunks(&final_text, 1800, 4);
        for chunk in chunks {
          let payload = build_wechat_send_payload(to_user_id, context_token, &chunk);
          let resp = client
            .post(&url)
            .headers(build_wechat_headers(Some(bot_token)))
            .json(&payload)
            .send()
            .await
            .map_err(|e| format!("\u{5FAE}\u{4FE1}\u{53D1}\u{9001}\u{6D88}\u{606F}\u{5931}\u{8D25}: {e}"))?;
          let status = resp.status();
          let body = resp.text().await.unwrap_or_default();
          if !status.is_success() {
            return Err(format!("\u{5FAE}\u{4FE1}\u{53D1}\u{9001}\u{6D88}\u{606F}\u{5F02}\u{5E38} (HTTP {status}): {}", clip_err_body(&body)));
          }
          if let Ok(v) = serde_json::from_str::<Value>(&body) {
            if let Some(ret) = v.get("ret").and_then(|r| r.as_i64()) {
              if ret != 0 {
                let err_msg = v
                  .get("errmsg")
                  .and_then(|m| m.as_str())
                  .unwrap_or("unknown");
                return Err(format!("\u{5FAE}\u{4FE1}\u{53D1}\u{9001}\u{6D88}\u{606F}\u{8FD4}\u{56DE}\u{9519}\u{8BEF} ret={ret}: {err_msg}"));
              }
            }
          }
        }
        Ok(())
      }
      OutboundSink::Qq {
        client,
        api_base,
        token_cache,
        peer_id,
        is_group_peer,
        msg_id,
      } => {
        let url = if *is_group_peer {
          format!(
            "{}/v2/groups/{peer_id}/messages",
            api_base.trim_end_matches('/')
          )
        } else {
          format!(
            "{}/v2/users/{peer_id}/messages",
            api_base.trim_end_matches('/')
          )
        };
        let chunks = split_text_chunks(&final_text, 1400, 3);
        for (idx, chunk) in chunks.into_iter().enumerate() {
          let seq = (idx as u32) + 1;
          let token = token_cache.get_token(false).await?;
          let mut body_json = json!({
            "content": chunk,
            "msg_type": 0,
            "msg_seq": seq,
          });
          if !msg_id.trim().is_empty() {
            body_json["msg_id"] = json!(msg_id);
          }
          let mut resp = client
            .post(&url)
            .header("Authorization", format!("QQBot {token}"))
            .json(&body_json)
            .send()
            .await
            .map_err(|e| format!("QQ \u{53D1}\u{9001}\u{6D88}\u{606F}\u{5931}\u{8D25}: {e}"))?;
          if resp.status().as_u16() == 401 {
            let fresh = token_cache.get_token(true).await?;
            resp = client
              .post(&url)
              .header("Authorization", format!("QQBot {fresh}"))
              .json(&body_json)
              .send()
              .await
              .map_err(|e| format!("QQ \u{91CD}\u{8BD5}\u{53D1}\u{9001}\u{5931}\u{8D25}: {e}"))?;
          }
          let status = resp.status();
          if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("QQ \u{53D1}\u{9001}\u{6D88}\u{606F}\u{5F02}\u{5E38} (HTTP {status}): {}", clip_err_body(&body)));
          }
        }
        Ok(())
      }
    }
  }
}

pub fn build_wechat_send_payload(to_user_id: &str, context_token: &str, text: &str) -> Value {
  let client_id = format!("dh-{}", Uuid::new_v4().simple());
  json!({
    "msg": {
      "from_user_id": "",
      "to_user_id": to_user_id,
      "client_id": client_id,
      "message_type": 2,
      "message_state": 2,
      "context_token": context_token,
      "item_list": [{
        "type": 1,
        "text_item": {
          "text": text
        }
      }]
    },
    "base_info": {
      "channel_version": "1.0.3"
    }
  })
}

pub async fn start_wechat_qr_login(raw_base_url: &str) -> Result<ImWechatQrStartResult, String> {
  let base_url = validate_wechat_base_url(raw_base_url)?;
  let client = crate::platform::new_reqwest_client_builder()
    .timeout(Duration::from_secs(15))
    .build()
    .map_err(|e| format!("\u{521D}\u{59CB}\u{5316} HTTP \u{5BA2}\u{6237}\u{7AEF}\u{5931}\u{8D25}: {e}"))?;
  let url = format!("{base_url}/ilink/bot/get_bot_qrcode?bot_type=3");
  let resp = client
    .get(&url)
    .headers(build_wechat_headers(None))
    .send()
    .await
    .map_err(|e| format!("\u{8BF7}\u{6C42}\u{5FAE}\u{4FE1} iLink \u{4E8C}\u{7EF4}\u{7801}\u{5931}\u{8D25}: {e}"))?;
  let status = resp.status();
  let body = resp.text().await.unwrap_or_default();
  if !status.is_success() {
    return Err(format!("\u{83B7}\u{53D6}\u{5FAE}\u{4FE1}\u{767B}\u{5F55}\u{4E8C}\u{7EF4}\u{7801}\u{5931}\u{8D25} (HTTP {status}): {}", clip_err_body(&body)));
  }
  let val: Value =
    serde_json::from_str(&body).map_err(|e| format!("\u{89E3}\u{6790}\u{5FAE}\u{4FE1}\u{4E8C}\u{7EF4}\u{7801}\u{54CD}\u{5E94}\u{5931}\u{8D25}: {e}"))?;
  let qrcode = val
    .get("qrcode")
    .and_then(|v| v.as_str())
    .map(str::trim)
    .filter(|s| !s.is_empty())
    .ok_or_else(|| format!("\u{5FAE}\u{4FE1}\u{4E8C}\u{7EF4}\u{7801}\u{54CD}\u{5E94}\u{7F3A}\u{5C11} qrcode: {}", clip_err_body(&body)))?
    .to_string();
  let qrcode_url = val
    .get("qrcode_img_content")
    .and_then(|v| v.as_str())
    .map(str::trim)
    .filter(|s| !s.is_empty())
    .unwrap_or(&qrcode)
    .to_string();
  let qr_svg_data_url = render_qr_svg_data_url(&qrcode_url)?;
  Ok(ImWechatQrStartResult {
    qrcode,
    qr_svg_data_url,
    qrcode_url,
    base_url,
  })
}

pub async fn poll_wechat_qr_login(
  raw_base_url: &str,
  qrcode: &str,
) -> Result<ImWechatQrPollResult, String> {
  let base_url = validate_wechat_base_url(raw_base_url)?;
  let trimmed_qr = qrcode.trim();
  if trimmed_qr.is_empty() {
    return Err("\u{7F3A}\u{5C11}\u{4E8C}\u{7EF4}\u{7801}\u{6807}\u{8BC6}".to_string());
  }
  let client = crate::platform::new_reqwest_client_builder()
    .timeout(Duration::from_secs(38))
    .build()
    .map_err(|e| format!("\u{521D}\u{59CB}\u{5316} HTTP \u{5BA2}\u{6237}\u{7AEF}\u{5931}\u{8D25}: {e}"))?;
  let mut url = reqwest::Url::parse(&format!("{base_url}/ilink/bot/get_qrcode_status"))
    .map_err(|e| format!("\u{65E0}\u{6548}\u{7684}\u{670D}\u{52A1}\u{5730}\u{5740}: {e}"))?;
  url.query_pairs_mut().append_pair("qrcode", trimmed_qr);

  let mut headers = build_wechat_headers(None);
  headers.insert(
    HeaderName::from_static("ilink-app-clientversion"),
    HeaderValue::from_static("1"),
  );
  let resp = match client.get(url).headers(headers).send().await {
    Ok(r) => r,
    Err(e) if e.is_timeout() => {
      return Ok(ImWechatQrPollResult {
        status: "wait".to_string(),
        bot_token: None,
        bot_id: None,
        user_id: None,
        base_url: Some(base_url),
        message: Some("Waiting for QR scan...".to_string()),
      });
    }
    Err(e) => return Err(format!("\u{8F6E}\u{8BE2}\u{626B}\u{7801}\u{72B6}\u{6001}\u{5931}\u{8D25}: {e}")),
  };

  let http_status = resp.status();
  let body = resp.text().await.unwrap_or_default();
  if !http_status.is_success() {
    return Err(format!("\u{8F6E}\u{8BE2}\u{626B}\u{7801}\u{72B6}\u{6001}\u{5931}\u{8D25} (HTTP {http_status}): {}", clip_err_body(&body)));
  }
  let val: Value =
    serde_json::from_str(&body).map_err(|e| format!("\u{89E3}\u{6790}\u{626B}\u{7801}\u{72B6}\u{6001}\u{5931}\u{8D25}: {e}"))?;
  let status = val
    .get("status")
    .and_then(|v| v.as_str())
    .unwrap_or("wait")
    .trim()
    .to_string();
  let str_field = |key: &str| -> Option<String> {
    val
      .get(key)
      .and_then(|v| v.as_str())
      .map(str::trim)
      .filter(|s| !s.is_empty())
      .map(ToString::to_string)
  };
  let bot_token = str_field("bot_token");
  let bot_id = str_field("ilink_bot_id");
  let user_id = str_field("ilink_user_id");
  let resolved_base = str_field("baseurl").and_then(|u| validate_wechat_base_url(&u).ok());
  let message = match status.as_str() {
    "wait" => Some("Scan the QR code above".to_string()),
    "scaned" => Some("Scanned; confirm login on phone".to_string()),
    "confirmed" => Some("Connected".to_string()),
    "expired" => Some("QR expired; regenerate".to_string()),
    _ => None,
  };
  Ok(ImWechatQrPollResult {
    status,
    bot_token,
    bot_id,
    user_id,
    base_url: resolved_base,
    message,
  })
}

pub fn parse_wechat_inbound_msgs(
  channel_id: &str,
  channel_name: &str,
  val: &Value,
) -> Vec<(String, InboundMessage)> {
  let Some(msgs) = val.get("msgs").and_then(|v| v.as_array()) else {
    return Vec::new();
  };
  let mut out = Vec::new();
  for m in msgs {
    let mtype = m.get("message_type").and_then(|v| v.as_i64()).unwrap_or(1);
    if mtype != 1 {
      continue;
    }
    let sender_id = m
      .get("from_user_id")
      .and_then(|v| v.as_str())
      .map(str::trim)
      .unwrap_or("")
      .to_string();
    if sender_id.is_empty() {
      continue;
    }
    let context_token = m
      .get("context_token")
      .and_then(|v| v.as_str())
      .map(str::trim)
      .unwrap_or("")
      .to_string();
    let dedup_id = m
      .get("client_id")
      .or_else(|| m.get("msg_id"))
      .and_then(|v| {
        v.as_str()
          .map(str::trim)
          .filter(|s| !s.is_empty())
          .map(ToString::to_string)
          .or_else(|| v.as_i64().map(|n| n.to_string()))
          .or_else(|| v.as_u64().map(|n| n.to_string()))
      })
      .unwrap_or_else(|| {
        let ct = m.get("create_time").and_then(|v| v.as_i64()).unwrap_or(0);
        format!("{sender_id}:{ct}:{context_token}")
      });

    let mut parts = Vec::new();
    if let Some(items) = m.get("item_list").and_then(|v| v.as_array()) {
      for item in items {
        let itype = item.get("type").and_then(|v| v.as_i64()).unwrap_or(0);
        if itype == 1 {
          if let Some(t) = item
            .get("text_item")
            .and_then(|ti| ti.get("text"))
            .and_then(|v| v.as_str())
          {
            if !t.trim().is_empty() {
              parts.push(t.trim().to_string());
            }
          }
        } else if itype == 3 {
          if let Some(t) = item
            .get("voice_item")
            .and_then(|vi| vi.get("text"))
            .and_then(|v| v.as_str())
          {
            if !t.trim().is_empty() {
              parts.push(t.trim().to_string());
            }
          }
        }
      }
    }
    if parts.is_empty() {
      if let Some(raw_text) = m.get("content").and_then(|v| v.as_str()) {
        let trimmed = raw_text.trim();
        if !trimmed.is_empty() {
          parts.push(trimmed.to_string());
        }
      }
    }
    let text = parts.join("\n").trim().to_string();
    if text.is_empty() {
      continue;
    }

    let short_sender: String = sender_id.chars().take(16).collect();
    out.push((
      dedup_id,
      InboundMessage {
        channel_id: channel_id.to_string(),
        channel_name: channel_name.to_string(),
        kind: ImChannelKind::WechatIlink,
        sender_id: sender_id.clone(),
        sender_label: format!("\u{5FAE}\u{4FE1} · {short_sender}"),
        peer_id: sender_id,
        is_group_peer: false,
        reply_token: context_token,
        text,
      },
    ));
  }
  out
}

fn clean_qq_at_prefix(raw: &str) -> String {
  let mut rest = raw.trim();
  loop {
    if let Some(after) = rest.strip_prefix("<@!") {
      if let Some(end) = after.find('>') {
        rest = after[end + 1..].trim_start();
        continue;
      }
    }
    if let Some(after) = rest.strip_prefix("<@") {
      if let Some(end) = after.find('>') {
        rest = after[end + 1..].trim_start();
        continue;
      }
    }
    break;
  }
  rest.trim().to_string()
}

pub fn parse_qq_dispatch_event(
  channel_id: &str,
  channel_name: &str,
  event_type: &str,
  data: &Value,
) -> Option<InboundMessage> {
  match event_type {
    "C2C_MESSAGE_CREATE" => {
      let msg_id = data
        .get("id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("")
        .to_string();
      let content = clean_qq_at_prefix(data.get("content").and_then(|v| v.as_str()).unwrap_or(""));
      let author = data.get("author")?;
      let sender_id = author
        .get("user_openid")
        .or_else(|| author.get("id"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_string();
      if content.is_empty() {
        return None;
      }
      let short_id: String = sender_id.chars().take(12).collect();
      Some(InboundMessage {
        channel_id: channel_id.to_string(),
        channel_name: channel_name.to_string(),
        kind: ImChannelKind::QqBot,
        sender_id: sender_id.clone(),
        sender_label: format!("QQ · {short_id}"),
        peer_id: sender_id,
        is_group_peer: false,
        reply_token: msg_id,
        text: content,
      })
    }
    "GROUP_AT_MESSAGE_CREATE" => {
      let msg_id = data
        .get("id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .unwrap_or("")
        .to_string();
      let group_openid = data
        .get("group_openid")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_string();
      let content = clean_qq_at_prefix(data.get("content").and_then(|v| v.as_str()).unwrap_or(""));
      if content.is_empty() {
        return None;
      }
      let author = data.get("author");
      let sender_id = author
        .and_then(|a| a.get("member_openid").or_else(|| a.get("id")))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&group_openid)
        .to_string();
      let short_id: String = sender_id.chars().take(12).collect();
      Some(InboundMessage {
        channel_id: channel_id.to_string(),
        channel_name: channel_name.to_string(),
        kind: ImChannelKind::QqBot,
        sender_id,
        sender_label: format!("QQ\u{7FA4} · {short_id}"),
        peer_id: group_openid,
        is_group_peer: true,
        reply_token: msg_id,
        text: content,
      })
    }
    _ => None,
  }
}

pub enum ImCommand {
  Help,
  ListGroups,
  ListMembers,
  ListAccounts,
  Status,
  Mode(String),
  Commander(String),
  UseTarget(String),
  UseGroup(String),
  UseAccount(String),
  Unknown(String),
}

pub fn parse_workflow_mode_arg(raw: &str) -> Option<GroupWorkflowMode> {
  match raw.trim().to_ascii_lowercase().as_str() {
    "1" | "\u{5E76}\u{884C}" | "\u{5E76}\u{53D1}" | "\u{5E76}\u{53D1}\u{95EE}\u{7B54}" | "parallel" => Some(GroupWorkflowMode::Parallel),
    "2" | "\u{8BC4}\u{5BA1}" | "\u{534F}\u{4F5C}\u{8BC4}\u{5BA1}" | "review" => Some(GroupWorkflowMode::Review),
    "3" | "\u{63A5}\u{529B}" | "\u{4E92}\u{4F20}" | "ai\u{4E92}\u{4F20}\u{63A5}\u{529B}" | "a2a" | "relay" => Some(GroupWorkflowMode::A2aRelay),
    "4" | "Commander" | "\u{7EDF}\u{7B79}" | "\u{6307}\u{6325}\u{5B98}\u{7EDF}\u{7B79}" | "commander" => Some(GroupWorkflowMode::Commander),
    _ => None,
  }
}

pub fn workflow_mode_label(mode: GroupWorkflowMode) -> &'static str {
  match mode {
    GroupWorkflowMode::Parallel => "\u{5E76}\u{53D1}\u{95EE}\u{7B54}",
    GroupWorkflowMode::Review => "\u{534F}\u{4F5C}\u{8BC4}\u{5BA1}",
    GroupWorkflowMode::A2aRelay => "AI\u{4E92}\u{4F20}\u{63A5}\u{529B}",
    GroupWorkflowMode::Commander => "\u{6307}\u{6325}\u{5B98}\u{7EDF}\u{7B79}",
  }
}

pub fn resolve_im_group_mentions(
  content: &str,
  members: &[(usize, AccountKey, String, String, bool, bool)],
) -> (bool, Vec<AccountKey>) {
  let mut picked: Vec<AccountKey> = Vec::new();
  let chars: Vec<(usize, char)> = content.char_indices().collect();
  for pos in 0..chars.len() {
    let ch = chars[pos].1;
    if ch != '@' && ch != '＠' {
      continue;
    }
    if pos > 0 && chars[pos - 1].1.is_ascii_alphanumeric() {
      continue;
    }
    let after_start = if pos + 1 < chars.len() {
      chars[pos + 1].0
    } else {
      break;
    };
    let rest = &content[after_start..];
    let tok_len = rest
      .find(|c: char| {
        c.is_whitespace() || matches!(c, ',' | '，' | '。' | ':' | '：' | ';' | '；' | '@' | '＠')
      })
      .unwrap_or(rest.len());
    let token = rest[..tok_len].trim();
    if token.is_empty() {
      continue;
    }
    let token_l = token.to_ascii_lowercase();
    if matches!(
      token_l.as_str(),
      "\u{5168}\u{4F53}" | "\u{5168}\u{4F53}\u{6210}\u{5458}" | "\u{6240}\u{6709}\u{4EBA}" | "all"
    ) {
      return (true, Vec::new());
    }

    let matched_key = if let Ok(num) = token.parse::<usize>() {
      members
        .iter()
        .find(|(idx, _, _, _, _, avail)| *idx == num && *avail)
        .or_else(|| members.iter().find(|(idx, _, _, _, _, _)| *idx == num))
        .map(|(_, k, _, _, _, _)| k.clone())
    } else {
      members
        .iter()
        .find(|(_, _, _, alias, _, _)| alias.eq_ignore_ascii_case(token))
        .or_else(|| {
          members
            .iter()
            .find(|(_, _, _, alias, _, _)| alias.to_ascii_lowercase().starts_with(&token_l))
        })
        .or_else(|| {
          members.iter().find(|(_, k, pname, _, _, _)| {
            pname.eq_ignore_ascii_case(token)
              || k.provider_id.as_str().eq_ignore_ascii_case(token)
          })
        })
        .or_else(|| {
          members.iter().find(|(_, _, pname, alias, _, _)| {
            alias.to_ascii_lowercase().contains(&token_l)
              || pname.to_ascii_lowercase().contains(&token_l)
          })
        })
        .map(|(_, k, _, _, _, _)| k.clone())
    };

    if let Some(key) = matched_key {
      if !picked.contains(&key) {
        picked.push(key);
      }
    }
  }
  (false, picked)
}

pub fn parse_im_command(raw_text: &str) -> Option<ImCommand> {
  let trimmed = raw_text.trim();
  let normalized = if let Some(rest) = trimmed.strip_prefix('／') {
    format!("/{rest}")
  } else if trimmed.starts_with('/') {
    trimmed.to_string()
  } else {
    return None;
  };
  let mut split = normalized.splitn(2, char::is_whitespace);
  let cmd = split.next().unwrap_or("").to_ascii_lowercase();
  let arg = split.next().unwrap_or("").trim().to_string();
  Some(match cmd.as_str() {
    "/help" | "/h" | "/?" | "/start" => ImCommand::Help,
    "/groups" | "/group" | "/g" => {
      if arg.is_empty() {
        ImCommand::ListGroups
      } else {
        ImCommand::UseGroup(arg)
      }
    }
    "/m" | "/members" | "/member" => ImCommand::ListMembers,
    "/accounts" | "/account" | "/a" => {
      if arg.is_empty() {
        ImCommand::ListAccounts
      } else {
        ImCommand::UseAccount(arg)
      }
    }
    "/chat" => ImCommand::UseAccount(arg),
    "/mode" => ImCommand::Mode(arg),
    "/commander" | "/cmd" => ImCommand::Commander(arg),
    "/use" | "/switch" => ImCommand::UseTarget(arg),
    "/status" | "/st" => ImCommand::Status,
    _ => ImCommand::Unknown(cmd),
  })
}

pub fn is_im_admin(cfg: &ImChannelConfig, sender_id: &str) -> bool {
  if !cfg.allow_all_senders {
    return true;
  }
  let clean_sender = sender_id.trim();
  if clean_sender.is_empty() {
    return false;
  }
  let owner = cfg.wechat_user_id.trim();
  if !owner.is_empty() && clean_sender == owner {
    return true;
  }
  cfg
    .allowed_senders
    .iter()
    .any(|s| s.trim() == clean_sender)
}

pub struct ImChannelRuntime {
  statuses: StdMutex<HashMap<String, ImChannelRuntimeStatus>>,
  workers: StdMutex<HashMap<String, watch::Sender<bool>>>,
  last_sinks: StdMutex<HashMap<String, OutboundSink>>,
  generation: AtomicU64,
  inbound_sem: Arc<Semaphore>,
}

impl ImChannelRuntime {
  pub fn new() -> Arc<Self> {
    Arc::new(Self {
      statuses: StdMutex::new(HashMap::new()),
      workers: StdMutex::new(HashMap::new()),
      last_sinks: StdMutex::new(HashMap::new()),
      generation: AtomicU64::new(0),
      inbound_sem: Arc::new(Semaphore::new(8)),
    })
  }

  fn update_status_for_gen<F>(&self, gen_id: u64, id: &str, f: F)
  where
    F: FnOnce(&mut ImChannelRuntimeStatus),
  {
    if self.generation.load(Ordering::SeqCst) != gen_id {
      return;
    }
    if let Ok(mut map) = self.statuses.lock() {
      if let Some(entry) = map.get_mut(id) {
        f(entry);
      }
    }
  }

  pub fn statuses(&self, configs: &[ImChannelConfig]) -> Vec<ImChannelRuntimeStatus> {
    let map = self.statuses.lock().ok();
    configs
      .iter()
      .map(|cfg| {
        if let Some(st) = map.as_ref().and_then(|m| m.get(&cfg.id)) {
          st.clone()
        } else {
          ImChannelRuntimeStatus {
            id: cfg.id.clone(),
            running: false,
            connected: false,
            state_label: if cfg.enabled {
              "Pending".to_string()
            } else {
              "Disabled".to_string()
            },
            last_error: None,
            last_inbound_at_ms: None,
            last_sender_id: None,
            handled_count: 0,
          }
        }
      })
      .collect()
  }

  pub fn stop_all(&self) {
    self.generation.fetch_add(1, Ordering::SeqCst);
    if let Ok(mut map) = self.workers.lock() {
      for (_, tx) in map.drain() {
        let _ = tx.send(true);
      }
    }
    if let Ok(mut st_map) = self.statuses.lock() {
      for st in st_map.values_mut() {
        st.running = false;
        st.connected = false;
        st.state_label = "Stopped".to_string();
      }
    }
    if let Ok(mut sinks) = self.last_sinks.lock() {
      sinks.clear();
    }
  }

  pub async fn push_to_bound_group_channels(
    &self,
    configs: &[ImChannelConfig],
    group_id: &str,
    text: &str,
  ) {
    let sinks: Vec<OutboundSink> = {
      let Ok(map) = self.last_sinks.lock() else {
        return;
      };
      configs
        .iter()
        .filter(|cfg| {
          cfg.enabled
            && cfg.target_kind == ImChannelTargetKind::Group
            && cfg.target_group_id.as_deref() == Some(group_id)
        })
        .filter_map(|cfg| map.get(&cfg.id).cloned())
        .collect()
    };
    for sink in sinks {
      if let Err(err) = sink.send_text(text).await {
        eprintln!("[im_channel] \u{7FA4}\u{6C47}\u{62A5}\u{63A8}\u{9001} IM \u{5931}\u{8D25} ({group_id}): {err}");
      }
    }
  }

  pub fn sync_channels(
    self: &Arc<Self>,
    mgr: Arc<SessionManager>,
    app: AppHandle,
    channels: Vec<ImChannelConfig>,
  ) {
    self.stop_all();
    let gen_id = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
    if let Ok(mut st_map) = self.statuses.lock() {
      st_map.clear();
      for ch in &channels {
        st_map.insert(
          ch.id.clone(),
          ImChannelRuntimeStatus {
            id: ch.id.clone(),
            running: ch.enabled,
            connected: false,
            state_label: if ch.enabled {
              "Connecting...".to_string()
            } else {
              "Disabled".to_string()
            },
            last_error: None,
            last_inbound_at_ms: None,
            last_sender_id: None,
            handled_count: 0,
          },
        );
      }
    }

    for ch in channels {
      if !ch.enabled {
        continue;
      }
      let (stop_tx, stop_rx) = watch::channel(false);
      if let Ok(mut map) = self.workers.lock() {
        map.insert(ch.id.clone(), stop_tx);
      }
      let runtime = Arc::clone(self);
      let mgr_clone = Arc::clone(&mgr);
      let app_clone = app.clone();
      match ch.kind {
        ImChannelKind::WechatIlink => {
          tauri::async_runtime::spawn(async move {
            run_wechat_ilink_worker(runtime, mgr_clone, app_clone, ch, gen_id, stop_rx).await;
          });
        }
        ImChannelKind::QqBot => {
          tauri::async_runtime::spawn(async move {
            run_qq_bot_worker(runtime, mgr_clone, app_clone, ch, gen_id, stop_rx).await;
          });
        }
      }
    }
  }
}

async fn handle_inbound_message(
  runtime: Arc<ImChannelRuntime>,
  mgr: Arc<SessionManager>,
  app: AppHandle,
  channel_id: String,
  gen_id: u64,
  mut stop_rx: watch::Receiver<bool>,
  msg: InboundMessage,
  sink: OutboundSink,
) {
  let permit = tokio::select! {
    _ = stop_rx.changed() => return,
    res = runtime.inbound_sem.acquire() => match res {
      Ok(p) => p,
      Err(_) => return,
    }
  };
  let _permit = permit;
  if *stop_rx.borrow() || runtime.generation.load(Ordering::SeqCst) != gen_id {
    return;
  }

  runtime.update_status_for_gen(gen_id, &channel_id, |st| {
    st.last_inbound_at_ms = Some(current_epoch_ms());
    st.last_sender_id = Some(msg.sender_id.clone());
  });

  let Some(cfg) = mgr.get_im_channel_config(&channel_id).await else {
    return;
  };
  if !cfg.enabled || *stop_rx.borrow() {
    return;
  }

  if !is_sender_allowed(&cfg, &msg.sender_id) {
    let reject = format!(
      "\u{672A}\u{6388}\u{6743}\u{8BBF}\u{95EE}（\u{4F60}\u{7684}\u{53D1}\u{9001}\u{8005} ID：{}）。\n\u{8BF7}\u{5148}\u{5728}\u{53E0}\u{53F7}\u{684C}\u{9762}\u{7AEF}「\u{8BBE}\u{7F6E} → \u{5916}\u{90E8}\u{6D88}\u{606F}\u{901A}\u{9053}」\u{628A}\u{8BE5} ID \u{52A0}\u{5165}\u{767D}\u{540D}\u{5355}。",
      msg.sender_id
    );
    let _ = sink.send_text(&reject).await;
    return;
  }

  if let Ok(mut map) = runtime.last_sinks.lock() {
    map.insert(channel_id.clone(), sink.clone());
  }

  if let Some(cmd) = parse_im_command(&msg.text) {
    let help_text = "\u{53E0}\u{53F7}\u{63A7}\u{5236}\u{6307}\u{4EE4}：\n• /m：\u{67E5}\u{770B}\u{5F53}\u{524D}\u{7FA4}\u{6210}\u{5458}\u{4E0E}\u{7F16}\u{53F7}（\u{914D}\u{5408} @1 \u{6216} @\u{5E73}\u{53F0}\u{540D} \u{70B9}\u{540D}）\n• /mode [\u{5E76}\u{884C}|\u{8BC4}\u{5BA1}|\u{63A5}\u{529B}|\u{6307}\u{6325}\u{5B98}]：\u{67E5}\u{770B}\u{6216}\u{5207}\u{6362}\u{7FA4}\u{804A}\u{6A21}\u{5F0F}\n• /commander \u{7F16}\u{53F7}\u{6216}\u{540D}\u{79F0}：\u{6307}\u{5B9A}\u{7FA4}\u{6307}\u{6325}\u{5B98}\n• /group [\u{7FA4}\u{540D}]：\u{67E5}\u{770B}\u{5168}\u{90E8}\u{7FA4}\u{804A} / \u{5207}\u{6362}\u{76EE}\u{6807}\u{7FA4}\n• /accounts：\u{67E5}\u{770B}\u{5168}\u{90E8}\u{8D26}\u{53F7}，/chat \u{8D26}\u{53F7}\u{540D}：\u{5207}\u{5355}\u{804A}\n• /status：\u{67E5}\u{770B}\u{5F53}\u{524D}\u{7ED1}\u{5B9A}\u{76EE}\u{6807}\u{4E0E}\u{6A21}\u{5F0F}\n• @1 @3 \u{95EE}\u{9898} \u{6216} @muse \u{95EE}\u{9898}：\u{6307}\u{5B9A} 1 \u{4E2A}\u{6216}\u{591A}\u{4E2A}\u{6210}\u{5458}\u{56DE}\u{590D}";
    let needs_admin = matches!(
      cmd,
      ImCommand::ListMembers
        | ImCommand::Mode(_)
        | ImCommand::Commander(_)
        | ImCommand::ListGroups
        | ImCommand::ListAccounts
        | ImCommand::UseGroup(_)
        | ImCommand::UseAccount(_)
        | ImCommand::UseTarget(_)
    );
    let reply = if needs_admin && !is_im_admin(&cfg, &msg.sender_id) {
      "\u{4EC5}\u{7BA1}\u{7406}\u{5458}\u{767D}\u{540D}\u{5355}\u{5185}\u{7684}\u{53D1}\u{9001}\u{8005}\u{53EF}\u{6267}\u{884C}\u{7BA1}\u{7406}\u{6307}\u{4EE4}（\u{5F00}\u{542F}“\u{5141}\u{8BB8}\u{6240}\u{6709}\u{4EBA}”\u{65F6}\u{666E}\u{901A}\u{6210}\u{5458}\u{4EC5}\u{53EF}\u{6B63}\u{5E38}\u{63D0}\u{95EE}）。".to_string()
    } else {
      match cmd {
      ImCommand::Help => help_text.to_string(),
      ImCommand::Unknown(raw_cmd) => {
        format!("\u{672A}\u{77E5}\u{6307}\u{4EE4}：{raw_cmd}\n（\u{4EE5} `/` \u{5F00}\u{5934}\u{4E3A}\u{53E0}\u{53F7}\u{63A7}\u{5236}\u{547D}\u{4EE4}，\u{4E0D}\u{4F1A}\u{53D1}\u{7ED9} AI）\n\n{help_text}")
      }
      ImCommand::ListMembers => {
        if cfg.target_kind != ImChannelTargetKind::Group || cfg.target_group_id.is_none() {
          "\u{5F53}\u{524D}\u{5904}\u{4E8E}\u{5355}\u{804A}\u{6A21}\u{5F0F}，\u{8BF7}\u{5148}\u{53D1}\u{9001} `/group \u{7FA4}\u{540D}` \u{5207}\u{6362}\u{5230}\u{7FA4}\u{804A}。".to_string()
        } else {
          let gid = cfg.target_group_id.as_deref().unwrap_or("");
          match mgr.list_im_group_members(gid).await {
            Ok((gname, gmode, members)) => {
              let lines = members
                .into_iter()
                .map(|(num, _, pname, alias, is_cmd, avail)| {
                  let mut tags = Vec::new();
                  if is_cmd {
                    tags.push("Commander");
                  }
                  if !avail {
                    tags.push("Signed out");
                  }
                  let tag_str = if tags.is_empty() {
                    String::new()
                  } else {
                    format!(" [{}]", tags.join("·"))
                  };
                  format!("{num}. {pname} · {alias}{tag_str}")
                })
                .collect::<Vec<_>>()
                .join("\n");
              format!(
                "\u{7FA4}\u{804A}「{gname}」（\u{6A21}\u{5F0F}：{}）：\n{lines}\n\n\u{652F}\u{6301}\u{53D1} `@1 @2 \u{95EE}\u{9898}` \u{6216} `@muse \u{95EE}\u{9898}` \u{6307}\u{5B9A}\u{6210}\u{5458}\u{56DE}\u{590D}。",
                workflow_mode_label(gmode)
              )
            }
            Err(err) => err,
          }
        }
      }
      ImCommand::Mode(arg) => {
        if cfg.target_kind != ImChannelTargetKind::Group || cfg.target_group_id.is_none() {
          "\u{5F53}\u{524D}\u{5904}\u{4E8E}\u{5355}\u{804A}\u{6A21}\u{5F0F}，\u{8BF7}\u{5148}\u{53D1}\u{9001} `/group \u{7FA4}\u{540D}` \u{5207}\u{6362}\u{5230}\u{7FA4}\u{804A}\u{540E}\u{518D}\u{5207}\u{6A21}\u{5F0F}。".to_string()
        } else {
          let gid = cfg.target_group_id.as_deref().unwrap_or("");
          if arg.is_empty() {
            match mgr.list_im_group_members(gid).await {
              Ok((gname, gmode, _)) => format!(
                "\u{7FA4}\u{804A}「{gname}」\u{5F53}\u{524D}\u{6A21}\u{5F0F}：{}\n\n\u{53D1}\u{9001} `/mode <\u{6A21}\u{5F0F}>` \u{5207}\u{6362}：\n1. \u{5E76}\u{884C}（\u{5E76}\u{53D1}\u{95EE}\u{7B54}）\n2. \u{8BC4}\u{5BA1}（\u{534F}\u{4F5C}\u{8BC4}\u{5BA1}）\n3. \u{63A5}\u{529B}（AI\u{4E92}\u{4F20}\u{63A5}\u{529B}）\n4. \u{6307}\u{6325}\u{5B98}（\u{6307}\u{6325}\u{5B98}\u{7EDF}\u{7B79}）",
                workflow_mode_label(gmode)
              ),
              Err(err) => err,
            }
          } else if let Some(next_mode) = parse_workflow_mode_arg(&arg) {
            match mgr.set_im_group_workflow(&app, gid, next_mode).await {
              Ok((gname, label)) => format!("\u{7FA4}\u{804A}「{gname}」\u{5DF2}\u{5207}\u{6362}\u{4E3A}：{label}"),
              Err(err) => err,
            }
          } else {
            "\u{672A}\u{8BC6}\u{522B}\u{7684}\u{6A21}\u{5F0F}「".to_string()
              + &arg
              + "」。\u{53EF}\u{9009}：\u{5E76}\u{884C} / \u{8BC4}\u{5BA1} / \u{63A5}\u{529B} / \u{6307}\u{6325}\u{5B98}（\u{6216}\u{6570}\u{5B57} 1~4）。"
          }
        }
      }
      ImCommand::Commander(arg) => {
        if cfg.target_kind != ImChannelTargetKind::Group || cfg.target_group_id.is_none() {
          "\u{5F53}\u{524D}\u{5904}\u{4E8E}\u{5355}\u{804A}\u{6A21}\u{5F0F}，\u{8BF7}\u{5148}\u{53D1}\u{9001} `/group \u{7FA4}\u{540D}` \u{5207}\u{6362}\u{5230}\u{7FA4}\u{804A}。".to_string()
        } else {
          let gid = cfg.target_group_id.as_deref().unwrap_or("");
          match mgr.set_im_group_commander(&app, gid, &arg).await {
            Ok((gname, label)) => {
              format!("\u{7FA4}\u{804A}「{gname}」\u{5DF2}\u{5207}\u{6362}\u{4E3A}\u{6307}\u{6325}\u{5B98}\u{6A21}\u{5F0F}，\u{6307}\u{6325}\u{5B98}：{label}")
            }
            Err(err) => err,
          }
        }
      }
      ImCommand::ListGroups => {
        let groups = mgr.list_im_group_summaries().await;
        if groups.is_empty() {
          "\u{5F53}\u{524D}\u{53E0}\u{53F7}\u{4E2D}\u{6682}\u{65E0}\u{7FA4}\u{804A}，\u{8BF7}\u{5148}\u{5728}\u{684C}\u{9762}\u{7AEF}\u{521B}\u{5EFA}\u{4E00}\u{4E2A}\u{7FA4}\u{804A}。".to_string()
        } else {
          let lines = groups
            .into_iter()
            .map(|(gid, name, mode)| {
              let active_mark = if cfg.target_kind == ImChannelTargetKind::Group
                && cfg.target_group_id.as_deref() == Some(gid.as_str())
              {
                " [\u{5F53}\u{524D}]"
              } else {
                ""
              };
              format!("• {name}（{mode}）{active_mark}")
            })
            .collect::<Vec<_>>()
            .join("\n");
          format!("\u{53EF}\u{7528}\u{7FA4}\u{804A}：\n{lines}\n\n\u{53D1}\u{9001} `/group \u{7FA4}\u{540D}` \u{6216} `/use \u{7FA4}\u{540D}` \u{53EF}\u{5207}\u{6362}\u{76EE}\u{6807}\u{7FA4}。")
        }
      }
      ImCommand::ListAccounts => {
        let accounts = mgr.list_im_account_summaries().await;
        if accounts.is_empty() {
          "\u{5F53}\u{524D}\u{53E0}\u{53F7}\u{4E2D}\u{6682}\u{65E0}\u{8D26}\u{53F7}，\u{8BF7}\u{5148}\u{5728}\u{684C}\u{9762}\u{7AEF}\u{6DFB}\u{52A0}\u{6216}\u{767B}\u{5F55}\u{8D26}\u{53F7}。".to_string()
        } else {
          let lines = accounts
            .into_iter()
            .map(|(key, pname, alias, authed)| {
              let active_mark = if cfg.target_kind == ImChannelTargetKind::Direct
                && cfg.target_account.as_ref() == Some(&key)
              {
                " [\u{5F53}\u{524D}]"
              } else {
                ""
              };
              let auth_tag = if authed { "" } else { "（\u{672A}\u{767B}\u{5F55}）" };
              format!("• {pname} · {alias}{auth_tag}{active_mark}")
            })
            .collect::<Vec<_>>()
            .join("\n");
          format!("\u{53EF}\u{7528}\u{8D26}\u{53F7}：\n{lines}\n\n\u{53D1}\u{9001} `/chat \u{8D26}\u{53F7}\u{540D}` \u{53EF}\u{5207}\u{6362}\u{5230}\u{8BE5}\u{8D26}\u{53F7}\u{5355}\u{804A}。")
        }
      }
      ImCommand::Status => {
        let mode_label = match cfg.reply_mode {
          ImChannelReplyMode::Summary => "\u{667A}\u{80FD}\u{6C47}\u{603B}",
          ImChannelReplyMode::All => "\u{5168}\u{90E8}\u{6210}\u{5458}\u{56DE}\u{590D}",
        };
        let target_desc = match cfg.target_kind {
          ImChannelTargetKind::Group => {
            let gname = match cfg.target_group_id.as_deref() {
              Some(gid) => mgr
                .list_im_group_summaries()
                .await
                .into_iter()
                .find(|(id, _, _)| id == gid)
                .map(|(_, n, _)| n)
                .unwrap_or_else(|| "\u{672A}\u{627E}\u{5230}\u{7FA4}\u{804A}".to_string()),
              None => "\u{672A}\u{7ED1}\u{5B9A}\u{7FA4}\u{804A}".to_string(),
            };
            format!("\u{7FA4}\u{804A}「{gname}」")
          }
          ImChannelTargetKind::Direct => {
            if let Some(ref key) = cfg.target_account {
              let alias = mgr
                .lookup_account_display(key)
                .await
                .unwrap_or_else(|| format!("{}::{}", key.provider_id.as_str(), key.uuid));
              format!("\u{5355}\u{804A}「{alias}」")
            } else {
              "\u{672A}\u{7ED1}\u{5B9A}\u{5355}\u{804A}\u{8D26}\u{53F7}".to_string()
            }
          }
        };
        format!(
          "\u{901A}\u{9053}：{}（{}）\n\u{7ED1}\u{5B9A}\u{76EE}\u{6807}：{}\n\u{56DE}\u{590D}\u{6A21}\u{5F0F}：{}",
          cfg.name,
          if cfg.kind == ImChannelKind::WechatIlink {
            "\u{5FAE}\u{4FE1} iLink"
          } else {
            "QQ \u{673A}\u{5668}\u{4EBA}"
          },
          target_desc,
          mode_label
        )
      }
      ImCommand::UseGroup(keyword) => {
        if keyword.is_empty() {
          "\u{8BF7}\u{6307}\u{5B9A}\u{7FA4}\u{540D}\u{5173}\u{952E}\u{8BCD}，\u{4F8B}\u{5982}：`/group \u{7814}\u{53D1}\u{7FA4}`".to_string()
        } else {
          match mgr
            .rebind_im_channel_group(&app, &channel_id, &keyword)
            .await
          {
            Ok((_gid, name)) => format!("\u{5DF2}\u{5207}\u{6362}\u{7ED1}\u{5B9A}\u{7FA4}\u{804A}\u{4E3A}：「{name}」"),
            Err(err) => err,
          }
        }
      }
      ImCommand::UseAccount(keyword) => {
        if keyword.is_empty() {
          "\u{8BF7}\u{6307}\u{5B9A}\u{8D26}\u{53F7}\u{540D}\u{79F0}\u{5173}\u{952E}\u{8BCD}，\u{4F8B}\u{5982}：`/chat muse`".to_string()
        } else {
          match mgr
            .rebind_im_channel_account(&app, &channel_id, &keyword)
            .await
          {
            Ok((_key, label)) => format!("\u{5DF2}\u{5207}\u{6362}\u{7ED1}\u{5B9A}\u{5355}\u{804A}\u{8D26}\u{53F7}\u{4E3A}：「{label}」"),
            Err(err) => err,
          }
        }
      }
      ImCommand::UseTarget(keyword) => {
        if keyword.is_empty() {
          "\u{8BF7}\u{6307}\u{5B9A}\u{76EE}\u{6807}\u{7FA4}\u{804A}\u{6216}\u{8D26}\u{53F7}\u{5173}\u{952E}\u{8BCD}，\u{4F8B}\u{5982}：`/use \u{7FA4}\u{804A}1` \u{6216} `/use muse`".to_string()
        } else {
          match mgr
            .rebind_im_channel_group(&app, &channel_id, &keyword)
            .await
          {
            Ok((_gid, name)) => format!("\u{5DF2}\u{5207}\u{6362}\u{7ED1}\u{5B9A}\u{7FA4}\u{804A}\u{4E3A}：「{name}」"),
            Err(_) => match mgr
              .rebind_im_channel_account(&app, &channel_id, &keyword)
              .await
            {
              Ok((_key, label)) => format!("\u{5DF2}\u{5207}\u{6362}\u{7ED1}\u{5B9A}\u{5355}\u{804A}\u{8D26}\u{53F7}\u{4E3A}：「{label}」"),
              Err(_) => format!("\u{672A}\u{627E}\u{5230}\u{5305}\u{542B}「{keyword}」\u{7684}\u{7FA4}\u{804A}\u{6216}\u{8D26}\u{53F7}，\u{53EF}\u{53D1}\u{9001} `/groups` \u{6216} `/accounts` \u{67E5}\u{770B}\u{5217}\u{8868}。"),
            },
          }
        }
      }
    }
    };
    if !*stop_rx.borrow() {
      let _ = sink.send_text(&reply).await;
    }
    return;
  }

  sink.send_typing().await;
  let (cancel_tx, cancel_rx) = oneshot::channel::<()>();
  let mut stop_fwd_rx = stop_rx.clone();
  let cancel_fwd = tauri::async_runtime::spawn(async move {
    while !*stop_fwd_rx.borrow() {
      if stop_fwd_rx.changed().await.is_err() {
        break;
      }
    }
    let _ = cancel_tx.send(());
  });
  let result = match cfg.target_kind {
    ImChannelTargetKind::Group => {
      let Some(ref gid) = cfg.target_group_id else {
        cancel_fwd.abort();
        if !*stop_rx.borrow() {
          let _ = sink
            .send_text("\u{5F53}\u{524D}\u{901A}\u{9053}\u{5C1A}\u{672A}\u{7ED1}\u{5B9A}\u{76EE}\u{6807}\u{7FA4}\u{804A}，\u{8BF7}\u{5728}\u{53E0}\u{53F7}\u{8BBE}\u{7F6E}\u{6216}\u{53D1}\u{9001} `/group \u{7FA4}\u{540D}` \u{8FDB}\u{884C}\u{7ED1}\u{5B9A}。")
            .await;
        }
        return;
      };
      let target_members = match mgr.list_im_group_members(gid).await {
        Ok((_, _, members)) => {
          let (mention_all, picked) = resolve_im_group_mentions(&msg.text, &members);
          if mention_all || picked.is_empty() {
            None
          } else {
            Some(picked)
          }
        }
        Err(_) => None,
      };
      mgr
        .dispatch_im_inbound_to_group(
          &app,
          gid,
          &msg.sender_label,
          &msg.text,
          target_members,
          cfg.reply_mode,
          cancel_rx,
        )
        .await
    }
    ImChannelTargetKind::Direct => {
      let Some(ref key) = cfg.target_account else {
        cancel_fwd.abort();
        if !*stop_rx.borrow() {
          let _ = sink
            .send_text("\u{5F53}\u{524D}\u{901A}\u{9053}\u{5C1A}\u{672A}\u{7ED1}\u{5B9A}\u{5355}\u{804A}\u{8D26}\u{53F7}，\u{8BF7}\u{5728}\u{53E0}\u{53F7}「\u{8BBE}\u{7F6E} → \u{5916}\u{90E8}\u{6D88}\u{606F}\u{901A}\u{9053}」\u{9009}\u{62E9}\u{76EE}\u{6807}\u{8D26}\u{53F7}。")
            .await;
        }
        return;
      };
      mgr
        .execute_bridge_ai_turn(
          &app,
          &key.provider_id,
          &key.uuid,
          &msg.text,
          &[],
          None,
          cancel_rx,
        )
        .await
    }
  };
  cancel_fwd.abort();

  if *stop_rx.borrow() || runtime.generation.load(Ordering::SeqCst) != gen_id {
    return;
  }

  match result {
    Ok(reply) => {
      runtime.update_status_for_gen(gen_id, &channel_id, |st| {
        st.handled_count = st.handled_count.saturating_add(1);
        st.last_error = None;
      });
      if let Err(err) = sink.send_text(&reply).await {
        runtime.update_status_for_gen(gen_id, &channel_id, |st| {
          st.last_error = Some(clip_err_body(&err));
        });
      }
    }
    Err(err) => {
      runtime.update_status_for_gen(gen_id, &channel_id, |st| {
        st.last_error = Some(clip_err_body(&err));
      });
      let _ = sink
        .send_text("\u{6267}\u{884C}\u{5931}\u{8D25}，\u{8BF7}\u{7A0D}\u{540E}\u{91CD}\u{8BD5}\u{6216}\u{67E5}\u{770B}\u{684C}\u{9762}\u{7AEF}\u{901A}\u{9053}\u{65E5}\u{5FD7}。")
        .await;
    }
  }
}

async fn run_wechat_ilink_worker(
  runtime: Arc<ImChannelRuntime>,
  mgr: Arc<SessionManager>,
  app: AppHandle,
  cfg: ImChannelConfig,
  gen_id: u64,
  mut stop_rx: watch::Receiver<bool>,
) {
  let channel_id = cfg.id.clone();
  let bot_token = cfg.wechat_bot_token.trim().to_string();
  if bot_token.is_empty() {
    runtime.update_status_for_gen(gen_id, &channel_id, |st| {
      st.running = false;
      st.connected = false;
      st.state_label = "\u{672A}\u{767B}\u{5F55}\u{5FAE}\u{4FE1}".to_string();
      st.last_error = Some("\u{8BF7}\u{5148}\u{70B9}\u{51FB}「\u{5FAE}\u{4FE1}\u{626B}\u{7801}\u{7ED1}\u{5B9A}」\u{83B7}\u{53D6}\u{6388}\u{6743}\u{4EE4}\u{724C}".to_string());
    });
    return;
  }

  let base_url = match validate_wechat_base_url(&cfg.wechat_base_url) {
    Ok(u) => u,
    Err(err) => {
      runtime.update_status_for_gen(gen_id, &channel_id, |st| {
        st.running = false;
        st.connected = false;
        st.state_label = "\u{914D}\u{7F6E}\u{65E0}\u{6548}".to_string();
        st.last_error = Some(err);
      });
      return;
    }
  };
  let updates_url = format!("{base_url}/ilink/bot/getupdates");
  let client = match crate::platform::new_reqwest_client_builder()
    .timeout(Duration::from_secs(48))
    .build()
  {
    Ok(c) => c,
    Err(e) => {
      runtime.update_status_for_gen(gen_id, &channel_id, |st| {
        st.running = false;
        st.connected = false;
        st.state_label = "\u{542F}\u{52A8}\u{5931}\u{8D25}".to_string();
        st.last_error = Some(format!("\u{521D}\u{59CB}\u{5316} HTTP \u{5BA2}\u{6237}\u{7AEF}\u{5931}\u{8D25}: {e}"));
      });
      return;
    }
  };

  let mut cursor = cfg.wechat_updates_buf.clone();
  let mut backoff_secs = 2u64;
  let mut seen_ids: VecDeque<String> = VecDeque::with_capacity(200);
  let mut seen_set: HashSet<String> = HashSet::with_capacity(200);
  let bot_id_self = cfg.wechat_bot_id.trim().to_string();

  runtime.update_status_for_gen(gen_id, &channel_id, |st| {
    st.running = true;
    st.connected = true;
    st.state_label = "\u{957F}\u{8F6E}\u{8BE2}\u{5728}\u{7EBF}".to_string();
    st.last_error = None;
  });

  loop {
    if *stop_rx.borrow() || runtime.generation.load(Ordering::SeqCst) != gen_id {
      break;
    }

    let req_fut = client
      .post(&updates_url)
      .headers(build_wechat_headers(Some(&bot_token)))
      .json(&json!({
        "get_updates_buf": cursor,
        "base_info": { "channel_version": "1.0.3" }
      }))
      .send();

    let resp_res = tokio::select! {
      _ = stop_rx.changed() => break,
      res = req_fut => res,
    };

    match resp_res {
      Ok(resp) => {
        let status = resp.status();
        let body_fut = resp.text();
        let body = tokio::select! {
          _ = stop_rx.changed() => break,
          txt = body_fut => txt.unwrap_or_default(),
        };
        if !status.is_success() {
          runtime.update_status_for_gen(gen_id, &channel_id, |st| {
            st.connected = false;
            st.state_label = "\u{8F6E}\u{8BE2}\u{5F02}\u{5E38}，\u{91CD}\u{8FDE}\u{4E2D}".to_string();
            st.last_error = Some(format!("getupdates HTTP {status}: {}", clip_err_body(&body)));
          });
          let sleep_secs = backoff_secs;
          backoff_secs = (backoff_secs * 2).min(30);
          tokio::select! {
            _ = stop_rx.changed() => break,
            _ = tokio::time::sleep(Duration::from_secs(sleep_secs)) => {}
          }
          continue;
        }

        let Ok(val) = serde_json::from_str::<Value>(&body) else {
          tokio::select! {
            _ = stop_rx.changed() => break,
            _ = tokio::time::sleep(Duration::from_secs(2)) => {}
          }
          continue;
        };

        let ret = val.get("ret").and_then(|v| v.as_i64()).unwrap_or(0);
        if ret != 0 {
          let err_msg = val
            .get("errmsg")
            .and_then(|v| v.as_str())
            .unwrap_or("iLink \u{670D}\u{52A1}\u{8FD4}\u{56DE}\u{5F02}\u{5E38}")
            .to_string();
          if ret == -14 {
            runtime.update_status_for_gen(gen_id, &channel_id, |st| {
              st.running = false;
              st.connected = false;
              st.state_label = "\u{767B}\u{5F55}\u{5DF2}\u{5931}\u{6548}".to_string();
              st.last_error = Some("\u{5FAE}\u{4FE1} iLink \u{4F1A}\u{8BDD}\u{5DF2}\u{8FC7}\u{671F}，\u{8BF7}\u{91CD}\u{65B0}\u{626B}\u{7801}\u{7ED1}\u{5B9A}".to_string());
            });
            break;
          }
          runtime.update_status_for_gen(gen_id, &channel_id, |st| {
            st.connected = false;
            st.state_label = "\u{91CD}\u{8FDE}\u{4E2D}".to_string();
            st.last_error = Some(format!("getupdates ret={ret}: {}", clip_err_body(&err_msg)));
          });
          let sleep_secs = backoff_secs;
          backoff_secs = (backoff_secs * 2).min(30);
          tokio::select! {
            _ = stop_rx.changed() => break,
            _ = tokio::time::sleep(Duration::from_secs(sleep_secs)) => {}
          }
          continue;
        }

        backoff_secs = 2;
        runtime.update_status_for_gen(gen_id, &channel_id, |st| {
          st.running = true;
          st.connected = true;
          st.state_label = "\u{957F}\u{8F6E}\u{8BE2}\u{5728}\u{7EBF}".to_string();
          st.last_error = None;
        });

        if let Some(next_buf) = val
          .get("get_updates_buf")
          .and_then(|v| v.as_str())
          .filter(|s| !s.is_empty() && *s != cursor.as_str())
        {
          cursor = next_buf.to_string();
          tokio::select! {
            _ = stop_rx.changed() => break,
            _ = mgr.update_im_wechat_cursor(&channel_id, &cursor) => {}
          }
        }

        for (dedup_id, inbound) in parse_wechat_inbound_msgs(&channel_id, &cfg.name, &val) {
          if !bot_id_self.is_empty() && inbound.sender_id == bot_id_self {
            continue;
          }
          if !seen_set.insert(dedup_id.clone()) {
            continue;
          }
          seen_ids.push_back(dedup_id);
          if seen_ids.len() > 200 {
            if let Some(old) = seen_ids.pop_front() {
              seen_set.remove(&old);
            }
          }
          let sink = OutboundSink::Wechat {
            client: client.clone(),
            base_url: base_url.clone(),
            bot_token: bot_token.clone(),
            to_user_id: inbound.peer_id.clone(),
            context_token: inbound.reply_token.clone(),
          };
          let rt = Arc::clone(&runtime);
          let mgr_task = Arc::clone(&mgr);
          let app_task = app.clone();
          let ch_id = channel_id.clone();
          let stop_child = stop_rx.clone();
          tauri::async_runtime::spawn(async move {
            handle_inbound_message(
              rt,
              mgr_task,
              app_task,
              ch_id,
              gen_id,
              stop_child,
              inbound,
              sink,
            )
            .await;
          });
        }
      }
      Err(err) if err.is_timeout() => {
        backoff_secs = 2;
        runtime.update_status_for_gen(gen_id, &channel_id, |st| {
          st.running = true;
          st.connected = true;
          st.state_label = "\u{957F}\u{8F6E}\u{8BE2}\u{5728}\u{7EBF}".to_string();
          st.last_error = None;
        });
      }
      Err(err) => {
        runtime.update_status_for_gen(gen_id, &channel_id, |st| {
          st.connected = false;
          st.state_label = "\u{7F51}\u{7EDC}\u{91CD}\u{8FDE}\u{4E2D}".to_string();
          st.last_error = Some(format!("\u{5FAE}\u{4FE1}\u{957F}\u{8F6E}\u{8BE2}\u{9519}\u{8BEF}: {err}"));
        });
        let sleep_secs = backoff_secs;
        backoff_secs = (backoff_secs * 2).min(30);
        tokio::select! {
          _ = stop_rx.changed() => break,
          _ = tokio::time::sleep(Duration::from_secs(sleep_secs)) => {}
        }
      }
    }
  }

  runtime.update_status_for_gen(gen_id, &channel_id, |st| {
    st.running = false;
    st.connected = false;
  });
}

async fn run_qq_bot_worker(
  runtime: Arc<ImChannelRuntime>,
  mgr: Arc<SessionManager>,
  app: AppHandle,
  cfg: ImChannelConfig,
  gen_id: u64,
  mut stop_rx: watch::Receiver<bool>,
) {
  let channel_id = cfg.id.clone();
  let app_id = cfg.qq_app_id.trim().to_string();
  let secret = cfg.qq_client_secret.trim().to_string();
  if app_id.is_empty() || secret.is_empty() {
    runtime.update_status_for_gen(gen_id, &channel_id, |st| {
      st.running = false;
      st.connected = false;
      st.state_label = "\u{914D}\u{7F6E}\u{4E0D}\u{5B8C}\u{6574}".to_string();
      st.last_error = Some("\u{8BF7}\u{586B}\u{5199} QQ \u{673A}\u{5668}\u{4EBA}\u{7684} AppID \u{4E0E} AppSecret".to_string());
    });
    return;
  }

  let api_base = if cfg.qq_sandbox {
    QQ_API_SANDBOX
  } else {
    QQ_API_PROD
  }
  .to_string();
  let client = match crate::platform::new_reqwest_client_builder()
    .timeout(Duration::from_secs(20))
    .build()
  {
    Ok(c) => c,
    Err(e) => {
      runtime.update_status_for_gen(gen_id, &channel_id, |st| {
        st.running = false;
        st.connected = false;
        st.state_label = "\u{542F}\u{52A8}\u{5931}\u{8D25}".to_string();
        st.last_error = Some(format!("\u{521D}\u{59CB}\u{5316} HTTP \u{5BA2}\u{6237}\u{7AEF}\u{5931}\u{8D25}: {e}"));
      });
      return;
    }
  };
  let token_cache = QqTokenCache::new(app_id, secret, client.clone());

  let mut session_id: Option<String> = None;
  let mut last_seq: Option<u64> = None;
  let mut backoff_secs = 2u64;
  let mut seen_msg_ids: VecDeque<String> = VecDeque::with_capacity(500);
  let mut seen_msg_set: HashSet<String> = HashSet::with_capacity(500);

  loop {
    if *stop_rx.borrow() || runtime.generation.load(Ordering::SeqCst) != gen_id {
      break;
    }

    let token = match tokio::select! {
      _ = stop_rx.changed() => break,
      res = token_cache.get_token(false) => res,
    } {
      Ok(t) => t,
      Err(err) => {
        runtime.update_status_for_gen(gen_id, &channel_id, |st| {
          st.connected = false;
          st.state_label = "\u{9274}\u{6743}\u{91CD}\u{8BD5}\u{4E2D}".to_string();
          st.last_error = Some(clip_err_body(&err));
        });
        let wait = backoff_secs;
        backoff_secs = (backoff_secs * 2).min(30);
        tokio::select! {
          _ = stop_rx.changed() => break,
          _ = tokio::time::sleep(Duration::from_secs(wait)) => {}
        }
        continue;
      }
    };

    let gw_url = format!("{api_base}/gateway");
    let gw_res = tokio::select! {
      _ = stop_rx.changed() => break,
      res = client.get(&gw_url).header("Authorization", format!("QQBot {token}")).send() => res,
    };
    let ws_url = match gw_res {
      Ok(r) if r.status().is_success() => {
        let body = tokio::select! {
          _ = stop_rx.changed() => break,
          txt = r.text() => txt.unwrap_or_default(),
        };
        serde_json::from_str::<Value>(&body)
          .ok()
          .and_then(|v| v.get("url").and_then(|u| u.as_str()).map(ToString::to_string))
          .unwrap_or_default()
      }
      Ok(r) => {
        let st_code = r.status();
        let body = tokio::select! {
          _ = stop_rx.changed() => break,
          txt = r.text() => txt.unwrap_or_default(),
        };
        if st_code.as_u16() == 401 {
          tokio::select! {
            _ = stop_rx.changed() => break,
            _ = token_cache.get_token(true) => {}
          }
        }
        runtime.update_status_for_gen(gen_id, &channel_id, |st| {
          st.connected = false;
          st.state_label = "\u{7F51}\u{5173}\u{83B7}\u{53D6}\u{5931}\u{8D25}".to_string();
          st.last_error = Some(format!("QQ Gateway HTTP {st_code}: {}", clip_err_body(&body)));
        });
        let wait = backoff_secs;
        backoff_secs = (backoff_secs * 2).min(30);
        tokio::select! {
          _ = stop_rx.changed() => break,
          _ = tokio::time::sleep(Duration::from_secs(wait)) => {}
        }
        continue;
      }
      Err(err) => {
        runtime.update_status_for_gen(gen_id, &channel_id, |st| {
          st.connected = false;
          st.state_label = "\u{7F51}\u{7EDC}\u{91CD}\u{8FDE}\u{4E2D}".to_string();
          st.last_error = Some(format!("\u{83B7}\u{53D6} QQ Gateway \u{5931}\u{8D25}: {err}"));
        });
        let wait = backoff_secs;
        backoff_secs = (backoff_secs * 2).min(30);
        tokio::select! {
          _ = stop_rx.changed() => break,
          _ = tokio::time::sleep(Duration::from_secs(wait)) => {}
        }
        continue;
      }
    };

    let ws_trimmed = ws_url.trim();
    let ws_safe = ws_trimmed
      .strip_prefix("wss://")
      .map(|rest| format!("https://{rest}"))
      .is_some_and(|https_equiv| crate::protocol_client::is_safe_public_url(&https_equiv, true));
    if ws_trimmed.is_empty() || !ws_safe {
      runtime.update_status_for_gen(gen_id, &channel_id, |st| {
        st.connected = false;
        st.state_label = "\u{7F51}\u{5173}\u{5730}\u{5740}\u{65E0}\u{6548}".to_string();
        st.last_error = Some("QQ Gateway \u{672A}\u{8FD4}\u{56DE}\u{5B89}\u{5168}\u{7684} wss:// \u{7F51}\u{5173}\u{5730}\u{5740}".to_string());
      });
      let wait = backoff_secs;
      backoff_secs = (backoff_secs * 2).min(30);
      tokio::select! {
        _ = stop_rx.changed() => break,
        _ = tokio::time::sleep(Duration::from_secs(wait)) => {}
      }
      continue;
    }

    let ws_stream = match tokio::select! {
      _ = stop_rx.changed() => break,
      res = tokio_tungstenite::connect_async(ws_trimmed) => res,
    } {
      Ok((stream, _)) => stream,
      Err(err) => {
        runtime.update_status_for_gen(gen_id, &channel_id, |st| {
          st.connected = false;
          st.state_label = "WebSocket \u{91CD}\u{8FDE}\u{4E2D}".to_string();
          st.last_error = Some(format!("\u{8FDE}\u{63A5} QQ WebSocket \u{5931}\u{8D25}: {err}"));
        });
        let wait = backoff_secs;
        backoff_secs = (backoff_secs * 2).min(30);
        tokio::select! {
          _ = stop_rx.changed() => break,
          _ = tokio::time::sleep(Duration::from_secs(wait)) => {}
        }
        continue;
      }
    };

    let (mut write, mut read) = ws_stream.split();
    let mut hb_interval = tokio::time::interval(Duration::from_secs(41));
    hb_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut hb_started = false;
    let mut should_stop = false;

    loop {
      tokio::select! {
        _ = stop_rx.changed() => {
          let _ = tokio::time::timeout(Duration::from_secs(1), write.send(WsMessage::Close(None))).await;
          should_stop = true;
          break;
        }
        _ = hb_interval.tick(), if hb_started => {
          let hb = json!({ "op": 1, "d": last_seq });
          if write.send(WsMessage::Text(hb.to_string().into())).await.is_err() {
            break;
          }
        }
        frame = read.next() => {
          let Some(Ok(msg)) = frame else {
            break;
          };
          let WsMessage::Text(txt) = msg else {
            if matches!(msg, WsMessage::Close(_)) {
              break;
            }
            continue;
          };
          let Ok(payload) = serde_json::from_str::<Value>(&txt) else {
            continue;
          };
          if let Some(s) = payload.get("s").and_then(|v| v.as_u64()) {
            last_seq = Some(s);
          }
          let op = payload.get("op").and_then(|v| v.as_u64()).unwrap_or(999);
          match op {
            10 => {
              let ms = payload
                .get("d")
                .and_then(|d| d.get("heartbeat_interval"))
                .and_then(|v| v.as_u64())
                .unwrap_or(41250)
                .clamp(5000, 120000);
              hb_interval = tokio::time::interval(Duration::from_millis(ms));
              hb_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
              hb_interval.tick().await;
              hb_started = true;

              let fresh_token = tokio::select! {
                _ = stop_rx.changed() => {
                  should_stop = true;
                  break;
                }
                res = token_cache.get_token(false) => res.unwrap_or_else(|_| token.clone()),
              };
              let auth_pkt = if let (Some(ref sid), Some(seq)) = (&session_id, last_seq) {
                json!({
                  "op": 6,
                  "d": {
                    "token": format!("QQBot {fresh_token}"),
                    "session_id": sid,
                    "seq": seq,
                  }
                })
              } else {
                json!({
                  "op": 2,
                  "d": {
                    "token": format!("QQBot {fresh_token}"),
                    "intents": QQ_INTENT_GROUP_AND_C2C,
                    "shard": [0, 1],
                    "properties": {
                      "$os": std::env::consts::OS,
                      "$browser": "diehao",
                      "$device": "diehao",
                    }
                  }
                })
              };
              if write.send(WsMessage::Text(auth_pkt.to_string().into())).await.is_err() {
                break;
              }
            }
            11 => {}
            7 => {
              break;
            }
            9 => {
              session_id = None;
              last_seq = None;
              runtime.update_status_for_gen(gen_id, &channel_id, |st| {
                st.connected = false;
                st.state_label = "\u{9274}\u{6743}\u{5931}\u{6548}，\u{91CD}\u{8FDE}\u{4E2D}".to_string();
                st.last_error = Some("QQ Gateway Invalid Session，\u{8BF7}\u{68C0}\u{67E5} AppID/Secret \u{4E0E}\u{6743}\u{9650}".to_string());
              });
              break;
            }
            0 => {
              let ev_type = payload.get("t").and_then(|v| v.as_str()).unwrap_or("");
              let data = payload.get("d").unwrap_or(&Value::Null);
              if ev_type == "READY" {
                if let Some(sid) = data.get("session_id").and_then(|v| v.as_str()) {
                  session_id = Some(sid.to_string());
                }
                backoff_secs = 2;
                runtime.update_status_for_gen(gen_id, &channel_id, |st| {
                  st.running = true;
                  st.connected = true;
                  st.state_label = "WebSocket \u{5DF2}\u{8FDE}\u{63A5}".to_string();
                  st.last_error = None;
                });
              } else if ev_type == "RESUMED" {
                backoff_secs = 2;
                runtime.update_status_for_gen(gen_id, &channel_id, |st| {
                  st.running = true;
                  st.connected = true;
                  st.state_label = "WebSocket \u{5DF2}\u{6062}\u{590D}".to_string();
                  st.last_error = None;
                });
              } else if let Some(inbound) =
                parse_qq_dispatch_event(&channel_id, &cfg.name, ev_type, data)
              {
                let dedup_id = inbound.reply_token.trim().to_string();
                if !dedup_id.is_empty() {
                  if !seen_msg_set.insert(dedup_id.clone()) {
                    continue;
                  }
                  seen_msg_ids.push_back(dedup_id);
                  if seen_msg_ids.len() > 500 {
                    if let Some(old) = seen_msg_ids.pop_front() {
                      seen_msg_set.remove(&old);
                    }
                  }
                }
                let sink = OutboundSink::Qq {
                  client: client.clone(),
                  api_base: api_base.clone(),
                  token_cache: token_cache.clone(),
                  peer_id: inbound.peer_id.clone(),
                  is_group_peer: inbound.is_group_peer,
                  msg_id: inbound.reply_token.clone(),
                };
                let rt = Arc::clone(&runtime);
                let mgr_task = Arc::clone(&mgr);
                let app_task = app.clone();
                let ch_id = channel_id.clone();
                let stop_child = stop_rx.clone();
                tauri::async_runtime::spawn(async move {
                  handle_inbound_message(
                    rt,
                    mgr_task,
                    app_task,
                    ch_id,
                    gen_id,
                    stop_child,
                    inbound,
                    sink,
                  )
                  .await;
                });
              }
            }
            _ => {}
          }
        }
      }
    }

    if should_stop || *stop_rx.borrow() {
      break;
    }

    runtime.update_status_for_gen(gen_id, &channel_id, |st| {
      st.connected = false;
      st.state_label = "\u{5DF2}\u{65AD}\u{5F00}，\u{91CD}\u{8FDE}\u{4E2D}".to_string();
    });
    let wait = backoff_secs;
    backoff_secs = (backoff_secs * 2).min(30);
    tokio::select! {
      _ = stop_rx.changed() => break,
      _ = tokio::time::sleep(Duration::from_secs(wait)) => {}
    }
  }

  runtime.update_status_for_gen(gen_id, &channel_id, |st| {
    st.running = false;
    st.connected = false;
  });
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::storage::{DEFAULT_WECHAT_ILINK_BASE_URL, ImChannelReplyMode, ImChannelTargetKind};

  fn sample_cfg(kind: ImChannelKind) -> ImChannelConfig {
    ImChannelConfig {
      id: "ch1".to_string(),
      name: "\u{6D4B}\u{8BD5}\u{901A}\u{9053}".to_string(),
      kind,
      enabled: true,
      target_kind: ImChannelTargetKind::Group,
      target_group_id: Some("g1".to_string()),
      target_account: None,
      reply_mode: ImChannelReplyMode::Summary,
      allow_all_senders: false,
      allowed_senders: vec!["user_ok".to_string()],
      wechat_base_url: DEFAULT_WECHAT_ILINK_BASE_URL.to_string(),
      wechat_bot_token: "tok_123".to_string(),
      wechat_bot_id: "bot_1".to_string(),
      wechat_user_id: "owner_wx".to_string(),
      wechat_updates_buf: String::new(),
      qq_app_id: "1001".to_string(),
      qq_client_secret: "sec".to_string(),
      qq_sandbox: false,
    }
  }

  #[test]
  fn parse_wechat_inbound_handles_item_list_and_filters_bot_echo() {
    let payload = json!({
      "ret": 0,
      "msgs": [
        {
          "from_user_id": "bot_1@im.bot",
          "message_type": 2,
          "content": "echo",
          "context_token": "ct0"
        },
        {
          "from_user_id": "o9cq809L_user@im.wechat",
          "client_id": "c100",
          "message_type": 1,
          "context_token": "ct1",
          "item_list": [
            { "type": 1, "text_item": { "text": "\u{5E2E}\u{6211}\u{603B}\u{7ED3}\u{4ECA}\u{65E5}\u{70ED}\u{70B9}" } }
          ]
        },
        {
          "from_user_id": "o9cq809L_voice@im.wechat",
          "client_id": "c101",
          "message_type": 1,
          "context_token": "ct2",
          "content": "\u{5907}\u{9009}\u{6B63}\u{6587}"
        }
      ]
    });
    let parsed = parse_wechat_inbound_msgs("ch1", "\u{5FAE}\u{4FE1}", &payload);
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed[0].0, "c100");
    assert_eq!(parsed[0].1.sender_id, "o9cq809L_user@im.wechat");
    assert_eq!(parsed[0].1.reply_token, "ct1");
    assert_eq!(parsed[0].1.text, "\u{5E2E}\u{6211}\u{603B}\u{7ED3}\u{4ECA}\u{65E5}\u{70ED}\u{70B9}");
    assert_eq!(parsed[1].1.text, "\u{5907}\u{9009}\u{6B63}\u{6587}");

    let send_body = build_wechat_send_payload("u1", "ct1", "\u{56DE}\u{590D}\u{5185}\u{5BB9}");
    assert_eq!(send_body["msg"]["to_user_id"], "u1");
    assert_eq!(send_body["msg"]["context_token"], "ct1");
    assert_eq!(send_body["msg"]["item_list"][0]["text_item"]["text"], "\u{56DE}\u{590D}\u{5185}\u{5BB9}");
  }

  #[test]
  fn parse_qq_dispatch_handles_c2c_and_group_at() {
    let c2c = json!({
      "id": "m_c2c",
      "content": "\u{4F60}\u{597D} QQ",
      "author": { "user_openid": "USER_OPENID_1" }
    });
    let m1 = parse_qq_dispatch_event("q1", "QQ", "C2C_MESSAGE_CREATE", &c2c).unwrap();
    assert!(!m1.is_group_peer);
    assert_eq!(m1.peer_id, "USER_OPENID_1");
    assert_eq!(m1.reply_token, "m_c2c");
    assert_eq!(m1.text, "\u{4F60}\u{597D} QQ");

    let grp = json!({
      "id": "m_grp",
      "group_openid": "GRP_OPENID_9",
      "content": "<@!102870204>  @Muse \u{5E2E}\u{6211}\u{770B}\u{4E0B}\u{65E5}\u{5FD7}",
      "author": { "member_openid": "MEM_7" }
    });
    let m2 = parse_qq_dispatch_event("q1", "QQ", "GROUP_AT_MESSAGE_CREATE", &grp).unwrap();
    assert!(m2.is_group_peer);
    assert_eq!(m2.peer_id, "GRP_OPENID_9");
    assert_eq!(m2.sender_id, "MEM_7");
    assert_eq!(m2.text, "@Muse \u{5E2E}\u{6211}\u{770B}\u{4E0B}\u{65E5}\u{5FD7}");
  }

  #[test]
  fn whitelist_chunking_command_and_note_strip_work() {
    let mut cfg = sample_cfg(ImChannelKind::WechatIlink);
    assert!(is_sender_allowed(&cfg, "user_ok"));
    assert!(is_sender_allowed(&cfg, "owner_wx"));
    assert!(!is_sender_allowed(&cfg, "stranger"));
    cfg.allow_all_senders = true;
    assert!(is_sender_allowed(&cfg, "stranger"));

    let stripped = strip_note_action_blocks("\u{5B8C}\u{6210}\u{7ED3}\u{8BBA}。\n```note_action\n{\"action\":\"create\"}\n```\n\u{8865}\u{5145}\u{8BF4}\u{660E}");
    assert!(!stripped.contains("note_action"));
    assert!(stripped.contains("\u{5B8C}\u{6210}\u{7ED3}\u{8BBA}。"));
    assert!(stripped.contains("\u{8865}\u{5145}\u{8BF4}\u{660E}"));

    let long_txt: String = "\u{6BB5}\u{843D}\n".repeat(650);
    let chunks = split_text_chunks(&long_txt, 500, 3);
    assert_eq!(chunks.len(), 3);
    assert!(chunks.last().unwrap().contains("\u{5DF2}\u{622A}\u{65AD}"));

    assert!(matches!(parse_im_command("/help"), Some(ImCommand::Help)));
    assert!(matches!(parse_im_command("／help"), Some(ImCommand::Help)));
    assert!(matches!(parse_im_command("/m"), Some(ImCommand::ListMembers)));
    assert!(matches!(parse_im_command("/members"), Some(ImCommand::ListMembers)));
    assert!(matches!(parse_im_command("/group"), Some(ImCommand::ListGroups)));
    assert!(matches!(parse_im_command("/groups"), Some(ImCommand::ListGroups)));
    assert!(matches!(parse_im_command("/accounts"), Some(ImCommand::ListAccounts)));
    match parse_im_command("/mode \u{6307}\u{6325}\u{5B98}") {
      Some(ImCommand::Mode(m)) => assert_eq!(parse_workflow_mode_arg(&m), Some(GroupWorkflowMode::Commander)),
      _ => panic!("expected /mode"),
    }
    assert_eq!(parse_workflow_mode_arg("2"), Some(GroupWorkflowMode::Review));
    match parse_im_command("/commander 1") {
      Some(ImCommand::Commander(c)) => assert_eq!(c, "1"),
      _ => panic!("expected /commander"),
    }
    match parse_im_command("/group \u{7814}\u{53D1}\u{7FA4}") {
      Some(ImCommand::UseGroup(k)) => assert_eq!(k, "\u{7814}\u{53D1}\u{7FA4}"),
      _ => panic!("expected /group use"),
    }
    match parse_im_command("/chat muse") {
      Some(ImCommand::UseAccount(k)) => assert_eq!(k, "muse"),
      _ => panic!("expected /chat use"),
    }
    match parse_im_command("/use \u{7814}\u{53D1}\u{7FA4}") {
      Some(ImCommand::UseTarget(k)) => assert_eq!(k, "\u{7814}\u{53D1}\u{7FA4}"),
      _ => panic!("expected /use"),
    }
    match parse_im_command("/unknowncmd") {
      Some(ImCommand::Unknown(c)) => assert_eq!(c, "/unknowncmd"),
      _ => panic!("expected unknown slash command to be intercepted"),
    }
    assert!(parse_im_command("\u{666E}\u{901A}\u{95EE}\u{9898}").is_none());

    let k1 = AccountKey {
      provider_id: crate::providers::ProviderId::muse(),
      uuid: "u1".to_string(),
    };
    let k2 = AccountKey {
      provider_id: crate::providers::ProviderId::hark(),
      uuid: "u2".to_string(),
    };
    let k3 = AccountKey {
      provider_id: crate::providers::ProviderId::cue(),
      uuid: "u3".to_string(),
    };
    let members = vec![
      (1, k1.clone(), "Muse".to_string(), "brave@gmail.com".to_string(), true, true),
      (2, k2.clone(), "Hark".to_string(), "ldjx@gmail.com".to_string(), false, true),
      (3, k3.clone(), "Cue".to_string(), "cue\u{4E3B}\u{53F7}".to_string(), false, true),
    ];
    assert_eq!(resolve_im_group_mentions("@1 @3 \u{8BF7}\u{56DE}\u{7B54}", &members), (false, vec![k1.clone(), k3.clone()]));
    assert_eq!(resolve_im_group_mentions("@muse @cue \u{5BF9}\u{6BD4}", &members), (false, vec![k1, k3]));
    assert_eq!(resolve_im_group_mentions("@\u{5168}\u{4F53} \u{8BA8}\u{8BBA}\u{4E00}\u{4E0B}", &members), (true, vec![]));
    assert_eq!(resolve_im_group_mentions("\u{8054}\u{7CFB} test@muse.com", &members), (false, vec![]));
  }
}
