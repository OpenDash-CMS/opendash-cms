"""Regression checks for the cross-platform dev.py process controller."""

import contextlib
import importlib.util
import io
from pathlib import Path
import queue
import sys
import tempfile
import unittest
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("opendash_dev", ROOT / "dev.py")
dev = importlib.util.module_from_spec(spec)
spec.loader.exec_module(dev)


class DevLauncherTests(unittest.TestCase):
    def test_default_site_uses_blank_repo_root(self):
        root, seeded = dev.resolve_site_config(None, False, {})
        self.assertEqual(root, dev.ROOT)
        self.assertFalse(seeded)

    def test_starter_blog_opt_in_uses_isolated_demo(self):
        root, seeded = dev.resolve_site_config(None, False, {}, starter_blog=True)
        self.assertEqual(root, dev.DEMO_SITE_ROOT)
        self.assertTrue(seeded)

    def test_explicit_site_and_db_overrides_do_not_seed(self):
        requested = Path("custom-site")
        cases = (
            (requested, False, {}, requested),
            (None, False, {"OPENDASH_SITE_ROOT": "existing-site"}, Path("existing-site")),
            (None, False, {"OPENDASH_DB_PATH": "existing.sqlite"}, dev.ROOT),
            (None, True, {}, dev.ROOT),
        )
        for starter_blog in (False, True):
            for override, no_demo, environment, expected in cases:
                with self.subTest(
                    environment=environment,
                    no_demo=no_demo,
                    starter_blog=starter_blog,
                ):
                    root, seeded = dev.resolve_site_config(
                        override, no_demo, environment, starter_blog=starter_blog
                    )
                    self.assertEqual(root, expected)
                    self.assertFalse(seeded)

    def test_cli_rejects_conflicting_starter_blog_flags(self):
        for argv in (
            ["dev.py", "--starter-blog", "--no-demo"],
            ["dev.py", "--starter-blog", "--site-root", "custom-site"],
        ):
            with self.subTest(argv=argv):
                with (
                    patch.object(sys, "argv", argv),
                    contextlib.redirect_stderr(io.StringIO()),
                ):
                    with self.assertRaises(SystemExit) as ctx:
                        dev.main()
                    self.assertEqual(ctx.exception.code, 2)

    def test_demo_site_seeded_once_and_reused_without_reset(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            site = root / "runtime" / "starter-blog" / "dev-local"
            runner = dev.DevRunner(root, site, 19077, False, queue.Queue(), False, seed_demo=True)

            def simulate_seed(args, cwd):
                self.assertEqual(cwd.resolve(), root.resolve())
                stage = root / "runtime" / "starter-blog" / args[args.index("--run-name") + 1]
                (stage / "database").mkdir(parents=True)
                (stage / "database" / "opendash.sqlite").write_bytes(b"demo-db")
                (stage / "seed-meta.json").write_text('{"fixture_id":"opendash-starter-blog","fixture_version":1,"state":"complete"}', encoding="utf-8")

            with patch.object(runner, "execute", side_effect=simulate_seed) as seed:
                runner.ensure_demo_site()
                self.assertEqual((site / "database" / "opendash.sqlite").read_bytes(), b"demo-db")
                self.assertEqual(len(list(site.parent.glob(".dev-init-*"))), 0)
                runner.ensure_demo_site()
                seed.assert_called_once()

    def test_demo_site_never_overwrites_existing_partial_data(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            site = root / "runtime" / "starter-blog" / "dev-local"
            site.mkdir(parents=True)
            original = site / "private.txt"
            original.write_text("preserve", encoding="utf-8")
            runner = dev.DevRunner(root, site, 19077, False, queue.Queue(), False, seed_demo=True)
            with patch.object(runner, "execute") as seed:
                with self.assertRaisesRegex(RuntimeError, "Không tự xóa/ghi đè"):
                    runner.ensure_demo_site()
                seed.assert_not_called()
            self.assertEqual(original.read_text(encoding="utf-8"), "preserve")

    def test_failed_demo_seed_preserves_partial_root(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            site = root / "runtime" / "starter-blog" / "dev-local"
            runner = dev.DevRunner(root, site, 19077, False, queue.Queue(), False, seed_demo=True)

            def fail_seed(args, _cwd):
                stage = root / "runtime" / "starter-blog" / args[args.index("--run-name") + 1]
                stage.mkdir(parents=True)
                (stage / "broken.txt").write_text("partial", encoding="utf-8")
                raise RuntimeError("seed failed")

            with patch.object(runner, "execute", side_effect=fail_seed):
                with self.assertRaisesRegex(RuntimeError, "seed failed"):
                    runner.ensure_demo_site()
            self.assertEqual((site / "broken.txt").read_text(), "partial")
            self.assertEqual(len(list(site.parent.glob(".dev-init-*"))), 0)

    def test_refuses_to_kill_unidentified_port_owner(self):
        with (
            patch.object(dev, "port_owner", return_value=1234),
            patch.object(dev, "is_opendash_process", return_value=False),
            patch.object(dev, "stop_port_owner") as stopper,
        ):
            with self.assertRaisesRegex(RuntimeError, "Không tự động dừng"):
                dev.take_over_port(19077, lambda _: None)
            stopper.assert_not_called()

    def test_refuses_unhealthy_opendash_port_owner(self):
        with (
            patch.object(dev, "port_owner", return_value=1234),
            patch.object(dev, "is_opendash_process", return_value=True),
            patch.object(dev, "health", return_value=False),
            patch.object(dev, "stop_port_owner") as stopper,
        ):
            with self.assertRaises(RuntimeError):
                dev.take_over_port(19077, lambda _: None)
            stopper.assert_not_called()

    def test_refuses_to_kill_opendash_from_another_worktree(self):
        with (
            patch.object(dev, "port_owner", return_value=1234),
            patch.object(dev, "is_opendash_process", return_value=False) as checker,
            patch.object(dev, "stop_port_owner") as stopper,
        ):
            expected = ROOT / "cms" / "target" / "debug" / "opendash.exe"
            with self.assertRaisesRegex(RuntimeError, "Không tự động dừng"):
                dev.take_over_port(19077, lambda _: None, expected)
            checker.assert_called_once_with(1234, expected)
            stopper.assert_not_called()

    def test_verifies_owner_before_takeover(self):
        with (
            patch.object(dev, "port_owner", side_effect=[1234, 4321]),
            patch.object(dev, "is_opendash_process", return_value=True),
            patch.object(dev, "health", return_value=True),
            patch.object(dev, "stop_port_owner") as stopper,
        ):
            with self.assertRaisesRegex(RuntimeError, "vừa thay đổi"):
                dev.take_over_port(19077, lambda _: None)
            stopper.assert_not_called()

    def test_stops_only_confirmed_opendash(self):
        with (
            patch.object(dev, "port_owner", side_effect=[1234, 1234, None]),
            patch.object(dev, "is_opendash_process", return_value=True),
            patch.object(dev, "health", return_value=True),
            patch.object(dev, "stop_port_owner") as stopper,
        ):
            dev.take_over_port(19077, lambda _: None)
            stopper.assert_called_once_with(1234)

    def test_only_starter_blog_demo_mounts_the_source_theme(self):
        from unittest.mock import Mock
        for default_demo in [True, False]:
            runner = dev.DevRunner(ROOT, ROOT, 19077, False, queue.Queue(), False, seed_demo=default_demo)
            process = Mock()
            process.poll.return_value = None
            with patch.object(runner, 'spawn', return_value=process) as spawn, patch.object(dev, 'health', return_value=True), patch.object(Path, 'is_file', return_value=True), patch.object(dev.threading.Thread, 'start'):
                runner.launch_server()
                args = spawn.call_args.args[0]
                self.assertEqual('--dev-theme' in args, default_demo)

    def test_reserved_live_port_is_rejected_before_lookup_or_build(self):
        with patch.object(dev, "port_owner") as owner, patch.object(dev, "stop_port_owner") as stopper:
            with self.assertRaisesRegex(RuntimeError, "live-main"):
                dev.take_over_port(18766, lambda _: None)
            owner.assert_not_called()
            stopper.assert_not_called()
        runner = dev.DevRunner(ROOT, ROOT, 18766, False, queue.Queue(), False)
        with patch.object(runner, "run") as run:
            with self.assertRaisesRegex(RuntimeError, "live-main"):
                runner.start()
            run.assert_not_called()

    def test_source_snapshot_notices_edits(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            source = root / "cms" / "admin" / "src" / "App.tsx"
            source.parent.mkdir(parents=True)
            source.write_text("old", encoding="utf-8")
            before = dev.source_snapshot(root)
            source.write_text("changed", encoding="utf-8")
            self.assertNotEqual(before, dev.source_snapshot(root))

    def test_stop_signals_controller(self):
        with patch.object(dev, "stop_process_tree") as stopper:
            runner = dev.DevRunner(ROOT, ROOT, 19077, True, queue.Queue(), False)
            runner.stop()
            self.assertTrue(runner.stop_event.is_set())
            stopper.assert_called_once_with(None)


if __name__ == "__main__":
    unittest.main()
