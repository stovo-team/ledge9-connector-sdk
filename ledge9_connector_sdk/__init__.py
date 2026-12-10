"""Minimal Ledge9 Connector SDK runtime contract."""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any, Callable


@dataclass(frozen=True)
class ConnectorManifest:
    connector_id: str
    name: str
    auth_mode: str
    capabilities: list[str]
    schema_version: str = "v1"


@dataclass(frozen=True)
class ActionExecuteContext:
    tenant_id: str
    automation_id: str
    run_id: str
    action_id: str
    connector_id: str
    capability: str
    target: str
    payload: dict[str, Any]
    idempotency_key: str
    user_bearer_token: str


class Ledge9ConnectorApp:
    """Routes incoming Ledge9 `/v1/actions/execute` requests by capability."""

    def __init__(self, manifest: ConnectorManifest) -> None:
        self.manifest = manifest
        self._handlers: dict[str, Callable[[ActionExecuteContext], dict[str, Any]]] = {}

    def capability(self, name: str):
        def decorator(fn: Callable[[ActionExecuteContext], dict[str, Any]]):
            self._handlers[name] = fn
            return fn
        return decorator

    def execute(self, ctx: ActionExecuteContext) -> dict[str, Any]:
        if not ctx.user_bearer_token:
            raise PermissionError("missing user bearer token")
        handler = self._handlers.get(ctx.capability)
        if handler is None:
            raise KeyError(f"unsupported capability: {ctx.capability}")
        return handler(ctx)
