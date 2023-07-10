use crate::evidence::SchedulePlan;
use crate::time::SimInstant;

/// Formats a compact CSV summary of all flight assignments inside a SchedulePlan.
pub fn format_assignments_csv(plan: &SchedulePlan) -> String {
    let mut out = String::from(
        "flight_id,runway,assigned_time,runway_time,block_time,terminal,tail_id,deicing_secs,delay_secs,cancelled,frozen,churned\n",
    );
    for a in &plan.assignments {
        out.push_str(&format!(
            "{},{:?},{},{},{},{:?},{},{},{},{},{},{}\n",
            a.flight_id,
            a.runway,
            a.assigned_time.format_hhmmss(),
            a.touchdown_or_takeoff_time.format_hhmmss(),
            a.in_or_out_block_time.format_hhmmss(),
            a.assigned_terminal,
            a.assigned_tail_id,
            a.deicing_secs,
            a.delay_secs,
            a.cancelled,
            a.was_frozen,
            a.churned
        ));
    }
    out
}

/// Formats a fixed-width ASCII summary table comparing multiple SchedulePlans.
pub fn format_policy_comparison_table(plans: &[SchedulePlan]) -> String {
    let mut out = String::new();
    out.push_str(
        "Policy               | Ops Done | Cancel | Saved Pax | Missed Pax | Mean Del | Churn | Objective\n",
    );
    out.push_str(
        "---------------------+----------+--------+-----------+------------+----------+-------+----------\n",
    );
    for p in plans {
        let m = &p.metrics;
        out.push_str(&format!(
            "{:20} | {:4}/{:<3} | {:6} | {:9} | {:10} | {:6.1}m | {:5} | {:>9}\n",
            p.policy.label(),
            m.completed_arrivals + m.completed_departures,
            m.total_flights,
            m.cancelled_flights,
            m.connections_saved_pax,
            m.connections_missed_pax,
            m.mean_delay_minutes,
            m.schedule_churn_count,
            m.total_objective_cost
        ));
    }
    let _ = SimInstant(0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evidence::{PolicyKind, ScheduleMetrics};
    use crate::version::{ENGINE_VERSION, SCHEMA_VERSION};

    #[test]
    fn csv_and_ascii_formatters_emit_headers_and_rows() {
        let plan = SchedulePlan {
            schema_version: SCHEMA_VERSION.into(),
            engine_version: ENGINE_VERSION.into(),
            scenario_id: "fmt".into(),
            input_sha256: "h".into(),
            policy: PolicyKind::RollingRobust,
            branch_id: "B".into(),
            assignments: vec![],
            connection_outcomes: vec![],
            metrics: ScheduleMetrics {
                total_flights: 10,
                completed_arrivals: 5,
                completed_departures: 5,
                cancelled_flights: 0,
                infeasible_flights: 0,
                total_delay_minutes: 40,
                mean_delay_minutes: 4.0,
                p95_delay_minutes: 9.0,
                max_delay_minutes: 10,
                schedule_churn_count: 2,
                total_churn_minutes: 6,
                connections_total_pax: 100,
                connections_saved_pax: 95,
                connections_missed_pax: 5,
                missed_connection_recourse_cost: 2_000,
                night_movements_count: 0,
                night_qc_milli_used: 0,
                carrier_fairness_jain: 0.99,
                carrier_delay_gini: 0.01,
                total_objective_cost: 12_000,
                cvar95_recourse_cost: 2_000,
            },
            epoch_traces: vec![],
            solver_wall_ms: 5,
            plan_sha256: String::new(),
        };
        assert!(format_assignments_csv(&plan).starts_with("flight_id,runway"));
        assert!(format_policy_comparison_table(&[plan]).contains("rolling_robust"));
    }
}
