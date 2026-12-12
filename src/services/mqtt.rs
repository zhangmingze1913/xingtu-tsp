//! Optional MQTT telemetry bridge.
//!
//! Payload contract (JSON):
//! `{"vin":"...","ts":"...","lat":31.2,"lon":121.4,"speed":30,"heading":90,
//!   "ignition":true,"soc":60,"odometer_km":1234.5}`
//!
//! HJ/T 1239 binary frames are not decoded here: the authoritative frame
//! layout is an external dependency.

use std::time::Duration;

use chrono::Utc;
use rumqttc::{AsyncClient, Event, MqttOptions, Packet, QoS};
use serde::Deserialize;
use serde_json::json;

use crate::{models::LocationSample, state::AppState, util::now_iso};

#[derive(Debug, Deserialize)]
pub struct MqttTelemetry {
    pub vin: String,
    pub lat: f64,
    pub lon: f64,
    #[serde(default)]
    pub speed: f64,
    #[serde(default)]
    pub heading: f64,
    #[serde(default)]
    pub ignition: bool,
    pub soc: Option<f64>,
    pub odometer_km: Option<f64>,
    pub ts: Option<String>,
}

pub fn parse_payload(payload: &[u8]) -> Result<MqttTelemetry, String> {
    if payload.len() > 64 * 1024 {
        return Err("payload too large".to_string());
    }
    let message: MqttTelemetry =
        serde_json::from_slice(payload).map_err(|error| format!("invalid MQTT JSON: {error}"))?;
    if message.vin.trim().is_empty() {
        return Err("vin is required".to_string());
    }
    if !(-90.0..=90.0).contains(&message.lat) || !(-180.0..=180.0).contains(&message.lon) {
        return Err("coordinates out of range".to_string());
    }
    if !(0.0..=300.0).contains(&message.speed) {
        return Err("speed out of range".to_string());
    }
    Ok(message)
}

fn parse_url(url: &str) -> Result<(String, u16), String> {
    let rest = url
        .strip_prefix("mqtt://")
        .or_else(|| url.strip_prefix("tcp://"))
        .ok_or_else(|| "TSP_MQTT_URL must start with mqtt:// or tcp://".to_string())?;
    let (host, port) = match rest.rsplit_once(':') {
        Some((host, port)) => (
            host,
            port.parse::<u16>()
                .map_err(|_| "invalid MQTT port".to_string())?,
        ),
        None => (rest, 1883),
    };
    if host.is_empty() {
        return Err("MQTT host is empty".to_string());
    }
    Ok((host.to_string(), port))
}

pub fn spawn(state: AppState) {
    let Ok(url) = std::env::var("TSP_MQTT_URL") else {
        return;
    };
    tokio::spawn(async move {
        if let Err(error) = serve(state, &url).await {
            tracing::error!(%error, "MQTT bridge stopped");
        }
    });
}

async fn serve(state: AppState, url: &str) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let (host, port) = parse_url(url)
        .map_err(|error| -> Box<dyn std::error::Error + Send + Sync> { error.into() })?;
    let client_id = std::env::var("TSP_MQTT_CLIENT_ID")
        .unwrap_or_else(|_| format!("xingtu-tsp-{}", std::process::id()));
    let mut options = MqttOptions::new(client_id, host, port);
    options.set_keep_alive(Duration::from_secs(30));
    if let (Ok(user), Ok(password)) = (
        std::env::var("TSP_MQTT_USERNAME"),
        std::env::var("TSP_MQTT_PASSWORD"),
    ) {
        options.set_credentials(user, password);
    }
    let (client, mut eventloop) = AsyncClient::new(options, 32);
    let topic = std::env::var("TSP_MQTT_TOPIC").unwrap_or_else(|_| "tsp/+/telemetry".to_string());
    client.subscribe(topic, QoS::AtLeastOnce).await?;
    tracing::info!(url, "MQTT telemetry bridge subscribed");
    loop {
        match eventloop.poll().await? {
            Event::Incoming(Packet::Publish(publish)) => {
                let message = match parse_payload(&publish.payload) {
                    Ok(message) => message,
                    Err(error) => {
                        tracing::warn!(%error, topic = %publish.topic, "MQTT payload rejected");
                        continue;
                    }
                };
                let Some(vehicle_id) = state.db.find_vehicle_id_by_vin(&message.vin).await? else {
                    tracing::warn!(vin = %message.vin, "MQTT telemetry for unknown VIN");
                    continue;
                };
                let sample = LocationSample {
                    vehicle_id,
                    ts: message.ts.unwrap_or_else(now_iso),
                    lat: message.lat,
                    lon: message.lon,
                    speed: message.speed,
                    heading: message.heading.rem_euclid(360.0),
                    ignition: message.ignition,
                    soc: message.soc,
                    odometer_km: message.odometer_km,
                    source: "mqtt".to_string(),
                    extra_json: None,
                };
                if let Err(error) = state.db.ingest_location(sample).await {
                    tracing::warn!(%error, vin = %message.vin, "MQTT telemetry ingest failed");
                    continue;
                }
                let ack =
                    json!({"vin": message.vin, "accepted": true, "ts": Utc::now().to_rfc3339()});
                let topic = format!("tsp/{}/ack", message.vin);
                if let Err(error) = client
                    .publish(topic, QoS::AtMostOnce, false, ack.to_string())
                    .await
                {
                    tracing::debug!(%error, "MQTT ack publish failed");
                }
            }
            Event::Incoming(Packet::Disconnect) => {
                tracing::warn!("MQTT broker disconnected");
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_payload_is_validated() {
        let message = parse_payload(
            br#"{"vin":"LSVAA123456789012","lat":31.2,"lon":121.4,"speed":30,"soc":60}"#,
        )
        .expect("payload");
        assert_eq!(message.vin, "LSVAA123456789012");
        assert!(parse_payload(br#"{"vin":"","lat":31,"lon":121}"#).is_err());
        assert!(parse_payload(br#"{"vin":"V","lat":91,"lon":121}"#).is_err());
        assert!(parse_payload(br#"{"vin":"V","lat":31,"lon":121,"speed":400}"#).is_err());
    }

    #[test]
    fn mqtt_urls_are_parsed() {
        assert_eq!(
            parse_url("mqtt://broker:1884").unwrap(),
            ("broker".into(), 1884)
        );
        assert_eq!(parse_url("mqtt://broker").unwrap(), ("broker".into(), 1883));
        assert!(parse_url("http://broker").is_err());
    }
}
