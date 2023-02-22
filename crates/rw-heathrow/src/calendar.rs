use rand::Rng;
use rand_chacha::ChaCha8Rng;
use rand::SeedableRng;
use rw_schema::{
    AircraftTail, FlightLeg, MovementKind, ProvenanceTag, QuotaCountBand, SimInstant, TerminalId,
    WakeCategory,
};

/// Demand wave template representing Christmas-scale arrival/departure banks at Heathrow.
#[derive(Debug, Clone, Copy)]
pub struct DemandWaveSpec {
    pub wave_id: &'static str,
    pub start_hour: i64,
    pub end_hour: i64,
    pub arrival_count: usize,
    pub departure_count: usize,
    pub long_haul_share_pct: u32,
}

pub const CHRISTMAS_BANK_WAVES: [DemandWaveSpec; 7] = [
    DemandWaveSpec {
        wave_id: "NIGHT-SHOULDER-0430",
        start_hour: 4,
        end_hour: 6,
        arrival_count: 16,
        departure_count: 0,
        long_haul_share_pct: 95,
    },
    DemandWaveSpec {
        wave_id: "BANK-AM-NORTH-ATLANTIC",
        start_hour: 6,
        end_hour: 9,
        arrival_count: 124,
        departure_count: 112,
        long_haul_share_pct: 52,
    },
    DemandWaveSpec {
        wave_id: "BANK-MID-MORNING",
        start_hour: 9,
        end_hour: 12,
        arrival_count: 110,
        departure_count: 120,
        long_haul_share_pct: 32,
    },
    DemandWaveSpec {
        wave_id: "BANK-MIDDAY-TURN",
        start_hour: 12,
        end_hour: 15,
        arrival_count: 108,
        departure_count: 114,
        long_haul_share_pct: 34,
    },
    DemandWaveSpec {
        wave_id: "BANK-PM-SWITCH-WAVE",
        start_hour: 15,
        end_hour: 18,
        arrival_count: 116,
        departure_count: 118,
        long_haul_share_pct: 40,
    },
    DemandWaveSpec {
        wave_id: "BANK-EVENING-OUTBOUND",
        start_hour: 18,
        end_hour: 21,
        arrival_count: 112,
        departure_count: 116,
        long_haul_share_pct: 45,
    },
    DemandWaveSpec {
        wave_id: "BANK-LATE-CLEANUP",
        start_hour: 21,
        end_hour: 23,
        arrival_count: 78,
        departure_count: 78,
        long_haul_share_pct: 25,
    },
];

const CARRIERS: [(&str, TerminalId, u32); 8] = [
    ("BAW", TerminalId::T5A, 48),
    ("BAW", TerminalId::T5B, 10),
    ("VIR", TerminalId::T3, 9),
    ("AAL", TerminalId::T3, 7),
    ("DLH", TerminalId::T2, 8),
    ("AFR", TerminalId::T4, 6),
    ("UAE", TerminalId::T3, 6),
    ("EIN", TerminalId::T2, 6),
];

const SHORT_HAUL_DESTS: [&str; 14] = [
    "AMS", "CDG", "FRA", "MAD", "MUC", "ZRH", "DUB", "EDI", "GLA", "MXP", "FCO", "LIS", "CPH",
    "OSL",
];
const LONG_HAUL_DESTS: [&str; 12] = [
    "JFK", "BOS", "ORD", "LAX", "SFO", "YYZ", "DXB", "SIN", "HKG", "HND", "JNB", "GRU",
];

fn pick_carrier(rng: &mut ChaCha8Rng) -> (&'static str, TerminalId) {
    let roll = rng.gen_range(0..100u32);
    let mut acc = 0u32;
    for &(code, term, weight) in &CARRIERS {
        acc += weight;
        if roll < acc {
            return (code, term);
        }
    }
    ("BAW", TerminalId::T5A)
}

fn equipment_for(long_haul: bool, rng: &mut ChaCha8Rng) -> (&'static str, WakeCategory, QuotaCountBand, u16, i64) {
    if long_haul {
        match rng.gen_range(0..100u32) {
            0..=9 => ("A388", WakeCategory::SuperHeavy, QuotaCountBand::Qc2, 469, 4_800),
            10..=54 => ("B77W", WakeCategory::UpperHeavy, QuotaCountBand::Qc1, 312, 4_200),
            55..=84 => ("A35K", WakeCategory::UpperHeavy, QuotaCountBand::Qc05, 331, 3_900),
            _ => ("B789", WakeCategory::LowerHeavy, QuotaCountBand::Qc05, 254, 3_600),
        }
    } else {
        match rng.gen_range(0..100u32) {
            0..=64 => ("A320", WakeCategory::UpperMedium, QuotaCountBand::Qc025, 174, 2_400),
            65..=89 => ("B738", WakeCategory::UpperMedium, QuotaCountBand::Qc05, 186, 2_550),
            _ => ("E190", WakeCategory::LowerMedium, QuotaCountBand::Qc0125, 104, 2_100),
        }
    }
}

/// Generates a synthetic fleet pool + Christmas-scale flight schedule across `num_days` days.
pub fn generate_christmas_calendar(
    seed: u64,
    num_days: i64,
    scale_pct: u32,
) -> (Vec<AircraftTail>, Vec<FlightLeg>) {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut tails = Vec::new();
    let mut flights = Vec::new();

    // Build an explicit pool of widebody + narrowbody airframes + standby spares.
    let wide_pool = 120usize;
    let narrow_pool = 180usize;
    for i in 0..(wide_pool + narrow_pool) {
        let is_wide = i < wide_pool;
        let (carrier, term) = pick_carrier(&mut rng);
        let (ac_type, wake, qc, seats, turn) = equipment_for(is_wide, &mut rng);
        let home_term = if is_wide && term == TerminalId::T5A {
            if i % 2 == 0 {
                TerminalId::T5B
            } else {
                TerminalId::T5C
            }
        } else {
            term
        };
        tails.push(AircraftTail {
            tail_id: format!("G-RW{:03}", i + 1),
            aircraft_type: ac_type.to_string(),
            carrier_code: carrier.to_string(),
            wake,
            qc_band: qc,
            seat_capacity: seats,
            min_turnaround_secs: turn,
            requires_deicing_in_frost: true,
            home_terminal: home_term,
            is_standby_spare: i % 30 == 29,
        });
    }

    let mut flight_seq = 1usize;
    let mut wide_cursor = 0usize;
    let mut narrow_cursor = wide_pool;

    for day in 0..num_days.max(1) {
        for wave in &CHRISTMAS_BANK_WAVES {
            let arr_n = (wave.arrival_count as u32 * scale_pct / 100).max(1) as usize;
            let dep_n = (wave.departure_count as u32 * scale_pct / 100) as usize;

            let window_start = if wave.start_hour == 4 {
                SimInstant::from_hms(day, 4, 32, 0)
            } else {
                SimInstant::from_hms(day, wave.start_hour, 0, 0)
            };
            let window_end = SimInstant::from_hms(day, wave.end_hour, 0, 0);
            let span = (window_end.0 - window_start.0).max(60);

            for idx in 0..arr_n {
                let long_haul = rng.gen_range(0..100u32) < wave.long_haul_share_pct;
                let tail = if long_haul {
                    let t = &tails[wide_cursor % wide_pool];
                    wide_cursor += 1;
                    t
                } else {
                    let t = &tails[wide_pool + (narrow_cursor % narrow_pool)];
                    narrow_cursor += 1;
                    t
                };

                let offset = ((idx as i64 * span) / (arr_n as i64).max(1))
                    + rng.gen_range(-45..=45i64);
                let sched = SimInstant(
                    (window_start.0 + offset).clamp(window_start.0, window_end.0 - 60),
                );
                let dest = if long_haul {
                    LONG_HAUL_DESTS[rng.gen_range(0..LONG_HAUL_DESTS.len())]
                } else {
                    SHORT_HAUL_DESTS[rng.gen_range(0..SHORT_HAUL_DESTS.len())]
                };
                let pax = ((tail.seat_capacity as u32) * rng.gen_range(76..=96) / 100) as u16;
                flights.push(FlightLeg {
                    flight_id: format!("SYN-{:05}", flight_seq),
                    callsign: format!("{}{:03}", tail.carrier_code, 100 + (flight_seq % 899)),
                    carrier_code: tail.carrier_code.clone(),
                    kind: MovementKind::Arrival,
                    wake: tail.wake,
                    qc_band: tail.qc_band,
                    tail_id: tail.tail_id.clone(),
                    terminal: tail.home_terminal,
                    origin_or_dest_iata: dest.to_string(),
                    scheduled_time: sched,
                    earliest_feasible_time: sched.add_secs(-300),
                    latest_feasible_time: sched.add_secs(18_000),
                    preferred_runway: None,
                    passenger_count: pax,
                    is_long_haul: long_haul,
                    is_protected_lifeline: dest == "EDI" || dest == "GLA",
                    bank_wave_id: Some(format!("D{}-{}", day, wave.wave_id)),
                    cancellation_cost: if long_haul { 52_000 } else { 18_000 },
                    delay_cost_per_min: if long_haul { 210 } else { 95 },
                    provenance: ProvenanceTag::PublicAggregateSynthetic,
                });
                flight_seq += 1;
            }

            for idx in 0..dep_n {
                let long_haul = rng.gen_range(0..100u32) < wave.long_haul_share_pct;
                let tail = if long_haul {
                    let t = &tails[wide_cursor % wide_pool];
                    wide_cursor += 1;
                    t
                } else {
                    let t = &tails[wide_pool + (narrow_cursor % narrow_pool)];
                    narrow_cursor += 1;
                    t
                };

                let offset = ((idx as i64 * span) / (dep_n as i64).max(1))
                    + rng.gen_range(-45..=45i64);
                let sched = SimInstant(
                    (window_start.0 + offset).clamp(window_start.0, window_end.0 - 60),
                );
                let dest = if long_haul {
                    LONG_HAUL_DESTS[rng.gen_range(0..LONG_HAUL_DESTS.len())]
                } else {
                    SHORT_HAUL_DESTS[rng.gen_range(0..SHORT_HAUL_DESTS.len())]
                };
                let pax = ((tail.seat_capacity as u32) * rng.gen_range(78..=97) / 100) as u16;
                flights.push(FlightLeg {
                    flight_id: format!("SYN-{:05}", flight_seq),
                    callsign: format!("{}{:03}", tail.carrier_code, 100 + (flight_seq % 899)),
                    carrier_code: tail.carrier_code.clone(),
                    kind: MovementKind::Departure,
                    wake: tail.wake,
                    qc_band: tail.qc_band,
                    tail_id: tail.tail_id.clone(),
                    terminal: tail.home_terminal,
                    origin_or_dest_iata: dest.to_string(),
                    scheduled_time: sched,
                    earliest_feasible_time: sched.add_secs(-180),
                    latest_feasible_time: sched.add_secs(21_600),
                    preferred_runway: None,
                    passenger_count: pax,
                    is_long_haul: long_haul,
                    is_protected_lifeline: dest == "EDI" || dest == "GLA",
                    bank_wave_id: Some(format!("D{}-{}", day, wave.wave_id)),
                    cancellation_cost: if long_haul { 58_000 } else { 20_000 },
                    delay_cost_per_min: if long_haul { 225 } else { 105 },
                    provenance: ProvenanceTag::PublicAggregateSynthetic,
                });
                flight_seq += 1;
            }
        }
    }

    flights.sort_by_key(|f| (f.scheduled_time, f.flight_id.clone()));
    (tails, flights)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_christmas_scale_day_with_synthetic_provenance() {
        let (tails, flights) = generate_christmas_calendar(42, 1, 100);
        assert_eq!(tails.len(), 300);
        assert!(flights.len() >= 1_300);
        assert!(flights
            .iter()
            .all(|f| f.provenance == ProvenanceTag::PublicAggregateSynthetic));
    }
}
