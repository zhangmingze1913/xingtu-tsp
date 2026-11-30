//! Multi-terminal JT/T 808 registration/auth/heartbeat load probe.
//!
//! This measures gateway connection + SQLite registration/auth, not telemetry
//! ingestion. Each virtual terminal registers (0x0100), reads the 0x8100 auth
//! code, authenticates (0x0102), then keeps the connection open with 0x0002.
//!
//! Usage:
//!   TSP_JT808_ADDR=127.0.0.1:18080 TSP_LOAD_TERMINALS=100 \
//!     cargo run --release --bin jt808-load

use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};
use xingtu_tsp::jt808::{
    codec::encode_location_response, Frame, MSG_HEARTBEAT, MSG_LOCATION_REPORT,
    MSG_REGISTER_RESPONSE, MSG_TERMINAL_AUTH, MSG_TERMINAL_REGISTER,
};
use xingtu_tsp::{build_frame, parse_frame};

fn registration_body() -> Vec<u8> {
    let mut body = Vec::with_capacity(37);
    body.extend_from_slice(&[0, 1, 0, 1]); // province/city
    body.extend_from_slice(b"LOAD0"); // manufacturer, 5 bytes
    body.extend_from_slice(b"LOAD-MODEL-0000000000"); // 20 bytes
    body.extend_from_slice(b"0000000"); // terminal id, 7 bytes
    body.push(0); // plate color
    body
}

async fn exchange(
    stream: &mut TcpStream,
    msg_id: u16,
    phone: &str,
    serial: u16,
    body: &[u8],
    timeout: Duration,
) -> Result<Frame, Box<dyn std::error::Error + Send + Sync>> {
    let frame = build_frame(msg_id, phone, serial, body)?;
    stream.write_all(&frame).await?;
    let mut buffer = [0u8; 4096];
    let read = tokio::time::timeout(timeout, stream.read(&mut buffer)).await??;
    if read == 0 {
        return Err("connection closed".into());
    }
    Ok(parse_frame(&buffer[..read])?)
}

#[derive(Clone)]
struct Provisioner {
    client: reqwest::Client,
    base: String,
    token: String,
    lock: Arc<tokio::sync::Mutex<()>>,
}

impl Provisioner {
    async fn login(
        base: &str,
        username: &str,
        password: &str,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let client = reqwest::Client::new();
        let response = client
            .post(format!("{base}/api/auth/login"))
            .json(&serde_json::json!({"username": username, "password": password}))
            .send()
            .await?;
        let status = response.status();
        let body: serde_json::Value = response.json().await?;
        if !status.is_success() {
            return Err(format!("admin login failed: {status} {body}").into());
        }
        let token = body
            .get("token")
            .or_else(|| body.get("access_token"))
            .and_then(|value| value.as_str())
            .ok_or("login response has no token")?
            .to_string();
        Ok(Self {
            client,
            base: base.trim_end_matches('/').to_string(),
            token,
            lock: Arc::new(tokio::sync::Mutex::new(())),
        })
    }

    async fn provision(
        &self,
        phone: &str,
        index: usize,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let _guard = self.lock.lock().await;
        let vin = format!("LTEST{index:012}");
        let plate = format!("测A{index:05}");
        let response = self
            .client
            .post(format!("{}/api/vehicles", self.base))
            .bearer_auth(&self.token)
            .json(&serde_json::json!({
                "vin": vin,
                "plate_no": plate,
                "model": "LOAD",
                "org_name": "LOAD"
            }))
            .send()
            .await?;
        let status = response.status();
        let body: serde_json::Value = response.json().await?;
        if !status.is_success() {
            return Err(format!("create vehicle {vin} failed: {status} {body}").into());
        }
        let vehicle_id = body
            .get("id")
            .or_else(|| body.get("vehicle").and_then(|vehicle| vehicle.get("id")))
            .and_then(|value| value.as_str())
            .ok_or("create vehicle response has no id")?;
        let mut last_error = String::new();
        for attempt in 0..5 {
            let response = self
                .client
                .post(format!("{}/api/terminals/{phone}/bind", self.base))
                .bearer_auth(&self.token)
                .json(&serde_json::json!({"vehicle_id": vehicle_id}))
                .send()
                .await?;
            let status = response.status();
            if status.is_success() {
                return Ok(());
            }
            last_error = response.text().await.unwrap_or_default();
            if status.as_u16() < 500 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100 * (attempt + 1))).await;
        }
        Err(format!("bind {phone} failed: {last_error}").into())
    }
}

fn phone_for(start_index: usize, index: usize) -> String {
    format!("99000{:07}", start_index + index)
}

#[allow(clippy::too_many_arguments)]
async fn terminal(
    address: String,
    start_index: usize,
    index: usize,
    heartbeats: usize,
    locations: usize,
    location_interval: Duration,
    hold: Duration,
    timeout: Duration,
    stagger: Duration,
    provisioner: Option<Arc<Provisioner>>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    if !stagger.is_zero() {
        tokio::time::sleep(stagger * index as u32).await;
    }
    let phone = phone_for(start_index, index);
    let mut stream = TcpStream::connect(&address).await?;
    stream.set_nodelay(true)?;

    let registration = exchange(
        &mut stream,
        MSG_TERMINAL_REGISTER,
        &phone,
        1,
        &registration_body(),
        timeout,
    )
    .await?;
    if registration.msg_id != MSG_REGISTER_RESPONSE || registration.body.len() < 4 {
        return Err(format!("{phone}: bad 0x8100 response").into());
    }
    if registration.body[2] != 0 {
        return Err(format!("{phone}: registration result {}", registration.body[2]).into());
    }
    let auth = String::from_utf8_lossy(&registration.body[3..])
        .trim_matches('\0')
        .trim()
        .to_string();
    let authenticated = exchange(
        &mut stream,
        MSG_TERMINAL_AUTH,
        &phone,
        2,
        auth.as_bytes(),
        timeout,
    )
    .await?;
    if authenticated.body.get(2).copied().unwrap_or(1) != 0 {
        return Err(format!("{phone}: auth rejected").into());
    }
    if let Some(provisioner) = &provisioner {
        provisioner.provision(&phone, start_index + index).await?;
    }

    for serial in 0..heartbeats {
        let ack = exchange(
            &mut stream,
            MSG_HEARTBEAT,
            &phone,
            (3 + serial) as u16,
            &[],
            timeout,
        )
        .await?;
        if ack.body.get(2).copied().unwrap_or(1) != 0 {
            return Err(format!("{phone}: heartbeat rejected").into());
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    for index in 0..locations {
        let ts = chrono::Utc::now().to_rfc3339();
        let body = encode_location_response(31.2304, 121.4737, 30.0, 90.0, true, &ts);
        let mut ack = exchange(
            &mut stream,
            MSG_LOCATION_REPORT,
            &phone,
            (1000 + index) as u16,
            &body,
            timeout,
        )
        .await?;
        for attempt in 0..3 {
            if ack.body.get(2).copied().unwrap_or(1) == 0 {
                break;
            }
            // Binding propagation and SQLite write contention can reject the
            // first point; retry with a short backoff.
            tokio::time::sleep(Duration::from_millis(300 * (attempt + 1))).await;
            ack = exchange(
                &mut stream,
                MSG_LOCATION_REPORT,
                &phone,
                (2000 + index * 4 + attempt as usize) as u16,
                &body,
                timeout,
            )
            .await?;
        }
        if ack.body.get(2).copied().unwrap_or(1) != 0 {
            return Err(format!("{phone}: location rejected").into());
        }
        if !location_interval.is_zero() {
            tokio::time::sleep(location_interval).await;
        }
    }
    if !hold.is_zero() {
        tokio::time::sleep(hold).await;
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let address = std::env::var("TSP_JT808_ADDR").unwrap_or_else(|_| "127.0.0.1:18080".into());
    let terminals: usize = std::env::var("TSP_LOAD_TERMINALS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(100);
    let heartbeats: usize = std::env::var("TSP_LOAD_HEARTBEATS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(3);
    let timeout_secs: u64 = std::env::var("TSP_LOAD_TIMEOUT_SECS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(15);
    let timeout = Duration::from_secs(timeout_secs);
    let hold = Duration::from_secs(
        std::env::var("TSP_LOAD_HOLD_SECS")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(0),
    );
    let stagger_ms: u64 = std::env::var("TSP_LOAD_STAGGER_MS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let stagger = Duration::from_millis(stagger_ms);
    let locations: usize = std::env::var("TSP_LOAD_LOCATIONS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let location_interval = Duration::from_millis(
        std::env::var("TSP_LOAD_LOCATION_INTERVAL_MS")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(1000),
    );
    let provision = std::env::var("TSP_LOAD_PROVISION")
        .map(|value| matches!(value.as_str(), "1" | "true" | "on" | "yes"))
        .unwrap_or(false);
    let api_url =
        std::env::var("TSP_LOAD_API_URL").unwrap_or_else(|_| "http://127.0.0.1:8090".into());
    let provisioner = if provision {
        let username = std::env::var("TSP_LOAD_ADMIN_USER").unwrap_or_else(|_| "admin".into());
        let password =
            std::env::var("TSP_LOAD_ADMIN_PASSWORD").unwrap_or_else(|_| "admin123".into());
        Some(Arc::new(
            Provisioner::login(&api_url, &username, &password).await?,
        ))
    } else {
        None
    };
    let start_index: usize = std::env::var("TSP_LOAD_START_INDEX")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    println!(
        "JT808 load: {terminals} terminals from {start_index}, {heartbeats} heartbeats, {locations} locations, gateway {address}"
    );
    if locations > 0 {
        println!(
            "WARNING: TSP_LOAD_LOCATIONS requires TSP_LOAD_PROVISION=true or pre-bound terminals; unbound terminals will fail 0x0200"
        );
    }
    let ok = Arc::new(AtomicUsize::new(0));
    let failed = Arc::new(AtomicUsize::new(0));
    let mut tasks = Vec::with_capacity(terminals);
    for index in 0..terminals {
        let address = address.clone();
        let provisioner = provisioner.clone();
        let ok = ok.clone();
        let failed = failed.clone();
        tasks.push(tokio::spawn(async move {
            match terminal(
                address,
                start_index,
                index,
                heartbeats,
                locations,
                location_interval,
                hold,
                timeout,
                stagger,
                provisioner,
            )
            .await
            {
                Ok(()) => {
                    ok.fetch_add(1, Ordering::Relaxed);
                }
                Err(error) => {
                    failed.fetch_add(1, Ordering::Relaxed);
                    eprintln!("terminal {index} failed: {error}");
                }
            }
        }));
    }
    for task in tasks {
        let _ = task.await;
    }
    println!(
        "JT808 load done: ok={} failed={}",
        ok.load(Ordering::Relaxed),
        failed.load(Ordering::Relaxed)
    );
    Ok(())
}
