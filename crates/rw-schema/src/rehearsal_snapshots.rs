use crate::audit_trail::{diff_schedule_plans, SchedulePlanDiff};
use crate::error::{ErrorCode, ErrorSeverity, RwError, RwResult};
use crate::evidence::{sha256_hex, PolicyKind, ScheduleMetrics, SchedulePlan};
use crate::time::SimInstant;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Compact bookmark snapshot indexing a rehearsed policy run for interactive workspace diffing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RehearsalBookmark {
    pub bookmark_id: String,
    pub scenario_id: String,
    pub policy: PolicyKind,
    pub branch_id: String,
    pub created_at_epoch_secs: i64,
    pub operator_note: String,
    pub plan_sha256: String,
    pub metrics: ScheduleMetrics,
    pub snapshot_digest: String,
}

/// Complete pairwise rehearsal comparison digest linking metrics deltas and slot-level diffs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BookmarkComparisonDigest {
    pub left_bookmark_id: String,
    pub right_bookmark_id: String,
    pub scenario_match: bool,
    pub saved_pax_delta: i64,
    pub mean_delay_mins_delta: f64,
    pub p95_delay_mins_delta: f64,
    pub churn_delta: i64,
    pub cancel_delta: i64,
    pub cvar95_cost_delta: i64,
    pub plan_diff: SchedulePlanDiff,
}

/// Chronological workspace repository of sealed rehearsal runs enabling reproducible A/B diffs.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RehearsalSnapshotLedger {
    pub schema_tag: String,
    pub bookmarks: Vec<RehearsalBookmark>,
    pub plans_by_bookmark: BTreeMap<String, SchedulePlan>,
}

impl RehearsalSnapshotLedger {
    pub fn new() -> Self {
        Self {
            schema_tag: "RW_SNAPSHOT_LEDGER_V1".to_string(),
            bookmarks: Vec::new(),
            plans_by_bookmark: BTreeMap::new(),
        }
    }

    /// Registers a sealed SchedulePlan snapshot with operator annotation and deterministic digest.
    pub fn record_snapshot(
        &mut self,
        bookmark_id: impl Into<String>,
        operator_note: impl Into<String>,
        recorded_at: SimInstant,
        plan: SchedulePlan,
    ) -> RwResult<&RehearsalBookmark> {
        let id = bookmark_id.into();
        if self.plans_by_bookmark.contains_key(&id) {
            return Err(RwError::validation(format!(
                "bookmark '{}' already recorded in ledger",
                id
            )));
        }
        let digest_input = format!("{}:{}:{}", id, plan.scenario_id, plan.plan_sha256);
        let snap_digest = sha256_hex(digest_input.as_bytes());

        let bm = RehearsalBookmark {
            bookmark_id: id.clone(),
            scenario_id: plan.scenario_id.clone(),
            policy: plan.policy,
            branch_id: plan.branch_id.clone(),
            created_at_epoch_secs: recorded_at.seconds(),
            operator_note: operator_note.into(),
            plan_sha256: plan.plan_sha256.clone(),
            metrics: plan.metrics.clone(),
            snapshot_digest: snap_digest,
        };
        self.plans_by_bookmark.insert(id, plan);
        self.bookmarks.push(bm);
        self.bookmarks
            .last()
            .ok_or_else(|| RwError::validation("failed pushing bookmark"))
    }

    /// Compares two stored snapshots side-by-side and returns exact diffs + KPI deltas.
    pub fn compare_bookmarks(
        &self,
        left_id: &str,
        right_id: &str,
    ) -> RwResult<BookmarkComparisonDigest> {
        let left = self
            .plans_by_bookmark
            .get(left_id)
            .ok_or_else(|| RwError::validation(format!("unknown bookmark '{}'", left_id)))?;
        let right = self
            .plans_by_bookmark
            .get(right_id)
            .ok_or_else(|| RwError::validation(format!("unknown bookmark '{}'", right_id)))?;

        if left.scenario_id != right.scenario_id {
            return Err(RwError::validation(format!(
                "cannot compare bookmarks from different scenarios ('{}' vs '{}')",
                left.scenario_id, right.scenario_id
            )));
        }

        let plan_diff = diff_schedule_plans(left, right)?;
        Ok(BookmarkComparisonDigest {
            left_bookmark_id: left_id.to_string(),
            right_bookmark_id: right_id.to_string(),
            scenario_match: true,
            saved_pax_delta: (right.metrics.connections_saved_pax as i64)
                - (left.metrics.connections_saved_pax as i64),
            mean_delay_mins_delta: right.metrics.mean_delay_minutes - left.metrics.mean_delay_minutes,
            p95_delay_mins_delta: right.metrics.p95_delay_minutes - left.metrics.p95_delay_minutes,
            churn_delta: (right.metrics.schedule_churn_count as i64)
                - (left.metrics.schedule_churn_count as i64),
            cancel_delta: (right.metrics.cancelled_flights as i64)
                - (left.metrics.cancelled_flights as i64),
            cvar95_cost_delta: right.metrics.cvar95_recourse_cost
                - left.metrics.cvar95_recourse_cost,
            plan_diff,
        })
    }

    /// Serializes ledger deterministically to JSON string.
    pub fn to_json_pretty(&self) -> RwResult<String> {
        serde_json::to_string_pretty(self).map_err(|e| {
            RwError::new(
                ErrorCode::SerializationError,
                ErrorSeverity::FatalInput,
                e.to_string(),
            )
        })
    }

    /// Restores ledger and verifies every bookmark digest matches its stored plan hash.
    pub fn from_json_verified(raw: &str) -> RwResult<Self> {
        let ledger: Self = serde_json::from_str(raw).map_err(|e| {
            RwError::new(
                ErrorCode::SerializationError,
                ErrorSeverity::FatalInput,
                e.to_string(),
            )
        })?;
        for bm in &ledger.bookmarks {
            let Some(plan) = ledger.plans_by_bookmark.get(&bm.bookmark_id) else {
                return Err(RwError::new(
                    ErrorCode::ManifestDigestMismatch,
                    ErrorSeverity::HardConstraintViolation,
                    format!("bookmark '{}' missing serialized plan", bm.bookmark_id),
                ));
            };
            let expect = sha256_hex(
                format!("{}:{}:{}", bm.bookmark_id, plan.scenario_id, plan.plan_sha256).as_bytes(),
            );
            if expect != bm.snapshot_digest {
                return Err(RwError::new(
                    ErrorCode::ManifestDigestMismatch,
                    ErrorSeverity::HardConstraintViolation,
                    format!(
                        "bookmark '{}' snapshot digest mismatch (stored {}, computed {})",
                        bm.bookmark_id, bm.snapshot_digest, expect
                    ),
                ));
            }
        }
        Ok(ledger)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::version::{ENGINE_VERSION, SCHEMA_VERSION};

    fn dummy_plan(policy: PolicyKind, saved_pax: u64) -> SchedulePlan {
        SchedulePlan {
            schema_version: SCHEMA_VERSION.to_string(),
            engine_version: ENGINE_VERSION.to_string(),
            scenario_id: "test-sc".to_string(),
            input_sha256: "in".to_string(),
            policy,
            branch_id: "B1".to_string(),
            assignments: vec![],
            connection_outcomes: vec![],
            metrics: ScheduleMetrics {
                total_flights: 10,
                completed_arrivals: 5,
                completed_departures: 5,
                cancelled_flights: 0,
                infeasible_flights: 0,
                total_delay_minutes: 30,
                mean_delay_minutes: 3.0,
                p95_delay_minutes: 8.0,
                max_delay_minutes: 12,
                schedule_churn_count: 1,
                total_churn_minutes: 5,
                connections_total_pax: 200,
                connections_saved_pax: saved_pax,
                connections_missed_pax: 200 - saved_pax,
                missed_connection_recourse_cost: 0,
                night_movements_count: 0,
                night_qc_milli_used: 0,
                carrier_fairness_jain: 0.99,
                carrier_delay_gini: 0.05,
                total_objective_cost: 12_000,
                cvar95_recourse_cost: 1_500,
            },
            epoch_traces: vec![],
            solver_wall_ms: 4,
            plan_sha256: format!("sha-{:?}", policy),
        }
    }

    #[test]
    fn ledger_roundtrips_and_compares_bookmarks_accurately() {
        let mut ledger = RehearsalSnapshotLedger::new();
        ledger
            .record_snapshot(
                "bm-punc",
                "baseline run",
                SimInstant::from_hms(0, 8, 0, 0),
                dummy_plan(PolicyKind::PunctualityOnly, 120),
            )
            .unwrap();
        ledger
            .record_snapshot(
                "bm-rob",
                "robust run",
                SimInstant::from_hms(0, 8, 15, 0),
                dummy_plan(PolicyKind::RollingRobust, 185),
            )
            .unwrap();

        let cmp = ledger.compare_bookmarks("bm-punc", "bm-rob").unwrap();
        assert_eq!(cmp.saved_pax_delta, 65);
        let raw = ledger.to_json_pretty().unwrap();
        let decoded = RehearsalSnapshotLedger::from_json_verified(&raw).unwrap();
        assert_eq!(decoded.bookmarks.len(), 2);
    }
}
