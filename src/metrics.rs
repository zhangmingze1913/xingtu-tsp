use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};

use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};

use crate::{cluster::ClusterStatus, state::AppState};

#[derive(Default)]
pub struct Metrics {
    pub http_requests: AtomicU64,
    pub telemetry_ingested: AtomicU64,
    pub alerts_created: AtomicU64,
    pub commands_created: AtomicU64,
    pub ws_connections: AtomicI64,
    pub jt808_connections: AtomicI64,
    pub jt808_disconnects: AtomicU64,
    pub jt808_rejected_connections: AtomicU64,
    pub terminal_cache_hits: AtomicU64,
    pub terminal_cache_misses: AtomicU64,
    pub jt808_frames: AtomicU64,
    pub jt808_frame_errors: AtomicU64,
    pub jt808_auth_failures: AtomicU64,
    pub telemetry_duplicates: AtomicU64,
    pub offline_sweeps: AtomicU64,
    pub jt808_downlinks: AtomicU64,
}

impl Metrics {
    pub fn render(&self, cluster: &ClusterStatus) -> String {
        let mut out = String::with_capacity(2048);
        out.push_str("# HELP xingtu_http_requests_total Total HTTP requests.\n");
        out.push_str("# TYPE xingtu_http_requests_total counter\n");
        out.push_str(&format!(
            "xingtu_http_requests_total {}\n",
            self.http_requests.load(Ordering::Relaxed)
        ));
        out.push_str("# HELP xingtu_telemetry_ingested_total Accepted location samples.\n");
        out.push_str("# TYPE xingtu_telemetry_ingested_total counter\n");
        out.push_str(&format!(
            "xingtu_telemetry_ingested_total {}\n",
            self.telemetry_ingested.load(Ordering::Relaxed)
        ));
        out.push_str("# HELP xingtu_alerts_created_total Alerts created by rules or devices.\n");
        out.push_str("# TYPE xingtu_alerts_created_total counter\n");
        out.push_str(&format!(
            "xingtu_alerts_created_total {}\n",
            self.alerts_created.load(Ordering::Relaxed)
        ));
        out.push_str("# HELP xingtu_commands_created_total Remote commands accepted.\n");
        out.push_str("# TYPE xingtu_commands_created_total counter\n");
        out.push_str(&format!(
            "xingtu_commands_created_total {}\n",
            self.commands_created.load(Ordering::Relaxed)
        ));
        out.push_str("# HELP xingtu_ws_connections Current WebSocket connections.\n");
        out.push_str("# TYPE xingtu_ws_connections gauge\n");
        out.push_str(&format!(
            "xingtu_ws_connections {}\n",
            self.ws_connections.load(Ordering::Relaxed)
        ));
        out.push_str("# HELP xingtu_jt808_connections Current JT/T 808 TCP connections.\n");
        out.push_str("# TYPE xingtu_jt808_connections gauge\n");
        out.push_str(&format!(
            "xingtu_jt808_connections {}\n",
            self.jt808_connections.load(Ordering::Relaxed)
        ));
        out.push_str("# HELP xingtu_jt808_rejected_connections_total JT/T 808 connections rejected by the process cap.\n");
        out.push_str("# TYPE xingtu_jt808_rejected_connections_total counter\n");
        out.push_str(&format!(
            "xingtu_jt808_rejected_connections_total {}\n",
            self.jt808_rejected_connections.load(Ordering::Relaxed)
        ));
        out.push_str("# HELP xingtu_terminal_cache_hits_total Terminal cache hits.\n");
        out.push_str("# TYPE xingtu_terminal_cache_hits_total counter\n");
        out.push_str(&format!(
            "xingtu_terminal_cache_hits_total {}\n",
            self.terminal_cache_hits.load(Ordering::Relaxed)
        ));
        out.push_str("# HELP xingtu_terminal_cache_misses_total Terminal cache misses.\n");
        out.push_str("# TYPE xingtu_terminal_cache_misses_total counter\n");
        out.push_str(&format!(
            "xingtu_terminal_cache_misses_total {}\n",
            self.terminal_cache_misses.load(Ordering::Relaxed)
        ));
        out.push_str("# HELP xingtu_jt808_disconnects_total JT/T 808 connections closed.\n");
        out.push_str("# TYPE xingtu_jt808_disconnects_total counter\n");
        out.push_str(&format!(
            "xingtu_jt808_disconnects_total {}\n",
            self.jt808_disconnects.load(Ordering::Relaxed)
        ));
        out.push_str("# HELP xingtu_jt808_frames_total JT/T 808 frames parsed.\n");
        out.push_str("# TYPE xingtu_jt808_frames_total counter\n");
        out.push_str(&format!(
            "xingtu_jt808_frames_total {}\n",
            self.jt808_frames.load(Ordering::Relaxed)
        ));
        out.push_str("# HELP xingtu_jt808_frame_errors_total JT/T 808 parse/checksum errors.\n");
        out.push_str("# TYPE xingtu_jt808_frame_errors_total counter\n");
        out.push_str(&format!(
            "xingtu_jt808_frame_errors_total {}\n",
            self.jt808_frame_errors.load(Ordering::Relaxed)
        ));
        out.push_str("# HELP xingtu_jt808_auth_failures_total JT/T 808 authentication failures.\n");
        out.push_str("# TYPE xingtu_jt808_auth_failures_total counter\n");
        out.push_str(&format!(
            "xingtu_jt808_auth_failures_total {}\n",
            self.jt808_auth_failures.load(Ordering::Relaxed)
        ));
        out.push_str("# HELP xingtu_telemetry_duplicates_total Duplicate vehicle/timestamp samples rejected.\n");
        out.push_str("# TYPE xingtu_telemetry_duplicates_total counter\n");
        out.push_str(&format!(
            "xingtu_telemetry_duplicates_total {}\n",
            self.telemetry_duplicates.load(Ordering::Relaxed)
        ));
        out.push_str("# HELP xingtu_offline_sweeps_total Offline sweep runs that changed state.\n");
        out.push_str("# TYPE xingtu_offline_sweeps_total counter\n");
        out.push_str(&format!(
            "xingtu_offline_sweeps_total {}\n",
            self.offline_sweeps.load(Ordering::Relaxed)
        ));
        out.push_str(
            "# HELP xingtu_jt808_downlinks_total JT/T 808 downlink frames sent by APIs.\n",
        );
        out.push_str("# TYPE xingtu_jt808_downlinks_total counter\n");
        out.push_str(&format!(
            "xingtu_jt808_downlinks_total {}\n",
            self.jt808_downlinks.load(Ordering::Relaxed)
        ));
        let archive = crate::media::archive::stats();
        out.push_str(
            "# HELP xingtu_archive_upload_success_total RustFS segment uploads completed.\n",
        );
        out.push_str("# TYPE xingtu_archive_upload_success_total counter\n");
        out.push_str(&format!(
            "xingtu_archive_upload_success_total {}\n",
            archive.upload_success
        ));
        out.push_str("# HELP xingtu_archive_upload_failure_total RustFS segment uploads failed after retries.\n");
        out.push_str("# TYPE xingtu_archive_upload_failure_total counter\n");
        out.push_str(&format!(
            "xingtu_archive_upload_failure_total {}\n",
            archive.upload_failure
        ));
        out.push_str("# HELP xingtu_archive_upload_retries_total RustFS upload retry attempts.\n");
        out.push_str("# TYPE xingtu_archive_upload_retries_total counter\n");
        out.push_str(&format!(
            "xingtu_archive_upload_retries_total {}\n",
            archive.upload_retries
        ));
        out.push_str("# HELP xingtu_archive_segments_dropped_total Media segments dropped without a keyframe.\n");
        out.push_str("# TYPE xingtu_archive_segments_dropped_total counter\n");
        out.push_str(&format!(
            "xingtu_archive_segments_dropped_total {}\n",
            archive.segments_dropped
        ));
        out.push_str(
            "# HELP xingtu_archive_cleanup_deleted_total Expired RustFS objects deleted.\n",
        );
        out.push_str("# TYPE xingtu_archive_cleanup_deleted_total counter\n");
        out.push_str(&format!(
            "xingtu_archive_cleanup_deleted_total {}\n",
            archive.cleanup_deleted
        ));
        out.push_str("# HELP xingtu_archive_playback_success_total Archived segments remuxed for playback.\n");
        out.push_str("# TYPE xingtu_archive_playback_success_total counter\n");
        out.push_str(&format!(
            "xingtu_archive_playback_success_total {}\n",
            archive.playback_success
        ));
        out.push_str(
            "# HELP xingtu_archive_playback_failure_total Archived segment playback failures.\n",
        );
        out.push_str("# TYPE xingtu_archive_playback_failure_total counter\n");
        out.push_str(&format!(
            "xingtu_archive_playback_failure_total {}\n",
            archive.playback_failure
        ));
        out.push_str(
            "# HELP xingtu_archive_upload_spooled_total Failed uploads persisted to disk.\n",
        );
        out.push_str("# TYPE xingtu_archive_upload_spooled_total counter\n");
        out.push_str(&format!(
            "xingtu_archive_upload_spooled_total {}\n",
            archive.upload_spooled
        ));
        out.push_str(
            "# HELP xingtu_archive_spool_replayed_total Spooled uploads replayed successfully.\n",
        );
        out.push_str("# TYPE xingtu_archive_spool_replayed_total counter\n");
        out.push_str(&format!(
            "xingtu_archive_spool_replayed_total {}\n",
            archive.spool_replayed
        ));
        out.push_str(
            "# HELP xingtu_archive_spool_failed_total Failed spool writes (disk full/IO).\n",
        );
        out.push_str("# TYPE xingtu_archive_spool_failed_total counter\n");
        out.push_str(&format!(
            "xingtu_archive_spool_failed_total {}\n",
            archive.spool_failed
        ));
        out.push_str("# HELP xingtu_archive_spool_pending Spooled uploads waiting for replay.\n");
        out.push_str("# TYPE xingtu_archive_spool_pending gauge\n");
        out.push_str(&format!(
            "xingtu_archive_spool_pending {}\n",
            archive.spool_pending
        ));
        out.push_str(
            "# HELP xingtu_archive_playback_cache_hit_total Archive playbacks served from cache.\n",
        );
        out.push_str("# TYPE xingtu_archive_playback_cache_hit_total counter\n");
        out.push_str(&format!(
            "xingtu_archive_playback_cache_hit_total {}\n",
            archive.playback_cache_hit
        ));
        out.push_str("# HELP xingtu_archive_playback_cache_miss_total Archive playbacks that required remux.\n");
        out.push_str("# TYPE xingtu_archive_playback_cache_miss_total counter\n");
        out.push_str(&format!(
            "xingtu_archive_playback_cache_miss_total {}\n",
            archive.playback_cache_miss
        ));
        let tdengine = crate::tdengine::stats();
        out.push_str("# HELP xingtu_vault_k8s_login_ok_total Vault Kubernetes logins succeeded.\n");
        out.push_str("# TYPE xingtu_vault_k8s_login_ok_total counter\n");
        out.push_str(&format!(
            "xingtu_vault_k8s_login_ok_total {}\n",
            crate::vault_keys::VAULT_K8S_LOGIN_OK.load(std::sync::atomic::Ordering::Relaxed)
        ));
        out.push_str(
            "# HELP xingtu_vault_k8s_login_failed_total Vault Kubernetes logins failed.\n",
        );
        out.push_str("# TYPE xingtu_vault_k8s_login_failed_total counter\n");
        out.push_str(&format!(
            "xingtu_vault_k8s_login_failed_total {}\n",
            crate::vault_keys::VAULT_K8S_LOGIN_FAILED.load(std::sync::atomic::Ordering::Relaxed)
        ));
        out.push_str("# HELP xingtu_vault_login_ok_total Vault AppRole logins succeeded.\n");
        out.push_str("# TYPE xingtu_vault_login_ok_total counter\n");
        out.push_str(&format!(
            "xingtu_vault_login_ok_total {}\n",
            crate::vault_keys::VAULT_LOGIN_OK.load(std::sync::atomic::Ordering::Relaxed)
        ));
        out.push_str("# HELP xingtu_vault_login_failed_total Vault AppRole logins failed.\n");
        out.push_str("# TYPE xingtu_vault_login_failed_total counter\n");
        out.push_str(&format!(
            "xingtu_vault_login_failed_total {}\n",
            crate::vault_keys::VAULT_LOGIN_FAILED.load(std::sync::atomic::Ordering::Relaxed)
        ));
        out.push_str("# HELP xingtu_vault_sync_ok_total Vault export key syncs succeeded.\n");
        out.push_str("# TYPE xingtu_vault_sync_ok_total counter\n");
        out.push_str(&format!(
            "xingtu_vault_sync_ok_total {}\n",
            crate::vault_keys::VAULT_SYNC_OK.load(std::sync::atomic::Ordering::Relaxed)
        ));
        out.push_str("# HELP xingtu_vault_sync_failed_total Vault export key syncs failed.\n");
        out.push_str("# TYPE xingtu_vault_sync_failed_total counter\n");
        out.push_str(&format!(
            "xingtu_vault_sync_failed_total {}\n",
            crate::vault_keys::VAULT_SYNC_FAILED.load(std::sync::atomic::Ordering::Relaxed)
        ));
        out.push_str("# HELP xingtu_reconcile_export_alerts_skipped_total Export failure alerts skipped by cooldown.\n");
        out.push_str("# TYPE xingtu_reconcile_export_alerts_skipped_total counter\n");
        out.push_str(&format!(
            "xingtu_reconcile_export_alerts_skipped_total {}\n",
            tdengine.export_alerts_skipped
        ));
        out.push_str(
            "# HELP xingtu_reconcile_export_alerts_sent_total Export failure alerts sent.\n",
        );
        out.push_str("# TYPE xingtu_reconcile_export_alerts_sent_total counter\n");
        out.push_str(&format!(
            "xingtu_reconcile_export_alerts_sent_total {}\n",
            tdengine.export_alerts_sent
        ));
        out.push_str("# HELP xingtu_reconcile_export_alerts_failed_total Export failure alert send failures.\n");
        out.push_str("# TYPE xingtu_reconcile_export_alerts_failed_total counter\n");
        out.push_str(&format!(
            "xingtu_reconcile_export_alerts_failed_total {}\n",
            tdengine.export_alerts_failed
        ));
        out.push_str(
            "# HELP xingtu_reconcile_export_jobs_recovered_total Stale export jobs recovered.\n",
        );
        out.push_str("# TYPE xingtu_reconcile_export_jobs_recovered_total counter\n");
        out.push_str(&format!(
            "xingtu_reconcile_export_jobs_recovered_total {}\n",
            tdengine.export_jobs_recovered
        ));
        out.push_str("# HELP xingtu_reconcile_export_jobs_resumed_total Reconciliation export jobs resumed.\n");
        out.push_str("# TYPE xingtu_reconcile_export_jobs_resumed_total counter\n");
        out.push_str(&format!(
            "xingtu_reconcile_export_jobs_resumed_total {}\n",
            tdengine.export_jobs_resumed
        ));
        out.push_str("# HELP xingtu_reconcile_export_jobs_retried_total Reconciliation export jobs retried.\n");
        out.push_str("# TYPE xingtu_reconcile_export_jobs_retried_total counter\n");
        out.push_str(&format!(
            "xingtu_reconcile_export_jobs_retried_total {}\n",
            tdengine.export_jobs_retried
        ));
        out.push_str("# HELP xingtu_reconcile_export_jobs_started_total Reconciliation export jobs started.\n");
        out.push_str("# TYPE xingtu_reconcile_export_jobs_started_total counter\n");
        out.push_str(&format!(
            "xingtu_reconcile_export_jobs_started_total {}\n",
            tdengine.export_jobs_started
        ));
        out.push_str("# HELP xingtu_reconcile_export_jobs_completed_total Reconciliation export jobs completed.\n");
        out.push_str("# TYPE xingtu_reconcile_export_jobs_completed_total counter\n");
        out.push_str(&format!(
            "xingtu_reconcile_export_jobs_completed_total {}\n",
            tdengine.export_jobs_completed
        ));
        out.push_str(
            "# HELP xingtu_reconcile_export_jobs_failed_total Reconciliation export jobs failed.\n",
        );
        out.push_str("# TYPE xingtu_reconcile_export_jobs_failed_total counter\n");
        out.push_str(&format!(
            "xingtu_reconcile_export_jobs_failed_total {}\n",
            tdengine.export_jobs_failed
        ));
        out.push_str("# HELP xingtu_reconcile_export_jobs_cancelled_total Reconciliation export jobs cancelled.\n");
        out.push_str("# TYPE xingtu_reconcile_export_jobs_cancelled_total counter\n");
        out.push_str(&format!(
            "xingtu_reconcile_export_jobs_cancelled_total {}\n",
            tdengine.export_jobs_cancelled
        ));
        out.push_str(
            "# HELP xingtu_tdengine_history_pruned_total Reconciliation history rows pruned.\n",
        );
        out.push_str("# TYPE xingtu_tdengine_history_pruned_total counter\n");
        out.push_str(&format!(
            "xingtu_tdengine_history_pruned_total {}\n",
            tdengine.history_pruned
        ));
        out.push_str("# HELP xingtu_tdengine_spooled_total TDengine samples persisted after retry exhaustion.\n");
        out.push_str("# TYPE xingtu_tdengine_spooled_total counter\n");
        out.push_str(&format!(
            "xingtu_tdengine_spooled_total {}\n",
            crate::tdengine_spool::SPOOLED.load(std::sync::atomic::Ordering::Relaxed)
        ));
        out.push_str("# HELP xingtu_tdengine_spool_replayed_total Spooled TDengine samples replayed successfully.\n");
        out.push_str("# TYPE xingtu_tdengine_spool_replayed_total counter\n");
        out.push_str(&format!(
            "xingtu_tdengine_spool_replayed_total {}\n",
            crate::tdengine_spool::REPLAYED.load(std::sync::atomic::Ordering::Relaxed)
        ));
        out.push_str(
            "# HELP xingtu_tdengine_spool_pending Spooled TDengine samples waiting for replay.\n",
        );
        out.push_str("# TYPE xingtu_tdengine_spool_pending gauge\n");
        out.push_str(&format!(
            "xingtu_tdengine_spool_pending {}\n",
            crate::tdengine_spool::SPOOL_PENDING.load(std::sync::atomic::Ordering::Relaxed)
        ));
        out.push_str("# HELP xingtu_tdengine_spool_failed_total TDengine spool write failures.\n");
        out.push_str("# TYPE xingtu_tdengine_spool_failed_total counter\n");
        out.push_str(&format!(
            "xingtu_tdengine_spool_failed_total {}\n",
            crate::tdengine_spool::SPOOL_FAILED.load(std::sync::atomic::Ordering::Relaxed)
        ));
        out.push_str(
            "# HELP xingtu_tdengine_reconcile_checks_total TDengine/PG reconciliation checks.\n",
        );
        out.push_str("# TYPE xingtu_tdengine_reconcile_checks_total counter\n");
        out.push_str(&format!(
            "xingtu_tdengine_reconcile_checks_total {}\n",
            tdengine.reconcile_checks
        ));
        out.push_str(
            "# HELP xingtu_tdengine_reconcile_mismatches_total Reconciliation count mismatches.\n",
        );
        out.push_str("# TYPE xingtu_tdengine_reconcile_mismatches_total counter\n");
        out.push_str(&format!(
            "xingtu_tdengine_reconcile_mismatches_total {}\n",
            tdengine.reconcile_mismatches
        ));
        out.push_str(
            "# HELP xingtu_tdengine_alert_sent_total Reconciliation alert webhooks sent.\n",
        );
        out.push_str("# TYPE xingtu_tdengine_alert_sent_total counter\n");
        out.push_str(&format!(
            "xingtu_tdengine_alert_sent_total {}\n",
            tdengine.alerts_sent
        ));
        out.push_str(
            "# HELP xingtu_tdengine_alert_failed_total Reconciliation alert webhook failures.\n",
        );
        out.push_str("# TYPE xingtu_tdengine_alert_failed_total counter\n");
        out.push_str(&format!(
            "xingtu_tdengine_alert_failed_total {}\n",
            tdengine.alerts_failed
        ));
        out.push_str("# HELP xingtu_tdengine_alert_skipped_total Alerts skipped by cooldown.\n");
        out.push_str("# TYPE xingtu_tdengine_alert_skipped_total counter\n");
        out.push_str(&format!(
            "xingtu_tdengine_alert_skipped_total {}\n",
            tdengine.alerts_skipped
        ));
        out.push_str("# HELP xingtu_tdengine_writes_total TDengine samples written.\n");
        out.push_str("# TYPE xingtu_tdengine_writes_total counter\n");
        out.push_str(&format!(
            "xingtu_tdengine_writes_total {}\n",
            tdengine.writes
        ));
        out.push_str(
            "# HELP xingtu_tdengine_failures_total TDengine writes failed after retries.\n",
        );
        out.push_str("# TYPE xingtu_tdengine_failures_total counter\n");
        out.push_str(&format!(
            "xingtu_tdengine_failures_total {}\n",
            tdengine.failures
        ));
        out.push_str("# HELP xingtu_tdengine_retries_total TDengine write retry attempts.\n");
        out.push_str("# TYPE xingtu_tdengine_retries_total counter\n");
        out.push_str(&format!(
            "xingtu_tdengine_retries_total {}\n",
            tdengine.retries
        ));
        out.push_str(
            "# HELP xingtu_tdengine_dropped_total TDengine samples dropped on a full queue.\n",
        );
        out.push_str("# TYPE xingtu_tdengine_dropped_total counter\n");
        out.push_str(&format!(
            "xingtu_tdengine_dropped_total {}\n",
            tdengine.dropped
        ));
        out.push_str("# HELP xingtu_tdengine_queue_depth TDengine write queue depth.\n");
        out.push_str("# TYPE xingtu_tdengine_queue_depth gauge\n");
        out.push_str(&format!(
            "xingtu_tdengine_queue_depth {}\n",
            tdengine.queue_depth
        ));
        out.push_str("# HELP xingtu_cluster_leader Whether this node owns scheduler leadership.\n");
        out.push_str("# TYPE xingtu_cluster_leader gauge\n");
        out.push_str(&format!(
            "xingtu_cluster_leader {}\n",
            if cluster.leader { 1 } else { 0 }
        ));
        out.push_str(
            "# HELP xingtu_cluster_enabled Whether Redis cluster coordination is enabled.\n",
        );
        out.push_str("# TYPE xingtu_cluster_enabled gauge\n");
        out.push_str(&format!(
            "xingtu_cluster_enabled {}\n",
            if cluster.enabled { 1 } else { 0 }
        ));
        out
    }
}

pub async fn count_http(State(state): State<AppState>, request: Request, next: Next) -> Response {
    state.metrics.http_requests.fetch_add(1, Ordering::Relaxed);
    next.run(request).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_includes_archive_counters() {
        let metrics = Metrics::default();
        let cluster = ClusterStatus {
            enabled: false,
            node_id: "test".to_string(),
            leader: false,
            redis_connected: false,
            raft_enabled: false,
            raft_node_id: None,
            raft_leader: None,
            raft_term: 0,
            raft_state: "idle".to_string(),
            raft_last_log: None,
        };
        let text = metrics.render(&cluster);
        assert!(text.contains("xingtu_archive_upload_success_total"));
        assert!(text.contains("xingtu_archive_segments_dropped_total"));
        assert!(text.contains("xingtu_archive_playback_failure_total"));
        assert!(text.contains("xingtu_archive_playback_cache_hit_total"));
        assert!(text.contains("xingtu_archive_spool_pending"));
        assert!(text.contains("xingtu_tdengine_writes_total"));
        assert!(text.contains("xingtu_tdengine_queue_depth"));
        assert!(text.contains("xingtu_tdengine_spool_pending"));
        assert!(text.contains("xingtu_tdengine_reconcile_checks_total"));
        assert!(text.contains("xingtu_tdengine_alert_sent_total"));
        assert!(text.contains("xingtu_tdengine_history_pruned_total"));
        assert!(text.contains("xingtu_reconcile_export_jobs_started_total"));
    }
}
