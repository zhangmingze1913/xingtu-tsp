//! Location report/batch ingestion.

use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) async fn ingest_location(
    state: &AppState,
    frame: &Frame,
    location: &LocationData,
    authenticated: bool,
    peer: &str,
    sessions: &mut HashSet<String>,
    terminal_vehicles: &mut HashMap<String, String>,
    _out_tx: &mpsc::Sender<Vec<u8>>,
) -> u8 {
    if !authenticated {
        tracing::debug!(terminal = %frame.terminal_id, "location before authentication rejected");
        return 1;
    }
    let vehicle_id = if let Some(vehicle_id) = terminal_vehicles.get(&frame.terminal_id) {
        vehicle_id.clone()
    } else {
        let Some(terminal) = terminal_for(state, &frame.terminal_id).await else {
            tracing::debug!(terminal = %frame.terminal_id, "location from unknown terminal");
            return 1;
        };
        let Some(vehicle_id) = terminal.vehicle_id else {
            tracing::debug!(terminal = %frame.terminal_id, "terminal is not bound to a vehicle");
            return 1;
        };
        terminal_vehicles.insert(frame.terminal_id.clone(), vehicle_id.clone());
        vehicle_id
    };
    // Redis session ownership is connection-scoped: refresh it on the first
    // location, not on every point. Heartbeats refresh the TTL separately.
    if !sessions.contains(frame.terminal_id.as_str()) {
        sessions.insert(frame.terminal_id.clone());
        state
            .cluster
            .register_session(&frame.terminal_id, peer)
            .await;
    }
    // 0x0002 owns the terminal heartbeat write. A location report must not
    // issue one UPDATE per point at 100k msg/s; the cluster session below
    // still marks the terminal online for routing.
    let sample = LocationSample {
        vehicle_id,
        ts: if location.ts.is_empty() {
            now_iso()
        } else {
            location.ts.clone()
        },
        lat: location.lat,
        lon: location.lon,
        speed: location.speed,
        heading: location.heading,
        ignition: location.ignition,
        soc: None,
        odometer_km: location.mileage_km,
        source: "jt808".to_string(),
        extra_json: location.extra_json.clone(),
    };
    if state
        .db
        .telemetry_exists(&sample.vehicle_id, &sample.ts)
        .await
        .unwrap_or(false)
    {
        state
            .metrics
            .telemetry_duplicates
            .fetch_add(1, Ordering::Relaxed);
        return 0;
    }
    match services::telemetry::ingest(state, sample).await {
        Ok(Some(_)) => {
            tracing::debug!(terminal = %frame.terminal_id, "JT808 location ingested");
            0
        }
        Ok(None) => 1,
        Err(error) => {
            tracing::warn!(%error, "JT808 location ingest failed");
            2
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn ingest_batch(
    state: &AppState,
    frame: &Frame,
    locations: &[LocationData],
    authenticated: bool,
    peer: &str,
    sessions: &mut HashSet<String>,
    terminal_vehicles: &mut HashMap<String, String>,
    _out_tx: &mpsc::Sender<Vec<u8>>,
) -> u8 {
    if !authenticated {
        return 1;
    }
    let vehicle_id = if let Some(vehicle_id) = terminal_vehicles.get(&frame.terminal_id) {
        vehicle_id.clone()
    } else {
        let Some(terminal) = terminal_for(state, &frame.terminal_id).await else {
            return 1;
        };
        let Some(vehicle_id) = terminal.vehicle_id else {
            return 1;
        };
        terminal_vehicles.insert(frame.terminal_id.clone(), vehicle_id.clone());
        vehicle_id
    };
    // Redis session ownership is connection-scoped: refresh it on the first
    // location, not on every point. Heartbeats refresh the TTL separately.
    if !sessions.contains(frame.terminal_id.as_str()) {
        sessions.insert(frame.terminal_id.clone());
        state
            .cluster
            .register_session(&frame.terminal_id, peer)
            .await;
    }
    // Heartbeat persistence is handled by 0x0002; locations only update
    // session ownership and telemetry.

    let timestamps: Vec<String> = locations
        .iter()
        .map(|location| {
            if location.ts.is_empty() {
                now_iso()
            } else {
                location.ts.clone()
            }
        })
        .collect();
    let existing = state
        .db
        .existing_telemetry_timestamps(&vehicle_id, &timestamps)
        .await
        .unwrap_or_default();
    let mut samples = Vec::with_capacity(locations.len());
    let mut seen = HashSet::new();
    for (location, ts) in locations.iter().zip(timestamps) {
        if !seen.insert(ts.clone()) {
            state
                .metrics
                .telemetry_duplicates
                .fetch_add(1, Ordering::Relaxed);
            continue;
        }
        if existing.contains(&ts) {
            state
                .metrics
                .telemetry_duplicates
                .fetch_add(1, Ordering::Relaxed);
            continue;
        }
        samples.push(LocationSample {
            vehicle_id: vehicle_id.clone(),
            ts,
            lat: location.lat,
            lon: location.lon,
            speed: location.speed,
            heading: location.heading,
            ignition: location.ignition,
            soc: None,
            odometer_km: location.mileage_km,
            source: "jt808".to_string(),
            extra_json: location.extra_json.clone(),
        });
    }
    if samples.is_empty() {
        return 0;
    }
    match services::telemetry::ingest_batch(state, samples).await {
        Ok(outcomes) if outcomes.iter().any(Option::is_some) => 0,
        Ok(_) => 1,
        Err(error) => {
            tracing::warn!(%error, "JT808 batch ingest failed");
            2
        }
    }
}
