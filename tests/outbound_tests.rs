use std::sync::Arc;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use ledge9_connector_sdk::{
    ActionExecuteRequest, ConnectCallbackRequest, ConnectExchangeResult, OutboundConnector,
    OutboundConnectorError, OutboundConnectorManifest, async_trait, outbound_router,
};
use serde_json::{Value, json};
use tower::ServiceExt;

struct FakeOutbound;

#[async_trait]
impl OutboundConnector for FakeOutbound {
    fn manifest(&self) -> OutboundConnectorManifest {
        OutboundConnectorManifest {
            schema_version: "v1".into(),
            connector_id: "demo".into(),
            name: "Demo Connector".into(),
            auth_mode: "oauth2_user".into(),
            capabilities: vec!["demo:send".into()],
        }
    }

    async fn connect_start_url(
        &self,
        tenant_id: &str,
        state: &str,
        redirect_uri: &str,
    ) -> Result<String, OutboundConnectorError> {
        Ok(format!(
            "{redirect_uri}?code=demo-code-{tenant_id}&state={state}"
        ))
    }

    async fn exchange_code(
        &self,
        req: ConnectCallbackRequest,
    ) -> Result<ConnectExchangeResult, OutboundConnectorError> {
        Ok(ConnectExchangeResult {
            access_token: format!("tok-{}", req.code),
            account_label: "owner@demo".into(),
        })
    }

    async fn execute(
        &self,
        req: ActionExecuteRequest,
        user_bearer_token: &str,
    ) -> Result<Value, OutboundConnectorError> {
        Ok(json!({
            "capability": req.capability,
            "token": user_bearer_token,
        }))
    }
}

#[tokio::test]
async fn outbound_router_serves_manifest_and_requires_bearer_token() {
    let app = outbound_router(Arc::new(FakeOutbound));

    let manifest_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/v1/manifest")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(manifest_resp.status(), StatusCode::OK);

    let unauth_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/actions/execute")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "tenant_id": "t1",
                        "automation_id": "a1",
                        "run_id": "r1",
                        "action_id": "act1",
                        "connector_id": "demo",
                        "capability": "demo:send",
                        "target": "u1",
                        "payload": {},
                        "idempotency_key": "k1"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth_resp.status(), StatusCode::UNAUTHORIZED);
}
