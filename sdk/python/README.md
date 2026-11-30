# xingtu-tsp Python SDK

Zero-dependency client for the stable HTTP API in `docs/openapi.json`.

```python
from xingtu_tsp import Client

admin = Client("http://127.0.0.1:8090", token="<jwt>")
key = admin.create_api_key("ci", "viewer", "Org-A")
client = Client("http://127.0.0.1:8090", api_key=key["key"])
print(client.branding("Org-A"))
```

Test:

```bash
python -m unittest discover -s sdk/python -v
```

Capabilities:

```text
health / branding
API key create/list/rotate/revoke/usage
Webhook create/list/test/deliveries/replay
Reseller assign/list/remove
Org/reseller usage
Audit
```

Not covered:

```text
protocol gateways (JT808/JT809/GB32960 are not HTTP)
billing settlement
video AI / mobile / maps
```
