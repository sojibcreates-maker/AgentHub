  use super::*;
  use crate::storage::save_store_atomic;

  fn make_test_account(provider_id: ProviderId, uuid: &str, alias: &str) -> AccountRecord {
    AccountRecord {
      provider_id,
      uuid: uuid.to_string(),
      alias: alias.to_string(),
      account_email: None,
      created_at_ms: 1,
      auto_alias: false,
      proxy_url: None,
      proxy_via_relay: false,
      proxy_pool_id: None,
      proxy_pool_node_id: None,
      proxy_session_nonce: None,
      timezone: None,
      avatar_url: None,
      quota_text: None,
      quota_percent: None,
      quota_detail: None,
      auth_state: AuthState::Unknown,
      auth_updated_at_ms: 0,
      cookie_expires_at_ms: None,
      cookie_session_only: false,
      lightweight_chat: false,
      cue_agents: Vec::new(),
      active_cue_agent_uid: None,
    }
  }

  #[tokio::test]
  async fn reorder_accounts_updates_only_target_provider_and_validates() {
    let temp_dir = std::env::temp_dir().join(format!("maam-reorder-test-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let store_path = temp_dir.join("accounts.json");

    let m1 = "00000000-0000-4000-8000-000000000001";
    let h1 = "00000000-0000-4000-8000-000000000002";
    let m2 = "00000000-0000-4000-8000-000000000003";
    let m3 = "00000000-0000-4000-8000-000000000004";
    let h2 = "00000000-0000-4000-8000-000000000005";

    let initial = AccountsStoreFile {
      version: crate::storage::STORE_VERSION,
      accounts: vec![
        make_test_account(ProviderId::muse(), m1, "m1"),
        make_test_account(ProviderId::hark(), h1, "h1"),
        make_test_account(ProviderId::muse(), m2, "m2"),
        make_test_account(ProviderId::muse(), m3, "m3"),
        make_test_account(ProviderId::hark(), h2, "h2"),
      ],
      last_committed: None,
      pending_cleanup: Vec::new(),
      group_chats: Vec::new(),
      external_agents: Vec::new(),
      cue_direct_chats: Vec::new(),
      proxy_pools: Vec::new(),
      custom_providers: Vec::new(),
      prompt_templates: Vec::new(),
      notes: Vec::new(),
      cloud_account: crate::storage::CloudAccountSession::default(),
      settings: AppSettings::default(),
    };
    save_store_atomic(&store_path, &initial).unwrap();

    let mgr = SessionManager::new(temp_dir.clone());
    let snap = mgr
      .reorder_accounts("muse", vec![m3.to_string(), m1.to_string(), m2.to_string()])
      .await
      .unwrap();
    let aliases: Vec<&str> = snap.accounts.iter().map(|a| a.alias.as_str()).collect();
    assert_eq!(aliases, vec!["m3", "h1", "m1", "m2", "h2"]);

    let reloaded = SessionManager::new(temp_dir.clone()).get_snapshot().await;
    let reloaded_aliases: Vec<&str> = reloaded.accounts.iter().map(|a| a.alias.as_str()).collect();
    assert_eq!(reloaded_aliases, vec!["m3", "h1", "m1", "m2", "h2"]);

    assert!(mgr
      .reorder_accounts("muse", vec![m1.to_string(), m2.to_string()])
      .await
      .is_err());
    assert!(mgr
      .reorder_accounts("muse", vec![m1.to_string(), m1.to_string(), m3.to_string()])
      .await
      .is_err());
    assert!(mgr
      .reorder_accounts("muse", vec![m1.to_string(), h1.to_string(), m3.to_string()])
      .await
      .is_err());

    let _ = std::fs::remove_dir_all(&temp_dir);
  }

  #[test]
  fn builtin_provider_navigation_policy() {
    let muse = resolve_provider(&ProviderId::muse()).unwrap();
    let google_oauth = Url::parse("https://accounts.google.com/o/oauth2/v2/auth").unwrap();
    assert_eq!(
      classify_top_level_url(&muse, &google_oauth, false),
      NavigationDecision::ExternalGoogleOAuth
    );
    let http_url = Url::parse("http://muse.ai/").unwrap();
    assert_eq!(
      classify_top_level_url(&muse, &http_url, false),
      NavigationDecision::Deny
    );
    let blob_null = Url::parse("blob:null/12345678-90ab-cdef-1234-567890abcdef").unwrap();
    assert_eq!(
      classify_top_level_url(&muse, &blob_null, false),
      NavigationDecision::AllowBlank
    );
    let space_asset = Url::parse("https://x.s.metaaiusercontent.com/a").unwrap();
    assert_eq!(
      classify_top_level_url(&muse, &space_asset, false),
      NavigationDecision::AllowHttps
    );
    let space_worker = Url::parse("https://app.meta-agents-apps.workers.dev/").unwrap();
    assert_eq!(
      classify_top_level_url(&muse, &space_worker, false),
      NavigationDecision::AllowHttps
    );
  }

  #[tokio::test]
  async fn group_chat_eligibility_and_member_validation() {
    let temp_dir = std::env::temp_dir().join(format!("maam-group-test-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let store_path = temp_dir.join("accounts.json");

    let valid_uuid = "00000000-0000-4000-8000-000000000101";
    let expired_uuid = "00000000-0000-4000-8000-000000000102";
    let logged_out_uuid = "00000000-0000-4000-8000-000000000103";

    let mut valid_acc = make_test_account(ProviderId::muse(), valid_uuid, "Muse1");
    valid_acc.auth_state = AuthState::Authenticated;
    valid_acc.cookie_expires_at_ms = Some(now_ms() + 86_400_000);

    let mut expired_acc = make_test_account(ProviderId::hark(), expired_uuid, "HarkExpired");
    expired_acc.auth_state = AuthState::Authenticated;
    expired_acc.cookie_expires_at_ms = Some(1_000);

    let mut logged_out_acc = make_test_account(ProviderId::muse(), logged_out_uuid, "Out");
    logged_out_acc.auth_state = AuthState::LoggedOut;

    let initial = AccountsStoreFile {
      version: crate::storage::STORE_VERSION,
      accounts: vec![valid_acc.clone(), expired_acc.clone(), logged_out_acc.clone()],
      last_committed: None,
      pending_cleanup: Vec::new(),
      group_chats: Vec::new(),
      external_agents: Vec::new(),
      cue_direct_chats: Vec::new(),
      proxy_pools: Vec::new(),
      custom_providers: Vec::new(),
      prompt_templates: Vec::new(),
      notes: Vec::new(),
      cloud_account: crate::storage::CloudAccountSession::default(),
      settings: AppSettings::default(),
    };
    save_store_atomic(&store_path, &initial).unwrap();

    let mgr = SessionManager::new(temp_dir.clone());
    let locked = mgr.inner.lock().await;
    let valid_key = AccountKey {
      provider_id: ProviderId::muse(),
      uuid: valid_uuid.to_string(),
    };
    let expired_key = AccountKey {
      provider_id: ProviderId::hark(),
      uuid: expired_uuid.to_string(),
    };
    let out_key = AccountKey {
      provider_id: ProviderId::muse(),
      uuid: logged_out_uuid.to_string(),
    };

    let deduped = SessionManager::normalize_group_members(
      &locked,
      vec![valid_key.clone(), valid_key.clone()],
      None,
    )
    .unwrap();
    assert_eq!(deduped, vec![valid_key]);
    assert!(SessionManager::normalize_group_members(&locked, vec![expired_key], None).is_err());
    assert!(SessionManager::normalize_group_members(&locked, vec![out_key], None).is_err());
    assert!(SessionManager::normalize_group_members(&locked, vec![], None).is_err());

    drop(locked);
    let _ = std::fs::remove_dir_all(&temp_dir);
  }

  #[test]
  fn parse_at_mentions_resolves_order_longest_match_and_all() {
    let k1 = AccountKey {
      provider_id: ProviderId::muse(),
      uuid: "00000000-0000-4000-8000-000000000001".to_string(),
    };
    let k2 = AccountKey {
      provider_id: ProviderId::muse(),
      uuid: "00000000-0000-4000-8000-000000000002".to_string(),
    };
    let k3 = AccountKey {
      provider_id: ProviderId::hark(),
      uuid: "00000000-0000-4000-8000-000000000003".to_string(),
    };
    let members = vec![
      (k1.clone(), "m1".to_string()),
      (k2.clone(), "m10".to_string()),
      (k3.clone(), "\u{5C0F}\u{8111}\u{888B}".to_string()),
    ];

    assert_eq!(
      SessionManager::parse_at_mentions("test @m10 \u{8BF7}\u{548C} @\u{5C0F}\u{8111}\u{888B}\u{5E2E}\u{6211}\u{770B}\u{770B} @m1 @m10", &members),
      (false, vec![k2.clone(), k3.clone(), k1.clone()])
    );
    assert_eq!(
      SessionManager::parse_at_mentions("email test@m1.com \u{4E0D}\u{5E94}\u{89E6}\u{53D1}", &members),
      (false, vec![])
    );
    assert_eq!(
      SessionManager::parse_at_mentions("\u{8BF7} @\u{5168}\u{4F53}\u{6210}\u{5458} \u{7ED9}\u{51FA}\u{7ED3}\u{8BBA}", &members),
      (true, vec![])
    );
    assert_eq!(
      SessionManager::parse_at_mentions("@all \u{603B}\u{7ED3}", &members),
      (true, vec![])
    );

    let dup_muse = AccountKey {
      provider_id: ProviderId::muse(),
      uuid: "00000000-0000-4000-8000-000000000004".to_string(),
    };
    let dup_cue = AccountKey {
      provider_id: ProviderId::cue(),
      uuid: "00000000-0000-4000-8000-000000000005".to_string(),
    };
    let dup_members = vec![
      (dup_muse.clone(), "same@gmail.com".to_string()),
      (dup_cue.clone(), "same@gmail.com".to_string()),
    ];
    assert_eq!(
      SessionManager::parse_at_mentions("@same@gmail.com(Cue) \u{4F60}\u{597D}", &dup_members),
      (false, vec![dup_cue.clone()])
    );
    assert_eq!(
      SessionManager::strip_routing_mentions("@same@gmail.com(Cue) \u{4F60}\u{597D}", &dup_members),
      "\u{4F60}\u{597D}"
    );

    let m1 = AccountKey {
      provider_id: ProviderId::muse(),
      uuid: "aa112233-0000-4000-8000-000000000001".to_string(),
    };
    let m2 = AccountKey {
      provider_id: ProviderId::muse(),
      uuid: "bb445566-0000-4000-8000-000000000002".to_string(),
    };
    let same_provider_members = vec![
      (m1.clone(), "work@gmail.com".to_string()),
      (m2.clone(), "work@gmail.com".to_string()),
    ];
    let tok2 = SessionManager::format_disambiguated_member_mention_token(
      &m2,
      "work@gmail.com",
      &same_provider_members,
    );
    assert_eq!(tok2, "work@gmail.com(Muse#bb4455)");
    assert_eq!(
      SessionManager::parse_at_mentions(&format!("\u{8BF7} @{tok2} \u{6267}\u{884C}\u{4EFB}\u{52A1}"), &same_provider_members),
      (false, vec![m2.clone()])
    );
    assert_eq!(
      SessionManager::select_a2a_relay_targets(
        &format!("\u{5DF2}\u{5B8C}\u{6210}，\u{4E0B}\u{4E00}\u{6B65}\u{4EA4}\u{7ED9} @{tok2} \u{590D}\u{6838}"),
        &m1,
        &same_provider_members,
        &[],
        2,
        false,
        3,
      ),
      vec![m2]
    );
  }

  #[cfg(desktop)]
  #[tokio::test]
  async fn group_turn_prompt_differential_sync_relay_and_rename() {
    let temp_dir = std::env::temp_dir().join(format!("maam-group-prompt-test-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let store_path = temp_dir.join("accounts.json");

    let u1 = "00000000-0000-4000-8000-000000000201";
    let u2 = "00000000-0000-4000-8000-000000000202";
    let u_removed = "00000000-0000-4000-8000-000000000203";

    let mut a1 = make_test_account(ProviderId::muse(), u1, "\u{67B6}\u{6784}\u{5E08}-\u{5C0F}\u{660E}");
    a1.auth_state = AuthState::Authenticated;
    let mut a2 = make_test_account(ProviderId::hark(), u2, "\u{4EE3}\u{7801}\u{5BA1}\u{67E5}-\u{5C0F}\u{7EA2}");
    a2.auth_state = AuthState::Authenticated;

    let k1 = AccountKey {
      provider_id: ProviderId::muse(),
      uuid: u1.to_string(),
    };
    let k2 = AccountKey {
      provider_id: ProviderId::hark(),
      uuid: u2.to_string(),
    };
    let k_removed = AccountKey {
      provider_id: ProviderId::muse(),
      uuid: u_removed.to_string(),
    };

    let group_id = "grp-prompt-1".to_string();
    let group = GroupChatRecord {
      id: group_id.clone(),
      name: "\u{67B6}\u{6784}\u{8BC4}\u{5BA1}\u{7FA4}".to_string(),
      members: vec![k1.clone(), k2.clone()],
      created_at_ms: 100,
      shared_context: "\u{6838}\u{5FC3}\u{7EA6}\u{675F}：\u{4F4E}\u{5185}\u{5B58}，\u{7981}\u{6B62}\u{5199}\u{6CE8}\u{91CA}".to_string(),
      shared_skills: vec![
        GroupSharedSkill {
          id: "sk1".to_string(),
          name: "\u{7B80}\u{6D01}\u{8F93}\u{51FA}".to_string(),
          description: String::new(),
          content: "\u{53EA}\u{8F93}\u{51FA}\u{7ED3}\u{8BBA}\u{4E0E}\u{98CE}\u{9669}".to_string(),
          enabled: true,
        },
        GroupSharedSkill {
          id: "sk2".to_string(),
          name: "\u{5DF2}\u{7981}\u{7528}".to_string(),
          description: String::new(),
          content: "\u{4E0D}\u{5E94}\u{6CE8}\u{5165}\u{6B64}\u{6761}\u{6280}\u{80FD}".to_string(),
          enabled: false,
        },
      ],
      member_roles: vec![GroupMemberRole {
        member: k2.clone(),
        role: "\u{5BA1}\u{67E5}\u{5E76}\u{53D1}\u{4E0E}\u{8FB9}\u{754C}\u{6761}\u{4EF6}".to_string(),
        cue_agent_uid: None,
        work_note: "\u{4E2A}\u{4EBA}\u{957F}\u{671F}\u{5DE5}\u{4F5C}\u{7B14}\u{8BB0}：\u{4F18}\u{5148}\u{6838}\u{5BF9}\u{9501}\u{987A}\u{5E8F}".to_string(),
        work_note_updated_at_ms: 100,
      }],
      workflow_mode: GroupWorkflowMode::Parallel,
      max_relay_hops: 2,
      commander: None,
      thread_bindings: Vec::new(),
      cross_member_context: true,
      allow_relay_return: true,
      max_revisits_per_member: 3,
      task_cards: Vec::new(),
      relay_templates: Vec::new(),
      automation: Default::default(),
      messages: vec![
        GroupChatMessage {
          id: "msg-old-removed".to_string(),
          role: "assistant".to_string(),
          sender: Some(k_removed),
          sender_name: "\u{79BB}\u{804C}\u{6210}\u{5458}-\u{65E7}\u{540D}".to_string(),
          content: "\u{5386}\u{53F2}\u{4FDD}\u{7559}\u{6B63}\u{6587}\u{5185}\u{5BB9}".to_string(),
          created_at_ms: 90,
          status: GroupReplyStatus::Done,
          targets: Vec::new(),
          error: None,
          stage_label: None,
          hop_depth: 0,
          auto_routed_channel: None,
          media: Vec::new(),
          pending_approval: None,
          remote_id: None,
          note_actions: Vec::new(),
          reply_to_id: None,
          task: None,
        },
        GroupChatMessage {
          id: "msg-u-1".to_string(),
          role: "user".to_string(),
          sender: None,
          sender_name: "\u{6211}".to_string(),
          content: "@\u{67B6}\u{6784}\u{5E08}-\u{5C0F}\u{660E} @\u{4EE3}\u{7801}\u{5BA1}\u{67E5}-\u{5C0F}\u{7EA2} \u{8BF7}\u{8BC4}\u{5BA1}".to_string(),
          created_at_ms: 100,
          status: GroupReplyStatus::Done,
          targets: vec![k1.clone(), k2.clone()],
          error: None,
          stage_label: None,
          hop_depth: 0,
          auto_routed_channel: None,
          media: Vec::new(),
          pending_approval: None,
          remote_id: None,
          note_actions: Vec::new(),
          reply_to_id: None,
          task: None,
        },
        GroupChatMessage {
          id: "msg-a-1".to_string(),
          role: "assistant".to_string(),
          sender: Some(k1.clone()),
          sender_name: "\u{67B6}\u{6784}\u{5E08}-\u{5C0F}\u{660E}".to_string(),
          content: "\u{5EFA}\u{8BAE}\u{4FDD}\u{6301}\u{4E0A}\u{9650} 2 \u{5E76}\u{53D1}\u{4EE5}\u{63A7}\u{5236}\u{5185}\u{5B58}".to_string(),
          created_at_ms: 101,
          status: GroupReplyStatus::Done,
          targets: Vec::new(),
          error: None,
          stage_label: None,
          hop_depth: 0,
          auto_routed_channel: None,
          media: Vec::new(),
          pending_approval: None,
          remote_id: None,
          note_actions: Vec::new(),
          reply_to_id: None,
          task: None,
        },
        GroupChatMessage {
          id: "msg-a-2".to_string(),
          role: "assistant".to_string(),
          sender: Some(k2.clone()),
          sender_name: "\u{4EE3}\u{7801}\u{5BA1}\u{67E5}-\u{5C0F}\u{7EA2}".to_string(),
          content: String::new(),
          created_at_ms: 102,
          status: GroupReplyStatus::Queued,
          targets: Vec::new(),
          error: None,
          stage_label: None,
          hop_depth: 0,
          auto_routed_channel: None,
          media: Vec::new(),
          pending_approval: None,
          remote_id: None,
          note_actions: Vec::new(),
          reply_to_id: None,
          task: None,
        },
      ],
    };

    let initial = AccountsStoreFile {
      version: crate::storage::STORE_VERSION,
      accounts: vec![a1, a2],
      last_committed: None,
      pending_cleanup: Vec::new(),
      group_chats: vec![group],
      external_agents: Vec::new(),
      cue_direct_chats: Vec::new(),
      proxy_pools: Vec::new(),
      custom_providers: Vec::new(),
      prompt_templates: Vec::new(),
      notes: Vec::new(),
      cloud_account: crate::storage::CloudAccountSession::default(),
      settings: AppSettings::default(),
    };
    save_store_atomic(&store_path, &initial).unwrap();

    let mgr = SessionManager::new(temp_dir.clone());

    let (_, _, p1, fp1, delivered_ids) = mgr
      .build_turn_prompt_for_member(
        &group_id,
        &k2,
        11,
        "msg-a-2",
        "msg-u-1",
        "@\u{67B6}\u{6784}\u{5E08}-\u{5C0F}\u{660E} @\u{4EE3}\u{7801}\u{5BA1}\u{67E5}-\u{5C0F}\u{7EA2} \u{8BF7}\u{8BC4}\u{5BA1}",
        None,
        0,
      )
      .await
      .unwrap();
    assert!(p1.contains("\u{8BF7}\u{4FA7}\u{91CD}\u{4ECE}「\u{5BA1}\u{67E5}\u{5E76}\u{53D1}\u{4E0E}\u{8FB9}\u{754C}\u{6761}\u{4EF6}」\u{89C6}\u{89D2}\u{56DE}\u{7B54}。"));
    assert!(p1.contains("\u{53C2}\u{8003}\u{80CC}\u{666F}：\n\u{6838}\u{5FC3}\u{7EA6}\u{675F}：\u{4F4E}\u{5185}\u{5B58}，\u{7981}\u{6B62}\u{5199}\u{6CE8}\u{91CA}"));
    assert!(p1.contains("\u{56DE}\u{7B54}\u{8981}\u{6C42}：\n- 《\u{7B80}\u{6D01}\u{8F93}\u{51FA}》：\u{53EA}\u{8F93}\u{51FA}\u{7ED3}\u{8BBA}\u{4E0E}\u{98CE}\u{9669}"));
    assert!(!p1.contains("\u{4E0D}\u{5E94}\u{6CE8}\u{5165}\u{6B64}\u{6761}\u{6280}\u{80FD}"));
    assert!(!p1.contains("[\u{4E0A}\u{6587}\u{7EAA}\u{8981}]"));
    assert!(p1.contains("\u{95EE}\u{9898}：\n\u{8BF7}\u{8BC4}\u{5BA1}"));
    assert!(!p1.contains("@\u{67B6}\u{6784}\u{5E08}-\u{5C0F}\u{660E}"));
    assert!(!p1.contains("\u{534F}\u{540C}"));
    assert!(!p1.contains("\u{5206}\u{5DE5}"));

    let email_members = vec![
      (k1.clone(), "alice@example.com".to_string()),
      (k2.clone(), "bob@example.com".to_string()),
    ];
    let stripped = SessionManager::strip_routing_mentions(
      "@alice@example.com @bob@example.com \u{5E2E}\u{6211}\u{5206}\u{6790}\u{4E00}\u{4E0B}\u{5E02}\u{9762}\u{4E0A}\u{6709}\u{54EA}\u{4E9B}\u{6E20}\u{9053}\u{53EF}\u{4EE5}\u{514D}\u{8D39}\u{8BD5}\u{7528}\u{8BE5}\u{6A21}\u{578B}",
      &email_members,
    );
    assert_eq!(stripped, "\u{5E2E}\u{6211}\u{5206}\u{6790}\u{4E00}\u{4E0B}\u{5E02}\u{9762}\u{4E0A}\u{6709}\u{54EA}\u{4E9B}\u{6E20}\u{9053}\u{53EF}\u{4EE5}\u{514D}\u{8D39}\u{8BD5}\u{7528}\u{8BE5}\u{6A21}\u{578B}");
    assert_eq!(SessionManager::sanitize_history_assistant_text("\u{4ECD}\u{5728}\u{53D1}\u{9001}\u{4E2D}\n\u{7A7A}\u{95F2}\u{4E2D}"), None);
    assert_eq!(
      SessionManager::sanitize_history_assistant_text("\u{6211}\u{4E0D}\u{548C}\u{5176}\u{4ED6}\u{8D26}\u{53F7}\u{7684}\u{52A9}\u{624B}\u{4E00}\u{8D77}\u{534F}\u{4F5C}\u{5206}\u{5DE5}，\u{4F46}\u{76F4}\u{63A5}\u{627E}\u{6211}\u{80FD}\u{67E5}\u{8D44}\u{6599}"),
      Some("\u{76F4}\u{63A5}\u{627E}\u{6211}\u{80FD}\u{67E5}\u{8D44}\u{6599}".to_string())
    );

    {
      let mut locked = mgr.inner.lock().await;
      locked
        .group_context_synced
        .insert((group_id.clone(), k2.clone()), (11, fp1));
      locked
        .group_member_context_ids
        .insert((group_id.clone(), k2.clone()), delivered_ids.into_iter().collect());
    }
    let (_, _, p2, fp2, _) = mgr
      .build_turn_prompt_for_member(&group_id, &k2, 11, "msg-a-2", "msg-u-1", "\u{7EE7}\u{7EED}\u{786E}\u{8BA4}", None, 0)
      .await
      .unwrap();
    assert_eq!(fp1, fp2);
    assert_eq!(p2, "\u{7EE7}\u{7EED}\u{786E}\u{8BA4}");

    let (_, _, p3, _, _) = mgr
      .build_turn_prompt_for_member(&group_id, &k2, 22, "msg-a-2", "msg-u-1", "\u{91CD}\u{8FDE}\u{540E}\u{7EE7}\u{7EED}", None, 0)
      .await
      .unwrap();
    assert!(p3.contains("\u{53C2}\u{8003}\u{80CC}\u{666F}：\n\u{6838}\u{5FC3}\u{7EA6}\u{675F}：\u{4F4E}\u{5185}\u{5B58}，\u{7981}\u{6B62}\u{5199}\u{6CE8}\u{91CA}"));

    let new_skill = vec![GroupSharedSkill {
      id: "sk1".to_string(),
      name: "\u{7B80}\u{6D01}\u{8F93}\u{51FA}".to_string(),
      description: String::new(),
      content: "\u{53EA}\u{8F93}\u{51FA}\u{7ED3}\u{8BBA}\u{4E0E}\u{98CE}\u{9669}".to_string(),
      enabled: true,
    }];
    let new_roles = vec![GroupMemberRole {
      member: k2.clone(),
      role: "\u{5BA1}\u{67E5}\u{5E76}\u{53D1}\u{4E0E}\u{8FB9}\u{754C}\u{6761}\u{4EF6}".to_string(),
      cue_agent_uid: None,
      work_note: String::new(),
      work_note_updated_at_ms: 0,
    }];
    mgr
      .update_group_knowledge(
        group_id.clone(),
        "\u{65B0}\u{4E0A}\u{4E0B}\u{6587}：\u{5DF2}\u{901A}\u{8FC7}\u{538B}\u{529B}\u{6D4B}\u{8BD5}".to_string(),
        new_skill,
        new_roles,
      )
      .await
      .unwrap();
    let (_, _, p4, _, _) = mgr
      .build_turn_prompt_for_member(&group_id, &k2, 11, "msg-a-2", "msg-u-1", "\u{68C0}\u{67E5}\u{65B0}\u{4E0A}\u{4E0B}\u{6587}", None, 0)
      .await
      .unwrap();
    assert!(p4.contains("\u{53C2}\u{8003}\u{80CC}\u{666F}：\n\u{65B0}\u{4E0A}\u{4E0B}\u{6587}：\u{5DF2}\u{901A}\u{8FC7}\u{538B}\u{529B}\u{6D4B}\u{8BD5}"));

    {
      let mut locked = mgr.inner.lock().await;
      locked.store.accounts[0].alias = "\u{8D44}\u{6DF1}\u{67B6}\u{6784}-\u{5927}\u{660E}".to_string();
    }
    let (_, _, p5, _, _) = mgr
      .build_turn_prompt_for_member(
        &group_id,
        &k2,
        11,
        "msg-a-2",
        "msg-u-1",
        "\u{590D}\u{6838}\u{5907}\u{6CE8}\u{540C}\u{6B65}",
        Some("\u{8BF7}\u{505A}\u{4EA4}\u{53C9}\u{8BC4}\u{5BA1}"),
        0,
      )
      .await
      .unwrap();
    assert!(p5.contains("[\u{9636}\u{6BB5}\u{8981}\u{6C42}]\n\u{8BF7}\u{505A}\u{4EA4}\u{53C9}\u{8BC4}\u{5BA1}"));
    assert!(p5.contains("[\u{80CC}\u{666F}\u{8D44}\u{6599}]\n\u{65B0}\u{4E0A}\u{4E0B}\u{6587}：\u{5DF2}\u{901A}\u{8FC7}\u{538B}\u{529B}\u{6D4B}\u{8BD5}"));
    assert!(p5.contains("- \u{8D44}\u{6DF1}\u{67B6}\u{6784}-\u{5927}\u{660E}: \u{5EFA}\u{8BAE}\u{4FDD}\u{6301}\u{4E0A}\u{9650} 2 \u{5E76}\u{53D1}\u{4EE5}\u{63A7}\u{5236}\u{5185}\u{5B58}"));
    assert!(p5.contains("- \u{79BB}\u{804C}\u{6210}\u{5458}-\u{65E7}\u{540D}: \u{5386}\u{53F2}\u{4FDD}\u{7559}\u{6B63}\u{6587}\u{5185}\u{5BB9}"));

    let (_, _, p5_muse, _, _) = mgr
      .build_turn_prompt_for_member(
        &group_id,
        &k1,
        11,
        "msg-a-2",
        "msg-u-1",
        "\u{590D}\u{6838}\u{5907}\u{6CE8}\u{540C}\u{6B65}",
        Some("\u{8BF7}\u{505A}\u{4EA4}\u{53C9}\u{8BC4}\u{5BA1}"),
        0,
      )
      .await
      .unwrap();
    assert!(p5_muse.contains("- \u{8D44}\u{6DF1}\u{67B6}\u{6784}-\u{5927}\u{660E}: \u{5EFA}\u{8BAE}\u{4FDD}\u{6301}\u{4E0A}\u{9650} 2 \u{5E76}\u{53D1}\u{4EE5}\u{63A7}\u{5236}\u{5185}\u{5B58}"));
    assert!(p5_muse.contains("- \u{79BB}\u{804C}\u{6210}\u{5458}-\u{65E7}\u{540D}: \u{5386}\u{53F2}\u{4FDD}\u{7559}\u{6B63}\u{6587}\u{5185}\u{5BB9}"));

    let _ = std::fs::remove_dir_all(&temp_dir);
  }

  #[cfg(desktop)]
  #[tokio::test]
  async fn hybrid_external_agents_a2a_anti_loop_and_thread_bindings() {
    let temp_dir = std::env::temp_dir().join(format!("maam-hybrid-group-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let mgr = SessionManager::new(temp_dir.clone());

    let api_snap = mgr
      .upsert_external_agent(
        None,
        ExternalAgentKind::OpenaiApi,
        "DeepSeek-API".to_string(),
        "https://api.deepseek.com/v1".to_string(),
        "sk-demo".to_string(),
        "deepseek-chat".to_string(),
        String::new(),
        vec![],
        None,
        Some("deepseek".to_string()),
        Some(false),
        Some(false),
      )
      .await
      .expect("create api agent");
    assert_eq!(api_snap.external_agents.len(), 1);
    let api_key = api_snap.external_agents[0].account_key();

    let cli_snap = mgr
      .upsert_external_agent(
        None,
        ExternalAgentKind::LocalCli,
        "ClaudeCLI".to_string(),
        String::new(),
        String::new(),
        String::new(),
        "claude".to_string(),
        vec!["-p".to_string()],
        None,
        None,
        None,
        None,
      )
      .await
      .expect("create cli agent");
    assert_eq!(cli_snap.external_agents.len(), 2);
    let cli_key = cli_snap.external_agents[1].account_key();

    let k3 = AccountKey {
      provider_id: ProviderId::muse(),
      uuid: "00000000-0000-4000-8000-000000000333".to_string(),
    };
    let members = vec![
      (api_key.clone(), "DeepSeek-API".to_string()),
      (cli_key.clone(), "ClaudeCLI".to_string()),
      (k3.clone(), "Muse-C".to_string()),
    ];
    let picked = SessionManager::select_a2a_relay_targets(
      "\u{6211}\u{5148}\u{7ED9}\u{51FA}\u{521D}\u{7A3F}，\u{8BF7} @DeepSeek-API \u{81EA}\u{67E5}\u{65E0}\u{610F}\u{4E49}，\u{8BF7} @ClaudeCLI \u{590D}\u{6838}，\u{4E5F}\u{53EF}\u{95EE} @Muse-C",
      &api_key,
      &members,
      &[api_key.clone()],
      2,
      false,
      3,
    );
    assert_eq!(picked, vec![cli_key.clone(), k3.clone()]);

    let visited_blocked = SessionManager::select_a2a_relay_targets(
      "\u{518D}\u{4EA4}\u{56DE} @DeepSeek-API \u{6216} @ClaudeCLI",
      &k3,
      &members,
      &[api_key.clone(), cli_key.clone(), k3.clone()],
      2,
      false,
      3,
    );
    assert!(visited_blocked.is_empty());

    let visited_returned = SessionManager::select_a2a_relay_targets(
      "\u{9000}\u{56DE}\u{7ED9} @DeepSeek-API \u{4FEE}\u{6539}",
      &k3,
      &members,
      &[api_key.clone(), cli_key.clone(), k3.clone()],
      2,
      true,
      2,
    );
    assert_eq!(visited_returned, vec![api_key.clone()]);

    let return_capped = SessionManager::select_a2a_relay_targets(
      "\u{518D}\u{6B21}\u{9000}\u{56DE} @DeepSeek-API",
      &k3,
      &members,
      &[api_key.clone(), api_key.clone(), cli_key.clone(), k3.clone()],
      2,
      true,
      2,
    );
    assert!(return_capped.is_empty());

    let mut acc = make_test_account(ProviderId::muse(), &k3.uuid, "Muse-C");
    acc.auth_state = AuthState::Authenticated;
    {
      let mut locked = mgr.inner.lock().await;
      locked.store.accounts.push(acc);
      locked.store.group_chats.push(GroupChatRecord {
        id: "g-hybrid-1".to_string(),
        name: "\u{6DF7}\u{5408}\u{7FA4}".to_string(),
        members: vec![api_key.clone(), cli_key.clone(), k3.clone()],
        created_at_ms: 1,
        messages: vec![],
        shared_context: "\u{80CC}\u{666F}\u{7EA6}\u{675F}：\u{4F4E}\u{529F}\u{8017}".to_string(),
        shared_skills: vec![],
        member_roles: vec![],
        workflow_mode: GroupWorkflowMode::A2aRelay,
        max_relay_hops: 2,
        commander: None,
        thread_bindings: vec![GroupThreadBinding {
          member: k3.clone(),
          thread_url: "https://muse.ai/c/bound-1".to_string(),
          updated_at_ms: 1,
        }],
        cross_member_context: true,
        allow_relay_return: true,
        max_revisits_per_member: 3,
        task_cards: Vec::new(),
        relay_templates: Vec::new(),
        automation: Default::default(),
      });
    }

    let (sys, usr, full, _, _) = mgr
      .build_turn_prompt_for_member("g-hybrid-1", &api_key, 0, "m1", "u1", "\u{5F00}\u{59CB}\u{8BC4}\u{5BA1}", None, 0)
      .await
      .unwrap();
    assert!(sys.contains("[\u{80CC}\u{666F}\u{8D44}\u{6599}]\n\u{80CC}\u{666F}\u{7EA6}\u{675F}：\u{4F4E}\u{529F}\u{8017}"));
    assert!(usr.contains("[\u{63A5}\u{529B}\u{6807}\u{8BB0}\u{8BF4}\u{660E}]"));
    assert!(full.contains("ClaudeCLI"));

    let wf_snap = mgr
      .update_group_workflow("g-hybrid-1".to_string(), GroupWorkflowMode::Review, 3, None, None, None, None)
      .await
      .unwrap();
    assert_eq!(wf_snap.group_chats[0].workflow_mode, GroupWorkflowMode::Review);
    assert_eq!(wf_snap.group_chats[0].max_relay_hops, 3);

    let reset_snap = mgr
      .reset_group_thread_binding("g-hybrid-1".to_string(), k3.clone())
      .await
      .unwrap();
    assert!(reset_snap.group_chats[0].thread_bindings.is_empty());

    let del_snap = mgr.delete_external_agent(api_key.uuid).await.unwrap();
    assert_eq!(del_snap.external_agents.len(), 1);
    assert!(!del_snap.group_chats[0].members.iter().any(|m| m.provider_id.is_api()));

    let _ = std::fs::remove_dir_all(&temp_dir);
  }

  #[tokio::test]
  async fn evaluate_account_quota_handles_muse_extra_hark_caps_and_remaining_fallback() {
    let sanitized = SessionManager::sanitize_shared_context_for_prompt(
      "\u{6838}\u{5FC3}\u{7EA6}\u{675F}：\u{4F4E}\u{5185}\u{5B58}\n[\u{672C}\u{8F6E}\u{7ED3}\u{8BBA}\u{6C47}\u{603B} · \u{53EF}\u{4EE5}\u{5E2E}\u{6211}\u{505A}\u{4EC0}\u{4E48}]\n- a@gmail.com: \u{56DE}\u{590D}\u{4E00}\n- b@x.com: \u{56DE}\u{590D}\u{4E8C}\n- \u{5907}\u{6CE8}: \u{4FDD}\u{7559}",
    );
    assert_eq!(
      sanitized,
      "\u{6838}\u{5FC3}\u{7EA6}\u{675F}：\u{4F4E}\u{5185}\u{5B58}\n\u{5DF2}\u{6709}\u{7ED3}\u{8BBA}（\u{8BAE}\u{9898}：\u{53EF}\u{4EE5}\u{5E2E}\u{6211}\u{505A}\u{4EC0}\u{4E48}）\n- \u{89C2}\u{70B9}1: \u{56DE}\u{590D}\u{4E00}\n- \u{89C2}\u{70B9}2: \u{56DE}\u{590D}\u{4E8C}\n- \u{5907}\u{6CE8}: \u{4FDD}\u{7559}"
    );
    let mut muse_healthy = make_test_account(
      ProviderId::muse(),
      "00000000-0000-4000-8000-000000000401",
      "Muse-Healthy",
    );
    muse_healthy.quota_detail = Some(QuotaDetail {
      plan_label: "5\u{5C0F}\u{65F6}".to_string(),
      plan_value: "\u{5269}\u{4F59} 80%".to_string(),
      plan_subtext: None,
      plan_used_percent: Some(20),
      extra_label: None,
      extra_value: None,
      extra_subtext: None,
      extra_used_percent: None,
    });
    let eval_healthy = evaluate_account_quota(&muse_healthy);
    assert!(!eval_healthy.depleted);
    assert!(eval_healthy.sticky_ok);
    assert_eq!(eval_healthy.tier, 0);
    assert_eq!(eval_healthy.effective_used_pct, 20);

    let mut muse_using_extra = make_test_account(
      ProviderId::muse(),
      "00000000-0000-4000-8000-000000000402",
      "Muse-Extra",
    );
    muse_using_extra.quota_detail = Some(QuotaDetail {
      plan_label: "5\u{5C0F}\u{65F6}".to_string(),
      plan_value: "\u{7528}\u{5C3D}".to_string(),
      plan_subtext: None,
      plan_used_percent: Some(100),
      extra_label: Some("\u{989D}\u{5916}".to_string()),
      extra_value: Some("\u{5269}\u{4F59} 70%".to_string()),
      extra_subtext: None,
      extra_used_percent: Some(30),
    });
    let eval_extra = evaluate_account_quota(&muse_using_extra);
    assert!(!eval_extra.depleted);
    assert_eq!(eval_extra.tier, 1);
    assert_eq!(eval_extra.effective_used_pct, 30);

    let mut hark_monthly_full = make_test_account(
      ProviderId::hark(),
      "00000000-0000-4000-8000-000000000403",
      "Hark-MonthFull",
    );
    hark_monthly_full.quota_detail = Some(QuotaDetail {
      plan_label: "\u{6BCF}\u{65E5}".to_string(),
      plan_value: "\u{5269}\u{4F59} 90%".to_string(),
      plan_subtext: None,
      plan_used_percent: Some(10),
      extra_label: Some("\u{6708}\u{4E0A}\u{9650}".to_string()),
      extra_value: Some("\u{5DF2}\u{6EE1}".to_string()),
      extra_subtext: None,
      extra_used_percent: Some(100),
    });
    let eval_hark = evaluate_account_quota(&hark_monthly_full);
    assert!(eval_hark.depleted);
    assert!(!eval_hark.sticky_ok);

    let mut rem_fallback = make_test_account(
      ProviderId::muse(),
      "00000000-0000-4000-8000-000000000404",
      "Muse-RemFallback",
    );
    rem_fallback.quota_percent = Some(10);
    let eval_rem = evaluate_account_quota(&rem_fallback);
    assert!(!eval_rem.depleted);
    assert!(!eval_rem.sticky_ok);
    assert_eq!(eval_rem.effective_used_pct, 90);
    assert_eq!(eval_rem.tier, 1);
  }

  #[tokio::test]
  async fn auto_channel_routing_sticky_quota_switch_cooldown_and_failover() {
    let temp_dir = std::env::temp_dir().join(format!("maam-auto-route-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let mgr = SessionManager::new(temp_dir.clone());

    let k1 = AccountKey {
      provider_id: ProviderId::muse(),
      uuid: "00000000-0000-4000-8000-000000000501".to_string(),
    };
    let k2 = AccountKey {
      provider_id: ProviderId::muse(),
      uuid: "00000000-0000-4000-8000-000000000502".to_string(),
    };
    let k3 = AccountKey {
      provider_id: ProviderId::muse(),
      uuid: "00000000-0000-4000-8000-000000000503".to_string(),
    };

    let mut a1 = make_test_account(ProviderId::muse(), &k1.uuid, "Muse-1");
    a1.auth_state = AuthState::Authenticated;
    a1.quota_percent = Some(60); // 40% used
    let mut a2 = make_test_account(ProviderId::muse(), &k2.uuid, "Muse-2");
    a2.auth_state = AuthState::Authenticated;
    a2.quota_percent = Some(90); // 10% used (highest remaining)
    let mut a3 = make_test_account(ProviderId::muse(), &k3.uuid, "Muse-3");
    a3.auth_state = AuthState::Authenticated;
    a3.quota_percent = Some(0); // depleted

    let mut locked = mgr.inner.lock().await;
    locked.store.accounts = vec![a1, a2, a3];
    locked.store.group_chats.push(GroupChatRecord {
      id: "g-auto-1".to_string(),
      name: "\u{81EA}\u{52A8}\u{8F6E}\u{6362}\u{7FA4}".to_string(),
      members: vec![k1.clone(), k2.clone(), k3.clone()],
      created_at_ms: 1,
      messages: Vec::new(),
      shared_context: String::new(),
      shared_skills: Vec::new(),
      member_roles: Vec::new(),
      workflow_mode: GroupWorkflowMode::Parallel,
      max_relay_hops: 2,
      commander: None,
      thread_bindings: Vec::new(),
      cross_member_context: true,
      allow_relay_return: true,
      max_revisits_per_member: 3,
      task_cards: Vec::new(),
      relay_templates: Vec::new(),
      automation: Default::default(),
    });
    let eligible = SessionManager::collect_group_eligible_members_locked(&locked, 0);

    // unit test
    let (picked1, _) = SessionManager::select_auto_channel_account_locked(
      &locked,
      "g-auto-1",
      &ProviderId::muse(),
      &eligible,
      &[],
      1_000,
    )
    .unwrap();
    assert_eq!(picked1, k2);

    // unit test
    locked
      .group_channel_last_account
      .insert(("g-auto-1".to_string(), ProviderId::muse()), k2.clone());
    locked.store.accounts[1].quota_percent = Some(30); // 70% used
    let (picked_sticky, _) = SessionManager::select_auto_channel_account_locked(
      &locked,
      "g-auto-1",
      &ProviderId::muse(),
      &eligible,
      &[],
      2_000,
    )
    .unwrap();
    assert_eq!(picked_sticky, k2);

    // unit test
    locked.store.accounts[1].quota_percent = Some(10); // 90% used
    let (picked_switch, _) = SessionManager::select_auto_channel_account_locked(
      &locked,
      "g-auto-1",
      &ProviderId::muse(),
      &eligible,
      &[],
      3_000,
    )
    .unwrap();
    assert_eq!(picked_switch, k1);

    // unit test
    locked
      .account_cooldown_until_ms
      .insert(k1.clone(), 50_000);
    let (picked_cooldown_avoid, _) = SessionManager::select_auto_channel_account_locked(
      &locked,
      "g-auto-1",
      &ProviderId::muse(),
      &eligible,
      &[],
      4_000,
    )
    .unwrap();
    assert_eq!(picked_cooldown_avoid, k2);

    // unit test
    let err = SessionManager::select_auto_channel_account_locked(
      &locked,
      "g-auto-1",
      &ProviderId::muse(),
      &eligible,
      &[k1, k2],
      5_000,
    )
    .unwrap_err();
    assert!(err.contains("\u{8017}\u{5C3D}") || err.contains("\u{5F85}\u{6388}\u{6743}"));

    drop(locked);
    let _ = std::fs::remove_dir_all(&temp_dir);
  }

  #[tokio::test]
  async fn resolve_group_dispatch_targets_enforces_same_channel_mutual_exclusion() {
    let temp_dir = std::env::temp_dir().join(format!("maam-auto-mutex-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let mgr = SessionManager::new(temp_dir.clone());

    let m1 = AccountKey {
      provider_id: ProviderId::muse(),
      uuid: "00000000-0000-4000-8000-000000000601".to_string(),
    };
    let m2 = AccountKey {
      provider_id: ProviderId::muse(),
      uuid: "00000000-0000-4000-8000-000000000602".to_string(),
    };
    let h1 = AccountKey {
      provider_id: ProviderId::hark(),
      uuid: "00000000-0000-4000-8000-000000000603".to_string(),
    };
    let h2 = AccountKey {
      provider_id: ProviderId::hark(),
      uuid: "00000000-0000-4000-8000-000000000604".to_string(),
    };

    let mut am1 = make_test_account(ProviderId::muse(), &m1.uuid, "Muse1");
    am1.auth_state = AuthState::Authenticated;
    am1.quota_percent = Some(50);
    let mut am2 = make_test_account(ProviderId::muse(), &m2.uuid, "Muse2");
    am2.auth_state = AuthState::Authenticated;
    am2.quota_percent = Some(90);
    let mut ah1 = make_test_account(ProviderId::hark(), &h1.uuid, "Hark1");
    ah1.auth_state = AuthState::Authenticated;
    ah1.quota_percent = Some(20);
    let mut ah2 = make_test_account(ProviderId::hark(), &h2.uuid, "Hark2");
    ah2.auth_state = AuthState::Authenticated;
    ah2.quota_percent = Some(80);

    let mut locked = mgr.inner.lock().await;
    locked.store.accounts = vec![am1, am2, ah1, ah2];
    locked.store.group_chats.push(GroupChatRecord {
      id: "g-mutex-1".to_string(),
      name: "\u{4E92}\u{65A5}\u{6D4B}\u{8BD5}\u{7FA4}".to_string(),
      members: vec![m1.clone(), m2.clone(), h1.clone(), h2.clone()],
      created_at_ms: 1,
      messages: Vec::new(),
      shared_context: String::new(),
      shared_skills: Vec::new(),
      member_roles: Vec::new(),
      workflow_mode: GroupWorkflowMode::Parallel,
      max_relay_hops: 2,
      commander: None,
      thread_bindings: Vec::new(),
      cross_member_context: true,
      allow_relay_return: true,
      max_revisits_per_member: 3,
      task_cards: Vec::new(),
      relay_templates: Vec::new(),
      automation: Default::default(),
    });
    let eligible = SessionManager::collect_group_eligible_members_locked(&locked, 0);

    // unit test
    // unit test
    let routed = SessionManager::resolve_group_dispatch_targets_locked(
      &mut locked,
      "g-mutex-1",
      "@Muse1 \u{8BF7}\u{770B}\u{4E0B}",
      &eligible,
      Some(vec![m2.clone()]),
      Some(vec!["muse".to_string(), "hark".to_string()]),
      10_000,
    )
    .unwrap();
    assert_eq!(routed.len(), 2);
    assert_eq!(routed[0].0, m1);
    assert_eq!(routed[0].2, None);
    assert_eq!(routed[1].0, h2);
    assert_eq!(routed[1].2, Some(ProviderId::hark()));

    // unit test
    let routed_chip = SessionManager::resolve_group_dispatch_targets_locked(
      &mut locked,
      "g-mutex-1",
      "\u{5BF9}\u{6BD4}\u{8FD9}\u{4E24}\u{79CD}\u{5B9E}\u{73B0}",
      &eligible,
      Some(vec![m1.clone()]),
      Some(vec!["muse".to_string(), "hark".to_string()]),
      11_000,
    )
    .unwrap();
    assert_eq!(routed_chip.len(), 2);
    assert_eq!(routed_chip[0].0, m1);
    assert_eq!(routed_chip[0].2, None);
    assert_eq!(routed_chip[1].0, h2);
    assert_eq!(routed_chip[1].2, Some(ProviderId::hark()));

    drop(locked);
    let _ = std::fs::remove_dir_all(&temp_dir);
  }

  #[test]
  fn clean_reply_text_and_hark_prompt_adaptation() {
    assert_eq!(
      SessionManager::clean_extracted_reply_text("Gemini \u{8BF4}\n\u{6536}\u{5230}！\u{4F60}\u{597D}，\u{6709}\u{4EC0}\u{4E48}\u{6211}\u{53EF}\u{4EE5}\u{5E2E}\u{4F60}\u{7684}\u{5417}？"),
      "\u{6536}\u{5230}！\u{4F60}\u{597D}，\u{6709}\u{4EC0}\u{4E48}\u{6211}\u{53EF}\u{4EE5}\u{5E2E}\u{4F60}\u{7684}\u{5417}？"
    );
    assert_eq!(
      SessionManager::clean_extracted_reply_text("Gemini said: Hello there"),
      "Hello there"
    );
    assert_eq!(
      SessionManager::clean_extracted_reply_text("Gemini \u{8BF4}"),
      ""
    );
    assert_eq!(
      SessionManager::clean_extracted_reply_text("Gemini \u{8BF4}\u{7684}\u{662F}\u{5BF9}\u{7684}，\u{786E}\u{5B9E}\u{5982}\u{6B64}。"),
      "Gemini \u{8BF4}\u{7684}\u{662F}\u{5BF9}\u{7684}，\u{786E}\u{5B9E}\u{5982}\u{6B64}。"
    );

    assert_eq!(
      SessionManager::adapt_question_for_hark("\u{5404}\u{4F4D}\u{597D}，\u{6536}\u{5230}\u{8BF7}\u{56DE}\u{590D}"),
      "\u{4F60}\u{597D}，\u{6536}\u{5230}\u{8BF7}\u{56DE}\u{590D}"
    );
    assert_eq!(
      SessionManager::adapt_question_for_hark("\u{5927}\u{5BB6}\u{89C9}\u{5F97}\u{8FD9}\u{4E2A}\u{65B9}\u{6848}\u{600E}\u{4E48}\u{6837}"),
      "\u{4F60}\u{89C9}\u{5F97}\u{8FD9}\u{4E2A}\u{65B9}\u{6848}\u{600E}\u{4E48}\u{6837}"
    );
    assert_eq!(
      SessionManager::adapt_question_for_hark("\u{5927}\u{90E8}\u{5206}\u{60C5}\u{51B5}\u{4E0D}\u{53D7}\u{5F71}\u{54CD}"),
      "\u{5927}\u{90E8}\u{5206}\u{60C5}\u{51B5}\u{4E0D}\u{53D7}\u{5F71}\u{54CD}"
    );

    let hark_ctx = SessionManager::sanitize_shared_context_for_hark(
      "[\u{672C}\u{8F6E}\u{7ED3}\u{8BBA}\u{6C47}\u{603B} · API\u{65B9}\u{6848}]\n- a@gmail.com: \u{4F7F}\u{7528} REST\n- \u{7EA6}\u{675F}: \u{4F4E}\u{5185}\u{5B58}",
    );
    assert!(hark_ctx.contains("\u{80CC}\u{666F}\u{8981}\u{70B9}（API\u{65B9}\u{6848}）："));
    assert!(hark_ctx.contains("- \u{4F7F}\u{7528} REST"));
    assert!(!hark_ctx.contains("\u{89C2}\u{70B9}1"));
  }

  #[tokio::test]
  async fn page_error_state_tracks_excludes_group_members_and_clears_on_recovery_or_logout() {
    let temp_dir = std::env::temp_dir().join(format!("maam-page-err-test-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let store_path = temp_dir.join("accounts.json");

    let mut a1 = make_test_account(
      ProviderId::muse(),
      "00000000-0000-4000-8000-000000000901",
      "Muse-Err",
    );
    a1.auth_state = AuthState::Authenticated;
    let mut a2 = make_test_account(
      ProviderId::muse(),
      "00000000-0000-4000-8000-000000000902",
      "Muse-Ok",
    );
    a2.auth_state = AuthState::Authenticated;

    let k1 = AccountKey {
      provider_id: a1.provider_id.clone(),
      uuid: a1.uuid.clone(),
    };
    let k2 = AccountKey {
      provider_id: a2.provider_id.clone(),
      uuid: a2.uuid.clone(),
    };

    let initial = AccountsStoreFile {
      version: crate::storage::STORE_VERSION,
      accounts: vec![a1, a2],
      last_committed: None,
      pending_cleanup: Vec::new(),
      group_chats: vec![GroupChatRecord {
        id: "g-err-1".to_string(),
        name: "\u{5F02}\u{5E38}\u{72B6}\u{6001}\u{6D4B}\u{8BD5}\u{7FA4}".to_string(),
        members: vec![k1.clone(), k2.clone()],
        created_at_ms: 1,
        messages: vec![],
        shared_context: String::new(),
        shared_skills: vec![],
        member_roles: vec![],
        workflow_mode: GroupWorkflowMode::Parallel,
        max_relay_hops: 2,
        commander: None,
        thread_bindings: vec![],
        cross_member_context: true,
        allow_relay_return: true,
        max_revisits_per_member: 3,
        task_cards: Vec::new(),
        relay_templates: Vec::new(),
        automation: Default::default(),
      }],
      external_agents: Vec::new(),
      cue_direct_chats: Vec::new(),
      proxy_pools: Vec::new(),
      custom_providers: Vec::new(),
      prompt_templates: Vec::new(),
      notes: Vec::new(),
      cloud_account: crate::storage::CloudAccountSession::default(),
      settings: AppSettings::default(),
    };
    save_store_atomic(&store_path, &initial).unwrap();

    let mgr = SessionManager::new(temp_dir.clone());
    let vid = 42u64;
    let mut locked = mgr.inner.lock().await;
    #[cfg(desktop)]
    locked.warm_pool.insert(
      k1.clone(),
      WarmDesktopEntry {
        account_key: k1.clone(),
        view_instance_id: vid,
        webview_label: "wv-err-test".to_string(),
        popup_label: None,
        paint_ready: true,
        readiness: tokio::sync::watch::channel(Ok(true)).0,
        staged_painted: true,
        navigation_reached: true,
        load_gen: Arc::new(AtomicU64::new(1)),
        last_url: None,
        captured_identity_hint: None,
        watcher_running: false,
        probe_notify: Arc::new(tokio::sync::Notify::new()),
        last_used_ms: 1,
        proxy_timeout_deadline_ms: 0,
        alive_flag: Arc::new(AtomicBool::new(true)),
        suspended: Arc::new(AtomicBool::new(false)),
      },
    );
    #[cfg(not(desktop))]
    {
      locked.active_slot = Some(ActiveSessionSlot {
        account_key: k1.clone(),
        view_instance_id: vid,
        switch_seq: 1,
        committed: true,
      });
    }

    let snap_err = SessionManager::apply_page_error_state_locked(
      &mut locked,
      k1.clone(),
      vid,
      "\u{9875}\u{9762}\u{51FA}\u{9519}，\u{8BF7}\u{68C0}\u{67E5}\u{4EE3}\u{7406}\u{6216}\u{6E05}\u{7406}\u{91CD}\u{767B}",
    )
    .expect("should emit snapshot on page error");
    assert_eq!(snap_err.account_errors.len(), 1);
    assert_eq!(snap_err.account_errors[0].uuid, k1.uuid);
    assert_eq!(
      snap_err.account_errors[0].message,
      "\u{9875}\u{9762}\u{51FA}\u{9519}，\u{8BF7}\u{68C0}\u{67E5}\u{4EE3}\u{7406}\u{6216}\u{6E05}\u{7406}\u{91CD}\u{767B}"
    );

    let eligible = SessionManager::collect_group_eligible_members_locked(&locked, 0);
    assert_eq!(eligible, vec![(k2.clone(), "Muse-Ok".to_string())]);

    let (snap_recovered, became_auth, _, _, _) = SessionManager::apply_detected_metadata_locked(
      &mut locked,
      &k1,
      vid,
      None,
      None,
      None,
      None,
      None,
      None,
    );
    assert!(!became_auth);
    let snap_recovered = snap_recovered.expect("should emit snapshot when clearing page error");
    assert!(snap_recovered.account_errors.is_empty());
    assert_eq!(
      SessionManager::collect_group_eligible_members_locked(&locked, 0).len(),
      2
    );

    SessionManager::apply_page_error_state_locked(
      &mut locked,
      k1.clone(),
      vid,
      "\u{767B}\u{5F55}\u{6001}\u{5F02}\u{5E38}，\u{8BF7}\u{9000}\u{51FA}\u{6216}\u{6E05}\u{7406}\u{91CD}\u{767B}",
    )
    .expect("re-insert page error");
    let snap_logged_out = SessionManager::apply_logged_out_state_locked(&mut locked, &k1, vid)
      .expect("should emit snapshot when transitioning to logged_out");
    assert!(snap_logged_out.account_errors.is_empty());
    assert_eq!(
      snap_logged_out
        .accounts
        .iter()
        .find(|a| a.uuid == k1.uuid)
        .unwrap()
        .auth_state,
      AuthState::LoggedOut
    );

    let _ = SessionManager::apply_page_error_state_locked(
      &mut locked,
      k1.clone(),
      vid,
      "\u{4E8C}\u{6B21}\u{5F02}\u{5E38}",
    )
    .expect("insert page error while already logged out");
    let snap_still_logged_out =
      SessionManager::apply_logged_out_state_locked(&mut locked, &k1, vid)
        .expect("clearing error on already logged_out account must still emit snapshot");
    assert!(snap_still_logged_out.account_errors.is_empty());

    drop(locked);
    let _ = std::fs::remove_dir_all(&temp_dir);
  }

  #[tokio::test]
  async fn soft_identity_upgrades_to_strong_email_and_reverts_placeholder_on_logout() {
    let temp_dir = std::env::temp_dir().join(format!("maam-soft-id-test-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let store_path = temp_dir.join("accounts.json");

    let mut acc = make_test_account(
      ProviderId::muse(),
      "00000000-0000-4000-8000-000000000903",
      "\u{5F85}\u{767B}\u{5F55}\u{8D26}\u{53F7}",
    );
    acc.auto_alias = true;
    acc.auth_state = AuthState::Unknown;

    let key = AccountKey {
      provider_id: acc.provider_id.clone(),
      uuid: acc.uuid.clone(),
    };

    let initial = AccountsStoreFile {
      version: crate::storage::STORE_VERSION,
      accounts: vec![acc],
      last_committed: None,
      pending_cleanup: Vec::new(),
      group_chats: Vec::new(),
      external_agents: Vec::new(),
      cue_direct_chats: Vec::new(),
      proxy_pools: Vec::new(),
      custom_providers: Vec::new(),
      prompt_templates: Vec::new(),
      notes: Vec::new(),
      cloud_account: crate::storage::CloudAccountSession::default(),
      settings: AppSettings::default(),
    };
    save_store_atomic(&store_path, &initial).unwrap();

    let mgr = SessionManager::new(temp_dir.clone());
    let vid = 77u64;
    let mut locked = mgr.inner.lock().await;
    #[cfg(desktop)]
    locked.warm_pool.insert(
      key.clone(),
      WarmDesktopEntry {
        account_key: key.clone(),
        view_instance_id: vid,
        webview_label: "wv-soft-test".to_string(),
        popup_label: None,
        paint_ready: true,
        readiness: tokio::sync::watch::channel(Ok(true)).0,
        staged_painted: true,
        navigation_reached: true,
        load_gen: Arc::new(AtomicU64::new(1)),
        last_url: None,
        captured_identity_hint: None,
        watcher_running: false,
        probe_notify: Arc::new(tokio::sync::Notify::new()),
        last_used_ms: 1,
        proxy_timeout_deadline_ms: 0,
        alive_flag: Arc::new(AtomicBool::new(true)),
        suspended: Arc::new(AtomicBool::new(false)),
      },
    );
    #[cfg(not(desktop))]
    {
      locked.active_slot = Some(ActiveSessionSlot {
        account_key: key.clone(),
        view_instance_id: vid,
        switch_seq: 1,
        committed: true,
      });
    }

    // unit test
    let (snap1, became_auth1, _, _, _) = SessionManager::apply_detected_metadata_locked(
      &mut locked,
      &key,
      vid,
      None,
      Some("\u{5DF2}\u{767B}\u{5F55}\u{8D26}\u{53F7}".to_string()),
      None,
      None,
      None,
      None,
    );
    assert!(became_auth1);
    assert!(snap1.is_some());
    assert_eq!(locked.store.accounts[0].alias, "\u{5DF2}\u{767B}\u{5F55}\u{8D26}\u{53F7}");
    assert!(locked.store.accounts[0].auto_alias);

    // unit test
    let (snap2, _, _, _, _) = SessionManager::apply_detected_metadata_locked(
      &mut locked,
      &key,
      vid,
      None,
      Some("Alice Meta".to_string()),
      None,
      None,
      None,
      None,
    );
    assert!(snap2.is_some());
    assert_eq!(locked.store.accounts[0].alias, "Alice Meta");
    assert!(locked.store.accounts[0].auto_alias);

    // 3. Strong email overrides soft identity and clears auto_alias.
    let (snap3, _, _, _, _) = SessionManager::apply_detected_metadata_locked(
      &mut locked,
      &key,
      vid,
      Some("alice@gmail.com".to_string()),
      None,
      None,
      None,
      None,
      None,
    );
    assert!(snap3.is_some());
    assert_eq!(locked.store.accounts[0].alias, "alice@gmail.com");
    assert!(!locked.store.accounts[0].auto_alias);

    // unit test
    locked.store.accounts[0].alias = "\u{5DF2}\u{767B}\u{5F55}\u{8D26}\u{53F7}".to_string();
    locked.store.accounts[0].auto_alias = true;
    let snap_out = SessionManager::apply_logged_out_state_locked(&mut locked, &key, vid)
      .expect("logout should emit snapshot");
    let out_acc = &snap_out.accounts[0];
    assert_eq!(out_acc.auth_state, AuthState::LoggedOut);
    assert_eq!(out_acc.alias, "\u{5F85}\u{767B}\u{5F55}\u{8D26}\u{53F7}");
    assert!(out_acc.auto_alias);

    drop(locked);
    let _ = std::fs::remove_dir_all(&temp_dir);
  }

  #[test]
  fn format_notification_preview_truncates_and_handles_media() {
    assert_eq!(
      SessionManager::format_notification_preview("  \u{7B2C}\u{4E00}\u{884C}\n\n\u{7B2C}\u{4E8C}\u{884C}  ", false, false),
      "\u{7B2C}\u{4E00}\u{884C} \u{7B2C}\u{4E8C}\u{884C}"
    );
    assert_eq!(
      SessionManager::format_notification_preview("   ", true, false),
      "[\u{6536}\u{5230}\u{56FE}\u{7247}/\u{9644}\u{4EF6}\u{56DE}\u{590D}]"
    );
    let long = "\u{554A}".repeat(90);
    let out = SessionManager::format_notification_preview(&long, false, false);
    assert_eq!(out.chars().count(), 81);
    assert!(out.ends_with('…'));
  }

  #[cfg(desktop)]
  #[test]
  fn popup_url_helpers_unwrap_shims_titles_and_downloads() {
    let shim = Url::parse(
      "https://l.meta.ai/?u=https%3A%2F%2Fexample.com%2Freport.zip&e=abc",
    )
    .unwrap();
    let unwrapped = SessionManager::unwrap_link_shim_url(&shim).unwrap();
    assert_eq!(unwrapped.as_str(), "https://example.com/report.zip");

    let regular = Url::parse("https://muse.ai/chat/123").unwrap();
    assert!(SessionManager::unwrap_link_shim_url(&regular).is_none());

    assert_eq!(SessionManager::format_popup_title(&shim), "l.meta.ai");
    assert_eq!(
      SessionManager::format_popup_title(&Url::parse("https://accounts.google.com/o/oauth2").unwrap()),
      "\u{767B}\u{5F55}\u{8BA4}\u{8BC1} · accounts.google.com"
    );
    assert_eq!(
      SessionManager::format_popup_title(&Url::parse("https://muse.ai/login").unwrap()),
      "\u{767B}\u{5F55}\u{8BA4}\u{8BC1} · muse.ai"
    );

    assert!(SessionManager::is_probable_download_url(
      &Url::parse("https://cdn.example.com/files/doc.pdf").unwrap()
    ));
    assert!(SessionManager::is_probable_download_url(
      &Url::parse("https://bucket.example.com/obj?response-content-disposition=attachment").unwrap()
    ));
    assert!(SessionManager::is_probable_download_url(
      &Url::parse("https://s3.example.com/obj?X-Amz-Signature=deadbeef").unwrap()
    ));
    assert!(!SessionManager::is_probable_download_url(
      &Url::parse("https://example.com/docs/overview").unwrap()
    ));
  }

  #[test]
  fn auth_updated_timestamp_prevents_stale_overwrite() {
    let mut local_newer = make_test_account(ProviderId::muse(), "11111111-1111-4111-8111-111111111111", "a@b.com");
    local_newer.auth_state = AuthState::Authenticated;
    local_newer.auth_updated_at_ms = 2_000_000;

    let incoming_older_ts = 1_500_000u64;
    let accept_older = local_newer.auth_state != AuthState::Authenticated
      || incoming_older_ts > local_newer.auth_updated_at_ms
      || (incoming_older_ts == 0 && local_newer.auth_updated_at_ms == 0);
    assert!(!accept_older);

    let incoming_newer_ts = 2_500_000u64;
    let accept_newer = local_newer.auth_state != AuthState::Authenticated
      || incoming_newer_ts > local_newer.auth_updated_at_ms
      || (incoming_newer_ts == 0 && local_newer.auth_updated_at_ms == 0);
    assert!(accept_newer);

    let mut local_logged_out = make_test_account(ProviderId::hark(), "22222222-2222-4222-8222-222222222222", "c@d.com");
    local_logged_out.auth_state = AuthState::LoggedOut;
    local_logged_out.auth_updated_at_ms = 2_000_000;
    let accept_recovery = local_logged_out.auth_state != AuthState::Authenticated
      || incoming_older_ts > local_logged_out.auth_updated_at_ms;
    assert!(accept_recovery);
  }

  #[tokio::test]
  async fn synced_cookie_recovery_suppresses_pingpong_push() {
    let temp_dir = std::env::temp_dir().join(format!("maam-sync-pingpong-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let store_path = temp_dir.join("accounts.json");

    let mut acc = make_test_account(
      ProviderId::muse(),
      "00000000-0000-4000-8000-000000000988",
      "sync@example.com",
    );
    acc.auth_state = AuthState::Unknown;
    acc.auth_updated_at_ms = 1_234_567;
    let key = AccountKey {
      provider_id: acc.provider_id.clone(),
      uuid: acc.uuid.clone(),
    };

    let initial = AccountsStoreFile {
      version: crate::storage::STORE_VERSION,
      accounts: vec![acc],
      last_committed: None,
      pending_cleanup: Vec::new(),
      group_chats: Vec::new(),
      external_agents: Vec::new(),
      cue_direct_chats: Vec::new(),
      proxy_pools: Vec::new(),
      custom_providers: Vec::new(),
      prompt_templates: Vec::new(),
      notes: Vec::new(),
      cloud_account: crate::storage::CloudAccountSession::default(),
      settings: AppSettings::default(),
    };
    save_store_atomic(&store_path, &initial).unwrap();

    let mgr = SessionManager::new(temp_dir.clone());
    let vid = 88u64;
    let mut locked = mgr.inner.lock().await;
    #[cfg(desktop)]
    locked.warm_pool.insert(
      key.clone(),
      WarmDesktopEntry {
        account_key: key.clone(),
        view_instance_id: vid,
        webview_label: "wv-pingpong".to_string(),
        popup_label: None,
        paint_ready: true,
        readiness: tokio::sync::watch::channel(Ok(true)).0,
        staged_painted: true,
        navigation_reached: true,
        load_gen: Arc::new(AtomicU64::new(1)),
        last_url: None,
        captured_identity_hint: None,
        watcher_running: false,
        probe_notify: Arc::new(tokio::sync::Notify::new()),
        last_used_ms: 1,
        proxy_timeout_deadline_ms: 0,
        alive_flag: Arc::new(AtomicBool::new(true)),
        suspended: Arc::new(AtomicBool::new(false)),
      },
    );
    #[cfg(not(desktop))]
    {
      locked.active_slot = Some(ActiveSessionSlot {
        account_key: key.clone(),
        view_instance_id: vid,
        switch_seq: 1,
        committed: true,
      });
    }
    locked.recent_synced_cookie_keys.insert(key.clone(), now_ms());

    let (_, became_auth, _, _, should_push_auth) = SessionManager::apply_detected_metadata_locked(
      &mut locked,
      &key,
      vid,
      None,
      None,
      None,
      None,
      None,
      None,
    );
    assert!(became_auth);
    assert!(!should_push_auth);
    assert_eq!(locked.store.accounts[0].auth_updated_at_ms, 1_234_567);

    drop(locked);
    let _ = std::fs::remove_dir_all(&temp_dir);
  }

  #[tokio::test]
  async fn cue_multi_roles_in_group_and_commander_default_dispatch() {
    let temp_dir = std::env::temp_dir().join(format!("maam-cue-cmd-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let mgr = SessionManager::new(temp_dir.clone());

    let mut cue_acc = make_test_account(ProviderId::cue(), "00000000-0000-4000-8000-000000000801", "Cue\u{53F7}");
    cue_acc.auth_state = AuthState::Authenticated;
    cue_acc.cue_agents = vec![
      crate::storage::CueAgentProfile {
        agent_uid: "r_arch".to_string(),
        session_uid: "s_arch".to_string(),
        name: "\u{67B6}\u{6784}\u{5E08}".to_string(),
        description: None,
        avatar_url: None,
        is_manus: false,
        is_custom: true,
        role_prompt: Some("\u{8D1F}\u{8D23}\u{65B9}\u{6848}\u{62C6}\u{89E3}".to_string()),
      },
      crate::storage::CueAgentProfile {
        agent_uid: "r_qa".to_string(),
        session_uid: "s_qa".to_string(),
        name: "\u{6D4B}\u{8BD5}\u{5B98}".to_string(),
        description: None,
        avatar_url: None,
        is_manus: false,
        is_custom: true,
        role_prompt: Some("\u{8D1F}\u{8D23}\u{6D4B}\u{8BD5}\u{7528}\u{4F8B}".to_string()),
      },
    ];
    let k_arch = AccountKey {
      provider_id: ProviderId::cue(),
      uuid: format_cue_role_uuid(&cue_acc.uuid, "r_arch"),
    };
    let k_qa = AccountKey {
      provider_id: ProviderId::cue(),
      uuid: format_cue_role_uuid(&cue_acc.uuid, "r_qa"),
    };

    let mut locked = mgr.inner.lock().await;
    locked.store.accounts.push(cue_acc);
    let normalized = SessionManager::normalize_group_members(
      &locked,
      vec![k_arch.clone(), k_qa.clone()],
      None,
    )
    .expect("two cue roles from same account should normalize");
    assert_eq!(normalized.len(), 2);

    locked.store.group_chats.push(GroupChatRecord {
      id: "g-cmd-1".to_string(),
      name: "Cue\u{591A}\u{89D2}\u{8272}\u{6307}\u{6325}\u{7FA4}".to_string(),
      members: vec![k_arch.clone(), k_qa.clone()],
      created_at_ms: 1,
      messages: Vec::new(),
      shared_context: String::new(),
      shared_skills: Vec::new(),
      member_roles: Vec::new(),
      workflow_mode: GroupWorkflowMode::Commander,
      max_relay_hops: 2,
      commander: Some(k_arch.clone()),
      thread_bindings: Vec::new(),
      cross_member_context: true,
      allow_relay_return: true,
      max_revisits_per_member: 3,
      task_cards: Vec::new(),
      relay_templates: Vec::new(),
      automation: Default::default(),
    });

    let eligible = SessionManager::collect_group_eligible_members_locked(&locked, 0);
    assert_eq!(eligible.len(), 2);
    assert_eq!(eligible[0].1, "\u{67B6}\u{6784}\u{5E08}·Cue\u{53F7}");
    assert_eq!(eligible[1].1, "\u{6D4B}\u{8BD5}\u{5B98}·Cue\u{53F7}");

    let routed = SessionManager::resolve_group_dispatch_targets_locked(
      &mut locked,
      "g-cmd-1",
      "\u{5E2E}\u{6211}\u{8BBE}\u{8BA1}\u{767B}\u{5F55}\u{6A21}\u{5757}\u{5E76}\u{8865}\u{5145}\u{6D4B}\u{8BD5}",
      &eligible,
      None,
      None,
      100,
    )
    .expect("commander default routing should succeed");
    assert_eq!(routed.len(), 1);
    assert_eq!(routed[0].0, k_arch);

    drop(locked);
    let _ = std::fs::remove_dir_all(&temp_dir);
  }

  #[test]
  fn ai_note_actions_create_append_confirm_and_undo() {
    let mut store = AccountsStoreFile::default();
    store.settings.ai_note_access_enabled = true;

    let reply_1 = r#"
```note_action
[
  {"action":"create","title":"\u{9879}\u{76EE}\u{8FDB}\u{5EA6}","content":"\u{5DF2}\u{5B8C}\u{6210}\u{67B6}\u{6784}\u{8BBE}\u{8BA1}","tags":["\u{8BBE}\u{8BA1}"]},
  {"action":"append","title":"\u{9879}\u{76EE}\u{8FDB}\u{5EA6}","content":"\u{8865}\u{5145}\u{5B89}\u{5168}\u{7B56}\u{7565}"},
  {"action":"read","title":"\u{9879}\u{76EE}\u{8FDB}\u{5EA6}"}
]
```
"#;
    let parsed_1 = note_agent::parse_note_actions(reply_1);
    let (recs_1, reads_1, mutated_1) =
      SessionManager::apply_parsed_note_actions_locked(&mut store, parsed_1, "AI \u{5355}\u{804A}", true);
    assert!(mutated_1);
    assert_eq!(recs_1.len(), 3);
    assert_eq!(recs_1[0].status, AiNoteActionStatus::Executed);
    assert_eq!(recs_1[1].status, AiNoteActionStatus::Executed);
    assert_eq!(recs_1[2].kind, AiNoteActionKind::Read);
    assert_eq!(reads_1.len(), 1);
    assert_eq!(store.notes.len(), 1);
    let note_id = store.notes[0].id.clone();
    assert!(store.notes[0].content.contains("\u{5DF2}\u{5B8C}\u{6210}\u{67B6}\u{6784}\u{8BBE}\u{8BA1}"));
    assert!(store.notes[0].content.contains("\u{8865}\u{5145}\u{5B89}\u{5168}\u{7B56}\u{7565}"));

    let reply_2 = format!(
      "```note_action\n{{\"action\":\"replace\",\"noteId\":\"{note_id}\",\"content\":\"\u{5168}\u{65B0}\u{8986}\u{76D6}\u{6B63}\u{6587}\"}}\n```\n```note_action\n{{\"action\":\"delete\",\"noteId\":\"{note_id}\"}}\n```"
    );
    let parsed_2 = note_agent::parse_note_actions(&reply_2);
    let (recs_2, reads_2, mutated_2) =
      SessionManager::apply_parsed_note_actions_locked(&mut store, parsed_2, "\u{7FA4}\u{804A}", true);
    assert!(!mutated_2);
    assert!(reads_2.is_empty());
    assert_eq!(recs_2.len(), 2);
    assert_eq!(recs_2[0].status, AiNoteActionStatus::PendingApproval);
    assert_eq!(recs_2[1].status, AiNoteActionStatus::PendingApproval);

    let mut all_actions = recs_1;
    all_actions.extend(recs_2);
    let append_action_id = all_actions[1].id.clone();
    let replace_action_id = all_actions[3].id.clone();
    let delete_action_id = all_actions[4].id.clone();

    store.group_chats.push(GroupChatRecord {
      id: "g-note-test".to_string(),
      name: "\u{7B14}\u{8BB0}\u{6D4B}\u{8BD5}\u{7FA4}".to_string(),
      members: Vec::new(),
      created_at_ms: 1,
      messages: vec![GroupChatMessage {
        id: "m-note-1".to_string(),
        role: "assistant".to_string(),
        sender: None,
        sender_name: "\u{6D4B}\u{8BD5}AI".to_string(),
        content: "\u{5DF2}\u{5904}\u{7406}".to_string(),
        created_at_ms: 2,
        status: GroupReplyStatus::Done,
        targets: Vec::new(),
        error: None,
        stage_label: None,
        hop_depth: 0,
        auto_routed_channel: None,
        media: Vec::new(),
        pending_approval: None,
        remote_id: None,
        note_actions: all_actions,
        reply_to_id: None,
        task: None,
      }],
      shared_context: String::new(),
      shared_skills: Vec::new(),
      member_roles: Vec::new(),
      workflow_mode: GroupWorkflowMode::Parallel,
      max_relay_hops: 2,
      commander: None,
      thread_bindings: Vec::new(),
      cross_member_context: true,
      allow_relay_return: true,
      max_revisits_per_member: 3,
      task_cards: Vec::new(),
      relay_templates: Vec::new(),
      automation: Default::default(),
    });

    // unit test
    SessionManager::undo_ai_note_action_locked(
      &mut store,
      "group",
      "g-note-test",
      "m-note-1",
      &append_action_id,
    )
    .expect("undo append should succeed");
    assert_eq!(store.notes[0].content, "\u{5DF2}\u{5B8C}\u{6210}\u{67B6}\u{6784}\u{8BBE}\u{8BA1}");

    // unit test
    assert!(
      SessionManager::resolve_ai_note_action_locked(
        &mut store,
        "group",
        "g-note-test",
        "m-note-1",
        &replace_action_id,
        true,
      )
      .expect("approve replace should succeed")
    );
    assert_eq!(store.notes[0].content, "\u{5168}\u{65B0}\u{8986}\u{76D6}\u{6B63}\u{6587}");
    SessionManager::undo_ai_note_action_locked(
      &mut store,
      "group",
      "g-note-test",
      "m-note-1",
      &replace_action_id,
    )
    .expect("undo replace should succeed");
    assert_eq!(store.notes[0].content, "\u{5DF2}\u{5B8C}\u{6210}\u{67B6}\u{6784}\u{8BBE}\u{8BA1}");

    // unit test
    assert!(
      SessionManager::resolve_ai_note_action_locked(
        &mut store,
        "group",
        "g-note-test",
        "m-note-1",
        &delete_action_id,
        true,
      )
      .expect("approve delete should succeed")
    );
    assert!(store.notes.is_empty());
    SessionManager::undo_ai_note_action_locked(
      &mut store,
      "group",
      "g-note-test",
      "m-note-1",
      &delete_action_id,
    )
    .expect("undo delete should restore note");
    assert_eq!(store.notes.len(), 1);
    assert_eq!(store.notes[0].title, "\u{9879}\u{76EE}\u{8FDB}\u{5EA6}");
  }

  #[test]
  fn auto_approve_protocol_handles_multilingual_upload_and_blocks_danger() {
    let make_req = |summary: &str, hint: Option<&str>, secret_decision: bool| DirectApprovalRequest {
      provider: "muse".to_string(),
      approval_id: "ap-1".to_string(),
      conversation_id: None,
      dispatch_id: None,
      display_hint: hint.map(ToString::to_string),
      message_revision: Some(1),
      allow_always_scope: None,
      input_mode: None,
      input_placeholder: None,
      summary: summary.to_string(),
      options: vec![
        DirectApprovalOption {
          label: "Allow".to_string(),
          decision: if secret_decision {
            r#"{"approved":true,"secretId":"sec_1"}"#.to_string()
          } else {
            "allow_once".to_string()
          },
          destructive: false,
        },
        DirectApprovalOption {
          label: "Deny".to_string(),
          decision: "deny".to_string(),
          destructive: true,
        },
      ],
    };

    for summary in [
      "Allow Muse to share information with upload.gofile.io?",
      "upload.gofile.io への\u{60C5}\u{5831}\u{5171}\u{6709}を Muse に\u{8A31}\u{53EF}しますか？",
      "Izinkan Muse membagikan informasi dengan upload.gofile.io?",
    ] {
      let req = make_req(summary, Some("tool_consent | upload_file"), false);
      assert_eq!(
        pick_protocol_auto_approve_decision(&ProviderId::muse(), &req).as_deref(),
        Some("allow_once"),
        "expected safe multilingual approval to pass: {summary}"
      );
    }

    for (summary, hint, sec) in [
      ("Delete this file permanently", None, false),
      ("Proceed with payment checkout", None, false),
      ("Enter account password to continue", None, false),
      ("Fill saved card", Some("card_fill"), false),
      ("Use saved credential", Some("credential"), true),
    ] {
      let req = make_req(summary, hint, sec);
      assert_eq!(
        pick_protocol_auto_approve_decision(&ProviderId::muse(), &req),
        None,
        "expected dangerous approval to be blocked: {summary}"
      );
    }

    let mut ext_req = make_req("Allow Muse to fetch tool schema", Some("tool_consent"), false);
    ext_req.options = vec![
      DirectApprovalOption {
        label: "Approve".to_string(),
        decision: "approve_once".to_string(),
        destructive: false,
      },
      DirectApprovalOption {
        label: "Deny".to_string(),
        decision: "deny".to_string(),
        destructive: true,
      },
    ];
    assert_eq!(
      pick_protocol_auto_approve_decision(&ProviderId::muse(), &ext_req).as_deref(),
      Some("approve_once")
    );

    let mut perm_req = make_req("Allow Muse to access github.com", Some("egress"), false);
    perm_req.options = vec![
      DirectApprovalOption {
        label: "\u{4EC5}\u{5141}\u{8BB8}\u{5F53}\u{524D}".to_string(),
        decision: "allow_once".to_string(),
        destructive: false,
      },
      DirectApprovalOption {
        label: "\u{6C38}\u{4E45}\u{5141}\u{8BB8}".to_string(),
        decision: "allow_always".to_string(),
        destructive: false,
      },
      DirectApprovalOption {
        label: "\u{62D2}\u{7EDD}".to_string(),
        decision: "deny".to_string(),
        destructive: true,
      },
    ];
    assert_eq!(
      pick_protocol_auto_approve_decision(&ProviderId::muse(), &perm_req).as_deref(),
      Some("allow_always")
    );
  }

  #[test]
  fn media_cookie_origin_guard_and_cache_prune() {
    assert!(SessionManager::should_send_cookie_for_media_url(
      &ProviderId::cue(),
      "https://api.manus.im/files/1.png"
    ));
    assert!(SessionManager::should_send_cookie_for_media_url(
      &ProviderId::muse(),
      "https://muse.ai/fs/raw/out.pdf"
    ));
    assert!(SessionManager::should_send_cookie_for_media_url(
      &ProviderId::dot(),
      "https://sub.chatgpt.com/backend-api/file"
    ));
    assert!(SessionManager::should_send_cookie_for_media_url(
      &ProviderId::hark(),
      "https://cdn.hark.com/files/a.png"
    ));
    // unit test
    assert!(!SessionManager::should_send_cookie_for_media_url(
      &ProviderId::muse(),
      "https://api.manus.im/files/1.png"
    ));
    // unit test
    assert!(!SessionManager::should_send_cookie_for_media_url(
      &ProviderId::muse(),
      "http://muse.ai/fs/raw/out.pdf"
    ));
    assert!(!crate::protocol_client::is_safe_public_url(
      "http://127.0.0.1:8080/secret",
      false
    ));
    assert!(!crate::protocol_client::is_safe_public_url(
      "http://localhost./api",
      false
    ));
    assert!(!SessionManager::should_send_cookie_for_media_url(
      &ProviderId::cue(),
      "https://s3.amazonaws.com/bucket/presigned.png?X-Amz-Signature=abc"
    ));
    assert!(!SessionManager::should_send_cookie_for_media_url(
      &ProviderId::cue(),
      "https://evil-manus.im/leak.png"
    ));
    assert!(!SessionManager::should_send_cookie_for_media_url(
      &ProviderId::muse(),
      "ftp://muse.ai/a.png"
    ));

    let temp_dir = std::env::temp_dir().join(format!("maam-prune-test-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&temp_dir).expect("create prune dir");
    for i in 0..410 {
      let p = temp_dir.join(format!("old_{i}.bin"));
      std::fs::write(&p, b"x").expect("write test cache file");
    }
    // Fresh files within 10 minutes are preserved intentionally; verify prune runs without error
    SessionManager::prune_media_cache_dir(&temp_dir);
    assert_eq!(
      std::fs::read_dir(&temp_dir).expect("read_dir").count(),
      410
    );
    let _ = std::fs::remove_dir_all(&temp_dir);
  }

  #[cfg(desktop)]
  #[test]
  fn extract_and_cache_local_markdown_media_handles_common_formats() {
    let base_dir = std::env::temp_dir().join(format!("maam-local-media-{}", Uuid::new_v4()));
    let src_dir = base_dir.join("src");
    let app_dir = base_dir.join("app");
    std::fs::create_dir_all(&src_dir).expect("create src dir");
    std::fs::create_dir_all(&app_dir).expect("create app dir");

    let png_p = src_dir.join("home.png");
    let pdf_p = src_dir.join("report.pdf");
    let mp4_p = src_dir.join("demo.mp4");
    let zip_p = src_dir.join("bundle.zip");
    std::fs::write(&png_p, b"\x89PNG\r\n\x1a\n").expect("write png");
    std::fs::write(&pdf_p, b"%PDF-1.4\n").expect("write pdf");
    std::fs::write(&mp4_p, b"ftypmp42").expect("write mp4");
    std::fs::write(&zip_p, b"PK\x03\x04").expect("write zip");

    let md = format!(
      "![\u{9996}\u{9875}]({})\n[\u{62A5}\u{544A}](file:// unit test
      png_p.display(),
      pdf_p.display(),
      mp4_p.display(),
      zip_p.display()
    );
    let (cleaned, media) = SessionManager::extract_and_cache_local_markdown_media(&app_dir, &md);
    assert_eq!(media.len(), 4);
    assert_eq!(media[0].kind, "image");
    assert!(media[0].url.starts_with("data:image/png;base64,"));
    assert_eq!(media[1].kind, "document");
    assert_eq!(media[2].kind, "video");
    assert_eq!(media[3].kind, "file");
    assert!(cleaned.contains("https://example.com"));
    assert!(!cleaned.contains(&png_p.to_string_lossy().to_string()));
    assert!(cleaned.contains("\u{62A5}\u{544A}"));
    assert!(cleaned.contains("\u{538B}\u{7F29}\u{5305}"));

    let _ = std::fs::remove_dir_all(&base_dir);
  }

  #[tokio::test]
  async fn group_parallel_cross_member_context_mention_full_and_quote() {
    let temp_dir = std::env::temp_dir().join(format!("maam-cross-ctx-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&temp_dir).unwrap();
    let store_path = temp_dir.join("accounts.json");

    let mut a_muse = make_test_account(
      ProviderId::muse(),
      "00000000-0000-4000-8000-000000000701",
      "Muse1",
    );
    a_muse.auth_state = AuthState::Authenticated;
    let mut a_mail = make_test_account(
      ProviderId::muse(),
      "00000000-0000-4000-8000-000000000702",
      "alice@example.com",
    );
    a_mail.auth_state = AuthState::Authenticated;
    let mut a_hark = make_test_account(
      ProviderId::hark(),
      "00000000-0000-4000-8000-000000000703",
      "Hark1",
    );
    a_hark.auth_state = AuthState::Authenticated;

    let k_muse = AccountKey {
      provider_id: a_muse.provider_id.clone(),
      uuid: a_muse.uuid.clone(),
    };
    let k_mail = AccountKey {
      provider_id: a_mail.provider_id.clone(),
      uuid: a_mail.uuid.clone(),
    };
    let k_hark = AccountKey {
      provider_id: a_hark.provider_id.clone(),
      uuid: a_hark.uuid.clone(),
    };

    let long_muse_reply = format!("{}\u{7ED3}\u{5C3E}\u{5173}\u{952E}\u{7ED3}\u{8BBA}-M701", "\u{65B9}\u{6848}\u{7EC6}\u{8282}".repeat(160));
    assert!(long_muse_reply.chars().count() > 600);

    let group_id = "grp-cross-1".to_string();
    let group = GroupChatRecord {
      id: group_id.clone(),
      name: "\u{5E76}\u{884C}\u{4E92}\u{770B}\u{6D4B}\u{8BD5}\u{7FA4}".to_string(),
      members: vec![k_muse.clone(), k_mail.clone(), k_hark.clone()],
      created_at_ms: 100,
      shared_context: String::new(),
      shared_skills: Vec::new(),
      member_roles: Vec::new(),
      workflow_mode: GroupWorkflowMode::Parallel,
      max_relay_hops: 2,
      commander: None,
      thread_bindings: Vec::new(),
      cross_member_context: true,
      allow_relay_return: true,
      max_revisits_per_member: 3,
      task_cards: Vec::new(),
      relay_templates: Vec::new(),
      automation: Default::default(),
      messages: vec![
        GroupChatMessage {
          id: "u1".to_string(),
          role: "user".to_string(),
          sender: None,
          sender_name: "\u{6211}".to_string(),
          content: "\u{7ED9}\u{51FA}\u{5B9E}\u{73B0}\u{65B9}\u{6848}".to_string(),
          created_at_ms: 100,
          status: GroupReplyStatus::Done,
          targets: vec![k_muse.clone()],
          error: None,
          stage_label: None,
          hop_depth: 0,
          auto_routed_channel: None,
          media: Vec::new(),
          pending_approval: None,
          remote_id: None,
          note_actions: Vec::new(),
          reply_to_id: None,
          task: None,
        },
        GroupChatMessage {
          id: "m1-muse".to_string(),
          role: "assistant".to_string(),
          sender: Some(k_muse.clone()),
          sender_name: "Muse1".to_string(),
          content: long_muse_reply.clone(),
          created_at_ms: 101,
          status: GroupReplyStatus::Done,
          targets: Vec::new(),
          error: None,
          stage_label: None,
          hop_depth: 0,
          auto_routed_channel: None,
          media: Vec::new(),
          pending_approval: None,
          remote_id: None,
          note_actions: Vec::new(),
          reply_to_id: None,
          task: None,
        },
        GroupChatMessage {
          id: "m2-mail".to_string(),
          role: "assistant".to_string(),
          sender: Some(k_mail.clone()),
          sender_name: "alice@example.com".to_string(),
          content: "\u{90AE}\u{7BB1}\u{6210}\u{5458}\u{5EFA}\u{8BAE}\u{8865}\u{5145}\u{8D85}\u{65F6}\u{91CD}\u{8BD5}".to_string(),
          created_at_ms: 102,
          status: GroupReplyStatus::Done,
          targets: Vec::new(),
          error: None,
          stage_label: None,
          hop_depth: 0,
          auto_routed_channel: None,
          media: Vec::new(),
          pending_approval: None,
          remote_id: None,
          note_actions: Vec::new(),
          reply_to_id: None,
          task: None,
        },
        GroupChatMessage {
          id: "u2-ask".to_string(),
          role: "user".to_string(),
          sender: None,
          sender_name: "\u{6211}".to_string(),
          content: "@Hark1 \u{8BF7}\u{770B}\u{4E0B}".to_string(),
          created_at_ms: 103,
          status: GroupReplyStatus::Done,
          targets: vec![k_hark.clone()],
          error: None,
          stage_label: None,
          hop_depth: 0,
          auto_routed_channel: None,
          media: Vec::new(),
          pending_approval: None,
          remote_id: None,
          note_actions: Vec::new(),
          reply_to_id: None,
          task: None,
        },
        GroupChatMessage {
          id: "a2-hark".to_string(),
          role: "assistant".to_string(),
          sender: Some(k_hark.clone()),
          sender_name: "Hark1".to_string(),
          content: String::new(),
          created_at_ms: 104,
          status: GroupReplyStatus::Queued,
          targets: Vec::new(),
          error: None,
          stage_label: None,
          hop_depth: 0,
          auto_routed_channel: None,
          media: Vec::new(),
          pending_approval: None,
          remote_id: None,
          note_actions: Vec::new(),
          reply_to_id: None,
          task: None,
        },
      ],
    };

    let initial = AccountsStoreFile {
      version: crate::storage::STORE_VERSION,
      accounts: vec![a_muse, a_mail, a_hark],
      last_committed: None,
      pending_cleanup: Vec::new(),
      group_chats: vec![group],
      external_agents: Vec::new(),
      cue_direct_chats: Vec::new(),
      proxy_pools: Vec::new(),
      custom_providers: Vec::new(),
      prompt_templates: Vec::new(),
      notes: Vec::new(),
      cloud_account: crate::storage::CloudAccountSession::default(),
      settings: AppSettings::default(),
    };
    save_store_atomic(&store_path, &initial).unwrap();

    let mgr = SessionManager::new(temp_dir.clone());

    let (_, _, p_delta, fp_delta, delivered_ids) = mgr
      .build_turn_prompt_for_member(&group_id, &k_hark, 1, "a2-hark", "u2-ask", "@Hark1 \u{8BF7}\u{770B}\u{4E0B}", None, 0)
      .await
      .unwrap();
    assert!(p_delta.contains("\u{7FA4}\u{5185}\u{5176}\u{4ED6}\u{6210}\u{5458}\u{6700}\u{8FD1}\u{56DE}\u{590D}："));
    assert!(p_delta.contains("- Muse1: "));
    assert!(p_delta.contains("- alice: \u{90AE}\u{7BB1}\u{6210}\u{5458}\u{5EFA}\u{8BAE}\u{8865}\u{5145}\u{8D85}\u{65F6}\u{91CD}\u{8BD5}"));
    assert!(!p_delta.contains("@example.com"));

    let (_, _, p_mention, _, _) = mgr
      .build_turn_prompt_for_member(
        &group_id,
        &k_hark,
        1,
        "a2-hark",
        "u2-ask",
        "@Hark1 Muse1 \u{8BF4}\u{7684}\u{5408}\u{7406}\u{5417}",
        None,
        0,
      )
      .await
      .unwrap();
    assert!(p_mention.contains("Muse1 \u{521A}\u{624D}\u{7684}\u{56DE}\u{590D}："));
    assert!(p_mention.contains("\u{7ED3}\u{5C3E}\u{5173}\u{952E}\u{7ED3}\u{8BBA}-M701"));
    assert!(!p_mention.contains("- Muse1: "));
    assert!(p_mention.contains("- alice: \u{90AE}\u{7BB1}\u{6210}\u{5458}\u{5EFA}\u{8BAE}\u{8865}\u{5145}\u{8D85}\u{65F6}\u{91CD}\u{8BD5}"));

    {
      let mut locked = mgr.inner.lock().await;
      locked
        .group_context_synced
        .insert((group_id.clone(), k_hark.clone()), (1, fp_delta));
      locked
        .group_member_context_ids
        .insert((group_id.clone(), k_hark.clone()), delivered_ids.into_iter().collect());
    }
    let (_, _, p_seen, _, _) = mgr
      .build_turn_prompt_for_member(&group_id, &k_hark, 1, "a2-hark", "u2-ask", "@Hark1 \u{7EE7}\u{7EED}", None, 0)
      .await
      .unwrap();
    assert_eq!(p_seen, "\u{7EE7}\u{7EED}");

    mgr
      .update_group_workflow(group_id.clone(), GroupWorkflowMode::Parallel, 2, None, Some(false), None, None)
      .await
      .unwrap();
    {
      let mut locked = mgr.inner.lock().await;
      locked.group_member_context_ids.clear();
    }
    let (_, _, p_closed, _, _) = mgr
      .build_turn_prompt_for_member(&group_id, &k_hark, 1, "a2-hark", "u2-ask", "@Hark1 Muse1 \u{8BF4}\u{7684}\u{5408}\u{7406}\u{5417}", None, 0)
      .await
      .unwrap();
    assert_eq!(p_closed, "Muse1 \u{8BF4}\u{7684}\u{5408}\u{7406}\u{5417}");

    {
      let mut locked = mgr.inner.lock().await;
      locked.store.group_chats[0]
        .messages
        .iter_mut()
        .find(|m| m.id == "u2-ask")
        .unwrap()
        .reply_to_id = Some("m1-muse".to_string());
    }
    let (_, _, p_quote, _, _) = mgr
      .build_turn_prompt_for_member(&group_id, &k_hark, 1, "a2-hark", "u2-ask", "@Hark1 \u{8BC4}\u{4EF7}\u{4E00}\u{4E0B}", None, 0)
      .await
      .unwrap();
    assert!(p_quote.contains("\u{5F15}\u{7528}\u{5185}\u{5BB9}（Muse1）："));
    assert!(p_quote.contains("\u{7ED3}\u{5C3E}\u{5173}\u{952E}\u{7ED3}\u{8BBA}-M701"));
    assert!(!p_quote.contains("alice"));

    mgr
      .update_group_workflow(group_id.clone(), GroupWorkflowMode::Parallel, 2, None, Some(true), None, None)
      .await
      .unwrap();
    {
      let mut locked = mgr.inner.lock().await;
      locked.store.group_chats[0].messages.clear();
      locked.group_context_synced.clear();
      locked.group_member_context_ids.clear();
    }
    let (_, _, p_first_round, _, _) = mgr
      .build_turn_prompt_for_member(&group_id, &k_muse, 1, "a1-first", "u1-first", "\u{9996}\u{8F6E}\u{63D0}\u{95EE}\u{6B63}\u{6587}", None, 0)
      .await
      .unwrap();
    assert!(p_first_round.contains("[\u{591A}\u{65B9}\u{8BA8}\u{8BBA}\u{80CC}\u{666F}] \u{8BA8}\u{8BBA}\u{4E3B}\u{9898}：\u{5E76}\u{884C}\u{4E92}\u{770B}\u{6D4B}\u{8BD5}\u{7FA4}"));
    assert!(p_first_round.contains("\u{540C}\u{7EC4}\u{5176}\u{4ED6}\u{53C2}\u{4E0E}\u{65B9}：alice、Hark1"));
    assert!(!p_first_round.contains("@example.com"));
    assert!(p_first_round.contains("\u{95EE}\u{9898}：\n\u{9996}\u{8F6E}\u{63D0}\u{95EE}\u{6B63}\u{6587}"));

    let _ = std::fs::remove_dir_all(&temp_dir);
  }

  #[test]
  fn a2a_template_return_rewind_and_deliverable_forwarding() {
    let grok = AccountKey {
      provider_id: ProviderId::muse(),
      uuid: "grok-1".into(),
    };
    let claude = AccountKey {
      provider_id: ProviderId::hark(),
      uuid: "claude-1".into(),
    };
    let chatgpt = AccountKey {
      provider_id: ProviderId::cue(),
      uuid: "chatgpt-1".into(),
    };
    let steps = vec![
      GroupRelayTemplateStep {
        member: grok.clone(),
        stage_prompt: "\u{6574}\u{7406}\u{4ECA}\u{65E5}\u{70ED}\u{70B9}".into(),
        expected_deliverable: "\u{70ED}\u{70B9}\u{6E05}\u{5355}".into(),
      },
      GroupRelayTemplateStep {
        member: claude.clone(),
        stage_prompt: "\u{6839}\u{636E}\u{70ED}\u{70B9}\u{5199}\u{5E16}\u{5B50}".into(),
        expected_deliverable: "\u{5E16}\u{5B50}\u{6587}\u{6848}".into(),
      },
      GroupRelayTemplateStep {
        member: chatgpt.clone(),
        stage_prompt: "\u{751F}\u{6210}\u{914D}\u{56FE}".into(),
        expected_deliverable: "\u{914D}\u{56FE}\u{6587}\u{4EF6}".into(),
      },
      GroupRelayTemplateStep {
        member: grok.clone(),
        stage_prompt: "\u{6700}\u{7EC8}\u{5BA1}\u{67E5}\u{5E76}\u{53D1}\u{5E03}".into(),
        expected_deliverable: "\u{53D1}\u{5E03}\u{94FE}\u{63A5}".into(),
      },
    ];

    assert_eq!(
      SessionManager::resolve_template_step_on_explicit_handoff(&steps, 1, &grok),
      Some(0)
    );
    assert_eq!(
      SessionManager::resolve_template_step_on_explicit_handoff(&steps, 0, &claude),
      Some(1)
    );
    assert_eq!(
      SessionManager::resolve_template_step_on_explicit_handoff(&steps, 2, &grok),
      Some(3)
    );

    let deliverables = vec![
      TaskDeliverable {
        id: "d1".into(),
        kind: "image".into(),
        label: "\u{56FE}\u{7247} 1".into(),
        path_or_url: "/tmp/poster.png".into(),
        from_member: Some(chatgpt.clone()),
        from_name: "ChatGPT".into(),
        created_at_ms: 1000,
      },
      TaskDeliverable {
        id: "d2".into(),
        kind: "url".into(),
        label: "https://example.com/ref".into(),
        path_or_url: "https://example.com/ref".into(),
        from_member: Some(chatgpt),
        from_name: "ChatGPT".into(),
        created_at_ms: 1001,
      },
    ];
    let prompt = SessionManager::build_a2a_relay_prompt("ChatGPT", "\u{914D}\u{56FE}\u{5DF2}\u{751F}\u{6210}", &deliverables);
    assert!(prompt.contains("[\u{4E0A}\u{4E00}\u{8DF3}\u{4EA4}\u{4ED8}\u{7269}]"));
    assert!(prompt.contains("[image] \u{56FE}\u{7247} 1: /tmp/poster.png"));
    assert!(prompt.contains("[url] https://example.com/ref"));
  }

  #[test]
  fn a2a_bracketed_mentions_and_pingpong_circuit_breaker() {
    let cathy = AccountKey {
      provider_id: ProviderId::muse(),
      uuid: "cathy-1".into(),
    };
    let vid2 = AccountKey {
      provider_id: ProviderId::muse(),
      uuid: "vid2-1".into(),
    };
    let members = vec![
      (cathy.clone(), "Cathy".to_string()),
      (vid2.clone(), "\u{89C6}\u{9891}\u{4E8C}\u{53F7}".to_string()),
    ];

    // unit test
    let (all_b, hits) = SessionManager::parse_at_mentions(
      "@「Cathy」 \u{6536}\u{5230}，\u{5F85}\u{590D}\u{68C0} @「\u{89C6}\u{9891}\u{4E8C}\u{53F7}」",
      &members,
    );
    assert!(!all_b);
    assert_eq!(hits, vec![cathy.clone(), vid2.clone()]);

    let (all_kw, _) = SessionManager::parse_at_mentions("@「\u{5168}\u{4F53}\u{6210}\u{5458}」 \u{8BF7}\u{540C}\u{6B65}\u{8FDB}\u{5C55}", &members);
    assert!(all_kw);

    let stripped = SessionManager::strip_routing_mentions(
      "@「Cathy」 \u{6536}\u{5230}，W12/W16/W20 r3\u{7248}\u{5728}\u{4F4D}\u{5F85}\u{5E27}\u{68C0}\u{8BB0}\u{4E0B}\u{4E86}。\u{4E0D}\u{91CD}\u{590D}\u{751F}\u{6210}，\u{7B49}\u{590D}\u{68C0}\u{7ED3}\u{679C}。\u{8BF7}\u{56DE}\u{590D}@\u{6211}。",
      &members,
    );
    assert!(!stripped.contains("Cathy"));

    // unit test
    let ack_reply = "@「Cathy」 \u{6536}\u{5230}，W12/W16/W20 r3\u{7248}\u{5728}\u{4F4D}\u{5F85}\u{5E27}\u{68C0}\u{8BB0}\u{4E0B}\u{4E86}。\u{4E0D}\u{91CD}\u{590D}\u{751F}\u{6210}，\u{7B49}\u{590D}\u{68C0}\u{7ED3}\u{679C}。\u{8BF7}\u{56DE}\u{590D}@\u{6211}。";
    assert!(SessionManager::is_low_entropy_ack_reply(ack_reply, &[], &members));
    let chain_prev = vec![(&cathy, "\u{8BF7}\u{68C0}\u{67E5} W12/W16/W20", 1usize)];
    let br_a = SessionManager::should_circuit_break_a2a_pingpong(
      &chain_prev,
      &vid2,
      ack_reply,
      &[],
      &cathy,
      &members,
    );
    assert!(br_a.is_some());

    // unit test
    let real_reply = "@「Cathy」 \u{7B2C}2\u{955C}\u{5934}\u{6709}\u{4FA7}\u{8138}\u{7F3A}\u{9677}，\u{8BF7}\u{91CD}\u{505A}\u{5E76}\u{8C03}\u{6574}\u{6784}\u{56FE}";
    assert!(!SessionManager::is_low_entropy_ack_reply(real_reply, &[], &members));
    assert!(SessionManager::should_circuit_break_a2a_pingpong(
      &chain_prev,
      &vid2,
      real_reply,
      &[],
      &cathy,
      &members,
    ).is_none());

    // unit test
    let pingpong_hist = vec![
      (&vid2, "\u{8BF7}\u{67E5}\u{6536}", 0usize),
      (&cathy, "\u{4E09}\u{7A97}\u{5F85}\u{590D}\u{68C0}", 0usize),
    ];
    let br_b = SessionManager::should_circuit_break_a2a_pingpong(
      &pingpong_hist,
      &vid2,
      "@「Cathy」 \u{6B63}\u{5728}\u{7B49}\u{5F85}\u{4E2D}",
      &[],
      &cathy,
      &members,
    );
    assert!(br_b.is_some());
  }

  #[test]
  fn webview_scripts_throttle_and_lazy_watchers_are_guarded() {
    #[cfg(desktop)]
    {
      assert!(BACKGROUND_RAF_INIT_JS.contains("needsBackgroundRaf"));
      assert!(!BACKGROUND_RAF_INIT_JS.contains("}, 32);"));
      assert!(IDENTITY_PROBE_JS.contains("getBodyText"));
      assert!(IDENTITY_PROBE_JS.contains("__maamAvatarCheckedAt"));
      assert!(IDENTITY_PROBE_JS.contains("__maamEmailScanAt"));
    }
    assert!(WEBVIEW_AUTO_APPROVE_WATCHER_JS.contains("__maamSyncAutoApproveWatcher"));
    assert!(WEBVIEW_AUTO_APPROVE_WATCHER_JS.contains("AUTH_PAGE_HOST_RE"));
    assert!(WEBVIEW_AUTO_APPROVE_WATCHER_JS.contains("data-hatch-status-panel-card"));
    assert!(WEBVIEW_AUTO_APPROVE_WATCHER_JS.contains("aria-pressed"));
    assert!(WEBVIEW_AUTO_APPROVE_WATCHER_JS.contains("visibleDialogs"));
    assert!(WEBVIEW_AUTO_APPROVE_WATCHER_JS.contains("EMPTY_PANEL_RE"));
    assert!(!WEBVIEW_AUTO_APPROVE_WATCHER_JS.contains("querySelectorAll('*')"));
    assert!(!WEBVIEW_AUTO_APPROVE_WATCHER_JS.contains("'style'"));
  }

  #[test]
  fn protocol_auto_approve_excludes_negative_always_and_matches_chinese_single() {
    let req_neg = DirectApprovalRequest {
      provider: "hark".to_string(),
      approval_id: "ap-neg".to_string(),
      conversation_id: None,
      dispatch_id: None,
      display_hint: None,
      message_revision: None,
      allow_always_scope: None,
      input_mode: None,
      input_placeholder: None,
      summary: "\u{662F}\u{5426}\u{5141}\u{8BB8}\u{6267}\u{884C}\u{547D}\u{4EE4}".to_string(),
      options: vec![
        DirectApprovalOption {
          label: "\u{59CB}\u{7EC8}\u{4E0D}\u{5141}\u{8BB8}".to_string(),
          decision: "always_block".to_string(),
          destructive: false,
        },
        DirectApprovalOption {
          label: "Always reject".to_string(),
          decision: "reject_forever".to_string(),
          destructive: false,
        },
        DirectApprovalOption {
          label: "\u{5141}\u{8BB8}".to_string(),
          decision: "\u{5141}\u{8BB8}".to_string(),
          destructive: false,
        },
      ],
    };
    assert_eq!(
      pick_protocol_auto_approve_decision(&ProviderId::hark(), &req_neg).as_deref(),
      Some("\u{5141}\u{8BB8}")
    );
  }

  #[test]
  fn cache_user_upload_attachments_caps_text_preview_at_1500_chars() {
    let tmp = std::env::temp_dir().join(format!("maam-cap-test-{}", Uuid::new_v4().simple()));
    let _ = std::fs::create_dir_all(&tmp);
    let long_text = "\u{6D4B}\u{8BD5}\u{5B57}\u{7B26}".repeat(1200);
    let att = crate::protocol_client::DirectUploadAttachment {
      name: "big.pdf".to_string(),
      mime_type: "application/pdf".to_string(),
      data_base64: base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b"%PDF-1.4\n"),
      size: 9,
      local_path: None,
      extracted_text: Some(long_text),
    };
    let cached = SessionManager::cache_user_upload_attachments(&tmp, &[att]).expect("cache");
    let preview = cached[0].text_preview.as_deref().unwrap_or("");
    assert_eq!(preview.chars().count(), 1500);
    let _ = std::fs::remove_dir_all(&tmp);
  }
