use serde::{Deserialize, Serialize};
use std::fmt;

/// Typed exit codes exposed by the CLI and verification harness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum ExitCode {
    Success = 0,
    InvalidInput = 2,
    SchemaMismatch = 3,
    InfeasibleSchedule = 4,
    VerificationFailed = 5,
    ResourceBoundExceeded = 6,
    IoFailure = 7,
    InternalError = 10,
}

impl ExitCode {
    pub fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Stable machine-readable error taxonomy across CLI, server, and evidence bundles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    InvalidConfigVersion,
    ValidationFailed,
    ClockSkewDetected,
    FrozenHorizonViolation,
    ChurnLimitExceeded,
    SeparationViolation,
    OccupancyConflict,
    AlternationViolation,
    CurfewQuotaExceeded,
    TurnaroundViolation,
    GateCapacityExceeded,
    DeicingCapacityExceeded,
    TailConservationBroken,
    ConnectionMathMismatch,
    ManifestDigestMismatch,
    ResourceLimitExceeded,
    NotFound,
    IoError,
    SerializationError,
    InfeasibleWindow,
}

/// Recoverability classification for degraded-mode and restart handling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorSeverity {
    Recoverable,
    HardConstraintViolation,
    FatalInput,
}

/// Structured domain error serialized into CLI JSON output, HTTP responses, and evidence logs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RwError {
    pub code: ErrorCode,
    pub severity: ErrorSeverity,
    pub message: String,
    pub context: Option<String>,
}

impl RwError {
    pub fn new(code: ErrorCode, severity: ErrorSeverity, message: impl Into<String>) -> Self {
        Self {
            code,
            severity,
            message: message.into(),
            context: None,
        }
    }

    pub fn with_context(mut self, ctx: impl Into<String>) -> Self {
        self.context = Some(ctx.into());
        self
    }

    pub fn validation(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::ValidationFailed, ErrorSeverity::FatalInput, message)
    }

    pub fn schema_version(message: impl Into<String>) -> Self {
        Self::new(
            ErrorCode::InvalidConfigVersion,
            ErrorSeverity::FatalInput,
            message,
        )
    }

    pub fn resource_limit(message: impl Into<String>) -> Self {
        Self::new(
            ErrorCode::ResourceLimitExceeded,
            ErrorSeverity::Recoverable,
            message,
        )
    }

    pub fn io(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::IoError, ErrorSeverity::Recoverable, message)
    }

    pub fn exit_code(&self) -> ExitCode {
        match self.code {
            ErrorCode::InvalidConfigVersion => ExitCode::SchemaMismatch,
            ErrorCode::ValidationFailed | ErrorCode::NotFound => ExitCode::InvalidInput,
            ErrorCode::InfeasibleWindow => ExitCode::InfeasibleSchedule,
            ErrorCode::ResourceLimitExceeded => ExitCode::ResourceBoundExceeded,
            ErrorCode::IoError | ErrorCode::SerializationError => ExitCode::IoFailure,
            _ => ExitCode::VerificationFailed,
        }
    }
}

impl fmt::Display for RwError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.context {
            Some(ctx) => write!(f, "[{:?}] {}: {}", self.code, self.message, ctx),
            None => write!(f, "[{:?}] {}", self.code, self.message),
        }
    }
}

impl std::error::Error for RwError {}

pub type RwResult<T> = Result<T, RwError>;

/// Pre-mutation validation report collecting all structural findings before execution.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ValidationReport {
    pub valid: bool,
    pub errors: Vec<RwError>,
    pub warnings: Vec<String>,
}

impl ValidationReport {
    pub fn ok() -> Self {
        Self {
            valid: true,
            errors: Vec::new(),
            warnings: Vec::new(),
        }
    }

    pub fn push_error(&mut self, err: RwError) {
        self.valid = false;
        self.errors.push(err);
    }

    pub fn push_warning(&mut self, msg: impl Into<String>) {
        self.warnings.push(msg.into());
    }

    pub fn into_result(self) -> RwResult<()> {
        if self.valid {
            Ok(())
        } else {
            let summary = self
                .errors
                .iter()
                .map(|e| e.to_string())
                .collect::<Vec<_>>()
                .join("; ");
            Err(RwError::validation(format!(
                "pre-mutation validation failed with {} errors: {}",
                self.errors.len(),
                summary
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_exit_code_mapping_is_stable() {
        let e = RwError::schema_version("unsupported v0").with_context("manifest.json");
        assert_eq!(e.exit_code(), ExitCode::SchemaMismatch);
        assert!(e.to_string().contains("manifest.json"));
    }

    #[test]
    fn validation_report_rejects_on_error() {
        let mut r = ValidationReport::ok();
        assert!(r.clone().into_result().is_ok());
        r.push_error(RwError::validation("negative separation"));
        assert!(!r.valid);
        assert!(r.into_result().is_err());
    }
}
