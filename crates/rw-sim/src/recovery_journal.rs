use rw_schema::{sha256_hex, PolicyKind, RwError, RwResult, SimInstant};
use serde::{Deserialize, Serialize};

/// Single operator rehearsal step recorded for deterministic session replay and rollback.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RehearsalStep {
    pub step_index: usize,
    pub scenario_id: String,
    pub policy: PolicyKind,
    pub cursor_time: SimInstant,
    pub action_label: String,
    pub result_plan_sha256: String,
    pub prev_journal_sha256: String,
    pub step_sha256: String,
}

/// Hash-chained operator rehearsal journal supporting deterministic step rollback & audit export.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RehearsalJournal {
    pub steps: Vec<RehearsalStep>,
}

impl RehearsalJournal {
    pub fn new() -> Self {
        Self { steps: Vec::new() }
    }

    pub fn record_step(
        &mut self,
        scenario_id: impl Into<String>,
        policy: PolicyKind,
        cursor_time: SimInstant,
        action_label: impl Into<String>,
        result_plan_sha256: impl Into<String>,
    ) -> RwResult<&RehearsalStep> {
        let prev_hash = self
            .steps
            .last()
            .map(|s| s.step_sha256.clone())
            .unwrap_or_else(|| "genesis".to_string());
        let mut step = RehearsalStep {
            step_index: self.steps.len(),
            scenario_id: scenario_id.into(),
            policy,
            cursor_time,
            action_label: action_label.into(),
            result_plan_sha256: result_plan_sha256.into(),
            prev_journal_sha256: prev_hash,
            step_sha256: String::new(),
        };
        let bytes = serde_json::to_vec(&step).map_err(|e| RwError::io(e.to_string()))?;
        step.step_sha256 = sha256_hex(&bytes);
        self.steps.push(step);
        Ok(self.steps.last().expect("pushed"))
    }

    pub fn verify_chain(&self) -> RwResult<()> {
        let mut expected_prev = "genesis".to_string();
        for s in &self.steps {
            if s.prev_journal_sha256 != expected_prev {
                return Err(RwError::validation(format!(
                    "rehearsal journal step {} prev_hash mismatch",
                    s.step_index
                )));
            }
            let mut copy = s.clone();
            copy.step_sha256.clear();
            let bytes = serde_json::to_vec(&copy).map_err(|e| RwError::io(e.to_string()))?;
            let actual = sha256_hex(&bytes);
            if actual != s.step_sha256 {
                return Err(RwError::validation(format!(
                    "rehearsal journal step {} hash mismatch",
                    s.step_index
                )));
            }
            expected_prev = s.step_sha256.clone();
        }
        Ok(())
    }

    pub fn rollback_to(&mut self, target_len: usize) {
        self.steps.truncate(target_len);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn journal_verifies_chain_and_supports_rollback() {
        let mut j = RehearsalJournal::new();
        j.record_step("sc1", PolicyKind::Nominal, SimInstant(100), "init", "h1")
            .unwrap();
        j.record_step("sc1", PolicyKind::RollingRobust, SimInstant(200), "inject_closure", "h2")
            .unwrap();
        assert!(j.verify_chain().is_ok());
        j.rollback_to(1);
        assert_eq!(j.steps.len(), 1);
        assert!(j.verify_chain().is_ok());
    }
}
