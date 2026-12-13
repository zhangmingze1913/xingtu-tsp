//! HTTP router and transport adapters.

pub mod alerts;
pub mod analytics;
pub mod api_keys;
pub mod audit;
pub mod auth;
pub mod branding;
pub mod cluster;
pub mod commands;
pub mod dashboard;
pub mod gb32960;
pub mod geofences;
pub mod health;
pub mod integrations;
pub mod media;
pub mod openapi;
pub mod orgs;
pub mod ota;
pub mod ota_batches;
pub mod resellers;
pub mod security;
pub mod telemetry;
pub mod terminal_downlink;
pub mod terminals;
pub mod trips;
pub mod users;
pub mod vehicle_activation;
pub mod vehicle_keys;
pub mod vehicle_shadow;
pub mod vehicles;
pub mod webhooks;
pub mod ws;

mod router;

pub(crate) use router::build_router;
