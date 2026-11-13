import json
import socket
import threading
import urllib.error
import urllib.request
from http.server import BaseHTTPRequestHandler

from helpers import FactoryTestCase, make_repo, run_git, stub_config, write

from factory import config as cfg
from factory.board import Board
from factory.hub import Hub, HubError, PeerPoller, QuietHTTPServer, is_loopback

NO_PROXY = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def get(url, headers=None, method="GET"):
    request = urllib.request.Request(url, headers=headers or {}, method=method)
    try:
        with NO_PROXY.open(request, timeout=10) as response:
            return response.status, dict(response.headers), response.read()
    except urllib.error.HTTPError as exc:
        with exc:
            return exc.code, dict(exc.headers), exc.read()


class HubTestCase(FactoryTestCase):
    def setUp(self):
        super().setUp()
        self.checkout, self.bare = make_repo(self.tmp)
        other = self.tmp / "other"
        run_git(self.tmp, "clone", "-q", str(self.bare), str(other))
        run_git(other, "checkout", "-q", "-b", "local-1")
        write(other / "docs/sdlc/local-1/status.json", json.dumps({"ticket": "local-1", "phase": "define",
                                                                  "status": "pass", "next": "plan"}))
        write(other / "docs/sdlc/local-1/factory.json", json.dumps({"ticket": "local-1", "owner_host": "x"}))
        write(other / "docs/sdlc/local-1/spec.md", "# Spec\n\nExport orders.\n")
        write(other / "docs/sdlc/local-1/evidence/ac1.txt", "ok\n")
        write(other / "docs/sdlc/local-1/evidence/deep/x.txt", "deep\n")
        write(other / "secret.txt", "top secret\n")
        run_git(other, "add", "-A")
        run_git(other, "commit", "-q", "-m", "work")
        run_git(other, "push", "-q", "origin", "local-1")
        run_git(self.checkout, "fetch", "-q", "origin")
        self.config = stub_config(self.checkout)

    def start(self, **kw):
        hub = Hub(self.config, Board(self.config), host="127.0.0.1", port=0, **kw)
        host, port = hub.start()
        self.addCleanup(hub.stop)
        return f"http://{host}:{port}"


class HubEndpointsTest(HubTestCase):
    def test_pages_and_api(self):
        base = self.start()
        code, headers, body = get(base + "/healthz")
        self.assertEqual((code, json.loads(body)["ok"]), (200, True))

        code, headers, body = get(base + "/")
        self.assertEqual(code, 200)
        self.assertTrue(headers["Content-Type"].startswith("text/html"))
        csp = headers["Content-Security-Policy"]
        for part in ("default-src 'none'", "script-src 'unsafe-inline'", "style-src 'unsafe-inline'",
                     "connect-src 'self'", "frame-ancestors 'none'"):
            self.assertIn(part, csp)
        self.assertEqual(headers["X-Content-Type-Options"], "nosniff")
        self.assertIn(b"<html", body[:200].lower())

        code, headers, body = get(base + "/fixture.json")
        self.assertEqual(code, 200)
        self.assertIn("tickets", json.loads(body))

        code, headers, body = get(base + "/api/board")
        self.assertEqual(code, 200)
        self.assertEqual(headers["Cache-Control"], "no-store")
        self.assertEqual(headers["X-Content-Type-Options"], "nosniff")
        board = json.loads(body)
        self.assertEqual([t["id"] for t in board["tickets"]], ["local-1"])
        self.assertEqual(board["tickets"][0]["artifacts"], ["spec.md", "evidence/ac1.txt"])

        code, _, body = get(base + "/api/status")
        status = json.loads(body)
        self.assertEqual((code, status["name"], status["self"]), (200, "testhost", True))

        code, headers, body = get(base + "/api/artifact?project=app&ticket=local-1&name=spec.md")
        self.assertEqual((code, body), (200, b"# Spec\n\nExport orders.\n"))
        self.assertTrue(headers["Content-Type"].startswith("text/plain"))
        self.assertEqual(headers["Cache-Control"], "no-store")
        code, _, body = get(base + "/api/artifact?project=app&ticket=local-1&name=evidence/ac1.txt")
        self.assertEqual((code, body), (200, b"ok\n"))

        code, _, _ = get(base + "/api/board", method="POST")
        self.assertEqual(code, 405)
        self.assertEqual(get(base + "/nope")[0], 404)
        self.assertEqual(get(base + "/api/nope")[0], 404)

    def test_artifact_validation(self):
        base = self.start()
        q = base + "/api/artifact?"
        bad_names = ["../../../secret.txt", "..%2F..%2F..%2Fsecret.txt", "evidence/../status.json",
                     "%2Fetc%2Fpasswd", "evidence/deep/x.txt", ".git", "evidence%2F..%2F..", "", "a%00b",
                     "spec.md%0A"]
        for name in bad_names:
            with self.subTest(name=name):
                code, _, body = get(f"{q}project=app&ticket=local-1&name={name}")
                self.assertEqual(code, 400, body)
                self.assertNotIn(b"top secret", body)
        for query, want in [
            ("project=app&ticket=local-1&name=spec.md&name=plan.md", 400),
            ("project=app&ticket=local-1", 400),
            ("project=app&ticket=local-1%3Brm&name=spec.md", 400),
            ("project=app&ticket=..%2Fmain&name=spec.md", 400),
            ("project=app&ticket=local-2&name=spec.md", 404),
            ("project=nope&ticket=local-1&name=spec.md", 404),
            ("project=app&ticket=local-1&name=plan.md", 404),
            ("project=app&ticket=local-1&name=status.json", 200),
        ]:
            with self.subTest(query=query):
                self.assertEqual(get(q + query)[0], want)


class HubAuthTest(HubTestCase):
    def test_token_required_for_api_only(self):
        base = self.start(token="s3cret", require_token=True)
        self.assertEqual(get(base + "/api/board")[0], 401)
        self.assertEqual(get(base + "/api/board", {"Authorization": "Bearer wrong"})[0], 401)
        self.assertEqual(get(base + "/api/board?token=wrong")[0], 401)
        self.assertEqual(get(base + "/api/board", {"Authorization": "Bearer s3cret"})[0], 200)
        self.assertEqual(get(base + "/api/board?token=s3cret")[0], 200)
        self.assertEqual(get(base + "/api/status?token=s3cret&token=s3cret")[0], 401)
        self.assertEqual(get(base + "/api/artifact?project=app&ticket=local-1&name=spec.md&token=s3cret")[0], 200)
        self.assertEqual(get(base + "/api/artifact?project=app&ticket=local-1&name=spec.md")[0], 401)
        self.assertEqual(get(base + "/")[0], 200)
        self.assertEqual(get(base + "/healthz")[0], 200)
        code, headers, _ = get(base + "/api/status")
        self.assertIn("Bearer", headers["WWW-Authenticate"])

    def test_refuses_a_non_loopback_host_without_a_token(self):
        board = Board(self.config)
        for host in ("0.0.0.0", "192.168.1.5", "::", "mbp.tailnet.ts.net"):
            with self.subTest(host=host):
                with self.assertRaisesRegex(HubError, "set hub.token"):
                    Hub(cfg.deep_merge(self.config, {"hub": {"host": host, "token": None}}), board)
        hub = Hub(cfg.deep_merge(self.config, {"hub": {"host": "0.0.0.0", "token": "t"}}), board)
        self.assertTrue(hub.require_token)
        loop = Hub(self.config, board)
        self.assertFalse(loop.require_token)

    def test_is_loopback(self):
        for host in ("127.0.0.1", "127.0.0.2", "::1", "[::1]", "localhost"):
            self.assertTrue(is_loopback(host), host)
        for host in ("0.0.0.0", "::", "10.0.0.1", "100.64.1.2", "example.com", ""):
            self.assertFalse(is_loopback(host), host)


# ---------------------------------------------------------------- peers


class FakePeer:
    """A machine's /api/status behind a token."""

    def __init__(self, token="peer-token"):
        entry = {"name": "studio", "self": True, "state": "online", "last_seen": "x", "version": "0.1.0",
                 "agents": {"claude": True}, "slots": {"used": 1, "max": 3},
                 "running": [{"project": "app", "ticket": "gh-3", "step": "build", "agent": "claude",
                              "model": "m", "started_at": "2026-11-12T09:00:00Z"}]}

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, *args):
                pass

            def do_GET(self):
                if self.headers.get("Authorization") != f"Bearer {token}":
                    self.send_response(401)
                    self.end_headers()
                    return
                body = json.dumps(entry).encode()
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

        self.server = QuietHTTPServer(("127.0.0.1", 0), Handler)
        self.url = f"http://127.0.0.1:{self.server.server_address[1]}"
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def stop(self):
        self.server.shutdown()
        self.server.server_close()


def closed_port():
    sock = socket.socket()
    sock.bind(("127.0.0.1", 0))
    port = sock.getsockname()[1]
    sock.close()
    return port


class PeerPollerTest(FactoryTestCase):
    def test_states_and_last_known_entry(self):
        peer = FakePeer()
        self.addCleanup(peer.stop)
        poller = PeerPoller({
            "studio": {"url": peer.url, "token": "peer-token"},
            "badtoken": {"url": peer.url, "token": "nope"},
            "nuc": {"url": f"http://127.0.0.1:{closed_port()}", "token": "t"},
            "weird": {"url": "file:///etc/passwd"},
        }, timeout=2)
        self.assertEqual([e["state"] for e in poller.entries()], ["checking"] * 4)
        poller.poll_once()
        entries = {e["name"]: e for e in poller.entries()}
        self.assertEqual(entries["studio"]["state"], "online")
        self.assertFalse(entries["studio"]["self"])
        self.assertEqual(entries["studio"]["slots"], {"used": 1, "max": 3})
        self.assertEqual(entries["studio"]["running"][0]["ticket"], "gh-3")
        self.assertEqual(entries["badtoken"]["state"], "unauthorized")
        self.assertEqual(entries["nuc"]["state"], "offline")
        self.assertIsNone(entries["nuc"]["last_seen"])
        self.assertEqual(entries["weird"]["state"], "offline")
        seen = entries["studio"]["last_seen"]

        peer.stop()
        poller.poll_once()
        studio = poller.entries()[0]
        self.assertEqual(studio["state"], "offline")
        self.assertEqual((studio["last_seen"], studio["version"], studio["running"][0]["ticket"]),
                         (seen, "0.1.0", "gh-3"))

    def test_board_lists_peers_after_this_machine(self):
        checkout, _ = make_repo(self.tmp)
        config = stub_config(checkout)
        peers = PeerPoller({"nuc": {"url": f"http://127.0.0.1:{closed_port()}"}}, timeout=1)
        board = Board(config, peers=peers.entries).build()
        self.assertEqual([(m["name"], m["self"], m["state"]) for m in board["machines"]],
                         [("testhost", True, "offline"), ("nuc", False, "checking")])
