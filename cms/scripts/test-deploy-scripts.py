#!/usr/bin/env python3
"""Offline self-tests and mock-server checks for OpenDash deploy scripts and templates."""

from __future__ import annotations

import functools
import hashlib
import http.server
import io
import json
import os
import platform
import shutil
import socketserver
import subprocess
import sys
import tarfile
import tempfile
import threading
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DEPLOY_DIR = ROOT / "cms" / "deploy"


def find_unix_tool(name: str) -> str | None:
    found = shutil.which(name)
    if found:
        return found
    if os.name == "nt":
        for candidate in (
            rf"C:\Program Files\Git\bin\{name}.exe",
            rf"C:\Program Files\Git\usr\bin\{name}.exe",
        ):
            if os.path.isfile(candidate):
                return candidate
    return None


def find_powershell() -> str | None:
    for name in ("pwsh", "powershell", "powershell.exe"):
        found = shutil.which(name)
        if found:
            return found
    return None


class QuietHandler(http.server.SimpleHTTPRequestHandler):
    def log_message(self, format: str, *args: object) -> None:  # noqa: A002
        return


def serve_dir_once(directory: Path) -> tuple[socketserver.TCPServer, int]:
    handler = functools.partial(QuietHandler, directory=str(directory))
    server = socketserver.TCPServer(("127.0.0.1", 0), handler)
    port = server.server_address[1]
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    return server, port


def assert_lf_only(path: Path) -> None:
    raw = path.read_bytes()
    assert b"\r\n" not in raw, f"Expected LF-only line endings in {path}"


def verify_static_templates() -> None:
    for rel in (
        "get-opendash.sh",
        "install-linux.sh",
        "opendash.service",
        "opendash@.service",
        "Caddyfile.example",
    ):
        assert_lf_only(DEPLOY_DIR / rel)

    for unit_name in ("opendash.service", "opendash@.service"):
        text = (DEPLOY_DIR / unit_name).read_text(encoding="utf-8")
        for required in (
            "UMask=0077",
            "RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX",
            "PrivateDevices=yes",
            "ProtectKernelTunables=yes",
            "ProtectKernelModules=yes",
            "ProtectControlGroups=yes",
            "ProtectSystem=strict",
            "opendash serve",
        ):
            assert required in text, f"{unit_name} missing directive: {required}"

    caddy = (DEPLOY_DIR / "Caddyfile.example").read_text(encoding="utf-8")
    for required in (
        "max_size 4100MiB",
        "header_up Host {host}",
        "flush_interval -1",
        "response_header_timeout 300s",
    ):
        assert required in caddy, f"Caddyfile.example missing: {required}"

    linux_sh = (DEPLOY_DIR / "install-linux.sh").read_text(encoding="utf-8")
    for required in (
        "--site",
        "--domain",
        "--port",
        "--external-db-dir",
        "--proxy",
        "--enable-service",
        "--confirm-backup",
        "--rollback",
        "check migration",
        "check db-compat",
        "import /etc/caddy/sites-enabled/*.caddy",
    ):
        assert required in linux_sh, f"install-linux.sh missing: {required}"


def verify_posix_shell_syntax_and_guards() -> None:
    sh = find_unix_tool("sh")
    assert sh is not None, "POSIX sh binary required (Git sh.exe fallback checked on Windows)"
    subprocess.run([sh, "-n", str(DEPLOY_DIR / "get-opendash.sh")], check=True)

    bash = find_unix_tool("bash")
    assert bash is not None, "bash binary required to syntax-check install-linux.sh"
    subprocess.run([bash, "-n", str(DEPLOY_DIR / "install-linux.sh")], check=True)

    bad_repo = subprocess.run(
        [sh, str(DEPLOY_DIR / "get-opendash.sh"), "--repo", "bad/repo/extra"],
        capture_output=True,
        text=True,
    )
    assert bad_repo.returncode != 0, "get-opendash.sh must reject malformed --repo"

    bad_http = subprocess.run(
        [sh, str(DEPLOY_DIR / "get-opendash.sh"), "--dry-run"],
        env={**os.environ, "OPENDASH_DOWNLOAD_BASE_URL": "http://example.com/releases"},
        capture_output=True,
        text=True,
    )
    assert bad_http.returncode != 0, "get-opendash.sh must reject plaintext non-loopback HTTP"

    if platform.system() in ("Linux", "Darwin"):
        arch = platform.machine().lower()
        target = {
            ("Linux", "x86_64"): "x86_64-unknown-linux-musl",
            ("Linux", "amd64"): "x86_64-unknown-linux-musl",
            ("Linux", "aarch64"): "aarch64-unknown-linux-musl",
            ("Linux", "arm64"): "aarch64-unknown-linux-musl",
            ("Darwin", "x86_64"): "x86_64-apple-darwin",
            ("Darwin", "arm64"): "aarch64-apple-darwin",
            ("Darwin", "aarch64"): "aarch64-apple-darwin",
        }[(platform.system(), arch)]
        with tempfile.TemporaryDirectory() as td:
            td_path = Path(td)
            tag = "v9.9.9"
            stem = f"opendash-{tag}-{target}"
            archive = f"{stem}.tar.gz"
            dl_dir = td_path / "srv" / "download" / tag
            latest_dir = td_path / "srv" / "latest" / "download"
            dl_dir.mkdir(parents=True)
            latest_dir.mkdir(parents=True)

            tar_path = dl_dir / archive
            with tarfile.open(tar_path, "w:gz") as tf:
                payload = b"#!/bin/sh\necho fake opendash\n"
                ti = tarfile.TarInfo(f"{stem}/opendash")
                ti.size = len(payload)
                ti.mode = 0o755
                tf.addfile(ti, io.BytesIO(payload))
            digest = hashlib.sha256(tar_path.read_bytes()).hexdigest()
            (dl_dir / "SHA256SUMS.txt").write_text(f"{digest}  {archive}\n", encoding="utf-8")
            (latest_dir / "release-index.json").write_text(
                json.dumps({"schema_version": 1, "tag": tag}),
                encoding="utf-8",
            )

            server, port = serve_dir_once(td_path / "srv")
            try:
                fake_home = td_path / "home"
                fake_home.mkdir()
                ok = subprocess.run(
                    [sh, str(DEPLOY_DIR / "get-opendash.sh"), "--cli-only"],
                    env={
                        **os.environ,
                        "HOME": str(fake_home),
                        "OPENDASH_DOWNLOAD_BASE_URL": f"http://127.0.0.1:{port}",
                    },
                    capture_output=True,
                    text=True,
                )
                assert ok.returncode == 0, f"get-opendash.sh --cli-only failed: {ok.stderr}"
                assert (fake_home / ".local" / "bin" / "opendash").is_file()

                # Fail-closed on mismatched SHA256SUMS.txt
                (dl_dir / "SHA256SUMS.txt").write_text(
                    f"{'0' * 64}  {archive}\n", encoding="utf-8"
                )
                bad_sum = subprocess.run(
                    [sh, str(DEPLOY_DIR / "get-opendash.sh"), "--cli-only", "--version", "9.9.9"],
                    env={
                        **os.environ,
                        "HOME": str(td_path / "home2"),
                        "OPENDASH_DOWNLOAD_BASE_URL": f"http://127.0.0.1:{port}",
                    },
                    capture_output=True,
                    text=True,
                )
                assert bad_sum.returncode != 0, "get-opendash.sh must fail on bad SHA256SUMS"
                assert not (td_path / "home2" / ".local" / "bin" / "opendash").exists()
            finally:
                server.shutdown()
                server.server_close()


def verify_powershell_installer() -> None:
    ps1 = DEPLOY_DIR / "install.ps1"
    text = ps1.read_text(encoding="utf-8")
    assert "$PSScriptRoot" not in text, "install.ps1 must not depend on $PSScriptRoot"
    assert "SecurityProtocolType]::Tls12" in text
    assert "-UseBasicParsing" in text

    ps = find_powershell()
    if ps is None:
        return

    parse_cmd = (
        "$errs = $null; "
        f"[void][System.Management.Automation.Language.Parser]::ParseFile('{ps1}', [ref]$null, [ref]$errs); "
        "if ($errs -and $errs.Count -gt 0) { $errs | ForEach-Object { $_.Message } | Out-String | Write-Error; exit 1 }"
    )
    subprocess.run([ps, "-NoProfile", "-Command", parse_cmd], check=True)

    with tempfile.TemporaryDirectory() as td:
        td_path = Path(td)
        tag = "v9.9.9"
        stem = f"opendash-{tag}-x86_64-pc-windows-msvc"
        archive = f"{stem}.zip"
        dl_dir = td_path / "srv" / "download" / tag
        latest_dir = td_path / "srv" / "latest" / "download"
        dl_dir.mkdir(parents=True)
        latest_dir.mkdir(parents=True)

        zip_path = dl_dir / archive
        with zipfile.ZipFile(zip_path, "w") as zf:
            zf.writestr(f"{stem}/opendash.exe", b"MZ-MOCK-OPENDASH")
            zf.writestr(f"{stem}/QUICKSTART.md", "# Mock Quickstart\n")
        digest = hashlib.sha256(zip_path.read_bytes()).hexdigest()
        (dl_dir / "SHA256SUMS.txt").write_text(f"{digest}  {archive}\n", encoding="utf-8")
        (latest_dir / "release-index.json").write_text(
            json.dumps({"schema_version": 1, "tag": tag}),
            encoding="utf-8",
        )

        server, port = serve_dir_once(td_path / "srv")
        try:
            dest_ok = td_path / "bin-ok"
            ok = subprocess.run(
                [
                    ps,
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                    str(ps1),
                    "-BaseUrl",
                    f"http://127.0.0.1:{port}",
                    "-InstallDir",
                    str(dest_ok),
                    "-NoPath",
                ],
                capture_output=True,
                text=True,
            )
            assert ok.returncode == 0, f"install.ps1 failed: {ok.stdout}\n{ok.stderr}"
            assert (dest_ok / "opendash.exe").read_bytes() == b"MZ-MOCK-OPENDASH"
            assert (dest_ok / "QUICKSTART.md").is_file()

            # Fail closed on checksum mismatch
            (dl_dir / "SHA256SUMS.txt").write_text(f"{'f' * 64}  {archive}\n", encoding="utf-8")
            dest_bad = td_path / "bin-bad"
            bad = subprocess.run(
                [
                    ps,
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                    str(ps1),
                    "-Version",
                    "9.9.9",
                    "-BaseUrl",
                    f"http://127.0.0.1:{port}",
                    "-InstallDir",
                    str(dest_bad),
                    "-NoPath",
                ],
                capture_output=True,
                text=True,
            )
            assert bad.returncode != 0, "install.ps1 must fail on bad SHA256"
            assert not (dest_bad / "opendash.exe").exists()
        finally:
            server.shutdown()
            server.server_close()


def self_test() -> int:
    verify_static_templates()
    verify_posix_shell_syntax_and_guards()
    verify_powershell_installer()
    print("PASS: deploy scripts & templates self-test")
    return 0


def main() -> int:
    if "--self-test" in sys.argv[1:]:
        return self_test()
    print("Usage: test-deploy-scripts.py --self-test", file=sys.stderr)
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
