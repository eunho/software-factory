"""The hub: one HTTP server per machine for the board, artifacts and this machine's status.

It binds loopback by default. Bound anywhere else it refuses to start without
`hub.token`, and every `/api/` request must carry it (`Authorization: Bearer`
or `?token=`). Peers listed under `machines` are polled in the background
through their `/api/status`.
"""
from __future__ import annotations

import hmac
import ipaddress
import json
import logging
import re
import socketserver
import threading
import urllib.error
import urllib.parse
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any

from factory import __version__
from factory.board import Board, valid_artifact_name
from factory.timeutil import utc_now_iso

log = logging.getLogger(__name__)

WEB_DIR = Path(__file__).resolve().parent / "web"
DASHBOARD = WEB_DIR / "dashboard.html"
FIXTURE = WEB_DIR / "fixture.json"
TICKET_RE = re.compile(r"^[a-z][a-z0-9]*-[0-9]{1,9}$")
MAX_ARTIFACT_BYTES = 2_000_000
PEER_INTERVAL_S = 15.0
PEER_TIMEOUT_S = 3.0
PEER_STATES = ("online", "offline", "unauthorized", "checking")
DASHBOARD_CSP = ("default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; "
                 "img-src 'self' data:; font-src 'self'; base-uri 'none'; form-action 'none'; "
                 "frame-ancestors 'none'")
TEXT_CSP = "default-src 'none'; sandbox"


class HubError(RuntimeError):
    """The hub cannot start as configured."""


def is_loopback(host: str) -> bool:
    """True for `localhost` and loopback addresses; any other name or address is not."""
    if host == "localhost":
        return True
    try:
        return ipaddress.ip_address(host.strip("[]")).is_loopback
    except ValueError:
        return False


# ---------------------------------------------------------------- peers


def _placeholder(name: str, state: str) -> dict[str, Any]:
    return {"name": name, "self": False, "state": state, "last_seen": None, "version": None, "agents": {},
            "slots": {"used": 0, "max": 0}, "running": []}


def fetch_status(url: str, token: str | None, timeout: float = PEER_TIMEOUT_S) -> tuple[str, dict[str, Any] | None]:
    """GET `<url>/api/status`: (`online`, entry), (`unauthorized`, None) or (`offline`, None)."""
    headers = {"Accept": "application/json"}
    if token:
        headers["Authorization"] = f"Bearer {token}"
    request = urllib.request.Request(url.rstrip("/") + "/api/status", headers=headers)
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    try:
        with opener.open(request, timeout=timeout) as response:
            data = json.loads(response.read(1_000_000))
    except urllib.error.HTTPError as exc:
        exc.close()
        return ("unauthorized" if exc.code in (401, 403) else "offline"), None
    except (urllib.error.URLError, OSError, ValueError):
        return "offline", None
    return ("online", data) if isinstance(data, dict) else ("offline", None)


class PeerPoller:
    """Polls each `machines` entry's `/api/status`; an unreachable machine keeps its last known entry."""

    def __init__(self, machines: dict[str, Any], *, interval: float = PEER_INTERVAL_S,
                 timeout: float = PEER_TIMEOUT_S):
        self.machines = {name: dict(spec or {}) for name, spec in (machines or {}).items()}
        self.interval = interval
        self.timeout = timeout
        self._lock = threading.Lock()
        self._entries = {name: _placeholder(name, "checking") for name in self.machines}
        self._stop = threading.Event()
        self._thread: threading.Thread | None = None

    def entries(self) -> list[dict[str, Any]]:
        """Every peer's entry, in config order."""
        with self._lock:
            return [dict(self._entries[name]) for name in self.machines]

    def _poll_one(self, name: str) -> None:
        spec = self.machines[name]
        url = str(spec.get("url") or "")
        if urllib.parse.urlsplit(url).scheme not in ("http", "https"):
            state, data = "offline", None
            log.warning("machine %s: url must be http(s)://host:port", name)
        else:
            state, data = fetch_status(url, spec.get("token"), self.timeout)
        with self._lock:
            entry = dict(self._entries.get(name) or _placeholder(name, state))
            if state == "online" and data is not None:
                entry.update({
                    "name": str(data.get("name") or name),
                    "version": data.get("version"),
                    "agents": data.get("agents") if isinstance(data.get("agents"), dict) else {},
                    "slots": data.get("slots") if isinstance(data.get("slots"), dict) else {"used": 0, "max": 0},
                    "running": [r for r in data.get("running") or [] if isinstance(r, dict)],
                    "last_seen": utc_now_iso(),
                })
            entry["self"] = False
            entry["state"] = state
            self._entries[name] = entry

    def poll_once(self) -> None:
        """Poll every peer once, in parallel."""
        threads = [threading.Thread(target=self._poll_one, args=(name,), daemon=True) for name in self.machines]
        for thread in threads:
            thread.start()
        for thread in threads:
            thread.join(self.timeout + 2)

    def start(self) -> None:
        """Poll in a background thread until `stop()`."""
        if not self.machines or self._thread is not None:
            return

        def loop() -> None:
            while not self._stop.is_set():
                self.poll_once()
                self._stop.wait(self.interval)

        self._thread = threading.Thread(target=loop, name="factory-peers", daemon=True)
        self._thread.start()

    def stop(self) -> None:
        """Stop the background thread."""
        self._stop.set()


# ---------------------------------------------------------------- the server


class QuietHTTPServer(ThreadingHTTPServer):
    """ThreadingHTTPServer without the reverse DNS lookup `HTTPServer.server_bind` does (it can stall for seconds)."""

    daemon_threads = True

    def server_bind(self) -> None:
        socketserver.TCPServer.server_bind(self)
        host, port = self.server_address[:2]
        self.server_name = str(host)
        self.server_port = int(port)


class Hub:
    """The HTTP server. `require_token` defaults to "the host is not loopback"."""

    def __init__(self, config: dict[str, Any], board: Board, *, host: str | None = None, port: int | None = None,
                 token: str | None = None, require_token: bool | None = None, peers: PeerPoller | None = None):
        hub = config.get("hub") or {}
        self.host = host or str(hub.get("host") or "127.0.0.1")
        self.port = int(hub.get("port", 4790) if port is None else port)
        self.token = token if token is not None else hub.get("token")
        self.require_token = (not is_loopback(self.host)) if require_token is None else require_token
        if self.require_token and not self.token:
            raise HubError(f"hub.host {self.host} is not loopback: set hub.token in the config "
                           "(every /api request will need it)")
        self.board = board
        self.peers = peers
        self.server: ThreadingHTTPServer | None = None
        self._thread: threading.Thread | None = None

    def authorized(self, header: str | None, query_tokens: list[str] | None) -> bool:
        """True when no token is required, or the request carries the right one (constant-time compare)."""
        if not self.require_token:
            return True
        supplied = None
        if header and header.startswith("Bearer "):
            supplied = header[len("Bearer "):].strip()
        elif query_tokens and len(query_tokens) == 1:
            supplied = query_tokens[0]
        if not supplied or not self.token:
            return False
        return hmac.compare_digest(supplied.encode(), str(self.token).encode())

    def start(self) -> tuple[str, int]:
        """Bind and serve in a background thread; returns the bound (host, port)."""
        self.server = QuietHTTPServer((self.host, self.port), _Handler)
        self.server.hub = self  # type: ignore[attr-defined]
        self._thread = threading.Thread(target=self.server.serve_forever, name="factory-hub", daemon=True)
        self._thread.start()
        if self.peers is not None:
            self.peers.start()
        host, port = self.server.server_address[:2]
        log.info("hub listening on http://%s:%s/", host, port)
        return str(host), int(port)

    def stop(self) -> None:
        """Stop serving and close the socket."""
        if self.peers is not None:
            self.peers.stop()
        if self.server is not None:
            self.server.shutdown()
            self.server.server_close()
            self.server = None

    @property
    def url(self) -> str:
        """The board's URL."""
        host, port = self.server.server_address[:2] if self.server else (self.host, self.port)
        shown = f"[{host}]" if ":" in str(host) else host
        return f"http://{shown}:{port}/"


class _Handler(BaseHTTPRequestHandler):
    server_version = "factory-hub"
    sys_version = ""

    @property
    def hub(self) -> Hub:
        return self.server.hub  # type: ignore[attr-defined]

    def log_message(self, format: str, *args: Any) -> None:  # noqa: A002 - signature of the base class
        log.debug("%s %s", self.address_string(), re.sub(r"token=[^&\s\"]*", "token=***", format % args))

    # ------------------------------------------------------------ responses

    def _send(self, code: int, body: bytes, content_type: str, *, head: bool = False,
              extra: dict[str, str] | None = None) -> None:
        self.send_response(code)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Referrer-Policy", "no-referrer")
        for key, value in (extra or {}).items():
            self.send_header(key, value)
        self.end_headers()
        if not head:
            self.wfile.write(body)

    def _json(self, code: int, data: Any, *, head: bool = False, extra: dict[str, str] | None = None) -> None:
        headers = {"Cache-Control": "no-store", **(extra or {})}
        self._send(code, json.dumps(data).encode(), "application/json; charset=utf-8", head=head, extra=headers)

    def _file(self, path: Path, content_type: str, *, head: bool, extra: dict[str, str]) -> None:
        try:
            body = path.read_bytes()
        except OSError:
            self._json(404, {"error": "not found"}, head=head)
            return
        self._send(200, body, content_type, head=head, extra=extra)

    # ------------------------------------------------------------ routing

    def do_GET(self) -> None:  # noqa: N802 - http.server naming
        self._route(head=False)

    def do_HEAD(self) -> None:  # noqa: N802
        self._route(head=True)

    def _not_allowed(self) -> None:
        self._json(405, {"error": "method not allowed"}, extra={"Allow": "GET, HEAD"})

    do_POST = do_PUT = do_PATCH = do_DELETE = _not_allowed  # noqa: N815

    def _route(self, head: bool) -> None:
        url = urllib.parse.urlsplit(self.path)
        path = url.path
        query = urllib.parse.parse_qs(url.query, keep_blank_values=True)
        if path in ("/", "/index.html"):
            self._file(DASHBOARD, "text/html; charset=utf-8", head=head,
                       extra={"Content-Security-Policy": DASHBOARD_CSP, "X-Frame-Options": "DENY",
                              "Cache-Control": "no-cache"})
            return
        if path == "/fixture.json":
            self._file(FIXTURE, "application/json; charset=utf-8", head=head, extra={"Cache-Control": "no-cache"})
            return
        if path == "/healthz":
            self._json(200, {"ok": True, "machine": self.hub.board.host, "version": __version__}, head=head)
            return
        if not path.startswith("/api/"):
            self._json(404, {"error": "not found"}, head=head)
            return
        if not self.hub.authorized(self.headers.get("Authorization"), query.get("token")):
            self._json(401, {"error": "unauthorized"}, head=head, extra={"WWW-Authenticate": 'Bearer realm="factory"'})
            return
        try:
            if path == "/api/board":
                self._json(200, self.hub.board.build(), head=head)
            elif path == "/api/status":
                self._json(200, self.hub.board.machine_entry(), head=head)
            elif path == "/api/artifact":
                self._artifact(query, head)
            else:
                self._json(404, {"error": "not found"}, head=head)
        except Exception:  # never leak a traceback to the client
            log.exception("hub: %s failed", path)
            self._json(500, {"error": "internal error"}, head=head)

    def _artifact(self, query: dict[str, list[str]], head: bool) -> None:
        def one(key: str) -> str | None:
            values = query.get(key) or []
            return values[0] if len(values) == 1 and values[0] else None

        project, ticket, name = one("project"), one("ticket"), one("name")
        if not (project and ticket and name):
            self._json(400, {"error": "project, ticket and name are required, once each"}, head=head)
            return
        if not valid_artifact_name(name):
            self._json(400, {"error": "name must be a plain file name or evidence/<file>"}, head=head)
            return
        if not TICKET_RE.fullmatch(ticket):
            self._json(400, {"error": "invalid ticket id"}, head=head)
            return
        board = self.hub.board
        if not board.known_ticket(project, ticket):
            self._json(404, {"error": "unknown project or ticket"}, head=head)
            return
        text = board.read_artifact(project, ticket, name)
        if text is None:
            self._json(404, {"error": f"{name} is not on origin/{ticket}"}, head=head)
            return
        body = text.encode("utf-8")[:MAX_ARTIFACT_BYTES]
        self._send(200, body, "text/plain; charset=utf-8", head=head,
                   extra={"Cache-Control": "no-store", "Content-Security-Policy": TEXT_CSP})
