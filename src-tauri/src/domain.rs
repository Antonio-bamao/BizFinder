use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchInput {
    pub region: String,
    pub keyword: String,
    pub target_count: u16,
    pub visible_browser: bool,
}

impl SearchInput {
    pub fn validate(&self) -> Result<(), StageError> {
        validate_text_field("region", &self.region)?;
        validate_text_field("keyword", &self.keyword)?;

        if !(1..=1000).contains(&self.target_count) {
            return Err(StageError::Validation(
                "target_count must be between 1 and 1000".to_string(),
            ));
        }

        Ok(())
    }
}

fn validate_text_field(name: &str, value: &str) -> Result<(), StageError> {
    let trimmed = value.trim();
    let count = trimmed.chars().count();

    if count == 0 || count > 100 {
        return Err(StageError::Validation(format!(
            "{name} length must be between 1 and 100 characters"
        )));
    }

    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Business {
    pub name: String,
    pub phone: Option<String>,
    pub phone_raw: Option<String>,
    pub address: Option<String>,
    pub lat: Option<f64>,
    pub lng: Option<f64>,
    pub website: Option<String>,
    pub social: Option<String>,
    pub source_url: String,
}

impl Business {
    pub fn from_scraped(
        name: impl Into<String>,
        source_url: impl Into<String>,
    ) -> Result<Self, StageError> {
        let name = name.into().trim().to_string();
        let source_url = source_url.into().trim().to_string();

        if name.is_empty() {
            return Err(StageError::Parse("business name is required".to_string()));
        }

        if source_url.is_empty() {
            return Err(StageError::Parse("source_url is required".to_string()));
        }

        Ok(Self {
            name,
            phone: None,
            phone_raw: None,
            address: None,
            lat: None,
            lng: None,
            website: None,
            social: None,
            source_url,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaceRef {
    pub index: usize,
    pub title: String,
    pub detail_url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Pending,
    Running,
    Paused,
    Done,
    Failed,
}

impl JobStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Running => "running",
            Self::Paused => "paused",
            Self::Done => "done",
            Self::Failed => "failed",
        }
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        match (self, next) {
            (Self::Pending, Self::Running) => true,
            (Self::Running, Self::Paused | Self::Done | Self::Failed) => true,
            (Self::Paused, Self::Running | Self::Failed) => true,
            _ => false,
        }
    }
}

impl TryFrom<&str> for JobStatus {
    type Error = StageError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "pending" => Ok(Self::Pending),
            "running" => Ok(Self::Running),
            "paused" => Ok(Self::Paused),
            "done" => Ok(Self::Done),
            "failed" => Ok(Self::Failed),
            other => Err(StageError::Storage(format!(
                "unknown persisted job status: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum UpsertOutcome {
    Inserted,
    Updated,
    Duplicate,
}

#[derive(Debug, Error, Serialize, Deserialize)]
pub enum StageError {
    #[error("validation failed: {0}")]
    Validation(String),
    #[error("navigation failed: {0}")]
    Navigation(String),
    #[error("captcha detected")]
    CaptchaDetected,
    #[error("selector missing: {0}")]
    SelectorMissing(String),
    #[error("timeout: {0}")]
    Timeout(String),
    #[error("parse error: {0}")]
    Parse(String),
    #[error("storage error: {0}")]
    Storage(String),
    #[error("manual intervention required: {0}")]
    ManualInterventionRequired(String),
    #[error("cloud quota error: {0}")]
    CloudQuota(String),
    #[error("not implemented: {0}")]
    NotImplemented(String),
}

impl StageError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Validation(_) => "validation",
            Self::Navigation(_) => "navigation",
            Self::CaptchaDetected => "captcha_detected",
            Self::SelectorMissing(_) => "selector_missing",
            Self::Timeout(_) => "timeout",
            Self::Parse(_) => "parse",
            Self::Storage(_) => "storage",
            Self::ManualInterventionRequired(_) => "manual_intervention_required",
            Self::CloudQuota(_) => "cloud_quota",
            Self::NotImplemented(_) => "not_implemented",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_search_input() {
        let input = SearchInput {
            region: "Barcelona".to_string(),
            keyword: "camisetas de futbol".to_string(),
            target_count: 200,
            visible_browser: true,
        };

        assert!(input.validate().is_ok());
    }

    #[test]
    fn rejects_empty_region() {
        let input = SearchInput {
            region: " ".to_string(),
            keyword: "shops".to_string(),
            target_count: 200,
            visible_browser: false,
        };

        assert!(matches!(input.validate(), Err(StageError::Validation(_))));
    }

    #[test]
    fn rejects_target_count_outside_bounds() {
        let input = SearchInput {
            region: "Barcelona".to_string(),
            keyword: "shops".to_string(),
            target_count: 0,
            visible_browser: false,
        };

        assert!(matches!(input.validate(), Err(StageError::Validation(_))));
    }
}
