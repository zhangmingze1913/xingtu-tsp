import json
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from xingtu_tsp import Client, TspError


class Handler(BaseHTTPRequestHandler):
    calls = []

    def _respond(self, status, payload):
        body = json.dumps(payload).encode()
        self.send_response(status)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        Handler.calls.append(("GET", self.path, dict(self.headers)))
        if self.path == "/api/health":
            self._respond(200, {"status": "ok"})
        else:
            self._respond(200, {"name": "Test", "primary_color": "#112233"})

    def do_POST(self):
        length = int(self.headers.get("content-length", "0"))
        body = self.rfile.read(length)
        Handler.calls.append(("POST", self.path, dict(self.headers), body))
        if self.path == "/api/api-keys":
            self._respond(201, {"id": "key-1", "key": "tsp_secret"})
        elif self.path == "/api/webhooks":
            self._respond(201, {"id": "hook-1", "secret": "whsec_x"})
        elif self.path == "/api/resellers":
            self._respond(201, {"parent_org": "Partner", "child_org": "Org-A"})
        else:
            self._respond(401, {"error": {"code": "unauthorized"}})

    def log_message(self, *args):
        pass


class ClientTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        cls.thread = threading.Thread(target=cls.server.serve_forever, daemon=True)
        cls.thread.start()
        host, port = cls.server.server_address
        cls.base = f"http://{host}:{port}"

    @classmethod
    def tearDownClass(cls):
        cls.server.shutdown()
        cls.server.server_close()

    def setUp(self):
        Handler.calls.clear()

    def test_api_key_header_and_branding(self):
        client = Client(self.base, api_key="test-key")
        brand = client.branding("Org-A")
        self.assertEqual(brand["name"], "Test")
        method, path, headers = Handler.calls[0]
        self.assertEqual(method, "GET")
        self.assertTrue(path.startswith("/api/branding?org=Org-A"))
        self.assertEqual(headers.get("X-Api-Key"), "test-key")

    def test_create_api_key_body(self):
        client = Client(self.base, token="jwt")
        created = client.create_api_key("ci", "viewer", "Org-A")
        self.assertEqual(created["id"], "key-1")
        method, path, headers, body = Handler.calls[0]
        self.assertEqual(path, "/api/api-keys")
        self.assertEqual(headers.get("Authorization"), "Bearer jwt")
        self.assertEqual(json.loads(body)["org_name"], "Org-A")


    def test_create_webhook_body(self):
        client = Client(self.base, token="jwt")
        created = client.create_webhook("https://example.com/hook", "whsec_test")
        self.assertEqual(created["id"], "hook-1")
        _, path, _, body = Handler.calls[0]
        self.assertEqual(path, "/api/webhooks")
        payload = json.loads(body)
        self.assertEqual(payload["url"], "https://example.com/hook")
        self.assertEqual(payload["secret"], "whsec_test")

    def test_assign_reseller_body(self):
        client = Client(self.base, token="jwt")
        assigned = client.assign_reseller("Partner", "Org-A")
        self.assertEqual(assigned["child_org"], "Org-A")
        _, path, _, body = Handler.calls[0]
        self.assertEqual(path, "/api/resellers")
        self.assertEqual(json.loads(body)["parent_org"], "Partner")

    def test_http_error_raises(self):
        client = Client(self.base)
        with self.assertRaises(TspError) as raised:
            client.test_webhook("missing")
        self.assertEqual(raised.exception.status, 401)


if __name__ == "__main__":
    unittest.main()
