use rw_schema::{ScenarioBundle, SchedulePlan, SimInstant};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BankWaveSyncStatus {
    pub bank_id: String,
    pub total_connections: usize,
    pub total_pax: u64,
    pub saved_pax: u64,
    pub mean_transfer_slack_mins: f64,
    pub critical_inbound_flight: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BankSyncReport {
    pub scenario_id: String,
    pub banks: Vec<BankWaveSyncStatus>,
    pub overall_save_rate_pct: f64,
}

/// Evaluates bank-wave synchronization quality across all directed passenger transfer waves.
pub fn analyze_bank_synchronization(scenario: &ScenarioBundle, plan: &SchedulePlan) -> BankSyncReport {
    let conn_bank: BTreeMap<&str, &str> = scenario
        .connections
        .iter()
        .map(|c| (c.connection_id.as_str(), c.bank_id.as_str()))
        .collect();

    let mut grouped: BTreeMap<String, Vec<&rw_schema::ConnectionOutcome>> = BTreeMap::new();
    for co in &plan.connection_outcomes {
        let bank = conn_bank
            .get(co.connection_id.as_str())
            .copied()
            .unwrap_or("UNBANKED");
        grouped.entry(bank.to_string()).or_default().push(co);
    }

    let mut banks = Vec::with_capacity(grouped.len());
    let mut sum_pax = 0u64;
    let mut sum_saved = 0u64;

    for (bank_id, list) in grouped {
        let total_connections = list.len();
        let total_pax: u64 = list.iter().map(|c| c.passenger_count as u64).sum();
        let saved_pax: u64 = list
            .iter()
            .filter(|c| c.saved)
            .map(|c| c.passenger_count as u64)
            .sum();
        sum_pax += total_pax;
        sum_saved += saved_pax;

        let slacks: Vec<f64> = list
            .iter()
            .filter(|c| c.available_transfer_secs >= 0)
            .map(|c| ((c.available_transfer_secs - c.required_mct_secs) as f64) / 60.0)
            .collect();
        let mean_slack = if slacks.is_empty() {
            0.0
        } else {
            slacks.iter().sum::<f64>() / slacks.len() as f64
        };

        let critical_inbound = list
            .iter()
            .filter(|c| !c.saved)
            .max_by_key(|c| c.recourse_cost)
            .map(|c| c.inbound_flight_id.clone());

        banks.push(BankWaveSyncStatus {
            bank_id,
            total_connections,
            total_pax,
            saved_pax,
            mean_transfer_slack_mins: mean_slack,
            critical_inbound_flight: critical_inbound,
        });
    }

    let overall_save_rate_pct = if sum_pax == 0 {
        100.0
    } else {
        (sum_saved as f64 / sum_pax as f64) * 100.0
    };

    let _ = SimInstant(0);
    BankSyncReport {
        scenario_id: scenario.scenario_id.clone(),
        banks,
        overall_save_rate_pct,
    }
}
