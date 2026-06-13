use std::future::Future;

use serde::{Deserialize, Serialize};

use crate::domain::StageError;

pub const PRODUCT_CODE: &str = "gmaps";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuotaReservation {
    pub id: String,
    pub reserved_count: u16,
    pub remaining_balance: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuotaDecision {
    ConfirmedPhone,
    DuplicateOrEmptyPhone,
    StageFailed,
}

impl QuotaDecision {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ConfirmedPhone => "confirmed_phone",
            Self::DuplicateOrEmptyPhone => "duplicate_or_empty_phone",
            Self::StageFailed => "stage_failed",
        }
    }
}

pub trait QuotaClient {
    fn reserve(
        &self,
        target_count: u16,
    ) -> impl Future<Output = Result<QuotaReservation, StageError>> + Send;

    fn confirm(
        &self,
        reservation_id: &str,
        place_index: usize,
        decision: QuotaDecision,
    ) -> impl Future<Output = Result<(), StageError>> + Send;

    fn release(
        &self,
        reservation_id: &str,
        place_index: usize,
        decision: QuotaDecision,
    ) -> impl Future<Output = Result<(), StageError>> + Send;
}

#[derive(Debug, Clone, Default)]
pub struct DisabledQuotaClient;

impl QuotaClient for DisabledQuotaClient {
    fn reserve(
        &self,
        _target_count: u16,
    ) -> impl Future<Output = Result<QuotaReservation, StageError>> + Send {
        async {
            Err(StageError::CloudQuota(
                "cloud quota endpoint and token are required before starting collection"
                    .to_string(),
            ))
        }
    }

    fn confirm(
        &self,
        _reservation_id: &str,
        _place_index: usize,
        _decision: QuotaDecision,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        async { Ok(()) }
    }

    fn release(
        &self,
        _reservation_id: &str,
        _place_index: usize,
        _decision: QuotaDecision,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        async { Ok(()) }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudQuotaClientConfig {
    pub endpoint: String,
    pub token: String,
    pub product: String,
}

impl CloudQuotaClientConfig {
    pub fn from_env() -> Result<Self, StageError> {
        let endpoint = std::env::var("BIZFINDER_QUOTA_ENDPOINT")
            .map(|value| value.trim().trim_end_matches('/').to_string())
            .unwrap_or_default();
        let token = std::env::var("BIZFINDER_AUTH_TOKEN")
            .map(|value| value.trim().to_string())
            .unwrap_or_default();

        if endpoint.is_empty() || token.is_empty() {
            return Err(StageError::CloudQuota(
                "BIZFINDER_QUOTA_ENDPOINT and BIZFINDER_AUTH_TOKEN are required".to_string(),
            ));
        }

        Ok(Self {
            endpoint,
            token,
            product: PRODUCT_CODE.to_string(),
        })
    }
}

#[derive(Debug, Clone)]
pub struct CloudQuotaClient {
    config: CloudQuotaClientConfig,
    client: reqwest::Client,
}

impl CloudQuotaClient {
    pub fn from_env() -> Result<Self, StageError> {
        Ok(Self {
            config: CloudQuotaClientConfig::from_env()?,
            client: reqwest::Client::new(),
        })
    }

    pub fn new(config: CloudQuotaClientConfig) -> Self {
        Self {
            config,
            client: reqwest::Client::new(),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}/{}", self.config.endpoint, path.trim_start_matches('/'))
    }
}

impl QuotaClient for CloudQuotaClient {
    fn reserve(
        &self,
        target_count: u16,
    ) -> impl Future<Output = Result<QuotaReservation, StageError>> + Send {
        let client = self.client.clone();
        let token = self.config.token.clone();
        let url = self.url("/v1/quota/reservations");
        let product = self.config.product.clone();
        async move {
            let response = client
                .post(url)
                .bearer_auth(token)
                .json(&ReserveQuotaRequest {
                    product,
                    units: target_count,
                })
                .send()
                .await
                .map_err(cloud_quota_transport_error)?;

            if !response.status().is_success() {
                return Err(cloud_quota_status_error(response).await);
            }

            let body = response
                .json::<ReserveQuotaResponse>()
                .await
                .map_err(cloud_quota_transport_error)?;
            let id = body.reservation_id.or(body.id).ok_or_else(|| {
                StageError::CloudQuota("quota reserve response missing reservation id".to_string())
            })?;

            Ok(QuotaReservation {
                id,
                reserved_count: body.reserved_count.unwrap_or(target_count),
                remaining_balance: body.remaining_balance,
            })
        }
    }

    fn confirm(
        &self,
        reservation_id: &str,
        place_index: usize,
        decision: QuotaDecision,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        let client = self.client.clone();
        let token = self.config.token.clone();
        let url = self.url(&format!("/v1/quota/reservations/{reservation_id}/confirm"));
        let product = self.config.product.clone();
        let reservation_id = reservation_id.to_string();
        async move {
            post_quota_decision(
                client,
                token,
                url,
                QuotaDecisionRequest {
                    product,
                    reservation_id,
                    place_index,
                    decision: decision.as_str().to_string(),
                },
            )
            .await
        }
    }

    fn release(
        &self,
        reservation_id: &str,
        place_index: usize,
        decision: QuotaDecision,
    ) -> impl Future<Output = Result<(), StageError>> + Send {
        let client = self.client.clone();
        let token = self.config.token.clone();
        let url = self.url(&format!("/v1/quota/reservations/{reservation_id}/release"));
        let product = self.config.product.clone();
        let reservation_id = reservation_id.to_string();
        async move {
            post_quota_decision(
                client,
                token,
                url,
                QuotaDecisionRequest {
                    product,
                    reservation_id,
                    place_index,
                    decision: decision.as_str().to_string(),
                },
            )
            .await
        }
    }
}

#[derive(Debug, Serialize)]
struct ReserveQuotaRequest {
    product: String,
    units: u16,
}

#[derive(Debug, Deserialize)]
struct ReserveQuotaResponse {
    reservation_id: Option<String>,
    id: Option<String>,
    reserved_count: Option<u16>,
    remaining_balance: Option<i64>,
}

#[derive(Debug, Serialize)]
struct QuotaDecisionRequest {
    product: String,
    reservation_id: String,
    place_index: usize,
    decision: String,
}

async fn post_quota_decision(
    client: reqwest::Client,
    token: String,
    url: String,
    request: QuotaDecisionRequest,
) -> Result<(), StageError> {
    let response = client
        .post(url)
        .bearer_auth(token)
        .json(&request)
        .send()
        .await
        .map_err(cloud_quota_transport_error)?;

    if response.status().is_success() {
        Ok(())
    } else {
        Err(cloud_quota_status_error(response).await)
    }
}

fn cloud_quota_transport_error(error: reqwest::Error) -> StageError {
    StageError::CloudQuota(error.to_string())
}

async fn cloud_quota_status_error(response: reqwest::Response) -> StageError {
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    if body.trim().is_empty() {
        StageError::CloudQuota(format!("quota service returned HTTP {status}"))
    } else {
        StageError::CloudQuota(format!("quota service returned HTTP {status}: {body}"))
    }
}
