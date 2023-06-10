use crate::error::{ErrorCode, ErrorSeverity, RwError, RwResult};
use crate::evidence::{ScheduleMetrics, SchedulePlan};
use crate::version::check_schema_version;

/// Verifies internal arithmetic and structural consistency of ScheduleMetrics against assignments.
pub fn check_metrics_internal_consistency(plan: &SchedulePlan) -> RwResult<()> {
    check_schema_version(&plan.schema_version)?;
    let m: &ScheduleMetrics = &plan.metrics;

    if m.completed_arrivals + m.completed_departures + m.cancelled_flights != m.total_flights {
        return Err(RwError::new(
            ErrorCode::ValidationFailed,
            ErrorSeverity::HardConstraintViolation,
            format!(
                "flight accounting mismatch: {} arr + {} dep + {} cx != {} total",
                m.completed_arrivals, m.completed_departures, m.cancelled_flights, m.total_flights
            ),
        ));
    }

    if m.connections_saved_pax + m.connections_missed_pax != m.connections_total_pax {
        return Err(RwError::new(
            ErrorCode::ConnectionMathMismatch,
            ErrorSeverity::HardConstraintViolation,
            format!(
                "connection pax mismatch: {} saved + {} missed != {} total",
                m.connections_saved_pax, m.connections_missed_pax, m.connections_total_pax
            ),
        ));
    }

    if !(0.0..=1.000001).contains(&m.carrier_fairness_jain) {
        return Err(RwError::validation(format!(
            "carrier_fairness_jain {} outside [0, 1]",
            m.carrier_fairness_jain
        )));
    }
    if !(0.0..=1.000001).contains(&m.carrier_delay_gini) {
        return Err(RwError::validation(format!(
            "carrier_delay_gini {} outside [0, 1]",
            m.carrier_delay_gini
        )));
    }

    let active = m.completed_arrivals + m.completed_departures;
    if active != plan.assignments.iter().filter(|a| !a.cancelled).count() {
        return Err(RwError::validation(
            "active flight count disagrees with non-cancelled assignment rows",
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::version::{ENGINE_VERSION, SCHEMA_VERSION};

    #[test]
    fn catches_inconsistent_connection_pax_totals() {
        let mut plan = SchedulePlan {
            schema_version: SCHEMA_VERSION.into(),
            engine_version: ENGINE_VERSION.into(),
            scenario_id: "c".into(),
            input_sha256: "h".into(),
            policy: crate::evidence::PolicyKind::Nominal,
            branch_id: "B".into(),
            assignments: vec![],
            connection_outcomes: vec![],
            metrics: ScheduleMetrics {
                total_flights: 0,
                completed_arrivals: 0,
                completed_departures: 0,
                cancelled_flights: 0,
                infeasible_flights: 0,
                total_delay_minutes: 0,
                mean_delay_minutes: 0.0,
                p95_delay_minutes: 0.0,
                max_delay_minutes: 0,
                schedule_churn_count: 0,
                total_churn_minutes: 0,
                connections_total_pax: 100,
                connections_saved_pax: 60,
                connections_missed_pax: 30,
                missed_connection_recourse_cost: 0,
                night_movements_count: 0,
                night_qc_milli_used: 0,
                carrier_fairness_jain: 1.0,
                carrier_delay_gini: 0.0,
                total_objective_cost: 0,
                cvar95_recourse_cost: 0,
            },
            epoch_traces: vec![],
            solver_wall_ms: 0,
            plan_sha256: String::new(),
        };
        assert!(check_metrics_internal_consistency(&plan).is_err());
        plan.metrics.connections_missed_pax = 40;
        assert!(check_metrics_internal_consistency(&plan).is_ok());
    }
}
