use crate::airport::{NightCycleWeek, NightQuotaPolicy, PhysicalRunway, QuotaCountBand};
use crate::calibration::IataSeason;
use crate::error::{ErrorCode, ErrorSeverity, RwError, RwResult};
use crate::evidence::FlightAssignment;
use crate::flight::FlightLeg;
use crate::time::SimInstant;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Multi-day night curfew & Quota Count (QC) balance sheet across core night sessions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NightSessionEntry {
    pub session_day: i64,
    pub cycle_week: NightCycleWeek,
    pub movement_count: u32,
    pub qc_milli_used: u64,
    pub early_morning_shoulder_count: u32,
    pub late_evening_count: u32,
    pub non_preferred_runway_count: u32,
    pub banned_qc_violations: u32,
    pub pre_0430_arrival_violations: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NightQuotaLedger {
    pub season: IataSeason,
    pub policy: NightQuotaPolicy,
    pub sessions: Vec<NightSessionEntry>,
    pub total_night_movements: u32,
    pub total_qc_milli: u64,
    pub seasonal_remaining_movements: i64,
    pub annual_remaining_movements: i64,
    pub compliant: bool,
}

impl NightQuotaLedger {
    pub fn build(
        season: IataSeason,
        policy: &NightQuotaPolicy,
        flights: &[FlightLeg],
        assignments: &[FlightAssignment],
        prior_season_used_movements: u32,
        prior_annual_used_movements: u32,
    ) -> RwResult<Self> {
        policy.validate()?;
        let f_map: BTreeMap<&str, &FlightLeg> =
            flights.iter().map(|f| (f.flight_id.as_str(), f)).collect();
        let mut by_session: BTreeMap<i64, NightSessionEntry> = BTreeMap::new();

        for a in assignments {
            if a.cancelled {
                continue;
            }
            let Some(&f) = f_map.get(a.flight_id.as_str()) else {
                continue;
            };
            let t = a.touchdown_or_takeoff_time;
            if !policy.is_in_core_night(t) && !policy.violates_voluntary_early_arrival(t) {
                continue;
            }
            let tod = t.time_of_day_secs();
            let session_day = if tod < SimInstant::DAY_SECS / 2 {
                t.day_index() - 1
            } else {
                t.day_index()
            };
            let entry = by_session.entry(session_day).or_insert(NightSessionEntry {
                session_day,
                cycle_week: policy.night_cycle_week,
                movement_count: 0,
                qc_milli_used: 0,
                early_morning_shoulder_count: 0,
                late_evening_count: 0,
                non_preferred_runway_count: 0,
                banned_qc_violations: 0,
                pre_0430_arrival_violations: 0,
            });
            entry.movement_count += 1;
            entry.qc_milli_used += f.qc_band.weight_milli();
            if tod >= 4 * 3600 + 30 * 60 && tod < 6 * 3600 {
                entry.early_morning_shoulder_count += 1;
            } else if tod >= 23 * 3600 + 30 * 60 {
                entry.late_evening_count += 1;
            }
            if f.kind == crate::wake::MovementKind::Arrival {
                if policy.violates_voluntary_early_arrival(t) {
                    entry.pre_0430_arrival_violations += 1;
                }
                if a.runway != policy.night_cycle_week.preferred_landing_runway() {
                    entry.non_preferred_runway_count += 1;
                }
            }
            if f.qc_band.banned_in_core_night() {
                entry.banned_qc_violations += 1;
            }
        }

        let sessions: Vec<NightSessionEntry> = by_session.into_values().collect();
        let total_night_movements: u32 = sessions.iter().map(|s| s.movement_count).sum();
        let total_qc_milli: u64 = sessions.iter().map(|s| s.qc_milli_used).sum();

        let seasonal_cap = match season {
            IataSeason::Summer => 3_250i64,
            IataSeason::Winter => 2_550i64,
        };
        let seasonal_remaining_movements =
            seasonal_cap - (prior_season_used_movements as i64 + total_night_movements as i64);
        let annual_remaining_movements = policy.annual_movement_cap as i64
            - (prior_annual_used_movements as i64 + total_night_movements as i64);

        let compliant = sessions.iter().all(|s| {
            s.movement_count <= policy.daily_movement_cap
                && s.qc_milli_used <= policy.daily_qc_budget_milli
                && s.banned_qc_violations == 0
                && s.pre_0430_arrival_violations == 0
        }) && seasonal_remaining_movements >= 0
            && annual_remaining_movements >= 0;

        Ok(Self {
            season,
            policy: policy.clone(),
            sessions,
            total_night_movements,
            total_qc_milli,
            seasonal_remaining_movements,
            annual_remaining_movements,
            compliant,
        })
    }

    pub fn require_compliant(&self) -> RwResult<()> {
        if !self.compliant {
            return Err(RwError::new(
                ErrorCode::CurfewQuotaExceeded,
                ErrorSeverity::HardConstraintViolation,
                format!(
                    "night quota ledger non-compliant (total_moves={}, total_qc_milli={}, seasonal_rem={})",
                    self.total_night_movements, self.total_qc_milli, self.seasonal_remaining_movements
                ),
            ));
        }
        Ok(())
    }
}

pub fn max_qc_points_for_band(band: QuotaCountBand) -> &'static str {
    match band {
        QuotaCountBand::Qc0 => "QC/0",
        QuotaCountBand::Qc0125 => "QC/0.125",
        QuotaCountBand::Qc025 => "QC/0.25",
        QuotaCountBand::Qc05 => "QC/0.5",
        QuotaCountBand::Qc1 => "QC/1",
        QuotaCountBand::Qc2 => "QC/2",
        QuotaCountBand::Qc4 => "QC/4",
        QuotaCountBand::Qc8 => "QC/8 (Night Banned)",
        QuotaCountBand::Qc16 => "QC/16 (Night Banned)",
    }
}

pub fn night_preferred_landing_runway(week: NightCycleWeek) -> PhysicalRunway {
    week.preferred_landing_runway()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::airport::TerminalId;
    use crate::flight::ProvenanceTag;
    use crate::wake::{MovementKind, WakeCategory};

    #[test]
    fn ledger_tracks_early_morning_shoulder_and_rejects_banned_qc8() {
        let pol = NightQuotaPolicy {
            night_window_start_tod_secs: 23 * 3600 + 30 * 60,
            night_window_end_tod_secs: 6 * 3600,
            voluntary_earliest_arrival_tod_secs: 4 * 3600 + 30 * 60,
            daily_movement_cap: 18,
            daily_qc_budget_milli: 18_000,
            seasonal_movement_cap: 2550,
            annual_movement_cap: 5800,
            night_cycle_week: NightCycleWeek::Week1WestNorth,
            allow_emergency_dispensation: false,
        };
        let f = FlightLeg {
            flight_id: "N1".into(),
            callsign: "BAW010".into(),
            carrier_code: "BAW".into(),
            kind: MovementKind::Arrival,
            wake: WakeCategory::UpperHeavy,
            qc_band: QuotaCountBand::Qc1,
            tail_id: "G-1".into(),
            terminal: TerminalId::T5B,
            origin_or_dest_iata: "SIN".into(),
            scheduled_time: SimInstant::from_hms(0, 4, 45, 0),
            earliest_feasible_time: SimInstant::from_hms(0, 4, 30, 0),
            latest_feasible_time: SimInstant::from_hms(0, 6, 30, 0),
            preferred_runway: Some(PhysicalRunway::North),
            passenger_count: 280,
            is_long_haul: true,
            is_protected_lifeline: false,
            bank_wave_id: None,
            cancellation_cost: 50_000,
            delay_cost_per_min: 200,
            provenance: ProvenanceTag::PublicAggregateSynthetic,
        };
        let a = FlightAssignment {
            flight_id: "N1".into(),
            runway: PhysicalRunway::North,
            assigned_time: SimInstant::from_hms(0, 4, 45, 0),
            touchdown_or_takeoff_time: SimInstant::from_hms(0, 4, 45, 0),
            in_or_out_block_time: SimInstant::from_hms(0, 4, 52, 0),
            assigned_terminal: TerminalId::T5B,
            assigned_tail_id: "G-1".into(),
            deicing_secs: 0,
            cancelled: false,
            was_frozen: false,
            churned: false,
            decision_known_at: SimInstant(0),
            delay_secs: 0,
            occupancy_end_time: SimInstant::from_hms(0, 4, 45, 54),
        };
        let ledger = NightQuotaLedger::build(IataSeason::Winter, &pol, &[f.clone()], &[a.clone()], 0, 0).unwrap();
        assert!(ledger.compliant);
        assert_eq!(ledger.total_night_movements, 1);

        let mut f_bad = f;
        f_bad.qc_band = QuotaCountBand::Qc8;
        let bad_ledger = NightQuotaLedger::build(IataSeason::Winter, &pol, &[f_bad], &[a], 0, 0).unwrap();
        assert!(!bad_ledger.compliant);
        assert!(bad_ledger.require_compliant().is_err());
    }
}
