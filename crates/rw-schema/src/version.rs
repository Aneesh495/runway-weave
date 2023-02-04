use crate::error::{RwError, RwResult};
use serde::{Deserialize, Serialize};

/// Current canonical contract schema version for scenarios, plans, and evidence bundles.
pub const SCHEMA_VERSION: &str = "runway-weave.v1";

/// Semantic version of the Runway Weave engine crate set.
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Explicit runtime resource bounds preventing unbounded memory, CPU, or storage growth.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceBounds {
    pub max_flights: usize,
    pub max_scenarios: usize,
    pub max_horizon_secs: i64,
    pub max_wall_time_ms: u64,
    pub max_artifact_bytes: u64,
}

impl Default for ResourceBounds {
    fn default() -> Self {
        Self {
            max_flights: 12_000,
            max_scenarios: 256,
            max_horizon_secs: 7 * 86_400,
            max_wall_time_ms: 120_000,
            max_artifact_bytes: 512 * 1024 * 1024,
        }
    }
}

impl ResourceBounds {
    pub fn validate(&self) -> RwResult<()> {
        if self.max_flights == 0 || self.max_flights > 50_000 {
            return Err(RwError::validation(
                "max_flights must be in 1..=50_000",
            ));
        }
        if self.max_scenarios == 0 || self.max_scenarios > 2_048 {
            return Err(RwError::validation(
                "max_scenarios must be in 1..=2_048",
            ));
        }
        if self.max_horizon_secs <= 0 || self.max_horizon_secs > 14 * 86_400 {
            return Err(RwError::validation(
                "max_horizon_secs must be positive and <= 14 days",
            ));
        }
        if self.max_artifact_bytes == 0 || self.max_artifact_bytes > 2_000_000_000 {
            return Err(RwError::validation(
                "max_artifact_bytes must be within 2 GB per artifact bundle",
            ));
        }
        Ok(())
    }
}

/// Validates that an input contract version matches a supported Runway Weave schema.
pub fn check_schema_version(found: &str) -> RwResult<()> {
    if found != SCHEMA_VERSION {
        return Err(RwError::schema_version(format!(
            "incompatible schema_version '{}'; expected '{}'",
            found, SCHEMA_VERSION
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_wrong_schema_version() {
        assert!(check_schema_version(SCHEMA_VERSION).is_ok());
        let err = check_schema_version("runway-weave.v0").unwrap_err();
        assert_eq!(err.code, crate::error::ErrorCode::InvalidConfigVersion);
    }

    #[test]
    fn resource_bounds_validate_limits() {
        let mut b = ResourceBounds::default();
        assert!(b.validate().is_ok());
        b.max_flights = 0;
        assert!(b.validate().is_err());
    }
}
