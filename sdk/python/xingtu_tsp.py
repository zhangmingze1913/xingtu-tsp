"""Minimal zero-dependency Python client for the xingtu-tsp API.

The contract is documented in docs/openapi.json. This client intentionally
covers the stable platform endpoints only; protocol gateways are not HTTP.
"""

from __future__ import annotations

import json
import urllib.error
import urllib.parse
import urllib.request
from typing import Any, Optional


class TspError(RuntimeError):
    def __init__(self, status: int, payload: Any):
        super().__init__(f"HTTP {status}: {payload}")
        self.status = status
        self.payload = payload


class Client:
    def __init__(
        self,
        base_url: str = "http://127.0.0.1:8090",
        *,
        token: Optional[str] = None,
        api_key: Optional[str] = None,
        timeout: float = 10.0,
    ) -> None:
        self.base_url = base_url.rstrip("/")
        self.token = token
        self.api_key = api_key
        self.timeout = timeout

    def _call(self, method: str, path: str, body: Any = None) -> Any:
        data = None
        headers = {"accept": "application/json"}
        if body is not None:
            data = json.dumps(body).encode("utf-8")
            headers["content-type"] = "application/json"
        if self.api_key:
            headers["x-api-key"] = self.api_key
        elif self.token:
            headers["authorization"] = f"Bearer {self.token}"
        request = urllib.request.Request(
            f"{self.base_url}{path}", data=data, headers=headers, method=method
        )
        try:
            with urllib.request.urlopen(request, timeout=self.timeout) as response:
                raw = response.read()
                return json.loads(raw) if raw else None
        except urllib.error.HTTPError as error:
            raw = error.read()
            try:
                payload = json.loads(raw) if raw else None
            except json.JSONDecodeError:
                payload = raw.decode("utf-8", "replace")
            raise TspError(error.code, payload) from error

    def health(self) -> Any:
        return self._call("GET", "/api/health")

    def branding(self, org: Optional[str] = None) -> Any:
        path = "/api/branding"
        if org:
            path += f"?org={urllib.parse.quote(org)}"
        return self._call("GET", path)

    def update_branding(
        self, org: str, name: str, primary_color: str, logo_url: Optional[str] = None
    ) -> Any:
        return self._call(
            "PUT",
            f"/api/branding/{urllib.parse.quote(org)}",
            {"name": name, "primary_color": primary_color, "logo_url": logo_url},
        )

    def create_api_key(
        self, name: str, role: str = "viewer", org_name: str = ""
    ) -> Any:
        return self._call(
            "POST",
            "/api/api-keys",
            {"name": name, "role": role, "org_name": org_name},
        )

    def list_api_keys(self) -> Any:
        return self._call("GET", "/api/api-keys")

    def rotate_api_key(self, key_id: str) -> Any:
        return self._call("POST", f"/api/api-keys/{key_id}/rotate")

    def revoke_api_key(self, key_id: str) -> Any:
        return self._call("DELETE", f"/api/api-keys/{key_id}")

    def api_key_usage(self, key_id: str) -> Any:
        return self._call("GET", f"/api/api-keys/{key_id}/usage")

    def create_webhook(self, url: str, secret: Optional[str] = None) -> Any:
        body = {"url": url}
        if secret:
            body["secret"] = secret
        return self._call("POST", "/api/webhooks", body)

    def list_webhooks(self) -> Any:
        return self._call("GET", "/api/webhooks")

    def test_webhook(self, webhook_id: str) -> Any:
        return self._call("POST", f"/api/webhooks/{webhook_id}/test")

    def webhook_deliveries(self, webhook_id: str) -> Any:
        return self._call("GET", f"/api/webhooks/{webhook_id}/deliveries")

    def replay_delivery(self, webhook_id: str, delivery_id: str) -> Any:
        return self._call(
            "POST",
            f"/api/webhooks/{webhook_id}/deliveries/{delivery_id}/replay",
        )

    def assign_reseller(self, parent_org: str, child_org: str) -> Any:
        return self._call(
            "POST",
            "/api/resellers",
            {"parent_org": parent_org, "child_org": child_org},
        )

    def list_resellers(self) -> Any:
        return self._call("GET", "/api/resellers")

    def remove_reseller(self, parent_org: str, child_org: str) -> Any:
        return self._call("DELETE", f"/api/resellers/{parent_org}/{child_org}")

    def org_usage(self) -> Any:
        return self._call("GET", "/api/usage/org")

    def reseller_usage(self, parent_org: str) -> Any:
        return self._call("GET", f"/api/usage/reseller/{parent_org}")

    def audit(self, action: Optional[str] = None) -> Any:
        path = "/api/audit"
        if action:
            path += f"?action={urllib.parse.quote(action)}"
        return self._call("GET", path)
