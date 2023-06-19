use rw_schema::{SimInstant, WakeCategory};
use serde::{Deserialize, Serialize};

/// 7-stage aircraft turnaround critical-path breakdown from AIBT to TOBT.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnaroundStageBreakdown {
    pub tail_id: String,
    pub wake: WakeCategory,
    pub in_block: SimInstant,
    pub deboarding_end: SimInstant,
    pub cabin_cleaning_end: SimInstant,
    pub catering_end: SimInstant,
    pub fueling_end: SimInstant,
    pub baggage_load_end: SimInstant,
    pub boarding_end: SimInstant,
    pub ready_for_pushback: SimInstant,
    pub total_critical_path_secs: i64,
}

/// Computes the 7-stage turnaround critical-path schedule where cleaning/catering/fueling
/// run in parallel after deboarding, followed by sequential boarding & pushback readiness.
pub fn compute_turnaround_critical_path(
    tail_id: &str,
    wake: WakeCategory,
    in_block: SimInstant,
    winter_factor_pct: u32,
) -> TurnaroundStageBreakdown {
    let scale = (winter_factor_pct.max(100)) as i64;
    let (deb, cln, cat, fuel, bag, brd) = match wake {
        WakeCategory::SuperHeavy => (900, 1_500, 1_800, 1_650, 2_100, 1_800),
        WakeCategory::UpperHeavy => (720, 1_200, 1_500, 1_350, 1_680, 1_500),
        WakeCategory::LowerHeavy => (600, 1_020, 1_260, 1_140, 1_440, 1_320),
        _ => (420, 600, 720, 660, 840, 900),
    };

    let deboarding_end = in_block.add_secs(deb);
    let cabin_cleaning_end = deboarding_end.add_secs((cln * scale) / 100);
    let catering_end = deboarding_end.add_secs((cat * scale) / 100);
    let fueling_end = deboarding_end.add_secs((fuel * scale) / 100);
    let baggage_load_end = deboarding_end.add_secs((bag * scale) / 100);

    let ground_ready = cabin_cleaning_end
        .max(catering_end)
        .max(fueling_end);
    let boarding_end = ground_ready.add_secs(brd);
    let ready_for_pushback = boarding_end.max(baggage_load_end).add_secs(180);

    TurnaroundStageBreakdown {
        tail_id: tail_id.to_string(),
        wake,
        in_block,
        deboarding_end,
        cabin_cleaning_end,
        catering_end,
        fueling_end,
        baggage_load_end,
        boarding_end,
        ready_for_pushback,
        total_critical_path_secs: ready_for_pushback.diff_secs(in_block),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn superheavy_turnaround_exceeds_narrowbody_critical_path() {
        let t0 = SimInstant::from_hms(0, 8, 0, 0);
        let a380 = compute_turnaround_critical_path("G-XLEA", WakeCategory::SuperHeavy, t0, 100);
        let a320 = compute_turnaround_critical_path("G-EUUA", WakeCategory::UpperMedium, t0, 100);
        assert!(a380.total_critical_path_secs > a320.total_critical_path_secs);
        assert!(a320.total_critical_path_secs >= 2_000);
    }
}
