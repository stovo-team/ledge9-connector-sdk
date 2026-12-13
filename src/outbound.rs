//! Outbound action & user-connect HTTP contract for Ledge9 connectors.

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutboundConnectorManifest {
    pub schema_version: String,
    pub connector_id: String,
    pub name: String,
    pub auth_mode: String,
    pub capabilities: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionExecuteRequest {
    pub tenant_id: String,
    pub automation_id: String,
    pub run_id: String,
    pub action_id: String,
    pub connector_id: String,
    pub capability: String,
    pub target: String,
    pub payload: Value,
    pub idempotency_key: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectCallbackRequest {
    pub code: String,
    pub tenant_id: String,
    pub redirect_uri: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectExchangeResult {
    pub access_token: String,
    pub account_label: String,
}

/// Result of refreshing a user-connected provider token before an action.
/// `updated_user_token` is the replacement credential that the Ledge9 runtime
/// must encrypt and persist before dispatching the action with `access_token`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectTokenRefreshResult {
    pub access_token: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_user_token: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutboundConnectorError {
    Unauthorized(String),
    UnsupportedCapability(String),
    InvalidPayload(String),
    RateLimited,
    Upstream(String),
}

impl IntoResponse for OutboundConnectorError {
    fn into_response(self) -> Response {
        let (status, msg) = match self {
            Self::Unauthorized(m) => (StatusCode::UNAUTHORIZED, m),
            Self::UnsupportedCapability(m) => (StatusCode::FORBIDDEN, m),
            Self::InvalidPayload(m) => (StatusCode::UNPROCESSABLE_ENTITY, m),
            Self::RateLimited => (StatusCode::TOO_MANY_REQUESTS, "rate_limited".into()),
            Self::Upstream(m) => (StatusCode::BAD_GATEWAY, m),
        };
        (status, Json(json!({ "error": msg }))).into_response()
    }
}

#[async_trait]
pub trait OutboundConnector: Send + Sync {
    fn manifest(&self) -> OutboundConnectorManifest;

    async fn connect_start_url(
        &self,
        tenant_id: &str,
        state: &str,
        redirect_uri: &str,
    ) -> Result<String, OutboundConnectorError>;

    async fn exchange_code(
        &self,
        req: ConnectCallbackRequest,
    ) -> Result<ConnectExchangeResult, OutboundConnectorError>;

    /// Refresh a user-connected credential before an action when the provider
    /// requires it. Connectors that use their saved credential directly can
    /// keep the default implementation.
    async fn refresh_user_token(
        &self,
        _user_bearer_token: &str,
    ) -> Result<Option<ConnectTokenRefreshResult>, OutboundConnectorError> {
        Ok(None)
    }

    async fn execute(
        &self,
        req: ActionExecuteRequest,
        user_bearer_token: &str,
    ) -> Result<Value, OutboundConnectorError>;
}

pub fn outbound_router(connector: Arc<dyn OutboundConnector>) -> Router {
    Router::new()
        .route("/healthz", get(healthz))
        .route("/v1/manifest", get(manifest_handler))
        .route("/v1/connect/start", get(connect_start_handler))
        .route("/v1/connect/callback", post(connect_callback_handler))
        .route("/v1/connect/refresh", post(connect_refresh_handler))
        .route("/v1/actions/execute", post(execute_handler))
        .with_state(connector)
}

async fn healthz() -> impl IntoResponse {
    (StatusCode::OK, Json(json!({ "status": "ok" })))
}

async fn manifest_handler(State(conn): State<Arc<dyn OutboundConnector>>) -> impl IntoResponse {
    (StatusCode::OK, Json(conn.manifest()))
}

async fn connect_start_handler(
    State(conn): State<Arc<dyn OutboundConnector>>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let tenant_id = params.get("tenant_id").map(String::as_str).unwrap_or("");
    let state = params.get("state").map(String::as_str).unwrap_or("");
    let redirect_uri = params.get("redirect_uri").map(String::as_str).unwrap_or("");
    match conn.connect_start_url(tenant_id, state, redirect_uri).await {
        Ok(url) => Redirect::temporary(&url).into_response(),
        Err(err) => err.into_response(),
    }
}

async fn connect_callback_handler(
    State(conn): State<Arc<dyn OutboundConnector>>,
    Json(req): Json<ConnectCallbackRequest>,
) -> Response {
    match conn.exchange_code(req).await {
        Ok(res) => (StatusCode::OK, Json(res)).into_response(),
        Err(err) => err.into_response(),
    }
}

async fn connect_refresh_handler(
    State(conn): State<Arc<dyn OutboundConnector>>,
    headers: HeaderMap,
) -> Response {
    let token = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| {
            s.strip_prefix("Bearer ")
                .or_else(|| s.strip_prefix("bearer "))
        })
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let Some(token) = token else {
        return OutboundConnectorError::Unauthorized("missing user bearer token".into())
            .into_response();
    };
    match conn.refresh_user_token(token).await {
        Ok(Some(result)) => (StatusCode::OK, Json(result)).into_response(),
        Ok(None) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => err.into_response(),
    }
}

async fn execute_handler(
    State(conn): State<Arc<dyn OutboundConnector>>,
    headers: HeaderMap,
    Json(req): Json<ActionExecuteRequest>,
) -> Response {
    let token = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| {
            s.strip_prefix("Bearer ")
                .or_else(|| s.strip_prefix("bearer "))
        })
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let Some(token) = token else {
        return OutboundConnectorError::Unauthorized("missing user bearer token".into())
            .into_response();
    };
    match conn.execute(req, token).await {
        Ok(res) => (StatusCode::OK, Json(res)).into_response(),
        Err(err) => err.into_response(),
    }
}
