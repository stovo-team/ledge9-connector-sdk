# Ledge9 Connector SDK Agent Guide

1. Use `ledge9` naming everywhere (`ledge9_connector_sdk`, `ledge9-*`). Never hardcode `stovo` identifiers.
2. Every connector exposes:
   - `GET /healthz`
   - `GET /v1/manifest` (returns `ConnectorManifest`)
   - `GET /v1/connect/start` & `POST /v1/connect/callback` (user OAuth/account connect flow)
   - `POST /v1/actions/execute` (executes `ActionExecuteRequest` using the user's `Authorization: Bearer` token)
3. Never read user account tokens from environment variables or Vault.
