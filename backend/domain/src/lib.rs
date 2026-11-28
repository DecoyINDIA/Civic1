use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrievanceStatus {
    Draft,
    AwaitingClarification,
    ReadyForSubmission,
    AwaitingCitizenConfirmation,
    Queued,
    SubmissionAttempted,
    SubmissionFailed,
    DeliveredButUnacknowledged,
    OfficiallyAcknowledged,
    UnderReview,
    Assigned,
    InProgress,
    AdditionalInformationRequested,
    ResolutionReported,
    CitizenVerificationPending,
    Resolved,
    Disputed,
    Rejected,
    EscalationRequested,
    Escalated,
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    Public,
    Private,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DomainError {
    #[error("illegal status transition from {from:?} to {to:?}")]
    IllegalTransition { from: GrievanceStatus, to: GrievanceStatus },
    #[error("official acknowledgement requires a verified official reference number")]
    MissingOfficialReference,
    #[error("unauthorized access to private grievance")]
    PrivateGrievanceAccessDenied,
}

pub fn validate_transition(
    from: GrievanceStatus,
    to: GrievanceStatus,
    official_reference: Option<&str>,
) -> Result<(), DomainError> {
    if to == GrievanceStatus::OfficiallyAcknowledged
        && official_reference.map(|s| s.trim().is_empty()).unwrap_or(true)
    {
        return Err(DomainError::MissingOfficialReference);
    }
    let allowed = matches!(
        (from, to),
        (GrievanceStatus::Draft, GrievanceStatus::AwaitingClarification | GrievanceStatus::ReadyForSubmission | GrievanceStatus::Closed)
            | (GrievanceStatus::AwaitingClarification, GrievanceStatus::ReadyForSubmission | GrievanceStatus::Draft | GrievanceStatus::Closed)
            | (GrievanceStatus::ReadyForSubmission, GrievanceStatus::AwaitingCitizenConfirmation | GrievanceStatus::Draft)
            | (GrievanceStatus::AwaitingCitizenConfirmation, GrievanceStatus::Queued | GrievanceStatus::Draft | GrievanceStatus::Closed)
            | (GrievanceStatus::Queued, GrievanceStatus::SubmissionAttempted | GrievanceStatus::SubmissionFailed)
            | (GrievanceStatus::SubmissionAttempted, GrievanceStatus::DeliveredButUnacknowledged | GrievanceStatus::OfficiallyAcknowledged | GrievanceStatus::SubmissionFailed)
            | (GrievanceStatus::SubmissionFailed, GrievanceStatus::Queued | GrievanceStatus::AwaitingCitizenConfirmation | GrievanceStatus::Closed)
            | (GrievanceStatus::DeliveredButUnacknowledged, GrievanceStatus::OfficiallyAcknowledged | GrievanceStatus::EscalationRequested | GrievanceStatus::Closed)
            | (GrievanceStatus::OfficiallyAcknowledged, GrievanceStatus::UnderReview | GrievanceStatus::Assigned | GrievanceStatus::InProgress | GrievanceStatus::Rejected | GrievanceStatus::EscalationRequested)
            | (GrievanceStatus::InProgress, GrievanceStatus::ResolutionReported | GrievanceStatus::AdditionalInformationRequested | GrievanceStatus::EscalationRequested)
            | (GrievanceStatus::ResolutionReported, GrievanceStatus::CitizenVerificationPending | GrievanceStatus::Resolved | GrievanceStatus::Disputed)
            | (GrievanceStatus::CitizenVerificationPending, GrievanceStatus::Resolved | GrievanceStatus::Disputed | GrievanceStatus::Closed)
            | (GrievanceStatus::Disputed, GrievanceStatus::EscalationRequested | GrievanceStatus::InProgress | GrievanceStatus::Closed)
    );
    if !allowed {
        return Err(DomainError::IllegalTransition { from, to });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_official_acknowledgement_without_reference() {
        let res = validate_transition(
            GrievanceStatus::DeliveredButUnacknowledged,
            GrievanceStatus::OfficiallyAcknowledged,
            None,
        );
        assert_eq!(res, Err(DomainError::MissingOfficialReference));
    }

    #[test]
    fn allows_valid_acknowledgement_with_reference() {
        let res = validate_transition(
            GrievanceStatus::DeliveredButUnacknowledged,
            GrievanceStatus::OfficiallyAcknowledged,
            Some("PG20261128001"),
        );
        assert!(res.is_ok());
    }
}
