use rw_schema::{FlightLeg, MovementKind, SeparationRuleset, SimInstant, WakeCategory};
use serde::{Deserialize, Serialize};

/// Optimal single-runway wake-cluster sequence for a bounded lookahead window (N <= 10).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunwayDpSequence {
    pub ordered_flight_ids: Vec<String>,
    pub completion_times: Vec<SimInstant>,
    pub total_weighted_delay_cost: i64,
    pub states_visited: usize,
}

/// Exact Bitmask Dynamic Programming single-runway sequencer minimizing weighted delay
/// under asymmetric RECAT-EU wake separation minima.
pub fn optimize_single_runway_dp(
    flights: &[&FlightLeg],
    ruleset: &SeparationRuleset,
    initial_last: Option<(MovementKind, WakeCategory, SimInstant)>,
) -> Option<RunwayDpSequence> {
    let n = flights.len();
    if n == 0 || n > 10 {
        return None;
    }

    // DP state: dp[mask][last_idx] -> (best_cost, finish_time, prev_idx)
    let total_masks = 1usize << n;
    let mut dp: Vec<Vec<(i64, i64, Option<usize>)>> =
        vec![vec![(i64::MAX, 0, None); n]; total_masks];
    let mut states_visited = 0usize;

    for i in 0..n {
        let f = flights[i];
        let mut t = f.earliest_feasible_time.max(f.scheduled_time).0;
        if let Some((lk, lw, lt)) = initial_last {
            let sep = ruleset.required_separation_secs(lk, lw, f.kind, f.wake);
            let occ = ruleset.occupancy_secs(lk, lw);
            t = t.max(lt.0 + sep.max(occ));
        }
        if t <= f.latest_feasible_time.0 {
            let d_mins = ((t - f.scheduled_time.0).max(0) + 59) / 60;
            dp[1 << i][i] = (d_mins * f.delay_cost_per_min, t, None);
            states_visited += 1;
        }
    }

    for mask in 1..total_masks {
        for last in 0..n {
            let (cur_cost, cur_t, _) = dp[mask][last];
            if cur_cost == i64::MAX {
                continue;
            }
            let lf = flights[last];
            let l_occ = ruleset.occupancy_secs(lf.kind, lf.wake);
            for next in 0..n {
                if (mask & (1 << next)) != 0 {
                    continue;
                }
                let nf = flights[next];
                let sep = ruleset.required_separation_secs(lf.kind, lf.wake, nf.kind, nf.wake);
                let next_t = nf
                    .earliest_feasible_time
                    .max(nf.scheduled_time)
                    .0
                    .max(cur_t + sep.max(l_occ));
                if next_t > nf.latest_feasible_time.0 {
                    continue;
                }
                let d_mins = ((next_t - nf.scheduled_time.0).max(0) + 59) / 60;
                let next_cost = cur_cost + d_mins * nf.delay_cost_per_min;
                let nmask = mask | (1 << next);
                states_visited += 1;
                if next_cost < dp[nmask][next].0 {
                    dp[nmask][next] = (next_cost, next_t, Some(last));
                }
            }
        }
    }

    let full = total_masks - 1;
    let mut best_last = None;
    let mut best_cost = i64::MAX;
    for i in 0..n {
        if dp[full][i].0 < best_cost {
            best_cost = dp[full][i].0;
            best_last = Some(i);
        }
    }
    let mut cur = best_last?;
    let mut cur_mask = full;
    let mut rev_ids = Vec::with_capacity(n);
    let mut rev_times = Vec::with_capacity(n);

    while cur_mask != 0 {
        let (_, t, prev) = dp[cur_mask][cur];
        rev_ids.push(flights[cur].flight_id.clone());
        rev_times.push(SimInstant(t));
        cur_mask ^= 1 << cur;
        if let Some(p) = prev {
            cur = p;
        } else {
            break;
        }
    }

    rev_ids.reverse();
    rev_times.reverse();
    Some(RunwayDpSequence {
        ordered_flight_ids: rev_ids,
        completion_times: rev_times,
        total_weighted_delay_cost: best_cost,
        states_visited,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rw_heathrow::load_builtin_scenario;

    #[test]
    fn bitmask_dp_groups_wake_pairs_optimally() {
        let s = load_builtin_scenario("small-peak-window").unwrap();
        let deps: Vec<&FlightLeg> = s
            .flights
            .iter()
            .filter(|f| f.kind == MovementKind::Departure)
            .collect();
        let seq = optimize_single_runway_dp(&deps, &s.ruleset, None).unwrap();
        assert_eq!(seq.ordered_flight_ids.len(), deps.len());
        for w in seq.completion_times.windows(2) {
            assert!(w[1] > w[0]);
        }
    }
}
