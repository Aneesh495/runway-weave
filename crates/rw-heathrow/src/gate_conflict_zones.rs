use rw_schema::TerminalId;
use serde::{Deserialize, Serialize};

/// Cul-de-sac apron pushback bottleneck zone constraining concurrent pushbacks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PushbackConflictZone {
    pub zone_id: &'static str,
    pub terminal: TerminalId,
    pub max_concurrent_pushbacks: usize,
    pub pushback_block_secs: i64,
}

pub const HEATHROW_PUSHBACK_ZONES: [PushbackConflictZone; 7] = [
    PushbackConflictZone {
        zone_id: "PB-T5A-NORTH-ALLEY",
        terminal: TerminalId::T5A,
        max_concurrent_pushbacks: 2,
        pushback_block_secs: 240,
    },
    PushbackConflictZone {
        zone_id: "PB-T5B-SPINE",
        terminal: TerminalId::T5B,
        max_concurrent_pushbacks: 2,
        pushback_block_secs: 270,
    },
    PushbackConflictZone {
        zone_id: "PB-T5C-EAST",
        terminal: TerminalId::T5C,
        max_concurrent_pushbacks: 2,
        pushback_block_secs: 270,
    },
    PushbackConflictZone {
        zone_id: "PB-T3-CULDESAC",
        terminal: TerminalId::T3,
        max_concurrent_pushbacks: 2,
        pushback_block_secs: 300,
    },
    PushbackConflictZone {
        zone_id: "PB-T2B-SATELLITE",
        terminal: TerminalId::T2,
        max_concurrent_pushbacks: 2,
        pushback_block_secs: 260,
    },
    PushbackConflictZone {
        zone_id: "PB-T4-WEST",
        terminal: TerminalId::T4,
        max_concurrent_pushbacks: 2,
        pushback_block_secs: 270,
    },
    PushbackConflictZone {
        zone_id: "PB-REMOTE-COACH",
        terminal: TerminalId::Remote,
        max_concurrent_pushbacks: 4,
        pushback_block_secs: 320,
    },
];

pub fn pushback_zone_for(terminal: TerminalId) -> &'static PushbackConflictZone {
    HEATHROW_PUSHBACK_ZONES
        .iter()
        .find(|z| z.terminal == terminal)
        .unwrap_or(&HEATHROW_PUSHBACK_ZONES[0])
}
