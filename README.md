# ledge9-connector-sdk

SDK and HTTP contract for building **Ledge9** outbound & user-connected connectors.

## Core Principles
1. **User-connected per tenant**: Users connect their own accounts via a Connect button / OAuth flow (`GET /v1/connect/start` -> `POST /v1/connect/callback`). Ledge9 stores each user's encrypted token per `(tenant_id, connector_id)` and passes it in `Authorization: Bearer <user_token>` on each `POST /v1/actions/execute` call.
2. **No static env/Vault user tokens**: Connectors must never rely on global service-wide user tokens in environment variables.
3. **Idempotent action execution**: `ActionExecuteRequest` includes `idempotency_key` and `capability`.
