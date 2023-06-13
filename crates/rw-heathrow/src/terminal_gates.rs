use rw_schema::{TerminalId, WakeCategory};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Individual stand / gate bay specification including MARS (Multi-Aircraft Ramp System) capability.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StandSlotSpec {
    pub stand_id: String,
    pub terminal: TerminalId,
    pub max_wake: WakeCategory,
    pub is_mars_dual_narrow: bool,
    pub cul_de_sac_alley: Option<String>,
    pub contact_airbridge: bool,
}

/// Generates an explicit stand inventory matching Heathrow terminal bank counts.
pub fn build_heathrow_stand_inventory() -> Vec<StandSlotSpec> {
    let mut stands = Vec::new();
    let specs = [
        (TerminalId::T2, "2", 28usize, 16usize, 3usize, true),
        (TerminalId::T3, "3", 34, 24, 6, true),
        (TerminalId::T4, "4", 24, 18, 4, true),
        (TerminalId::T5A, "5A", 36, 12, 2, true),
        (TerminalId::T5B, "5B", 18, 16, 4, true),
        (TerminalId::T5C, "5C", 14, 14, 6, true),
        (TerminalId::Remote, "REM", 42, 20, 2, false),
    ];

    for (term, prefix, total, wide_cnt, super_cnt, contact) in specs {
        for i in 1..=total {
            let max_wake = if i <= super_cnt {
                WakeCategory::SuperHeavy
            } else if i <= wide_cnt {
                WakeCategory::UpperHeavy
            } else {
                WakeCategory::UpperMedium
            };
            let alley = if i % 6 == 0 || i % 6 == 1 {
                Some(format!("ALLEY-{}-{}", prefix, i / 6))
            } else {
                None
            };
            stands.push(StandSlotSpec {
                stand_id: format!("STD-{}-{:02}", prefix, i),
                terminal: term,
                max_wake,
                is_mars_dual_narrow: contact && i <= wide_cnt,
                cul_de_sac_alley: alley,
                contact_airbridge: contact,
            });
        }
    }
    stands
}

pub fn count_stands_by_wake_compatibility(stands: &[StandSlotSpec]) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for s in stands {
        let key = format!("{:?}:{}", s.terminal, s.max_wake.code());
        *counts.entry(key).or_insert(0) += 1;
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stand_inventory_matches_total_bank_capacity() {
        let inv = build_heathrow_stand_inventory();
        assert_eq!(inv.len(), 196);
        let super_stands = inv.iter().filter(|s| s.max_wake == WakeCategory::SuperHeavy).count();
        assert_eq!(super_stands, 27);
    }
}
