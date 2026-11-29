use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use civic1_integrations::{
    build_official_email_payload, AuthorityRecord, CapabilityLevel, PacketInput,
};
use civic1_workers::{
    CircuitState, EmailError, EmailTransport, InMemoryOutboxStore, LettreSmtpTransport,
    NewOutboxItem, OutboundEmail, OutboxError, OutboxStatus, OutboxStore, OutboxWorker, SmtpConfig,
    WorkerConfig,
};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use uuid::Uuid;

fn bmc_authority() -> AuthorityRecord {
    AuthorityRecord {
        id: "IN-OD-BBSR-BMC".to_string(),
        official_name: "Bhubaneswar Municipal Corporation".to_string(),
        submission_capability_level: CapabilityLevel::B,
        verified_email: Some("grievance@bmc.gov.in".to_string()),
        official_grievance_portal: Some("https://janasunani.odisha.gov.in".to_string()),
    }
}

fn sample_outbox_item(idem: &str, now: DateTime<Utc>) -> NewOutboxItem {
    let auth = bmc_authority();
    let input = PacketInput {
        civic1_code: format!("CIVIC1-BBSR-{idem}"),
        title: "Waterlogging in Jayadev Vihar".to_string(),
        structured_description: "Stormwater drain blocked near Jayadev Vihar square.".to_string(),
        category_id: "drainage".to_string(),
        location_summary: "Jayadev Vihar, Bhubaneswar, Odisha".to_string(),
        evidence_hashes: vec!["deadbeef".to_string()],
        idempotency_key: idem.to_string(),
        citizen_confirmed: true,
    };
    let payload = build_official_email_payload(&auth, &input).unwrap();
    NewOutboxItem {
        grievance_id: Uuid::new_v4(),
        authority_id: auth.id,
        capability_level: CapabilityLevel::B,
        channel: "official_email".to_string(),
        idempotency_key: idem.to_string(),
        recipient_email: Some(payload.to_email.clone()),
        payload: serde_json::to_value(&payload).unwrap(),
        max_attempts: Some(5),
        next_retry_at: Some(now),
    }
}

struct FailingTransport {
    attempts: AtomicUsize,
}

#[async_trait]
impl EmailTransport for FailingTransport {
    async fn send_email(&self, _msg: &OutboundEmail) -> Result<(), EmailError> {
        self.attempts.fetch_add(1, Ordering::SeqCst);
        Err(EmailError::Transport(
            "simulated smtp 421 temporary failure".to_string(),
        ))
    }
}

struct FlakyTransport {
    fail_until_attempt: usize,
    attempts: AtomicUsize,
    sent: Mutex<Vec<OutboundEmail>>,
}

#[async_trait]
impl EmailTransport for FlakyTransport {
    async fn send_email(&self, msg: &OutboundEmail) -> Result<(), EmailError> {
        let attempt = self.attempts.fetch_add(1, Ordering::SeqCst) + 1;
        if attempt <= self.fail_until_attempt {
            Err(EmailError::Transport(format!(
                "transient failure #{attempt}"
            )))
        } else {
            self.sent.lock().unwrap().push(msg.clone());
            Ok(())
        }
    }
}

#[test]
fn smtp_config_parses_env_lookup() {
    let mut vars = HashMap::new();
    vars.insert("SMTP_HOST", "smtp.example.org");
    vars.insert("SMTP_PORT", "2525");
    vars.insert("SMTP_USERNAME", "civic1");
    vars.insert("SMTP_PASSWORD", "secret");
    vars.insert("SMTP_FROM_ADDRESS", "noreply@civic1.in");
    vars.insert("SMTP_TLS", "true");
    vars.insert("SMTP_TIMEOUT_SECS", "15");

    let cfg = SmtpConfig::from_lookup(|k| vars.get(k).map(|v| (*v).to_string())).unwrap();
    assert_eq!(cfg.host, "smtp.example.org");
    assert_eq!(cfg.port, 2525);
    assert_eq!(cfg.username.as_deref(), Some("civic1"));
    assert_eq!(cfg.password.as_deref(), Some("secret"));
    assert_eq!(cfg.from_address, "noreply@civic1.in");
    assert!(cfg.use_tls);
    assert_eq!(cfg.timeout_secs, 15);
}

#[tokio::test]
async fn outbox_enforces_idempotency_key_uniqueness() {
    let store = InMemoryOutboxStore::new();
    let now = Utc::now();
    store
        .enqueue(sample_outbox_item("idem-dup-1", now))
        .await
        .unwrap();
    let err = store
        .enqueue(sample_outbox_item("idem-dup-1", now))
        .await
        .unwrap_err();
    assert!(matches!(err, OutboxError::DuplicateIdempotencyKey(k) if k == "idem-dup-1"));
}

#[tokio::test]
async fn outbox_worker_retries_with_exponential_backoff_and_dead_letters_at_five() {
    let store = Arc::new(InMemoryOutboxStore::new());
    let transport = Arc::new(FailingTransport {
        attempts: AtomicUsize::new(0),
    });
    let config = WorkerConfig {
        batch_size: 10,
        max_attempts: 5,
        // Keep circuit threshold high so we test all 5 retry attempts directly.
        circuit_failure_threshold: 10,
        circuit_cooldown_secs: 60,
    };
    let worker = OutboxWorker::new(store.clone(), transport.clone(), config);

    let mut t = Utc::now();
    let item = store
        .enqueue(sample_outbox_item("idem-dlq-1", t))
        .await
        .unwrap();

    // Expected backoff sequence for attempts 0, 1, 2, 3: 30s, 60s, 120s, 240s; attempt 4 -> dead_letter.
    let expected_waits = [30i64, 60, 120, 240];
    for (idx, wait) in expected_waits.iter().enumerate() {
        let report = worker.run_once(t).await.unwrap();
        assert_eq!(report.retried, 1, "attempt {idx} should retry");
        assert_eq!(report.dead_lettered, 0);

        let updated = store.get(item.id).await.unwrap().unwrap();
        assert_eq!(updated.status, OutboxStatus::Pending);
        assert_eq!(updated.retry_count, (idx + 1) as u32);
        assert_eq!(updated.next_retry_at, t + Duration::seconds(*wait));
        assert!(updated
            .error_detail
            .as_deref()
            .unwrap()
            .contains("simulated smtp 421"));

        // Running 1 second early should claim nothing.
        let early = worker
            .run_once(updated.next_retry_at - Duration::seconds(1))
            .await
            .unwrap();
        assert_eq!(early.claimed, 0);

        t = updated.next_retry_at;
    }

    // 5th attempt exhausts max_attempts=5 and transitions to dead_letter.
    let final_report = worker.run_once(t).await.unwrap();
    assert_eq!(final_report.dead_lettered, 1);
    assert_eq!(final_report.retried, 0);

    let dead = store.get(item.id).await.unwrap().unwrap();
    assert_eq!(dead.status, OutboxStatus::DeadLetter);
    assert_eq!(dead.retry_count, 5);
    assert_eq!(transport.attempts.load(Ordering::SeqCst), 5);
}

#[tokio::test]
async fn circuit_breaker_opens_defers_without_burning_retries_and_recovers() {
    let store = Arc::new(InMemoryOutboxStore::new());
    let transport = Arc::new(FlakyTransport {
        fail_until_attempt: 2,
        attempts: AtomicUsize::new(0),
        sent: Mutex::new(Vec::new()),
    });
    let config = WorkerConfig {
        batch_size: 10,
        max_attempts: 5,
        circuit_failure_threshold: 2,
        circuit_cooldown_secs: 45,
    };
    let worker = OutboxWorker::new(store.clone(), transport.clone(), config);

    let t0 = Utc::now();
    let item1 = store
        .enqueue(sample_outbox_item("idem-cb-1", t0))
        .await
        .unwrap();
    let item2 = store
        .enqueue(sample_outbox_item("idem-cb-2", t0))
        .await
        .unwrap();

    // Both items fail once -> 2 consecutive failures -> circuit opens for IN-OD-BBSR-BMC.
    let r1 = worker.run_once(t0).await.unwrap();
    assert_eq!(r1.retried, 2);
    assert!(matches!(
        worker.circuit_breaker().state_of("IN-OD-BBSR-BMC"),
        CircuitState::Open { .. }
    ));

    // A third item due immediately while circuit is Open is deferred without incrementing retry_count.
    let item3 = store
        .enqueue(sample_outbox_item("idem-cb-3", t0))
        .await
        .unwrap();
    let r2 = worker.run_once(t0 + Duration::seconds(5)).await.unwrap();
    assert_eq!(r2.deferred_circuit_open, 1);
    let item3_after = store.get(item3.id).await.unwrap().unwrap();
    assert_eq!(item3_after.status, OutboxStatus::Pending);
    assert_eq!(item3_after.retry_count, 0);
    assert!(item3_after
        .error_detail
        .as_deref()
        .unwrap()
        .contains("circuit open"));

    // After cooldown (45s) + retry backoff (30s -> >=45s), half-open probe succeeds and closes circuit.
    let t_recover = t0 + Duration::seconds(60);
    let r3 = worker.run_once(t_recover).await.unwrap();
    assert_eq!(r3.delivered, 3);
    assert!(matches!(
        worker.circuit_breaker().state_of("IN-OD-BBSR-BMC"),
        CircuitState::Closed {
            consecutive_failures: 0
        }
    ));

    assert_eq!(
        store.get(item1.id).await.unwrap().unwrap().status,
        OutboxStatus::Delivered
    );
    assert_eq!(
        store.get(item2.id).await.unwrap().unwrap().status,
        OutboxStatus::Delivered
    );
    assert_eq!(
        store.get(item3.id).await.unwrap().unwrap().status,
        OutboxStatus::Delivered
    );
    assert_eq!(transport.sent.lock().unwrap().len(), 3);
}

#[tokio::test]
async fn e2e_smtp_sink_delivers_real_email_and_transitions_outbox_to_delivered() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let captured_mail = Arc::new(Mutex::new(Vec::<String>::new()));
    let captured_clone = captured_mail.clone();

    let server_handle = tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let (read_half, mut write_half) = socket.into_split();
        let mut reader = BufReader::new(read_half);

        write_half
            .write_all(b"220 civic1-smtp-sink ESMTP\r\n")
            .await
            .unwrap();

        let mut in_data = false;
        let mut data_buf = String::new();
        let mut line = String::new();

        loop {
            line.clear();
            let n = reader.read_line(&mut line).await.unwrap();
            if n == 0 {
                break;
            }
            if in_data {
                if line == ".\r\n" || line == ".\n" {
                    in_data = false;
                    captured_clone.lock().unwrap().push(data_buf.clone());
                    data_buf.clear();
                    write_half
                        .write_all(b"250 2.0.0 Ok: queued\r\n")
                        .await
                        .unwrap();
                } else {
                    data_buf.push_str(&line);
                }
                continue;
            }

            let upper = line.trim().to_ascii_uppercase();
            if upper.starts_with("EHLO") || upper.starts_with("HELO") {
                write_half
                    .write_all(b"250-civic1-smtp-sink\r\n250 OK\r\n")
                    .await
                    .unwrap();
            } else if upper.starts_with("MAIL FROM:") || upper.starts_with("RCPT TO:") {
                write_half.write_all(b"250 2.1.0 Ok\r\n").await.unwrap();
            } else if upper == "DATA" {
                in_data = true;
                write_half
                    .write_all(b"354 End data with <CR><LF>.<CR><LF>\r\n")
                    .await
                    .unwrap();
            } else if upper == "QUIT" {
                write_half.write_all(b"221 2.0.0 Bye\r\n").await.unwrap();
                break;
            } else {
                write_half.write_all(b"250 Ok\r\n").await.unwrap();
            }
        }
    });

    let smtp_cfg = SmtpConfig {
        host: addr.ip().to_string(),
        port: addr.port(),
        username: None,
        password: None,
        from_address: "grievances@civic1.local".to_string(),
        use_tls: false,
        timeout_secs: 5,
    };
    let transport = Arc::new(LettreSmtpTransport::from_config(&smtp_cfg).unwrap());
    let store = Arc::new(InMemoryOutboxStore::new());
    let worker = OutboxWorker::new(store.clone(), transport, WorkerConfig::default());

    let now = Utc::now();
    let item = store
        .enqueue(sample_outbox_item("idem-e2e-1", now))
        .await
        .unwrap();
    assert_eq!(item.status, OutboxStatus::Pending);

    let report = worker.run_once(now).await.unwrap();
    assert_eq!(report.claimed, 1);
    assert_eq!(report.delivered, 1);
    assert_eq!(report.retried, 0);
    assert_eq!(report.dead_lettered, 0);

    let updated = store.get(item.id).await.unwrap().unwrap();
    assert_eq!(updated.status, OutboxStatus::Delivered);
    assert!(updated.delivered_at.is_some());
    assert!(updated.error_detail.is_none());

    server_handle.await.unwrap();

    let messages = captured_mail.lock().unwrap();
    assert_eq!(messages.len(), 1);
    let normalized = messages[0].replace("=\r\n", "").replace("\r\n", " ");
    assert!(normalized.contains("grievance@bmc.gov.in"));
    assert!(normalized.contains("CIVIC1-BBSR-idem-e2e-1"));
    assert!(normalized.contains("Waterlogging in Jayadev Vihar"));
    assert!(normalized.contains("delivered_unacknowledged"));
}
