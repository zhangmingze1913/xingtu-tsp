use axum::{
    extract::State,
    http::{header, HeaderName, HeaderValue, Method, Request},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Router,
};
use tower_http::{
    compression::CompressionLayer,
    cors::CorsLayer,
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};

use super::{
    alerts, analytics, api_keys, audit, auth, branding, cluster, commands, dashboard, gb32960,
    geofences, health, integrations, media, openapi, orgs, ota, ota_batches, resellers, security,
    telemetry, terminal_downlink, terminals, trips, users, vehicle_activation, vehicle_keys,
    vehicle_shadow, vehicles, webhooks, ws,
};
use crate::{error::AppError, state::AppState};

pub fn build_router(state: AppState) -> Router {
    let api = Router::new()
        .route("/health", get(health::health))
        .route("/openapi.json", get(openapi::spec))
        .route("/branding", get(branding::get))
        .route("/api-keys", get(api_keys::list).post(api_keys::create))
        .route("/api-keys/{id}", axum::routing::delete(api_keys::revoke))
        .route("/api-keys/{id}/rotate", post(api_keys::rotate))
        .route("/api-keys/{id}/usage", get(api_keys::usage))
        .route("/usage/org", get(api_keys::org_usage))
        .route("/usage/reseller/{parent}", get(api_keys::reseller_usage))
        .route("/resellers", get(resellers::list).post(resellers::assign))
        .route("/orgs/{org}", axum::routing::delete(orgs::purge))
        .route(
            "/resellers/{parent}/{child}",
            axum::routing::delete(resellers::remove),
        )
        .route("/webhooks", get(webhooks::list).post(webhooks::create))
        .route("/webhooks/{id}", axum::routing::delete(webhooks::delete))
        .route("/webhooks/{id}/test", post(webhooks::test))
        .route("/webhooks/{id}/deliveries", get(webhooks::deliveries))
        .route(
            "/webhooks/{id}/deliveries/{delivery_id}/replay",
            post(webhooks::replay),
        )
        .route("/branding/{org}", put(branding::put))
        .route("/ready", get(health::ready))
        .route("/metrics", get(cluster::metrics))
        .route("/cluster/status", get(cluster::status))
        .route("/auth/login", post(auth::login))
        .route("/auth/refresh", post(auth::refresh))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/me", get(auth::me))
        .route("/users", get(users::list).post(users::create))
        .route(
            "/users/{id}",
            axum::routing::patch(users::update).delete(users::delete),
        )
        .route(
            "/users/{id}/password",
            axum::routing::put(users::reset_password),
        )
        .route("/dashboard", get(dashboard::overview))
        .route("/analytics/operations", get(analytics::operations))
        .route("/vehicles", get(vehicles::list).post(vehicles::create))
        .route("/vehicles/export", get(vehicles::export))
        .route("/vehicles/map", get(vehicles::map))
        .route("/vehicles/nearby", get(vehicles::nearby))
        .route(
            "/vehicles/{id}/keys",
            get(vehicle_keys::list).post(vehicle_keys::create),
        )
        .route(
            "/vehicles/{id}/keys/{key_id}",
            axum::routing::delete(vehicle_keys::revoke),
        )
        .route(
            "/vehicles/{id}/keys/{key_id}/renew",
            post(vehicle_keys::renew),
        )
        .route(
            "/vehicles/{id}/keys/{key_id}/rotate",
            post(vehicle_keys::rotate),
        )
        .route(
            "/vehicles/{id}/key-commands",
            post(vehicle_keys::key_command),
        )
        .route("/vehicles/{id}/shadow", get(vehicle_shadow::get))
        .route(
            "/vehicles/{id}/shadow/desired",
            axum::routing::put(vehicle_shadow::put_desired),
        )
        .route(
            "/vehicles/{id}/shadow/reported",
            post(vehicle_shadow::put_reported),
        )
        .route("/vehicles/{id}/ota", get(ota::list).post(ota::create))
        .route(
            "/ota/batches",
            get(ota_batches::list).post(ota_batches::create),
        )
        .route("/ota/batches/{id}", get(ota_batches::get))
        .route("/ota/batches/{id}/cancel", post(ota_batches::cancel))
        .route("/ota/batches/{id}/pause", post(ota_batches::pause))
        .route("/ota/batches/{id}/resume", post(ota_batches::resume))
        .route("/ota/batches/{id}/retry", post(ota_batches::retry))
        .route("/ota/batches/{id}/rollback", post(ota_batches::rollback))
        .route("/ota/batches/{id}/gray", post(ota_batches::gray))
        .route("/ota/batches/{id}/export", get(ota_batches::export))
        .route("/ota/batches/{id}/approve", post(ota_batches::approve))
        .route("/ota/batches/{id}/reject", post(ota_batches::reject))
        .route("/vehicles/{id}/ota/{job_id}/report", post(ota::report))
        .route(
            "/vehicles/{id}/activation",
            get(vehicle_activation::get).post(vehicle_activation::issue),
        )
        .route(
            "/vehicles/{id}/activate",
            post(vehicle_activation::activate),
        )
        .route(
            "/vehicles/{id}/owners",
            get(vehicle_activation::owners).post(vehicle_activation::bind_owner),
        )
        .route(
            "/vehicles/{id}/owners/{user_id}/transfer",
            post(vehicle_activation::transfer_owner),
        )
        .route(
            "/vehicles/{id}/owner-candidates",
            get(vehicle_activation::owner_candidates),
        )
        .route(
            "/vehicles/{id}/owners/{user_id}",
            axum::routing::delete(vehicle_activation::unbind_owner),
        )
        .route(
            "/vehicles/{id}",
            get(vehicles::get)
                .patch(vehicles::update)
                .delete(vehicles::delete),
        )
        .route("/vehicles/{id}/trajectory", get(telemetry::trajectory))
        .route(
            "/vehicles/{id}/trajectory/export",
            get(telemetry::trajectory_export),
        )
        .route("/vehicles/{id}/trips", get(vehicles::trips))
        .route(
            "/vehicles/{id}/commands",
            get(commands::list_commands).post(commands::create_command),
        )
        .route(
            "/vehicles/{id}/pii",
            axum::routing::delete(vehicles::erase_pii),
        )
        .route("/vehicles/{id}/terminal", post(vehicles::bind_terminal))
        .route("/telemetry", post(telemetry::ingest))
        .route("/gb32960/ingest", post(gb32960::ingest_frame))
        .route("/gb32960/devices", get(gb32960::list_devices))
        .route(
            "/gb32960/devices/{vin}",
            axum::routing::put(gb32960::set_device),
        )
        .route("/trips", get(trips::list))
        .route("/trips/export", get(trips::export))
        .route("/trips/{id}", get(trips::get))
        .route("/geofences", get(geofences::list).post(geofences::create))
        .route(
            "/geofences/{id}",
            get(geofences::get)
                .patch(geofences::update)
                .delete(geofences::delete),
        )
        .route("/alerts", get(alerts::list))
        .route("/alerts/export", get(alerts::export))
        .route("/alerts/ack-all", post(alerts::ack_all))
        .route("/alerts/{id}/ack", post(alerts::ack))
        .route("/commands", get(commands::list))
        .route("/commands/{id}", get(commands::get))
        .route("/audit", get(audit::list))
        .route("/security/compliance", get(security::compliance))
        .route("/media/sample.mp4", get(media::sample_mp4))
        .route("/media/live/{sim}/{channel}", get(media::live_mp4))
        .route(
            "/media/sessions/{sim}/{channel}",
            axum::routing::delete(media::close_session),
        )
        .route(
            "/media/live/{sim}/{channel}/stream",
            get(media::live_stream),
        )
        .route("/media/sessions", get(media::sessions))
        .route("/media/archive", get(media::archive_list))
        .route("/media/archive/playback", get(media::archive_playback))
        .route("/media/archive/{*key}", get(media::archive_get))
        .route("/audit/export", get(audit::export))
        .route("/integrations/standards", get(integrations::standards))
        .route(
            "/integrations/timeseries/reconcile",
            get(integrations::timeseries_reconcile),
        )
        .route(
            "/integrations/timeseries/reconciliations",
            get(integrations::timeseries_reconciliations),
        )
        .route(
            "/integrations/timeseries/reconciliations/export",
            get(integrations::timeseries_reconciliations_export),
        )
        .route(
            "/integrations/timeseries/reconciliations/export/page",
            get(integrations::timeseries_reconciliations_export_page),
        )
        .route(
            "/integrations/timeseries/reconciliations/export/jobs",
            axum::routing::post(integrations::start_reconciliation_export_job),
        )
        .route(
            "/integrations/timeseries/reconciliations/export/jobs/{id}",
            get(integrations::reconciliation_export_job),
        )
        .route(
            "/integrations/timeseries/reconciliations/export/jobs/{id}/download",
            get(integrations::download_reconciliation_export_job),
        )
        .route(
            "/integrations/timeseries/reconciliations/export/jobs/{id}/cancel",
            axum::routing::post(integrations::cancel_reconciliation_export_job),
        )
        .route(
            "/integrations/timeseries/reconciliations/export/jobs/{id}/retry",
            axum::routing::post(integrations::retry_reconciliation_export_job),
        )
        .route(
            "/integrations/timeseries/reconciliations/export/jobs/{id}/resume",
            axum::routing::post(integrations::resume_reconciliation_export_job),
        )
        .route(
            "/integrations/timeseries/reconciliations/export/download/{token}",
            get(integrations::download_reconciliation_export_by_token),
        )
        .route(
            "/integrations/timeseries/spool",
            get(integrations::timeseries_spool),
        )
        .route(
            "/integrations/timeseries/spool/replay",
            axum::routing::post(integrations::timeseries_spool_replay),
        )
        .route("/terminals", get(terminals::list))
        .route("/terminals/export", get(terminals::export))
        .route("/terminals/{id}", get(terminals::get))
        .route("/terminals/{id}/bind", post(terminals::bind))
        .route(
            "/terminals/{phone}/parameters",
            get(terminal_downlink::get_parameters).post(terminal_downlink::set_parameters),
        )
        .route(
            "/terminals/{phone}/attributes",
            get(terminal_downlink::get_attributes).post(terminal_downlink::query_attributes),
        )
        .route(
            "/terminals/{phone}/parameters/history",
            get(terminal_downlink::parameter_history),
        )
        .route(
            "/terminals/{phone}/parameters/diff",
            get(terminal_downlink::parameter_diff),
        )
        .route(
            "/terminals/{phone}/parameters/retry",
            post(terminal_downlink::retry_parameters),
        )
        .route(
            "/terminals/{phone}/control",
            post(terminal_downlink::control),
        )
        .route(
            "/terminals/{phone}/vehicle-control",
            post(terminal_downlink::vehicle_control),
        )
        .route(
            "/terminals/{phone}/downlinks/{serial}",
            get(terminal_downlink::downlink_status),
        )
        .route(
            "/terminals/{phone}/query-location",
            post(terminal_downlink::query_location),
        )
        .route(
            "/terminals/{phone}/query-parameters",
            post(terminal_downlink::query_parameters),
        )
        .route(
            "/terminals/{phone}/query-all-parameters",
            post(terminal_downlink::query_all_parameters),
        )
        .route(
            "/terminals/{phone}/text",
            post(terminal_downlink::text_command),
        )
        .route(
            "/terminals/{phone}/temp-tracking",
            get(terminal_downlink::get_temp_tracking).post(terminal_downlink::temp_tracking),
        )
        .route(
            "/terminals/{phone}/link-test",
            get(terminal_downlink::get_link_test).post(terminal_downlink::link_test),
        )
        .route(
            "/terminals/{phone}/alarm-ack",
            post(terminal_downlink::alarm_ack),
        )
        .route("/ws", get(ws::ws_handler))
        .fallback(api_not_found)
        .with_state(state.clone());

    let index = state.config.web_dir.join("index.html");
    let static_site = ServeDir::new(&state.config.web_dir).fallback(ServeFile::new(index));

    let mut cors = CorsLayer::new()
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            "x-api-key".parse().unwrap(),
        ]);
    if !state.config.cors_origins.is_empty() {
        let origins: Vec<HeaderValue> = state
            .config
            .cors_origins
            .iter()
            .filter_map(|origin| HeaderValue::from_str(origin).ok())
            .collect();
        cors = cors.allow_origin(origins);
    }

    let jwks = Router::new()
        .route("/.well-known/jwks.json", get(auth::jwks))
        .route("/media", get(media::player))
        .with_state(state.clone());

    Router::new()
        .merge(jwks)
        .nest("/api", api)
        .fallback_service(static_site)
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            crate::metrics::count_http,
        ))
        .layer(CompressionLayer::new())
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            security_headers,
        ))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            csrf_guard,
        ))
}

fn content_security_policy() -> &'static str {
    static CSP: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    CSP.get_or_init(|| {
        let hashes = crate::api::media::inline_script_hashes().join(" ");
        format!(
            "default-src 'self'; script-src 'self' {hashes}; style-src 'self' 'unsafe-inline'; img-src 'self' data: https:; connect-src 'self' ws: wss:; font-src 'self' data:; object-src 'none'; base-uri 'self'; frame-ancestors 'self'"
        )
    })
    .as_str()
}

async fn csrf_guard(
    State(_state): State<AppState>,
    request: Request<axum::body::Body>,
    next: Next,
) -> Response {
    let method = request.method().clone();
    let unsafe_method = matches!(
        method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    );
    let path = request.uri().path();
    if unsafe_method
        && path != "/api/auth/login"
        && request.headers().get(header::AUTHORIZATION).is_none()
        && crate::auth::access_cookie(request.headers()).is_some()
    {
        let cookie = crate::auth::cookie_value(request.headers(), "tsp_csrf");
        let supplied = request
            .headers()
            .get("x-csrf-token")
            .and_then(|value| value.to_str().ok())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        if cookie.is_none() || supplied.is_none() || cookie != supplied {
            return AppError::forbidden("CSRF 校验失败").into_response();
        }
    }
    next.run(request).await
}

async fn security_headers(
    State(state): State<AppState>,
    request: Request<axum::body::Body>,
    next: Next,
) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(content_security_policy()),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::X_FRAME_OPTIONS,
        HeaderValue::from_static("SAMEORIGIN"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("geolocation=(self), camera=(), microphone=()"),
    );
    if state.config.production {
        headers.insert(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=31536000; includeSubDomains"),
        );
    }
    response
}

async fn api_not_found() -> AppError {
    AppError::not_found("接口不存在")
}
