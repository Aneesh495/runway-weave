use rw_schema::{
    validate_scenario_bundle, EventKind, FlowDirection, PhysicalRunway, RwResult, ScenarioBundle,
    ScenarioEvent, SimInstant, TerminalId, TimeWindow,
};
use serde::{Deserialize, Serialize};

/// Reusable operational disruption template composable onto any ScenarioBundle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "template", rename_all = "snake_case")]
pub enum DisruptionTemplate {
    SuddenRunwayClosure {
        runway: PhysicalRunway,
        start: SimInstant,
        duration_secs: i64,
        lead_notice_secs: i64,
        reason: String,
    },
    CrosswindEasterlyShift {
        start: SimInstant,
        end: SimInstant,
        dependent_buffer_secs: i64,
        lead_notice_secs: i64,
    },
    SnowDeicingSquall {
        start: SimInstant,
        duration_secs: i64,
        multiplier_pct: u32,
        active_pads_override: u32,
        lead_notice_secs: i64,
    },
    TerminalGatePowerOutage {
        terminal: TerminalId,
        start: SimInstant,
        duration_secs: i64,
        unavailable_stands: u32,
        lead_notice_secs: i64,
    },
    AtlanticJetstreamBankDelay {
        window: TimeWindow,
        added_delay_secs: i64,
        lead_notice_secs: i64,
    },
}

/// Applies a sequence of DisruptionTemplates onto a ScenarioBundle, sealing every causal event.
pub fn compose_disruptions(
    mut bundle: ScenarioBundle,
    templates: &[DisruptionTemplate],
) -> RwResult<ScenarioBundle> {
    let mut next_seq = bundle.events.iter().map(|e| e.seq).max().unwrap_or(0) + 1;

    for tmpl in templates {
        match tmpl {
            DisruptionTemplate::SuddenRunwayClosure {
                runway,
                start,
                duration_secs,
                lead_notice_secs,
                reason,
            } => {
                let win = TimeWindow::new(*start, start.add_secs((*duration_secs).max(60)))?;
                let known_at = start.add_secs(-(*lead_notice_secs).max(0)).max(bundle.horizon.start);
                let ev = ScenarioEvent {
                    seq: next_seq,
                    event_id: format!("CMP-CLS-{}", next_seq),
                    known_at,
                    effective_at: *start,
                    kind: EventKind::RunwayClosure {
                        runway: *runway,
                        window: win,
                        reason: reason.clone(),
                    },
                    payload_sha256: String::new(),
                }
                .seal()?;
                bundle.events.push(ev);
                next_seq += 1;
            }
            DisruptionTemplate::CrosswindEasterlyShift {
                start,
                end,
                dependent_buffer_secs,
                lead_notice_secs,
            } => {
                let win = TimeWindow::new(*start, *end)?;
                let known_at = start.add_secs(-(*lead_notice_secs).max(0)).max(bundle.horizon.start);
                let ev = ScenarioEvent {
                    seq: next_seq,
                    event_id: format!("CMP-EST-{}", next_seq),
                    known_at,
                    effective_at: *start,
                    kind: EventKind::FlowConfigurationSwitch {
                        new_flow: FlowDirection::Easterly,
                        effective_window: win,
                        parallel_independent: false,
                        dependent_buffer_secs: (*dependent_buffer_secs).max(20),
                    },
                    payload_sha256: String::new(),
                }
                .seal()?;
                bundle.events.push(ev);
                next_seq += 1;
            }
            DisruptionTemplate::SnowDeicingSquall {
                start,
                duration_secs,
                multiplier_pct,
                active_pads_override,
                lead_notice_secs,
            } => {
                let win = TimeWindow::new(*start, start.add_secs((*duration_secs).max(300)))?;
                let known_at = start.add_secs(-(*lead_notice_secs).max(0)).max(bundle.horizon.start);
                let ev = ScenarioEvent {
                    seq: next_seq,
                    event_id: format!("CMP-ICE-{}", next_seq),
                    known_at,
                    effective_at: *start,
                    kind: EventKind::DeicingSurge {
                        window: win,
                        multiplier_pct: (*multiplier_pct).clamp(110, 400),
                        active_pads_override: Some((*active_pads_override).max(2)),
                    },
                    payload_sha256: String::new(),
                }
                .seal()?;
                bundle.events.push(ev);
                next_seq += 1;
            }
            DisruptionTemplate::TerminalGatePowerOutage {
                terminal,
                start,
                duration_secs,
                unavailable_stands,
                lead_notice_secs,
            } => {
                let win = TimeWindow::new(*start, start.add_secs((*duration_secs).max(300)))?;
                let known_at = start.add_secs(-(*lead_notice_secs).max(0)).max(bundle.horizon.start);
                let ev = ScenarioEvent {
                    seq: next_seq,
                    event_id: format!("CMP-GAT-{}", next_seq),
                    known_at,
                    effective_at: *start,
                    kind: EventKind::GateBankOutage {
                        terminal: *terminal,
                        window: win,
                        unavailable_stands: *unavailable_stands,
                    },
                    payload_sha256: String::new(),
                }
                .seal()?;
                bundle.events.push(ev);
                next_seq += 1;
            }
            DisruptionTemplate::AtlanticJetstreamBankDelay {
                window,
                added_delay_secs,
                lead_notice_secs,
            } => {
                let matching: Vec<(String, SimInstant)> = bundle
                    .flights
                    .iter()
                    .filter(|f| {
                        f.kind == rw_schema::MovementKind::Arrival
                            && f.is_long_haul
                            && window.contains(f.scheduled_time)
                    })
                    .take(16)
                    .map(|f| (f.flight_id.clone(), f.scheduled_time))
                    .collect();
                for (fid, sched) in matching {
                    let known_at = sched.add_secs(-(*lead_notice_secs).max(600)).max(bundle.horizon.start);
                    let ev = ScenarioEvent {
                        seq: next_seq,
                        event_id: format!("CMP-JET-{}", next_seq),
                        known_at,
                        effective_at: sched,
                        kind: EventKind::EffectiveObservation {
                            flight_id: fid,
                            observed_ready_time: sched.add_secs(*added_delay_secs),
                            delay_cause: "Composed Atlantic jetstream arrival wave".into(),
                        },
                        payload_sha256: String::new(),
                    }
                    .seal()?;
                    bundle.events.push(ev);
                    next_seq += 1;
                }
            }
        }
    }

    validate_scenario_bundle(&bundle).into_result()?;
    Ok(bundle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenarios::load_builtin_scenario;

    #[test]
    fn composes_compound_disruptions_with_valid_causality() {
        let base = load_builtin_scenario("lhr-christmas-24h").unwrap();
        let composed = compose_disruptions(
            base,
            &[
                DisruptionTemplate::SnowDeicingSquall {
                    start: SimInstant::from_hms(0, 7, 0, 0),
                    duration_secs: 7_200,
                    multiplier_pct: 185,
                    active_pads_override: 8,
                    lead_notice_secs: 900,
                },
                DisruptionTemplate::TerminalGatePowerOutage {
                    terminal: TerminalId::T5A,
                    start: SimInstant::from_hms(0, 8, 0, 0),
                    duration_secs: 5_400,
                    unavailable_stands: 5,
                    lead_notice_secs: 600,
                },
            ],
        )
        .unwrap();
        assert!(composed.events.len() >= 4);
    }
}
