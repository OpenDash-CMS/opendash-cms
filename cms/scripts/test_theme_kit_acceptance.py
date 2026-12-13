"""Offline acceptance boundary fixtures."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import threading
import unittest
from http.server import BaseHTTPRequestHandler, HTTPServer
import zipfile

from theme_kit_acceptance import CLIENT, allowed, api, inspect_zip, session


class Acceptance(unittest.TestCase):
    def test_reject_redirect(self):
        hits = []

        class Handler(BaseHTTPRequestHandler):
            def do_GET(self):
                hits.append(self.path)
                self.send_response(302)
                self.send_header("Location", f"http://localhost:{self.server.server_port}/other")
                self.end_headers()

            def log_message(self, *args):
                pass

        with HTTPServer(("127.0.0.1", 0), Handler) as server:
            thread = threading.Thread(target=server.serve_forever, daemon=True)
            thread.start()
            try:
                with self.assertRaisesRegex(ValueError, "302"):
                    api(f"http://127.0.0.1:{server.server_port}", "fixture", "/read")
            finally:
                server.shutdown()
                thread.join()
        self.assertEqual(hits, ["/read"])

    def test_permissions(self):
        self.assertFalse(allowed("rest", "shop", "/api/admin/themes", {}))
        self.assertFalse(allowed("rest", "shop", "/api/v1/themes/demo-service/files/batch", {}))
        self.assertFalse(allowed("mcp", "shop", "/mcp", {"method": "tools/call",
                         "params": {"name": "activate_theme"}}))

    def test_bad_archives(self):
        with TemporaryDirectory() as directory:
            path = Path(directory) / "fixture.zip"
            for name in ("../secret", "/root/key", "runtime/test", "database/a.sqlite"):
                with zipfile.ZipFile(path, "w") as z:
                    for item in ("index.html", "theme.json", name):
                        z.writestr(item, "sample")
                with self.assertRaises(ValueError):
                    inspect_zip(path, theme=True)

    @unittest.skipUnless(hasattr(__import__("socket"), "AF_UNIX"), "requires Unix sockets")
    def test_timeout_and_abort(self):
        with TemporaryDirectory(dir="/tmp") as tmp:
            folder = Path(tmp)
            args = (folder, "http://127.0.0.1:1", "fake", "rest", "service")
            with self.assertRaises(TimeoutError):
                session(*args, seconds=0, ready=lambda *a, **k: None)
            self.assertEqual(list(folder.iterdir()), [])
            def abort():
                import socket
                with socket.socket(socket.AF_UNIX) as sock:
                    sock.connect(str(folder / "operator.sock"))
                    sock.sendall(json.dumps(["abort", None]).encode()+b"\n")
            thread = threading.Thread(target=abort)
            with self.assertRaisesRegex(RuntimeError, "aborted"):
                session(*args, seconds=3, ready=lambda *a, **k: thread.start())
            thread.join()
            self.assertEqual(list(folder.iterdir()), [])


if __name__ == "__main__":
    unittest.main()
