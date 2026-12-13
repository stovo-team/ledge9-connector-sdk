# Ledge9 Connector SDK (Rust)

Rust SDK and protocol host for out-of-process Ledge9 Insight connectors. The SDK keeps the existing HTTP/JSON v1 wire contract so Rust services can replace the former Python host without changing Insight clients.

## Build and test

```sh
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

## Connector host

Run `ledge9-connector host --manifest connectors.json --listen 0.0.0.0:8080`. The JSON manifest maps connector kinds to isolated HTTP services:

```json
{
  "connectors": {
    "calendar": "http://calendar-connector:8081",
    "jira": "http://jira-connector:8082"
  }
}
```

Set `CONNECTOR_AUTH_TOKEN` to require bearer auth. `POST /connectors/reload` rereads the manifest; built-in connector kinds cannot be replaced. The host also supports Unix-domain sockets with `--uds /run/ledge9/connectors.sock`. It routes connector calls over HTTP/JSON and does not load plugin source code into its process.

The stable connector routes are `/scopes`, `/backfill/begin`, `/backfill/continue`, `/events`, `/changes`, `/resources/{id}/snapshot`, `/authorization:check`, and `/citations:resolve`. Use `/connectors/{kind}/...` or root routes with `X-Connector-Kind`. `/health` and authenticated `/connectors` remain available.

### User-connected outbound connectors

`outbound_router` exposes `POST /v1/connect/start`, `POST /v1/connect/callback`, `POST /v1/connect/refresh`, and `POST /v1/actions/execute`. The runtime calls `/v1/connect/refresh` with the saved per-tenant credential before an action. Connectors that do not need refresh return `204 No Content` through the default trait method. A refresh-capable connector returns `ConnectTokenRefreshResult` with a short-lived `access_token` for the action and, when the provider rotates it, an `updated_user_token`. The runtime encrypts and persists the replacement credential before dispatching the action. Older services without this route remain compatible; the runtime treats `404` and `405` as no refresh support.

## CLI

- `ledge9-connector test <url> [--kind <kind>]` validates the scopes, backfill, and events response shapes.
- `ledge9-connector init <kind>` creates a Rust project scaffold.
- `ledge9-connector host --manifest <path>` starts the routing host.

Connector implementations use the `Connector` async trait and `ConnectorHost` from this crate. See `examples/minimal_connector.rs` for the protocol fixture.

## Compatibility

This is the Rust 0.2 SDK. Existing Python connector projects must be migrated to Rust or exposed as separately managed HTTP services before removing their Python runtime. The host itself remains language-neutral at the process boundary.

## License

Apache-2.0
