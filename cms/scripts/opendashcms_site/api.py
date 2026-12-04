"""Stdlib authenticated transport and isolated native process lifecycle."""
from contextlib import contextmanager
from http.cookiejar import CookieJar
import json
import os
from pathlib import Path
import socket
import subprocess
import time
from urllib.error import HTTPError, URLError
from urllib.request import HTTPCookieProcessor, Request, build_opener

from . import FORBIDDEN_PORT


class API:
    """Minimal authenticated JSON/multipart client using CSRF + ETag headers."""

    def __init__(self, base):
        self.base = base
        self.csrf = None
        self.opener = build_opener(HTTPCookieProcessor(CookieJar()))

    def request(
        self,
        method,
        path,
        data=None,
        *,
        content_type=None,
        headers=None,
        expected=(200, 201, 204),
    ):
        hdrs = {'Origin': self.base, **(headers or {})}
        if self.csrf:
            hdrs['X-CSRF-Token'] = self.csrf
        if data is not None and not isinstance(data, bytes):
            data = json.dumps(data, ensure_ascii=False).encode()
            content_type = 'application/json'
        if content_type:
            hdrs['Content-Type'] = content_type
        try:
            response = self.opener.open(
                Request(self.base + path, data=data, headers=hdrs, method=method),
                timeout=30,
            )
        except HTTPError as error:
            response = error
        with response:
            raw = response.read()
            status = response.status
            result_headers = dict(response.headers)
        if status not in expected:
            detail = raw.decode(errors='replace')[:600]
            raise RuntimeError(f'{method} {path}: HTTP {status}; {detail}')
        try:
            value = json.loads(raw) if raw else None
        except (ValueError, UnicodeDecodeError):
            value = raw
        return value, result_headers

    def json(self, method, path, data=None, **kwargs):
        return self.request(method, path, data, **kwargs)[0]

    def login(self, username, password):
        result = self.json('POST', '/auth/login', {'username': username, 'password': password})
        self.csrf = result['csrf_token']
        return result

    def update(self, path, value):
        _, headers = self.request('GET', path)
        etag = next(v for k, v in headers.items() if k.lower() == 'etag')
        return self.json('PUT', path, value, headers={'If-Match': etag})


def free_port():
    """Return an ephemeral loopback port distinct from FORBIDDEN_PORT."""
    for _ in range(16):
        with socket.socket() as sock:
            sock.bind(('127.0.0.1', 0))
            port = sock.getsockname()[1]
        if port != FORBIDDEN_PORT:
            return port
    raise RuntimeError('Unable to allocate an ephemeral port')


def ensure_allowed_port(port):
    """Reject the Owner live-main port across seed, inspect, and serve."""
    if port == FORBIDDEN_PORT:
        raise ValueError(f'Port {FORBIDDEN_PORT} is reserved for Owner-managed live-main')


@contextmanager
def running_server(binary, site, port=0):
    """Run an isolated opendash binary against a dedicated site directory."""
    ensure_allowed_port(port)
    port = port or free_port()
    ensure_allowed_port(port)
    binary = Path(binary).resolve(strict=True)
    site = Path(site).resolve()
    env = {k: v for k, v in os.environ.items() if not k.startswith('OPENDASH_')}
    env.update(
        OPENDASH_SITE_ROOT=str(site),
        OPENDASH_DB_PATH=str(site / 'database/opendash.sqlite'),
        OPENDASH_HOST='127.0.0.1',
        OPENDASH_PORT=str(port),
        OPENDASH_PUBLIC_ORIGIN=f'http://127.0.0.1:{port}',
    )
    log_path = site / 'server.log'
    fd = os.open(log_path, os.O_WRONLY | os.O_CREAT | os.O_APPEND, 0o600)
    with os.fdopen(fd, 'ab') as log:
        proc = subprocess.Popen(
            [str(binary)],
            cwd=site,
            env=env,
            stdout=log,
            stderr=subprocess.STDOUT,
        )
        api = API(f'http://127.0.0.1:{port}')
        try:
            deadline = time.monotonic() + 45
            while time.monotonic() < deadline:
                if proc.poll() is not None:
                    raise RuntimeError('Isolated server exited; inspect its private server.log')
                try:
                    api.json('GET', '/api/health')
                    break
                except (URLError, RuntimeError):
                    time.sleep(0.1)
            else:
                raise RuntimeError('Isolated server startup timed out')
            yield api
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()
