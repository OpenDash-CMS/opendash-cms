#!/usr/bin/env python3
"""Grouped and change-aware Rust test runner for OpenDash CMS.

Splits the 88+ integration test binaries in `cms/crates/opendash-server/tests/`
into 7 domain groups so each task/Slice only compiles and executes the tests
relevant to its changed files, while keeping `opendash-core` always fast and
providing `--group all --release` for pre-release full verification.

Usage:
    python3 cms/scripts/run-tests.py --list
    python3 cms/scripts/run-tests.py --check
    python3 cms/scripts/run-tests.py --changed
    python3 cms/scripts/run-tests.py --group theme,builder
    python3 cms/scripts/run-tests.py --group content --filter revisions
    python3 cms/scripts/run-tests.py --group all --release
    python3 cms/scripts/run-tests.py --self-test
"""

from __future__ import annotations

import argparse
from dataclasses import dataclass
import fnmatch
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[2]
CMS_DIR = ROOT / "cms"
CARGO_MANIFEST = CMS_DIR / "Cargo.toml"
SERVER_TESTS_DIR = CMS_DIR / "crates" / "opendash-server" / "tests"
ADMIN_DIST_INDEX = CMS_DIR / "admin" / "dist" / "index.html"


@dataclass(frozen=True)
class GroupSpec:
    name: str
    description: str
    test_patterns: tuple[str, ...]
    unit_filters: tuple[str, ...]
    run_plugin_sdk: bool = False


GROUPS: tuple[GroupSpec, ...] = (
    GroupSpec(
        name="theme",
        description="Theme v1, Starter revisions, C-SEC templates, overrides, imports, public rendering",
        test_patterns=("theme",),
        unit_filters=(
            "theme::",
            "template_sec::",
            "content_render::",
            "document::",
            "field_hydrate::",
            "public_context::",
            "package::",
            "cache::",
            "dev_mode::",
            "storage::theme",
            "storage::import",
            "storage::public_content",
            "storage::template_queries",
            "routes::public_csp",
            "routes::themes",
            "routes::public::",
            "routes::public_content::admin_bar::",
            "app_origin::",
        ),
    ),
    GroupSpec(
        name="builder",
        description="Visual Builder, Studio Mode 1/2, Patterns, Page Scope & Declarative Blocks",
        test_patterns=("builder",),
        unit_filters=(
            "page::",
            "field_hydrate::",
            "storage::builder",
            "storage::page",
            "storage::revisions",
            "storage::template_queries",
            "routes::builder",
            "routes::mcp_http::block_digest",
            "routes::public_csp",
            "routes::revisions",
            "routes::public_content::admin_bar::",
        ),
    ),
    GroupSpec(
        name="content",
        description="CPT schemas, Field Groups, Entries, Entry Table, Lifecycle & Taxonomy",
        test_patterns=("content",),
        unit_filters=(
            "i18n_revisions::",
            "field_hydrate::",
            "storage::content",
            "storage::entries",
            "storage::entry_lifecycle",
            "storage::entry_table",
            "storage::fields",
            "storage::options_pages",
            "storage::revisions",
            "storage::search",
            "storage::taxonomy",
            "storage::template_queries",
            "routes::entries",
            "routes::fields",
            "routes::options_pages",
            "routes::revisions",
            "routes::taxonomy",
        ),
    ),
    GroupSpec(
        name="plugin",
        description="Plugin runtime (Wasmi/JS), Hooks, Egress SSRF, Projections, Admin Extensions & SDK",
        test_patterns=("plugin", "plugin_egress_ssrf"),
        unit_filters=(
            "plugin::",
            "hooks::",
            "cache::",
            "field_hydrate::",
            "storage::entry_lifecycle",
            "storage::plugin",
            "storage::template_queries",
            "routes::plugin",
        ),
        run_plugin_sdk=True,
    ),
    GroupSpec(
        name="i18n",
        description="Admin i18n, Multilingual Content, Locale Routing & Theme L10n",
        test_patterns=("i18n",),
        unit_filters=(
            "i18n::",
            "i18n_redirects::",
            "i18n_revisions::",
            "l10n::",
            "field_hydrate::",
            "storage::settings",
            "routes::settings",
            "app_origin::",
            "metadata_response::",
        ),
    ),
    GroupSpec(
        name="site-media-seo",
        description="Settings, Menus, Permalinks, SEO, Sitemap, Contact, SMTP & Media/Video",
        test_patterns=("site_media_seo", "seo_*"),
        unit_filters=(
            "media::",
            "media_video::",
            "i18n_redirects::",
            "smtp::",
            "contact_sheets::",
            "storage::contact_export",
            "storage::contact_sheets::",
            "storage::contact_triage",
            "storage::secret_refs::",
            "field_hydrate::",
            "storage::menu",
            "storage::permalinks",
            "storage::restore",
            "storage::settings",
            "storage::builder::s03_media_acl_tests",
            "routes::api_v1::media",
            "routes::media",
            "routes::options_pages",
            "routes::search",
            "routes::settings",
        ),
    ),
    GroupSpec(
        name="ops",
        description="SiteCoordinator, Maintenance Barriers, Media Reconcile, Backup, Restore & Runtime Config",
        test_patterns=("ops",),
        unit_filters=(
            "api_audit::",
            "backup::artifact_tests::",
            "storage_migration::",
            "package_fs::",
            "storage::activity_logs",
            "storage::package_installations",
            "storage::restore",
            "storage::storage_layout",
            "operations::",
            "paths::",
            "secrets::",
            "storage::operations",
            "storage::options_pages",
            "storage::auth",
            "routes::operations",
            "routes::options_pages",
            "routes::public_csp",
            "routes::search",
            "cli_setup::",
            "app_origin::",
            "config::",
            "storage::fast_test_template",
            "storage::fast_test_site_template",
            "metadata_response::",
            "updates::",
            "storage::updates",
            "routes::updates",
        ),
    ),
    GroupSpec(
        name="commerce",
        description="OpenDash Commerce Core (Products, Variants, Carts, Checkout, Orders, Storefront & Blocks)",
        test_patterns=("commerce", "commerce_*"),
        unit_filters=(
            "storage::commerce",
            "storage::settings::commerce_settings",
            "routes::commerce",
            "builtin_themes::commerce",
            "page::blocks_commerce",
            "storage::template_queries::commerce_queries",
            "smtp::commerce_mail",
        ),
    ),
)

GROUP_MAP: dict[str, GroupSpec] = {group.name: group for group in GROUPS}
ALL_GROUP_NAMES: tuple[str, ...] = tuple(group.name for group in GROUPS)


@dataclass(frozen=True)
class SelectionPlan:
    groups: tuple[str, ...]
    run_core: bool
    run_plugin_sdk: bool
    run_all_workspace: bool
    integration_tests: tuple[str, ...]
    unit_filters: tuple[str, ...]
    admin_only_note: bool
    reasons: tuple[str, ...]


def discover_integration_tests(tests_dir: Path = SERVER_TESTS_DIR) -> list[str]:
    if not tests_dir.is_dir():
        return []
    return sorted(path.stem for path in tests_dir.glob("*.rs") if path.is_file())


def map_tests_to_groups(
    test_stems: list[str],
) -> tuple[dict[str, list[str]], list[str]]:
    by_group: dict[str, list[str]] = {group.name: [] for group in GROUPS}
    unmapped: list[str] = []
    for stem in sorted(test_stems):
        matched = False
        for group in GROUPS:
            if any(fnmatch.fnmatch(stem, pat) for pat in group.test_patterns):
                by_group[group.name].append(stem)
                matched = True
        if not matched:
            unmapped.append(stem)
    return by_group, unmapped


def normalize_relpath(raw: str) -> str:
    return raw.strip().replace("\\", "/").lstrip("./")


def classify_changed_file(rel: str) -> tuple[set[str], set[str], bool, bool]:
    """Return (groups, extra_integration_tests, escalate_all, is_admin_only)."""
    path = normalize_relpath(rel)
    if not path:
        return set(), set(), False, False

    if not path.startswith("cms/"):
        return set(), set(), False, False

    if path.startswith("cms/examples/themes/opendash-starter-theme/"):
        return {"theme", "ops"}, set(), False, False

    if path.startswith("cms/examples/themes/opendashcms-theme/"):
        return {"theme", "ops"}, set(), False, False

    if path.startswith("cms/examples/themes/opendash-storefront-theme/"):
        return {"commerce", "theme", "ops"}, set(), False, False

    if path.startswith("cms/examples/plugins/vietqr-webhook-plugin/"):
        return {"commerce", "plugin"}, set(), False, False

    if path.endswith(".md") or path.startswith("cms/deploy/") or path.startswith("cms/examples/"):
        return set(), set(), False, False

    if path == "cms/admin/scripts/build-public-tailwind.mjs":
        return {"theme"}, set(), False, False

    if path.startswith("cms/admin/"):
        return set(), set(), False, True

    if path.startswith("cms/scripts/"):
        return set(), set(), False, False

    if path.startswith("cms/fixtures/starter-blog/"):
        return {"theme"}, set(), False, False

    if path.startswith("cms/fixtures/opendashcms-site/"):
        return {"theme"}, set(), False, False

    if path.startswith("cms/fixtures/storefront-demo/"):
        return {"commerce", "theme", "ops"}, set(), False, False

    if path.startswith("cms/fixtures/"):
        return {"ops", "content"}, set(), False, False

    if path.startswith("cms/l10n/"):
        return {"i18n", "ops"}, set(), False, False

    if path in {
        "cms/Cargo.toml",
        "cms/Cargo.lock",
        "cms/rust-toolchain.toml",
        "cms/crates/opendash-core/Cargo.toml",
        "cms/crates/opendash-embedded-assets/Cargo.toml",
        "cms/crates/opendash-migrations/Cargo.toml",
        "cms/crates/opendash-template-sec/Cargo.toml",
        "cms/crates/opendash-engine/Cargo.toml",
        "cms/crates/opendash-server/Cargo.toml",
        "cms/crates/opendash-plugin-sdk/Cargo.toml",
    }:
        return set(ALL_GROUP_NAMES), set(), True, False

    if path.startswith("cms/crates/opendash-migrations/"):
        return set(ALL_GROUP_NAMES), set(), True, False

    if path.startswith("cms/crates/opendash-embedded-assets/"):
        if path == "cms/crates/opendash-embedded-assets/build.rs":
            return {"i18n", "ops"}, set(), False, False
        if path in {
            "cms/crates/opendash-embedded-assets/src/lib.rs",
            "cms/crates/opendash-embedded-assets/src/admin_assets.rs",
        }:
            return {"theme", "builder", "i18n", "ops"}, set(), False, False
        return set(ALL_GROUP_NAMES), set(), True, False

    if path.startswith("cms/crates/opendash-template-sec/src/"):
        sub_ts = path[len("cms/crates/opendash-template-sec/src/") :]
        if sub_ts.startswith("template_sec/") or sub_ts == "template_sec.rs":
            return {"theme", "builder"}, set(), False, False
        if sub_ts.startswith("document/") or sub_ts == "document.rs":
            return {"theme", "builder", "content"}, set(), False, False
        if sub_ts == "lib.rs":
            return {"theme", "builder", "content"}, set(), False, False
        return set(ALL_GROUP_NAMES), set(), True, False

    if path.startswith("cms/cloud-library/"):
        return {"builder", "theme"}, set(), False, False

    if path.startswith("cms/crates/opendash-plugin-sdk/") or path.startswith("cms/sdk/"):
        return {"plugin"}, set(), False, False

    if path.startswith("cms/crates/opendash-core/src/search/"):
        return {"content", "theme", "builder", "site-media-seo"}, set(), False, False

    if path.startswith("cms/crates/opendash-core/src/richtext/"):
        return {"builder", "content"}, set(), False, False

    if path.startswith("cms/crates/opendash-core/src/"):
        sub_core = path[len("cms/crates/opendash-core/src/") :]
        core_prefixes: tuple[tuple[str, set[str]], ...] = (
            ("theme/", {"theme"}),
            ("builder/", {"builder", "content"}),
            ("builder_blocks/", {"builder", "theme"}),
            ("block_schema/", {"builder", "theme"}),
            ("blueprint/", {"ops", "theme", "content", "site-media-seo"}),
            ("cloud_library/", {"builder", "theme", "site-media-seo"}),
            ("icons/", {"builder", "theme"}),
            ("media/", {"site-media-seo", "theme", "ops"}),
            ("package_storage/", {"ops", "theme", "plugin"}),
            ("richtext/", {"builder", "content"}),
            ("seo/", {"site-media-seo", "content", "i18n"}),
            ("content/", {"content"}),
            ("plugin/", {"plugin"}),
            ("l10n/", {"i18n"}),
            ("redirects/", {"site-media-seo"}),
            ("revisions/", {"builder", "content"}),
            ("commerce/", {"commerce"}),
            ("updates/", {"ops"}),
        )
        for prefix, groups in core_prefixes:
            if sub_core.startswith(prefix):
                return groups, set(), False, False
        filename = path.rsplit("/", 1)[-1]
        core_routes: dict[str, set[str]] = {
            "theme.rs": {"theme"},
            "icons.rs": {"theme", "builder"},
            "builder.rs": {"builder", "content"},
            "builder_blocks.rs": {"builder"},
            "block_schema.rs": {"builder", "theme"},
            "blueprint.rs": {"ops", "theme", "content", "site-media-seo"},
            "richtext.rs": {"builder", "content"},
            "schemas.rs": {"ops", "builder", "theme"},
            "runtime_policies.rs": {"theme", "builder", "ops"},
            "backup_manifest_v2.rs": {"ops"},
            "hooks_tests.rs": {"plugin"},
            "content.rs": {"content"},
            "plugin.rs": {"plugin"},
            "hooks.rs": {"plugin"},
            "admin_extensions.rs": {"plugin", "content"},
            "i18n.rs": {"i18n"},
            "mail.rs": {"site-media-seo"},
            "sheets.rs": {"site-media-seo", "ops"},
            "contact.rs": {"site-media-seo"},
            "backup.rs": {"ops"},
            "commerce.rs": {"commerce"},
        }
        if filename in core_routes:
            return core_routes[filename], set(), False, False
        return set(ALL_GROUP_NAMES), set(), True, False

    if path.startswith("cms/crates/opendash-server/tests/") and path.endswith(".rs"):
        rel_test = path[len("cms/crates/opendash-server/tests/") :]
        if "/" in rel_test:
            top_dir = rel_test.split("/", 1)[0]
            dir_to_group = {
                "theme": "theme",
                "builder": "builder",
                "content": "content",
                "plugin": "plugin",
                "i18n": "i18n",
                "site_media_seo": "site-media-seo",
                "ops": "ops",
                "commerce": "commerce",
            }
            if top_dir in dir_to_group:
                return {dir_to_group[top_dir]}, set(), False, False
            return set(ALL_GROUP_NAMES), set(), True, False
        stem = Path(path).stem
        groups = {
            group.name
            for group in GROUPS
            if any(fnmatch.fnmatch(stem, pat) for pat in group.test_patterns)
        }
        return groups, {stem}, False, False

    if path.startswith("cms/migrations/") and path.endswith(".sql"):
        lower = path.rsplit("/", 1)[-1].lower()
        groups: set[str] = {"theme"}  # Starter startup exercises all migrations.
        keyword_map = (
            (("theme", "override", "layout"), "theme"),
            (("plugin", "projection", "extension", "hook", "functions_runtime"), "plugin"),
            (("entry", "content", "taxonomy", "field", "lifecycle", "trash", "search", "fts", "fts5", "revision", "autosave"), "content"),
            (("builder", "pattern", "section", "block"), "builder"),
            (("i18n", "multilingual", "locale"), "i18n"),
            (("permalink", "redirect", "404", "seo", "menu", "media", "responsive", "variant", "contact", "smtp", "option", "setting", "acf_content_structure"), "site-media-seo"),
            (("backup", "operation", "maintenance", "restore", "job", "replace"), "ops"),
            (("commerce", "product", "order", "cart", "shipping", "discount"), "commerce"),
        )
        matched_any = False
        for keywords, target in keyword_map:
            if any(kw in lower for kw in keywords):
                groups.add(target)
                matched_any = True
        if not matched_any:
            return set(ALL_GROUP_NAMES), set(), True, False
        return groups, set(), False, False

    for crate_src_prefix in (
        "cms/crates/opendash-engine/src/",
        "cms/crates/opendash-server/src/",
    ):
        if not path.startswith(crate_src_prefix):
            continue
        sub = path[len(crate_src_prefix) :]
        if sub.startswith("builtin_themes/commerce/") or sub == "builtin_themes/opendash-commerce.js":
            return {"commerce", "theme"}, set(), False, False
        if sub.startswith("builtin_themes/"):
            return {"theme"}, set(), False, False
        if sub.startswith("builtin_blocks/"):
            return {"builder", "theme"}, set(), False, False
        if sub.startswith("plugin/"):
            return {"plugin"}, set(), False, False
        if sub in {
            "lib.rs",
            "main.rs",
            "cli_main.rs",
            "app.rs",
            "app_origin.rs",
            "auth.rs",
            "error.rs",
            "error_middleware.rs",
            "state.rs",
            "storage/mod.rs",
            "storage/api_tokens.rs",
            "storage/oauth.rs",
            "routes/mod.rs",
            "routes/auth.rs",
            "routes/auth_tokens.rs",
            "routes/api_v1/mod.rs",
            "routes/mcp_http/mod.rs",
            "routes/mcp_http/dispatch.rs",
        } or sub.startswith(("auth/", "storage/auth", "routes/auth", "routes/oauth/")):
            return set(ALL_GROUP_NAMES), set(), True, False
        server_routes: dict[str, set[str]] = {
            # Theme & public rendering
            "builtin_themes.rs": {"theme"},
            "theme.rs": {"theme"},
            "template_sec.rs": {"theme"},
            "content_render.rs": {"theme", "content"},
            "document.rs": {"theme"},
            "public_context.rs": {"theme", "site-media-seo"},
            "package.rs": {"theme", "plugin"},
            "cache.rs": {"theme", "plugin"},
            "storage/theme.rs": {"theme"},
            "storage/theme_tests.rs": {"theme"},
            "storage/overrides.rs": {"theme", "builder"},
            "storage/import.rs": {"theme"},
            "storage/public_content.rs": {"theme", "content"},
            "routes/themes.rs": {"theme"},
            "routes/import.rs": {"theme"},
            "routes/public.rs": {"theme"},
            "routes/public_content.rs": {"theme", "content"},
            # Builder & Studio
            "page.rs": {"builder", "theme"},
            "page/blocks_commerce.rs": {"commerce", "builder", "theme"},
            "storage/builder.rs": {"builder"},
            "storage/page.rs": {"builder"},
            "storage/patterns.rs": {"builder"},
            "routes/builder.rs": {"builder"},
            "routes/patterns.rs": {"builder"},
            # Content, Entries & Taxonomy
            "storage/content.rs": {"content"},
            "storage/entries.rs": {"content"},
            "storage/entry_table.rs": {"content"},
            "storage/fields.rs": {"theme", "builder", "content", "plugin", "i18n", "site-media-seo"},
            "field_hydrate.rs": {"theme", "builder", "content", "plugin", "i18n", "site-media-seo"},
            "field_hydrate_tests.rs": {"theme", "builder", "content", "plugin", "i18n", "site-media-seo"},
            "storage/taxonomy.rs": {"content"},
            "storage/dashboard.rs": {"content"},
            "routes/content.rs": {"content"},
            "routes/entries.rs": {"content"},
            "routes/fields.rs": {"theme", "builder", "content", "plugin", "i18n", "site-media-seo"},
            "routes/dashboard.rs": {"content"},
            "search.rs": {"content"},
            "revisions.rs": {"content"},
            # Plugins & Hooks
            "hooks.rs": {"plugin"},
            "storage/plugin.rs": {"plugin"},
            "storage/plugin_kv.rs": {"plugin"},
            "storage/plugin_projections.rs": {"plugin"},
            "storage/admin_extensions.rs": {"plugin", "content"},
            "routes/plugin.rs": {"plugin"},
            # Multilingual & i18n
            "i18n.rs": {"i18n"},
            "i18n_redirects.rs": {"i18n", "site-media-seo"},
            "i18n_revisions.rs": {"i18n", "content"},
            "routes/l10n.rs": {"i18n"},
            # Site, Media, SEO, Contact & SMTP
            "contact.rs": {"site-media-seo"},
            "media.rs": {"site-media-seo"},
            "media_lifecycle.rs": {"site-media-seo", "ops"},
            "media_video.rs": {"site-media-seo"},
            "redirects.rs": {"site-media-seo"},
            "seo.rs": {"site-media-seo"},
            "storage/contact.rs": {"site-media-seo"},
            "storage/media.rs": {"site-media-seo"},
            "storage/media_lifecycle.rs": {"site-media-seo", "ops"},
            "storage/media_refs.rs": {"site-media-seo", "builder", "theme"},
            "storage/secret_refs.rs": {"site-media-seo", "ops"},
            "storage/s03_media_acl_tests.rs": {"site-media-seo", "theme"},
            "storage/menu.rs": {"site-media-seo", "theme"},
            "storage/permalinks.rs": {"site-media-seo", "content"},
            "storage/seo.rs": {"site-media-seo"},
            "storage/sitemap.rs": {"site-media-seo"},
            "storage/settings.rs": {"site-media-seo", "i18n", "theme"},
            "routes/contact.rs": {"site-media-seo"},
            "routes/contact_sheets.rs": {"site-media-seo"},
            "app_setup.rs": {"site-media-seo", "ops"},
            "routes/media.rs": {"site-media-seo"},
            "routes/menu.rs": {"site-media-seo"},
            "routes/options_pages.rs": {"theme", "content", "site-media-seo", "ops"},
            "routes/seo.rs": {"site-media-seo"},
            "routes/search.rs": {"site-media-seo", "theme", "ops"},
            "routes/sitemap.rs": {"site-media-seo"},
            "routes/smtp.rs": {"site-media-seo"},
            "routes/settings.rs": {"site-media-seo", "i18n", "theme"},
            # Operations, Backup & Recovery
            "activity.rs": {"ops"},
            "api_audit.rs": {"ops"},
            "backup.rs": {"ops"},
            "backup_archive.rs": {"ops"},
            "backup_artifact_tests.rs": {"ops"},
            "backup_worker.rs": {"ops"},
            "cli.rs": {"ops"},
            "cli_dev.rs": {"ops", "theme", "plugin"},
            "cli_updates.rs": {"ops"},
            "cli_logs.rs": {"ops"},
            "cli_storage.rs": {"ops"},
            "cli_theme.rs": {"ops", "theme"},
            "seo_sitemap_worker.rs": {"site-media-seo"},
            "restore.rs": {"ops"},
            "operations.rs": {"ops"},
            "operations_tests.rs": {"ops"},
            "operations_worker_process.rs": {"ops"},
            "config.rs": {"ops"},
            "paths.rs": {"ops"},
            "paths_resolve.rs": {"ops"},
            "secrets.rs": {"ops", "site-media-seo"},
            "storage/activity_logs.rs": {"ops"},
            "storage/admin_ops_tests.rs": {"site-media-seo"},
            "storage/backup.rs": {"ops"},
            "storage/contact_export.rs": {"site-media-seo"},
            "storage/contact_triage.rs": {"site-media-seo"},
            "storage/customers.rs": {"plugin", "ops"},
            "storage/fast_test_template.rs": {"ops"},
            "storage/fast_test_site_template.rs": {"ops"},
            "metadata_response.rs": {"i18n", "ops"},
            "metadata_middleware_benchmark_tests.rs": {"i18n", "ops"},
            "storage/l10n_compile_sync.rs": {"theme", "plugin", "i18n"},
            "storage/media_pin_views.rs": {"site-media-seo"},
            "storage/package_installations.rs": {"ops"},
            "storage/plugin_templates.rs": {"plugin", "theme"},
            "storage/restore.rs": {"ops", "site-media-seo"},
            "storage/storage_layout.rs": {"ops"},
            "storage/storage_layout_audit.rs": {"ops"},
            "storage/storage_layout_migration.rs": {"ops"},
            "storage/operations.rs": {"ops"},
            "storage/operations_tests.rs": {"ops"},
            "storage/updates.rs": {"ops"},
            "storage/upgrade_checks.rs": {"ops"},
            "routes/activity.rs": {"ops"},
            "routes/contact_export.rs": {"site-media-seo"},
            "routes/contact_triage.rs": {"site-media-seo"},
            "routes/customer_auth.rs": {"plugin", "site-media-seo"},
            "routes/health.rs": {"ops"},
            "routes/operations.rs": {"ops"},
            "routes/public_csp.rs": {"theme", "builder", "plugin", "ops"},
            "routes/seo_analysis_limits.rs": {"site-media-seo"},
            "routes/seo_authoring.rs": {"site-media-seo"},
            "routes/seo_proposals.rs": {"site-media-seo"},
            # Generated & specialized API v1 / MCP HTTP modules (keep routes/{api_v1,mcp_http}/{mod,dispatch}.rs on ALL)
            "routes/api_v1/blueprint.rs": {"ops", "theme", "content", "site-media-seo"},
            "routes/api_v1/builder.rs": {"builder", "theme"},
            "routes/api_v1/commerce.rs": {"commerce"},
            "routes/api_v1/contact_forms.rs": {"site-media-seo"},
            "routes/api_v1/design.rs": {"builder", "theme"},
            "routes/api_v1/entries.rs": {"content"},
            "routes/api_v1/media.rs": {"site-media-seo"},
            "routes/api_v1/openapi.rs": {"ops", "site-media-seo"},
            "routes/api_v1/overview.rs": {"ops", "site-media-seo"},
            "routes/api_v1/plugin_ops.rs": {"plugin"},
            "routes/api_v1/plugins.rs": {"plugin"},
            "routes/api_v1/seo_openapi.rs": {"site-media-seo", "ops"},
            "routes/api_v1/site_ops.rs": {"ops", "site-media-seo"},
            "routes/api_v1/site_ops_ext.rs": {"ops", "site-media-seo"},
            "routes/api_v1/themes.rs": {"theme"},
            "routes/api_v1/themes_files.rs": {"theme"},
            "routes/api_v1/themes_overrides.rs": {"theme"},
            "routes/api_v1/themes_preview.rs": {"theme"},
            "routes/mcp_http/block_digest.rs": {"builder", "theme"},
            "routes/mcp_http/tools_commerce.rs": {"commerce"},
            "routes/mcp_http/tools_contact.rs": {"site-media-seo"},
            "routes/mcp_http/tools_content.rs": {"content"},
            "routes/mcp_http/tools_design.rs": {"builder", "theme"},
            "routes/mcp_http/tools_plugin.rs": {"plugin"},
            "routes/mcp_http/tools_plugin_ops.rs": {"plugin"},
            "routes/mcp_http/tools_seo.rs": {"site-media-seo"},
            "routes/mcp_http/tools_site.rs": {"ops", "site-media-seo"},
            "routes/mcp_http/tools_theme.rs": {"theme"},
            "routes/mcp_http/tools_theme_lifecycle.rs": {"theme"},
        }
        if sub.startswith("storage/search/") or sub == "storage/search.rs":
            return {"content", "site-media-seo", "theme", "ops"}, set(), False, False
        if sub in server_routes:
            return server_routes[sub], set(), False, False
        server_prefixes: tuple[tuple[str, set[str]], ...] = (
            ("cli/", {"ops"}),
            ("cli_setup/", {"ops"}),
            ("mcp/", {"ops"}),
            ("package_fs/", {"ops", "theme", "plugin"}),
            ("storage_migration/", {"ops"}),
            ("theme/", {"theme"}),
            ("template_sec/", {"theme", "builder"}),
            ("content_render/", {"theme", "content"}),
            ("document/", {"theme"}),
            ("dev_mode/", {"theme"}),
            ("field_hydrate/", {"theme", "builder", "content", "plugin", "i18n", "site-media-seo"}),
            ("storage/blueprint/", {"ops", "theme", "content", "site-media-seo"}),
            ("storage/contact_export", {"site-media-seo"}),
            ("storage/package_installations/", {"ops"}),
            ("storage/plugin_db/", {"plugin", "ops"}),
            ("storage/restore/", {"ops", "site-media-seo"}),
            ("storage/storage_layout", {"ops"}),
            ("storage/template_queries/", {"theme", "builder", "plugin", "content"}),
            ("storage/theme/", {"theme"}),
            ("storage/theme_tests/", {"theme"}),
            ("storage/overrides/", {"theme", "builder"}),
            ("storage/import/", {"theme"}),
            ("storage/public_content/", {"theme", "content"}),
            ("routes/themes/", {"theme", "builder"}),
            ("routes/public_content/", {"theme", "content"}),
            ("page/", {"builder", "theme"}),
            ("cloud_library/", {"builder", "theme", "site-media-seo"}),
            ("routes/cloud_library/", {"builder", "theme", "site-media-seo"}),
            ("storage/cloud_library/", {"builder", "theme", "site-media-seo"}),
            ("storage/builder/", {"builder"}),
            ("storage/page/", {"builder", "theme"}),
            ("storage/content/", {"content"}),
            ("storage/entries/", {"content"}),
            ("storage/entry_lifecycle/", {"content", "plugin"}),
            ("storage/entry_table/", {"content"}),
            ("storage/fields/", {"theme", "builder", "content", "plugin", "i18n", "site-media-seo"}),
            ("storage/taxonomy/", {"content"}),
            ("storage/options_pages/", {"theme", "content", "site-media-seo", "ops"}),
            ("routes/taxonomy/", {"content"}),
            ("routes/entries/", {"content"}),
            ("search/", {"content"}),
            ("storage/search/", {"content"}),
            ("routes/search/", {"content"}),
            ("revisions/", {"content"}),
            ("storage/revisions/", {"content"}),
            ("routes/revisions/", {"builder", "content", "ops"}),
            ("routes/extensions/", {"plugin", "content"}),
            ("hooks/", {"plugin"}),
            ("storage/plugin/", {"plugin"}),
            ("storage/plugin_projections/", {"plugin"}),
            ("routes/plugin/", {"plugin"}),
            ("l10n/", {"i18n"}),
            ("media/", {"site-media-seo", "ops"}),
            ("media_lifecycle/", {"site-media-seo", "ops"}),
            ("media_video/", {"site-media-seo"}),
            ("storage/media/", {"site-media-seo", "ops"}),
            ("routes/media/", {"site-media-seo", "ops"}),
            ("storage/menu/", {"site-media-seo", "theme"}),
            ("storage/permalinks/", {"site-media-seo", "content"}),
            ("storage/redirects/", {"site-media-seo"}),
            ("storage/seo/", {"site-media-seo"}),
            ("storage/settings/", {"site-media-seo", "i18n", "theme"}),
            ("routes/redirects/", {"site-media-seo"}),
            ("smtp/", {"site-media-seo", "ops"}),
            ("contact_sheets/", {"site-media-seo", "ops"}),
            ("storage/smtp/", {"site-media-seo", "ops"}),
            ("storage/contact_sheets/", {"site-media-seo", "ops"}),
            ("backup_worker/", {"ops"}),
            ("secrets/", {"ops", "site-media-seo"}),
            ("routes/operations/", {"ops"}),
            ("storage/commerce/", {"commerce"}),
            ("routes/commerce/", {"commerce"}),
            ("storage/settings/commerce_settings.rs", {"commerce", "site-media-seo"}),
            ("storage/template_queries/commerce_queries.rs", {"commerce", "theme"}),
            ("seo/", {"site-media-seo"}),
            ("restore/", {"ops"}),
            ("updates/", {"ops"}),
            ("routes/updates/", {"ops"}),
        )
        for prefix, groups in server_prefixes:
            if sub.startswith(prefix):
                return groups, set(), False, False
        # Shared runtime entrypoints (lib.rs, main.rs, cli_main.rs, app.rs, state.rs, auth.rs, error.rs, storage/mod.rs, etc.)
        return set(ALL_GROUP_NAMES), set(), True, False

    # Any other unrecognized file inside cms/crates/ escalates safely.
    if path.startswith("cms/crates/"):
        return set(ALL_GROUP_NAMES), set(), True, False

    return set(), set(), False, False


def _strip_unit_targets(plan: SelectionPlan, extra_reason: str | None = None) -> SelectionPlan:
    reasons = list(plan.reasons)
    if extra_reason and extra_reason not in reasons:
        reasons.append(extra_reason)
    return SelectionPlan(
        groups=plan.groups,
        run_core=False,
        run_plugin_sdk=False,
        run_all_workspace=False,
        integration_tests=plan.integration_tests,
        unit_filters=(),
        admin_only_note=plan.admin_only_note,
        reasons=tuple(reasons),
    )


def build_plan_from_groups(
    group_names: list[str],
    all_tests: list[str],
    extra_tests: set[str] | None = None,
    reasons: list[str] | None = None,
    force_all_workspace: bool = False,
    no_unit: bool = False,
) -> SelectionPlan:
    extra = set(extra_tests or ())
    if force_all_workspace or "all" in group_names:
        plan = SelectionPlan(
            groups=ALL_GROUP_NAMES,
            run_core=True,
            run_plugin_sdk=True,
            run_all_workspace=True,
            integration_tests=tuple(sorted(set(all_tests) | extra)),
            unit_filters=(),
            admin_only_note=False,
            reasons=tuple(reasons or ["explicit all"]),
        )
        return _strip_unit_targets(plan, "--no-unit flag") if no_unit else plan

    if group_names == ["core"]:
        plan = SelectionPlan(
            groups=(),
            run_core=True,
            run_plugin_sdk=False,
            run_all_workspace=False,
            integration_tests=tuple(sorted(extra)),
            unit_filters=(),
            admin_only_note=False,
            reasons=tuple(reasons or ["core only"]),
        )
        return _strip_unit_targets(plan, "--no-unit flag") if no_unit else plan

    ordered_groups = tuple(g for g in ALL_GROUP_NAMES if g in group_names)
    by_group, _ = map_tests_to_groups(all_tests)

    selected_tests: set[str] = set(extra)
    unit_filters: list[str] = []
    run_plugin_sdk = False
    for name in ordered_groups:
        spec = GROUP_MAP[name]
        selected_tests.update(by_group.get(name, ()))
        for flt in spec.unit_filters:
            if flt not in unit_filters:
                unit_filters.append(flt)
        if spec.run_plugin_sdk:
            run_plugin_sdk = True

    plan = SelectionPlan(
        groups=ordered_groups,
        run_core=True,
        run_plugin_sdk=run_plugin_sdk,
        run_all_workspace=False,
        integration_tests=tuple(sorted(selected_tests)),
        unit_filters=tuple(unit_filters),
        admin_only_note=False,
        reasons=tuple(reasons or [f"groups={','.join(ordered_groups)}"]),
    )
    return _strip_unit_targets(plan, "--no-unit flag") if no_unit else plan


WIRING_ONLY_FILES: frozenset[str] = frozenset(
    {
        "cms/crates/opendash-core/src/lib.rs",
        "cms/crates/opendash-template-sec/src/lib.rs",
        "cms/crates/opendash-engine/src/lib.rs",
        "cms/crates/opendash-engine/src/storage/mod.rs",
        "cms/crates/opendash-server/src/lib.rs",
        "cms/crates/opendash-server/src/main.rs",
        "cms/crates/opendash-server/src/routes/mod.rs",
        "cms/crates/opendash-server/src/app.rs",
    }
)

_MOD_DECL_RE = re.compile(
    r"^(?:pub(?:\s*\([^)]+\))?\s+)?mod\s+[A-Za-z_][A-Za-z0-9_]*\s*;$"
)
_USE_DECL_RE = re.compile(
    r"^(?:pub(?:\s*\([^)]+\))?\s+)?use\s+[A-Za-z0-9_:{},\s\*]+\s*;$"
)
_ATTR_DECL_RE = re.compile(r"^#\[(?:cfg|allow)\([^)\n]+\)\]$")
_FORBIDDEN_DECL_TOKENS_RE = re.compile(
    r"\b(?:fn|struct|enum|impl|static|const|let|unsafe|async|extern|trait|type|macro_rules)\b"
)

_APP_FORBIDDEN_TOKENS_RE = re.compile(
    r"\b(?:fn|let|const|static|struct|enum|impl|layer|with_state|from_fn|"
    r"middleware|cors|if|match|return|async|auth)\b|Router::|\bAppState\b"
)
_APP_USE_START_RE = re.compile(
    r"^use\s+(?:crate::)?routes::[A-Za-z0-9_:{},\s\*]*;?$"
)
_APP_IMPORT_ITEM_RE = re.compile(
    r"^(?:[A-Za-z_][A-Za-z0-9_]*(?:\s+as\s+[A-Za-z_][A-Za-z0-9_]*)?"
    r"(?:::[A-Za-z0-9_:{},\s\*]*)?|\}[,;]?)$"
)
_APP_ROUTE_STRING_RE = re.compile(r'"/[A-Za-z0-9_/{}.*:-]*"')
_APP_ROUTE_ALLOWED_CHARS_RE = re.compile(r"^[A-Za-z0-9_:,().\s]+$")
_APP_CALL_NAME_RE = re.compile(r"\b([A-Za-z_][A-Za-z0-9_]*)\s*\(")
_APP_ALLOWED_CALLS = frozenset({"route", "nest", "get", "post", "put", "patch", "delete"})


def _extract_diff_changed_lines(diff_text: str) -> list[str]:
    changed: list[str] = []
    for raw in diff_text.splitlines():
        if raw.startswith(("+++", "---", "@@", "diff ", "index ", "\\")):
            continue
        if not raw.startswith(("+", "-")):
            continue
        stripped = raw[1:].strip()
        if not stripped or stripped.startswith("//"):
            continue
        changed.append(stripped)
    return changed


def _is_app_wiring_line(line: str) -> bool:
    if _APP_FORBIDDEN_TOKENS_RE.search(line):
        return False
    if line.startswith("use ") or line.startswith("use\t"):
        return bool(_APP_USE_START_RE.match(line))
    if _APP_IMPORT_ITEM_RE.match(line):
        return True
    if line in {")", "),", ");"}:
        return True
    without_strings = _APP_ROUTE_STRING_RE.sub("", line)
    if '"' in without_strings or not _APP_ROUTE_ALLOWED_CHARS_RE.match(without_strings):
        return False
    for match in _APP_CALL_NAME_RE.finditer(without_strings):
        if match.group(1) not in _APP_ALLOWED_CALLS:
            return False
    return True


def is_wiring_only_diff(rel: str, diff_text: str) -> bool:
    """Return True if a diff in a WIRING_ONLY_FILES entrypoint only registers mods/routes."""
    path = normalize_relpath(rel)
    if path not in WIRING_ONLY_FILES:
        return False
    changed_lines = _extract_diff_changed_lines(diff_text)
    if not changed_lines:
        return False
    if path == "cms/crates/opendash-server/src/app.rs":
        return all(_is_app_wiring_line(line) for line in changed_lines)
    for line in changed_lines:
        if _FORBIDDEN_DECL_TOKENS_RE.search(line):
            return False
        if not (
            _MOD_DECL_RE.match(line)
            or _USE_DECL_RE.match(line)
            or _ATTR_DECL_RE.match(line)
        ):
            return False
    return True


def _is_domain_integration_test_file(rel: str) -> bool:
    path = normalize_relpath(rel)
    prefix = "cms/crates/opendash-server/tests/"
    if not path.startswith(prefix) or not path.endswith(".rs"):
        return False
    rel_test = path[len(prefix) :]
    if rel_test == "support.rs" or rel_test.startswith("support/"):
        return False
    return True


def build_plan_from_files(
    changed_files: list[str],
    all_tests: list[str],
    wiring_only_files: set[str] | None = None,
    no_unit: bool = False,
) -> SelectionPlan:
    groups: set[str] = set()
    extra_tests: set[str] = set()
    escalate_all = False
    saw_admin_only = False
    saw_domain_integration_test = False
    has_non_test_target = False
    reasons: list[str] = []
    wiring_set = {normalize_relpath(item) for item in (wiring_only_files or ())}
    deferred_wiring: list[str] = []

    for raw in changed_files:
        rel = normalize_relpath(raw)
        if not rel:
            continue
        if rel in wiring_set:
            deferred_wiring.append(rel)
            has_non_test_target = True
            continue
        file_groups, file_extra, file_all, is_admin = classify_changed_file(rel)
        if file_all:
            escalate_all = True
            has_non_test_target = True
            reasons.append(f"{rel} -> all (shared core)")
        elif file_groups or file_extra:
            groups.update(file_groups)
            extra_tests.update(file_extra)
            if _is_domain_integration_test_file(rel):
                saw_domain_integration_test = True
            else:
                has_non_test_target = True
            tag = ",".join(sorted(file_groups)) if file_groups else ",".join(sorted(file_extra))
            reasons.append(f"{rel} -> {tag}")
        elif is_admin:
            saw_admin_only = True

    if deferred_wiring:
        if groups or extra_tests:
            for rel in deferred_wiring:
                reasons.append(f"{rel} -> wiring-only (deferred to matched domain)")
        else:
            escalate_all = True
            for rel in deferred_wiring:
                reasons.append(f"{rel} -> all (wiring-only without domain file)")

    if escalate_all:
        return build_plan_from_groups(
            ["all"],
            all_tests,
            extra_tests=extra_tests,
            reasons=reasons,
            force_all_workspace=True,
            no_unit=no_unit,
        )

    if not groups and not extra_tests:
        return SelectionPlan(
            groups=(),
            run_core=False,
            run_plugin_sdk=False,
            run_all_workspace=False,
            integration_tests=(),
            unit_filters=(),
            admin_only_note=saw_admin_only,
            reasons=tuple(reasons),
        )

    plan = build_plan_from_groups(
        sorted(groups), all_tests, extra_tests=extra_tests, reasons=reasons, no_unit=no_unit
    )
    if not no_unit and saw_domain_integration_test and not has_non_test_target:
        return _strip_unit_targets(plan, "tests/**-only diff -> skipping unit --lib targets")
    return plan


def resolve_git_diff_target(base_ref: str, repo_root: Path = ROOT) -> str | None:
    candidates = [base_ref, "origin/main", "HEAD^", "HEAD"]
    resolved_base: str | None = None
    for ref in candidates:
        res = subprocess.run(
            ["git", "-C", str(repo_root), "rev-parse", "--verify", "--quiet", ref],
            capture_output=True,
            text=True,
            check=False,
        )
        if res.returncode == 0:
            resolved_base = ref
            break

    if resolved_base is None:
        return None
    mb = subprocess.run(
        ["git", "-C", str(repo_root), "merge-base", resolved_base, "HEAD"],
        capture_output=True,
        text=True,
        check=False,
    )
    return mb.stdout.strip() if mb.returncode == 0 and mb.stdout.strip() else resolved_base


def detect_git_changed_files(base_ref: str, repo_root: Path = ROOT) -> list[str]:
    diff_target = resolve_git_diff_target(base_ref, repo_root=repo_root)
    files: set[str] = set()
    if diff_target is not None:
        # Compare working tree (committed + staged + unstaged) against merge-base.
        diff = subprocess.run(
            ["git", "-C", str(repo_root), "diff", "--name-only", diff_target],
            capture_output=True,
            text=True,
            check=True,
        )
        files.update(line.strip() for line in diff.stdout.splitlines() if line.strip())

    untracked = subprocess.run(
        ["git", "-C", str(repo_root), "ls-files", "--others", "--exclude-standard"],
        capture_output=True,
        text=True,
        check=True,
    )
    files.update(line.strip() for line in untracked.stdout.splitlines() if line.strip())
    return sorted(files)


def detect_wiring_only_files(
    changed_files: list[str], base_ref: str, repo_root: Path = ROOT
) -> set[str]:
    diff_target = resolve_git_diff_target(base_ref, repo_root=repo_root)
    if diff_target is None:
        return set()
    wiring_only: set[str] = set()
    for raw in changed_files:
        rel = normalize_relpath(raw)
        if rel not in WIRING_ONLY_FILES:
            continue
        proc = subprocess.run(
            ["git", "-C", str(repo_root), "diff", "-U0", diff_target, "--", rel],
            capture_output=True,
            text=True,
            check=False,
        )
        if proc.returncode == 0 and is_wiring_only_diff(rel, proc.stdout):
            wiring_only.add(rel)
    return wiring_only


def canonical_tmpdir_env(base_env: dict[str, str], platform: str | None = None) -> dict[str, str]:
    """Avoid macOS `/var -> /private/var` and Windows short/link temp path mismatches."""
    env = dict(base_env)
    active_platform = platform or ("nt" if os.name == "nt" else sys.platform)
    if active_platform == "darwin":
        raw_tmp = env.get("TMPDIR") or tempfile.gettempdir()
        resolved = os.path.realpath(raw_tmp)
        if not resolved or not Path(resolved).is_dir():
            resolved = "/private/tmp"
        env["TMPDIR"] = resolved
    elif active_platform in {"nt", "win32"}:
        for key in ("TEMP", "TMP"):
            raw = env.get(key)
            if raw:
                resolved = os.path.realpath(raw)
                if resolved and Path(resolved).is_dir():
                    env[key] = resolved
    return env


def default_nextest_threads(base_env: dict[str, str] | os._Environ[str] | None = None) -> str:
    """Cap nextest concurrent test processes to match safe server-spawn headroom."""
    env = base_env if base_env is not None else os.environ
    explicit = str(env.get("NEXTEST_TEST_THREADS", "")).strip()
    if explicit:
        return explicit
    cpus = os.cpu_count() or 4
    return str(min(4, max(2, cpus // 2)))


def test_runner_env(base_env: dict[str, str], platform: str | None = None) -> dict[str, str]:
    """Build subprocess environment with canonical TMPDIR and bounded default parallelism."""
    env = canonical_tmpdir_env(base_env, platform=platform)
    if not env.get("RUST_TEST_THREADS", "").strip():
        env["RUST_TEST_THREADS"] = "4"
    if not env.get("TOKIO_WORKER_THREADS", "").strip():
        env["TOKIO_WORKER_THREADS"] = "2"
    return env


def prepare_fast_test_env(
    base_env: dict[str, str],
    *,
    release: bool,
    no_fast_test: bool,
    template_dir: Path | None,
) -> dict[str, str]:
    """Configure or strip OPENDASH_DEBUG_FAST_TEST / OPENDASH_TEST_TEMPLATE_DB."""
    env = dict(base_env)
    if release or no_fast_test:
        env.pop("OPENDASH_DEBUG_FAST_TEST", None)
        env.pop("OPENDASH_TEST_TEMPLATE_DB", None)
        return env
    env["OPENDASH_DEBUG_FAST_TEST"] = "1"
    if template_dir is not None:
        env["OPENDASH_TEST_TEMPLATE_DB"] = str(template_dir / "template.sqlite")
    return env


def resolve_test_runner(mode: str) -> str:
    """Resolve `auto|nextest|cargo` test execution backend cleanly."""
    if mode == "cargo":
        return "cargo"
    has_nextest = shutil.which("cargo-nextest") is not None
    if not has_nextest:
        probe = subprocess.run(
            ["cargo", "nextest", "--version"],
            capture_output=True,
            text=True,
            check=False,
        )
        has_nextest = probe.returncode == 0
    if has_nextest:
        return "nextest"
    if mode == "nextest":
        raise RuntimeError("cargo-nextest is not installed or unavailable on PATH.")
    return "cargo"


def _nextest_filter_clause(value: str) -> str:
    escaped = re.escape(value).replace("/", r"\/")
    return f"test(/{escaped}/)"


def _nextest_unit_filter_expr(unit_filters: tuple[str, ...]) -> str:
    clauses = " | ".join(f"test(/^{flt}/)" for flt in unit_filters)
    return clauses


UNIT_FILTER_CRATE_ORDER: tuple[str, ...] = (
    "opendash-template-sec",
    "opendash-engine",
    "opendash-server",
)

UNIT_FILTER_TEMPLATE_SEC_PREFIXES: tuple[str, ...] = (
    "template_sec::",
    "document::",
)

UNIT_FILTER_SERVER_PREFIXES: tuple[str, ...] = (
    "routes::",
    "app_origin::",
    "app_setup::",
    "app::",
    "cli::",
    "cli_dev::",
    "cli_logs::",
    "cli_main::",
    "cli_setup::",
    "cli_storage::",
    "cli_theme::",
    "mcp::",
    "metadata_response::",
    "error_middleware::",
    "metadata_middleware_benchmark_tests::",
)


def classify_unit_filter_crate(prefix: str) -> str:
    if prefix.startswith(UNIT_FILTER_TEMPLATE_SEC_PREFIXES):
        return "opendash-template-sec"
    if prefix.startswith(UNIT_FILTER_SERVER_PREFIXES):
        return "opendash-server"
    return "opendash-engine"


def partition_unit_filters(unit_filters: tuple[str, ...]) -> list[tuple[str, tuple[str, ...]]]:
    grouped: dict[str, list[str]] = {crate: [] for crate in UNIT_FILTER_CRATE_ORDER}
    for flt in unit_filters:
        owner = classify_unit_filter_crate(flt)
        if flt not in grouped[owner]:
            grouped[owner].append(flt)
    return [(crate, tuple(grouped[crate])) for crate in UNIT_FILTER_CRATE_ORDER if grouped[crate]]


def build_nextest_commands(
    plan: SelectionPlan,
    release: bool,
    test_filter: str | None = None,
    test_threads: str | int | None = None,
) -> list[list[str]]:
    threads = str(test_threads) if test_threads is not None else default_nextest_threads()
    base = [
        "cargo",
        "nextest",
        "--no-pager",
        "run",
        "--manifest-path",
        str(CARGO_MANIFEST),
        "--locked",
        "--cargo-quiet",
        "--cargo-quiet",
        "--show-progress=none",
        "--status-level",
        "fail",
        "--failure-output",
        "immediate-final",
        "-j",
        threads,
    ]
    if test_filter:
        base.append("--no-tests=pass")
    if release:
        base.append("--release")

    if plan.run_all_workspace:
        cmd = [*base, "--workspace", "--lib", "--tests"]
        if test_filter:
            cmd.extend(["-E", _nextest_filter_clause(test_filter)])
        return [cmd]

    commands: list[list[str]] = []
    if plan.run_core:
        cmd = [*base, "-p", "opendash-core", "--lib"]
        if test_filter:
            cmd.extend(["-E", _nextest_filter_clause(test_filter)])
        commands.append(cmd)
    if plan.run_plugin_sdk:
        cmd = [*base, "-p", "opendash-plugin-sdk", "--lib"]
        if test_filter:
            cmd.extend(["-E", _nextest_filter_clause(test_filter)])
        commands.append(cmd)

    lib_base = list(base)
    if "--no-tests=pass" not in lib_base:
        lib_base.append("--no-tests=pass")

    for crate_name, crate_filters in partition_unit_filters(plan.unit_filters):
        lib_bin = crate_name.replace("-", "_")
        unit_expr = _nextest_unit_filter_expr(crate_filters)
        expr = f"package(={crate_name}) & kind(=lib) & binary(={lib_bin}) & ({unit_expr})"
        if test_filter:
            expr = f"({expr}) & {_nextest_filter_clause(test_filter)}"
        commands.append([*lib_base, "-p", crate_name, "--lib", "-E", expr])

    if plan.integration_tests:
        srv_cmd = [*base, "-p", "opendash-server"]
        for stem in plan.integration_tests:
            srv_cmd.extend(["--test", stem])
        if test_filter:
            expr = f"package(=opendash-server) & kind(=test) & {_nextest_filter_clause(test_filter)}"
            srv_cmd.extend(["-E", expr])
        commands.append(srv_cmd)
    return commands


def build_cargo_commands(
    plan: SelectionPlan, release: bool, test_filter: str | None = None
) -> list[list[str]]:
    base = ["cargo", "test", "--manifest-path", str(CARGO_MANIFEST), "--locked"]
    if release:
        base.append("--release")

    if plan.run_all_workspace:
        cmd = [*base, "--workspace", "--lib", "--tests"]
        if test_filter:
            cmd.extend(["--", test_filter])
        return [cmd]

    commands: list[list[str]] = []
    if plan.run_core:
        cmd = [*base, "-p", "opendash-core", "--lib"]
        if test_filter:
            cmd.extend(["--", test_filter])
        commands.append(cmd)
    if plan.run_plugin_sdk:
        cmd = [*base, "-p", "opendash-plugin-sdk", "--lib"]
        if test_filter:
            cmd.extend(["--", test_filter])
        commands.append(cmd)
    for crate_name, crate_filters in partition_unit_filters(plan.unit_filters):
        filters = [test_filter] if test_filter else list(crate_filters)
        commands.append([*base, "-p", crate_name, "--lib", "--", *filters])
    if plan.integration_tests:
        cmd = [*base, "-p", "opendash-server"]
        for stem in plan.integration_tests:
            cmd.extend(["--test", stem])
        if test_filter:
            cmd.extend(["--", test_filter])
        commands.append(cmd)
    return commands


def print_group_listing(all_tests: list[str]) -> int:
    by_group, unmapped = map_tests_to_groups(all_tests)
    print(f"OpenDash Rust Test Groups ({len(all_tests)} integration test files):\n")
    for group in GROUPS:
        stems = by_group[group.name]
        print(f"  {group.name:<15} ({len(stems):>2} integration tests) — {group.description}")
        print(f"    tests: {', '.join(stems) if stems else '(none)'}")
        print(f"    unit : {', '.join(group.unit_filters)}")
    print("\nSpecial targets:")
    print("  core            — only opendash-core unit tests (~2s)")
    print("  all             — full workspace (all 7 groups + all unit tests + SDK)")
    if unmapped:
        print(f"\nERROR: {len(unmapped)} unmapped integration test file(s): {', '.join(unmapped)}", file=sys.stderr)
        return 1
    print("\nCoverage check: PASS (0 unmapped integration test files).")
    return 0


class RunTestsSelfTest(unittest.TestCase):
    def test_zero_unmapped_integration_tests(self) -> None:
        all_tests = discover_integration_tests()
        self.assertGreaterEqual(len(all_tests), 7, "expected consolidated domain integration tests")
        _, unmapped = map_tests_to_groups(all_tests)
        self.assertEqual(unmapped, [], f"every tests/*.rs must belong to a group: {unmapped}")

    def test_docs_only_skips_rust(self) -> None:
        all_tests = discover_integration_tests()
        plan = build_plan_from_files(["AGENTS.md", "docs/designs/SITEMAP.md"], all_tests)
        self.assertFalse(plan.run_core)
        self.assertEqual(plan.groups, ())
        self.assertEqual(build_cargo_commands(plan, release=False), [])

    def test_admin_only_skips_rust_with_note(self) -> None:
        all_tests = discover_integration_tests()
        plan = build_plan_from_files(["cms/admin/src/App.tsx"], all_tests)
        self.assertFalse(plan.run_core)
        self.assertTrue(plan.admin_only_note)
        self.assertEqual(build_cargo_commands(plan, release=False), [])

    def test_standalone_starter_theme_and_fixture_are_mapped(self) -> None:
        all_tests = discover_integration_tests()
        for path, expected in [
            ("cms/examples/themes/opendash-starter-theme/index.html", ("theme", "ops")),
            ("cms/fixtures/starter-blog/content.json", ("theme",)),
            ("cms/examples/themes/opendashcms-theme/index.html", ("theme", "ops")),
            ("cms/fixtures/opendashcms-site/manifest.json", ("theme",)),
            ("cms/examples/themes/opendash-storefront-theme/index.html", ("theme", "ops", "commerce")),
            ("cms/fixtures/storefront-demo/blueprint.json", ("theme", "ops", "commerce")),
        ]:
            with self.subTest(path=path):
                plan = build_plan_from_files([path], all_tests)
                self.assertEqual(plan.groups, expected)
                self.assertIn("theme", plan.integration_tests)

    def test_theme_starter_routes_only_theme_group(self) -> None:
        all_tests = discover_integration_tests()
        plan = build_plan_from_files(
            [
                "cms/crates/opendash-server/src/builtin_themes/mod.rs",
                "cms/crates/opendash-engine/src/storage/theme/mod.rs",
            ],
            all_tests,
        )
        self.assertEqual(plan.groups, ("theme",))
        self.assertTrue(plan.run_core)
        self.assertFalse(plan.run_all_workspace)
        self.assertIn("theme", plan.integration_tests)
        self.assertNotIn("ops", plan.integration_tests)

    def test_nested_integration_test_routes_to_group(self) -> None:
        all_tests = discover_integration_tests()
        plan = build_plan_from_files(
            ["cms/crates/opendash-server/tests/theme/starter_theme.rs"],
            all_tests,
        )
        self.assertEqual(plan.groups, ("theme",))
        self.assertFalse(plan.run_all_workspace)
        self.assertFalse(plan.run_core)
        self.assertEqual(plan.unit_filters, ())
        self.assertIn("theme", plan.integration_tests)

    def test_brand_new_integration_test_always_included(self) -> None:
        all_tests = discover_integration_tests()
        plan = build_plan_from_files(
            ["cms/crates/opendash-server/tests/brand_new_feature_test.rs"],
            all_tests,
        )
        self.assertIn("brand_new_feature_test", plan.integration_tests)
        self.assertFalse(plan.run_all_workspace)
        self.assertFalse(plan.run_core)
        self.assertEqual(plan.unit_filters, ())

    def test_shared_core_change_escalates_to_all(self) -> None:
        all_tests = discover_integration_tests()
        for critical in (
            "cms/Cargo.toml",
            "cms/crates/opendash-migrations/Cargo.toml",
            "cms/crates/opendash-migrations/src/lib.rs",
            "cms/crates/opendash-template-sec/Cargo.toml",
            "cms/crates/opendash-engine/Cargo.toml",
            "cms/crates/opendash-engine/src/lib.rs",
            "cms/crates/opendash-embedded-assets/src/error_catalog.rs",
            "cms/crates/opendash-core/src/id.rs",
            "cms/crates/opendash-core/src/field_schema.rs",
            "cms/crates/opendash-engine/src/auth.rs",
            "cms/crates/opendash-server/src/app.rs",
            "cms/crates/opendash-server/src/app_origin.rs",
            "cms/crates/opendash-server/src/cli_main.rs",
            "cms/crates/opendash-server/src/error_middleware.rs",
            "cms/crates/opendash-server/tests/support/auth_security_harness.rs",
        ):
            plan = build_plan_from_files([critical], all_tests)
            self.assertTrue(plan.run_all_workspace, f"{critical} must escalate to all")

    def test_fields_endpoints_route_to_domain_groups(self) -> None:
        all_tests = discover_integration_tests()
        plan = build_plan_from_files(
            [
                "cms/crates/opendash-engine/src/field_hydrate/mod.rs",
                "cms/crates/opendash-engine/src/storage/fields/mod.rs",
                "cms/crates/opendash-server/src/routes/fields.rs",
            ],
            all_tests,
        )
        self.assertFalse(plan.run_all_workspace)
        self.assertEqual(
            set(plan.groups),
            {"theme", "builder", "content", "plugin", "i18n", "site-media-seo"},
        )
        self.assertIn("field_hydrate::", plan.unit_filters)
        self.assertIn("storage::fields", plan.unit_filters)
        self.assertIn("routes::fields", plan.unit_filters)

    def test_domain_migration_stays_targeted(self) -> None:
        all_tests = discover_integration_tests()
        plan = build_plan_from_files(
            ["cms/migrations/0053_theme_functions_runtime.sql"],
            all_tests,
        )
        self.assertFalse(plan.run_all_workspace)
        self.assertEqual(set(plan.groups), {"theme", "plugin"})

    def test_macos_tmpdir_resolves_symlink(self) -> None:
        # Simulate Darwin's filesystem alias without assuming the CI host has it.
        with patch("os.path.realpath", return_value="/private/var/tmp") as resolve:
            with patch.object(Path, "is_dir", return_value=True):
                env = canonical_tmpdir_env({"TMPDIR": "/var/tmp"}, platform="darwin")
        resolve.assert_called_once_with("/var/tmp")
        self.assertEqual(env["TMPDIR"], "/private/var/tmp")

    def test_macos_missing_tmpdir_uses_canonical_fallback(self) -> None:
        with patch("os.path.realpath", return_value="/missing"):
            with patch.object(Path, "is_dir", return_value=False):
                env = canonical_tmpdir_env({"TMPDIR": "/missing"}, platform="darwin")
        self.assertEqual(env["TMPDIR"], "/private/tmp")

    def test_seo_integration_targets_belong_to_site_media_group(self) -> None:
        names = [name for name in discover_integration_tests() if name.startswith("seo_")]
        expected = {"seo_authoring_foundation", "seo_mcp_proposals", "seo_mcp_transport",
                    "seo_sitemap_consistency", "seo_sitemap_large_site"}
        self.assertTrue(expected.issubset(names))
        grouped, unmapped = map_tests_to_groups(names)
        self.assertEqual(unmapped, [])
        self.assertEqual(set(grouped["site-media-seo"]), set(names))

    def test_revisions_and_autosaves_routing(self) -> None:
        all_tests = discover_integration_tests()
        mig_plan = build_plan_from_files(
            ["cms/migrations/0059_entry_revisions_and_autosaves.sql"],
            all_tests,
        )
        self.assertFalse(mig_plan.run_all_workspace)
        self.assertEqual(set(mig_plan.groups), {"theme", "content"})

        core_plan = build_plan_from_files(
            ["cms/crates/opendash-core/src/revisions/text_diff.rs"],
            all_tests,
        )
        self.assertFalse(core_plan.run_all_workspace)
        self.assertEqual(set(core_plan.groups), {"builder", "content"})
        self.assertIn("storage::revisions", core_plan.unit_filters)

        server_plan = build_plan_from_files(
            ["cms/crates/opendash-engine/src/storage/revisions/capture.rs"],
            all_tests,
        )
        self.assertFalse(server_plan.run_all_workspace)
        self.assertEqual(set(server_plan.groups), {"content"})
        self.assertIn("storage::revisions", server_plan.unit_filters)

    def test_runner_env_defaults_rust_test_threads_to_4(self) -> None:
        env = test_runner_env({"TMPDIR": "/private/tmp"}, platform="linux")
        self.assertEqual(env["RUST_TEST_THREADS"], "4")
        self.assertEqual(env["TOKIO_WORKER_THREADS"], "2")

    def test_runner_env_preserves_explicit_rust_test_threads(self) -> None:
        env = test_runner_env(
            {"TMPDIR": "/private/tmp", "RUST_TEST_THREADS": "8", "TOKIO_WORKER_THREADS": "4"},
            platform="linux",
        )
        self.assertEqual(env["RUST_TEST_THREADS"], "8")
        self.assertEqual(env["TOKIO_WORKER_THREADS"], "4")

    def test_modular_subdirectories_route_without_escalating_to_all(self) -> None:
        all_tests = discover_integration_tests()
        cases = (
            ("cms/crates/opendash-core/src/theme/mod.rs", {"theme"}),
            ("cms/crates/opendash-core/src/content/types.rs", {"content"}),
            ("cms/crates/opendash-template-sec/src/template_sec/policy/mod.rs", {"theme", "builder"}),
            ("cms/crates/opendash-template-sec/src/document/full_document.rs", {"theme", "builder", "content"}),
            ("cms/crates/opendash-engine/src/storage/entries/list.rs", {"content"}),
            ("cms/crates/opendash-engine/src/storage/entry_lifecycle/trash.rs", {"content", "plugin"}),
            ("cms/crates/opendash-server/src/routes/revisions/revisions_handlers.rs", {"builder", "content", "ops"}),
            ("cms/crates/opendash-server/src/routes/operations/backup.rs", {"ops"}),
            ("cms/l10n/vi.po", {"i18n", "ops"}),
        )
        for path, expected_groups in cases:
            plan = build_plan_from_files([path], all_tests)
            self.assertFalse(plan.run_all_workspace, f"{path} should stay targeted")
            self.assertEqual(set(plan.groups), expected_groups, path)

        rev_route_plan = build_plan_from_files(
            ["cms/crates/opendash-server/src/routes/revisions/autosave_handlers.rs"],
            all_tests,
        )
        self.assertIn("routes::revisions", rev_route_plan.unit_filters)

        shared = build_plan_from_files(["cms/crates/opendash-core/src/field_schema/spec/mod.rs"], all_tests)
        self.assertTrue(shared.run_all_workspace)

    def test_wiring_only_diff_accepts_mod_use_and_route_registrations(self) -> None:
        mod_diff = (
            "diff --git a/cms/crates/opendash-server/src/routes/mod.rs "
            "b/cms/crates/opendash-server/src/routes/mod.rs\n"
            "@@ -20,0 +21 @@\n"
            "+pub mod revisions;\n"
        )
        self.assertTrue(is_wiring_only_diff("cms/crates/opendash-server/src/routes/mod.rs", mod_diff))

        main_diff = (
            "diff --git a/cms/crates/opendash-server/src/main.rs "
            "b/cms/crates/opendash-server/src/main.rs\n"
            "@@ -31,0 +32 @@\n"
            "+mod revisions;\n"
        )
        self.assertTrue(is_wiring_only_diff("cms/crates/opendash-server/src/main.rs", main_diff))

        self.assertTrue(
            is_wiring_only_diff("cms/crates/opendash-engine/src/lib.rs", "+pub mod demo_mod;\n")
        )
        self.assertTrue(
            is_wiring_only_diff("cms/crates/opendash-template-sec/src/lib.rs", "+pub mod template_sec;\n")
        )
        self.assertTrue(
            is_wiring_only_diff("cms/crates/opendash-server/src/lib.rs", "+pub mod cli_setup;\n")
        )

        app_diff = (
            "diff --git a/cms/crates/opendash-server/src/app.rs "
            "b/cms/crates/opendash-server/src/app.rs\n"
            "@@ -40,0 +41 @@\n"
            "+        revisions::{revision_list, revision_restore},\n"
            "@@ -250,0 +252,4 @@\n"
            "+        .route(\n"
            '+            "/api/admin/entries/{id}/revisions",\n'
            "+            get(revision_list).post(revision_restore),\n"
            "+        )\n"
        )
        self.assertTrue(is_wiring_only_diff("cms/crates/opendash-server/src/app.rs", app_diff))

    def test_wiring_only_diff_rejects_runtime_or_security_edits(self) -> None:
        bad_storage = (
            "@@ -50,0 +51,2 @@\n"
            "+pub async fn init_db_extra() {}\n"
        )
        self.assertFalse(is_wiring_only_diff("cms/crates/opendash-engine/src/storage/mod.rs", bad_storage))

        bad_app_layer = (
            "@@ -100,0 +101 @@\n"
            '+        .route("/api/admin/x", post(handler).layer(DefaultBodyLimit::max(4096)))\n'
        )
        self.assertFalse(is_wiring_only_diff("cms/crates/opendash-server/src/app.rs", bad_app_layer))

        bad_app_middleware = (
            "@@ -100,0 +101 @@\n"
            "+        .layer(middleware::from_fn(require_admin))\n"
        )
        self.assertFalse(is_wiring_only_diff("cms/crates/opendash-server/src/app.rs", bad_app_middleware))

        bad_app_use = (
            "@@ -10,0 +11 @@\n"
            "+use crate::auth::require_admin;\n"
        )
        self.assertFalse(is_wiring_only_diff("cms/crates/opendash-server/src/app.rs", bad_app_use))

    def test_wiring_only_files_defer_to_domain_or_escalate_alone(self) -> None:
        all_tests = discover_integration_tests()
        wiring = {
            "cms/crates/opendash-server/src/routes/mod.rs",
            "cms/crates/opendash-server/src/app.rs",
            "cms/crates/opendash-engine/src/lib.rs",
        }
        plan = build_plan_from_files(
            [
                "cms/crates/opendash-server/src/routes/mod.rs",
                "cms/crates/opendash-server/src/app.rs",
                "cms/crates/opendash-engine/src/lib.rs",
                "cms/crates/opendash-engine/src/storage/revisions/list.rs",
            ],
            all_tests,
            wiring_only_files=wiring,
        )
        self.assertFalse(plan.run_all_workspace)
        self.assertEqual(plan.groups, ("content",))

        alone = build_plan_from_files(
            ["cms/crates/opendash-server/src/app.rs"],
            all_tests,
            wiring_only_files={"cms/crates/opendash-server/src/app.rs"},
        )
        self.assertTrue(alone.run_all_workspace)

    def test_feature_migrations_stay_targeted(self) -> None:
        all_tests = discover_integration_tests()
        search_plan = build_plan_from_files(
            ["cms/migrations/0059_public_site_search_fts5.sql"], all_tests
        )
        self.assertFalse(search_plan.run_all_workspace)
        self.assertEqual(set(search_plan.groups), {"theme", "content"})

        rev_plan = build_plan_from_files(
            ["cms/migrations/0060_entry_revisions_autosave.sql"], all_tests
        )
        self.assertFalse(rev_plan.run_all_workspace)
        self.assertEqual(set(rev_plan.groups), {"theme", "content"})

        media_plan = build_plan_from_files(
            ["cms/migrations/0061_responsive_media_variants.sql"], all_tests
        )
        self.assertFalse(media_plan.run_all_workspace)
        self.assertEqual(set(media_plan.groups), {"theme", "site-media-seo"})

        acf_plan = build_plan_from_files(
            ["cms/migrations/0061_acf_content_structure.sql"], all_tests
        )
        self.assertFalse(acf_plan.run_all_workspace)
        self.assertEqual(set(acf_plan.groups), {"theme", "content", "site-media-seo"})

        opt_plan = build_plan_from_files(
            ["cms/crates/opendash-server/src/routes/options_pages.rs"], all_tests
        )
        self.assertFalse(opt_plan.run_all_workspace)
        self.assertEqual(set(opt_plan.groups), {"theme", "content", "site-media-seo", "ops"})

    def test_build_cargo_commands_applies_test_filter(self) -> None:
        all_tests = discover_integration_tests()
        plan = build_plan_from_files(
            ["cms/crates/opendash-server/src/routes/revisions/list.rs"], all_tests
        )
        cmds = build_cargo_commands(plan, release=False, test_filter="revisions")
        self.assertFalse(any("--bin" in c for c in cmds))
        self.assertTrue(
            any(
                "-p" in c and "opendash-engine" in c and "--lib" in c and c[-2:] == ["--", "revisions"]
                for c in cmds
            )
        )
        self.assertTrue(
            any(
                "-p" in c and "opendash-server" in c and "--lib" in c and c[-2:] == ["--", "revisions"]
                for c in cmds
            )
        )
        self.assertTrue(
            any(
                "-p" in c and "opendash-server" in c and "--test" in c and c[-2:] == ["--", "revisions"]
                for c in cmds
            )
        )
        self.assertTrue(
            any(
                "-p" in c and "opendash-core" in c and "--lib" in c and c[-2:] == ["--", "revisions"]
                for c in cmds
            )
        )

    def test_check_dry_run_exits_zero(self) -> None:
        self.assertEqual(main(["--check", "--dry-run"]), 0)

    def test_commerce_paths_route_to_commerce_group(self) -> None:
        all_tests = discover_integration_tests()
        for path in (
            "cms/migrations/0081_commerce_core.sql",
            "cms/crates/opendash-core/src/commerce/pricing.rs",
            "cms/crates/opendash-engine/src/storage/commerce/checkout.rs",
            "cms/crates/opendash-server/src/routes/commerce/public_checkout.rs",
            "cms/crates/opendash-server/tests/commerce/checkout_concurrency.rs",
        ):
            plan = build_plan_from_files([path], all_tests)
            self.assertFalse(plan.run_all_workspace, path)
            self.assertIn("commerce", plan.groups, path)

    def test_newly_mapped_domain_files_and_security_escalations(self) -> None:
        all_tests = discover_integration_tests()
        targeted_cases = (
            ("cms/crates/opendash-server/src/routes/api_v1/themes.rs", {"theme"}),
            ("cms/crates/opendash-server/src/routes/api_v1/entries.rs", {"content"}),
            ("cms/crates/opendash-server/src/routes/api_v1/media.rs", {"site-media-seo"}),
            ("cms/crates/opendash-server/src/routes/api_v1/plugins.rs", {"plugin"}),
            ("cms/crates/opendash-server/src/routes/mcp_http/block_digest.rs", {"builder", "theme"}),
            ("cms/crates/opendash-server/src/routes/mcp_http/tools_content.rs", {"content"}),
            ("cms/crates/opendash-server/src/routes/public_csp.rs", {"theme", "builder", "plugin", "ops"}),
            ("cms/crates/opendash-server/src/metadata_response.rs", {"i18n", "ops"}),
            ("cms/crates/opendash-engine/src/storage/template_queries/mod.rs", {"theme", "builder", "plugin", "content"}),
            ("cms/crates/opendash-engine/src/storage/plugin_db/pool.rs", {"plugin", "ops"}),
            ("cms/crates/opendash-engine/src/storage/restore/budget_tests.rs", {"ops", "site-media-seo"}),
            ("cms/crates/opendash-engine/src/storage/activity_logs.rs", {"ops"}),
            ("cms/crates/opendash-engine/src/storage/fast_test_template.rs", {"ops"}),
            ("cms/crates/opendash-engine/src/storage/fast_test_site_template.rs", {"ops"}),
            ("cms/crates/opendash-engine/src/package_fs/mod.rs", {"ops", "theme", "plugin"}),
            ("cms/crates/opendash-server/src/cli_dev.rs", {"ops", "theme", "plugin"}),
            ("cms/crates/opendash-server/src/cli/auth.rs", {"ops"}),
            ("cms/crates/opendash-server/src/mcp/mod.rs", {"ops"}),
            ("cms/crates/opendash-core/src/schemas.rs", {"ops", "builder", "theme"}),
            ("cms/crates/opendash-core/src/blueprint/mod.rs", {"ops", "theme", "content", "site-media-seo"}),
            ("cms/crates/opendash-core/src/seo/mod.rs", {"site-media-seo", "content", "i18n"}),
            ("cms/crates/opendash-core/src/runtime_policies.rs", {"theme", "builder", "ops"}),
            ("cms/crates/opendash-embedded-assets/src/lib.rs", {"theme", "builder", "i18n", "ops"}),
            ("cms/crates/opendash-embedded-assets/build.rs", {"i18n", "ops"}),
            ("cms/crates/opendash-core/src/cloud_library/mod.rs", {"builder", "theme", "site-media-seo"}),
            ("cms/crates/opendash-server/src/routes/cloud_library/import.rs", {"builder", "theme", "site-media-seo"}),
            ("cms/cloud-library/categories.json", {"builder", "theme"}),
            ("cms/l10n/opendash.pot", {"i18n", "ops"}),
        )
        for path, expected_groups in targeted_cases:
            plan = build_plan_from_files([path], all_tests)
            self.assertFalse(plan.run_all_workspace, f"{path} should stay targeted")
            self.assertEqual(set(plan.groups), expected_groups, path)

        security_critical = (
            "cms/crates/opendash-core/src/api_auth.rs",
            "cms/crates/opendash-server/src/routes/api_v1/mod.rs",
            "cms/crates/opendash-server/src/routes/mcp_http/mod.rs",
            "cms/crates/opendash-server/src/routes/mcp_http/dispatch.rs",
            "cms/crates/opendash-server/src/routes/auth.rs",
            "cms/crates/opendash-server/src/routes/auth_tokens.rs",
            "cms/crates/opendash-server/src/routes/oauth/endpoints.rs",
            "cms/crates/opendash-engine/src/storage/api_tokens.rs",
            "cms/crates/opendash-engine/src/storage/oauth.rs",
            "cms/crates/opendash-engine/src/storage/mod.rs",
            "cms/crates/opendash-embedded-assets/src/builtin_blocks.rs",
        )
        for critical in security_critical:
            plan = build_plan_from_files([critical], all_tests)
            self.assertTrue(plan.run_all_workspace, f"{critical} must escalate to all")

    def test_ten_new_unit_filters_registered_in_groups(self) -> None:
        self.assertIn("storage::template_queries", GROUP_MAP["plugin"].unit_filters)
        self.assertIn("routes::mcp_http::block_digest", GROUP_MAP["builder"].unit_filters)
        self.assertIn("routes::public_csp", GROUP_MAP["builder"].unit_filters)
        self.assertIn("routes::public_content::admin_bar::", GROUP_MAP["builder"].unit_filters)
        self.assertIn("routes::public_csp", GROUP_MAP["theme"].unit_filters)
        self.assertIn("routes::public::", GROUP_MAP["theme"].unit_filters)
        self.assertIn("routes::public_content::admin_bar::", GROUP_MAP["theme"].unit_filters)
        self.assertIn("app_origin::", GROUP_MAP["theme"].unit_filters)
        self.assertIn("storage::template_queries", GROUP_MAP["content"].unit_filters)
        self.assertIn("app_origin::", GROUP_MAP["i18n"].unit_filters)
        self.assertIn("metadata_response::", GROUP_MAP["i18n"].unit_filters)
        self.assertIn("routes::api_v1::media", GROUP_MAP["site-media-seo"].unit_filters)
        self.assertIn("storage::contact_triage", GROUP_MAP["site-media-seo"].unit_filters)
        self.assertIn("storage::contact_export", GROUP_MAP["site-media-seo"].unit_filters)
        self.assertIn("storage::restore", GROUP_MAP["site-media-seo"].unit_filters)
        for flt in (
            "api_audit::",
            "backup::artifact_tests::",
            "routes::public_csp",
            "storage::activity_logs",
            "storage::restore",
            "cli_setup::",
            "app_origin::",
            "config::",
            "storage::fast_test_template",
            "storage::fast_test_site_template",
            "metadata_response::",
        ):
            self.assertIn(flt, GROUP_MAP["ops"].unit_filters)

    def test_build_nextest_commands_scopes_targets_and_filtersets(self) -> None:
        all_tests = discover_integration_tests()
        plan = build_plan_from_files(
            [
                "cms/crates/opendash-server/src/routes/revisions/list.rs",
                "cms/crates/opendash-template-sec/src/template_sec/css.rs",
            ],
            all_tests,
        )
        cmds = build_nextest_commands(plan, release=False, test_filter="revisions", test_threads=4)
        self.assertEqual(
            cmds[0][:6],
            ["cargo", "nextest", "--no-pager", "run", "--manifest-path", str(CARGO_MANIFEST)],
        )
        self.assertFalse(any("--bin" in c for c in cmds))
        tsec_lib = next(c for c in cmds if "opendash-template-sec" in c)
        eng_lib = next(c for c in cmds if "opendash-engine" in c)
        srv_lib = next(c for c in cmds if "opendash-server" in c and "--lib" in c)
        srv_test = next(c for c in cmds if "opendash-server" in c and "--test" in c)
        for cmd in (tsec_lib, eng_lib, srv_lib, srv_test):
            self.assertEqual(cmd[cmd.index("-j") + 1], "4")
            self.assertIn("--no-tests=pass", cmd)
            self.assertEqual(cmd.count("--cargo-quiet"), 2)
        self.assertIn("binary(=opendash_template_sec)", tsec_lib[tsec_lib.index("-E") + 1])
        self.assertIn("binary(=opendash_engine)", eng_lib[eng_lib.index("-E") + 1])
        self.assertIn("binary(=opendash_server)", srv_lib[srv_lib.index("-E") + 1])
        self.assertIn("kind(=test)", srv_test[srv_test.index("-E") + 1])
        self.assertNotIn("--test", eng_lib)
        self.assertNotIn("--lib", srv_test)

    def test_tests_only_diff_skips_lib_but_support_escalates(self) -> None:
        all_tests = discover_integration_tests()
        plan = build_plan_from_files(
            [
                "AGENTS.md",
                "cms/crates/opendash-server/tests/builder/cloud_template_library.rs",
            ],
            all_tests,
        )
        self.assertEqual(plan.groups, ("builder",))
        self.assertFalse(plan.run_core)
        self.assertFalse(plan.run_plugin_sdk)
        self.assertFalse(plan.run_all_workspace)
        self.assertEqual(plan.unit_filters, ())
        self.assertEqual(plan.integration_tests, ("builder",))
        cmds = build_nextest_commands(plan, release=False, test_filter="cloud_template_library", test_threads=4)
        self.assertEqual(len(cmds), 1)
        self.assertNotIn("--lib", cmds[0])
        self.assertIn("--test", cmds[0])

        sup_plan = build_plan_from_files(
            [
                "cms/crates/opendash-server/tests/builder/cloud_template_library.rs",
                "cms/crates/opendash-server/tests/support/template_fixture.rs",
            ],
            all_tests,
        )
        self.assertTrue(sup_plan.run_all_workspace)

    def test_no_unit_strips_unit_targets_across_groups_and_files(self) -> None:
        all_tests = discover_integration_tests()
        g_plan = build_plan_from_groups(["builder"], all_tests, no_unit=True)
        self.assertFalse(g_plan.run_core)
        self.assertEqual(g_plan.unit_filters, ())
        self.assertEqual(g_plan.integration_tests, ("builder",))
        all_no_unit = build_plan_from_groups(["all"], all_tests, no_unit=True)
        self.assertFalse(all_no_unit.run_all_workspace)
        self.assertFalse(all_no_unit.run_core)
        self.assertFalse(all_no_unit.run_plugin_sdk)
        self.assertEqual(all_no_unit.integration_tests, tuple(sorted(all_tests)))
        self.assertEqual(main(["--group", "builder", "--no-unit", "--dry-run"]), 0)

    def test_default_nextest_threads_bounds_cpu_count(self) -> None:
        with patch("os.cpu_count", return_value=12):
            self.assertEqual(default_nextest_threads({}), "4")
        with patch("os.cpu_count", return_value=24):
            self.assertEqual(default_nextest_threads({}), "4")
        with patch("os.cpu_count", return_value=4):
            self.assertEqual(default_nextest_threads({}), "2")
        self.assertEqual(default_nextest_threads({"NEXTEST_TEST_THREADS": "3"}), "3")

    def test_windows_tmpdir_canonicalizes_temp_and_tmp(self) -> None:
        with patch("os.path.realpath", side_effect=lambda p: p.replace("~1", "_LONG")) as resolve:
            with patch.object(Path, "is_dir", return_value=True):
                env = canonical_tmpdir_env({"TEMP": r"C:\RUN~1\Temp", "TMP": r"C:\TMP~1"}, platform="nt")
        self.assertEqual(resolve.call_count, 2)
        self.assertEqual(env["TEMP"], r"C:\RUN_LONG\Temp")
        self.assertEqual(env["TMP"], r"C:\TMP_LONG")

    def test_prepare_fast_test_env_enables_debug_fast_and_strips_on_release(self) -> None:
        tpl_dir = Path("/private/tmp/od-fast-test-123")
        debug_env = prepare_fast_test_env({}, release=False, no_fast_test=False, template_dir=tpl_dir)
        self.assertEqual(debug_env["OPENDASH_DEBUG_FAST_TEST"], "1")
        self.assertEqual(debug_env["OPENDASH_TEST_TEMPLATE_DB"], str(tpl_dir / "template.sqlite"))

        rel_env = prepare_fast_test_env(debug_env, release=True, no_fast_test=False, template_dir=tpl_dir)
        self.assertNotIn("OPENDASH_DEBUG_FAST_TEST", rel_env)
        self.assertNotIn("OPENDASH_TEST_TEMPLATE_DB", rel_env)

        disabled_env = prepare_fast_test_env(debug_env, release=False, no_fast_test=True, template_dir=tpl_dir)
        self.assertNotIn("OPENDASH_DEBUG_FAST_TEST", disabled_env)
        self.assertNotIn("OPENDASH_TEST_TEMPLATE_DB", disabled_env)


def run_self_test() -> int:
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(RunTestsSelfTest)
    result = unittest.TextTestRunner(verbosity=2).run(suite)
    return 0 if result.wasSuccessful() else 1


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Run OpenDash Rust tests by domain group or git diff."
    )
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--list", action="store_true", help="List groups and verify test coverage.")
    mode.add_argument(
        "--check",
        action="store_true",
        help="Tier-0 fast syntax/type check (cargo check --workspace --bins --lib).",
    )
    mode.add_argument(
        "--group",
        help=f"Comma-separated group names: core, all, {', '.join(ALL_GROUP_NAMES)}",
    )
    mode.add_argument(
        "--changed",
        action="store_true",
        help="Auto-select test groups from changed/untracked files against --base.",
    )
    mode.add_argument("--self-test", action="store_true", help="Run built-in runner self-tests.")
    parser.add_argument(
        "--base",
        default="origin/main",
        help="Git base ref for --changed (default: origin/main).",
    )
    parser.add_argument(
        "--files",
        nargs="+",
        help="Explicit list of changed repo-relative paths (implies --changed routing).",
    )
    parser.add_argument(
        "--filter",
        help="Optional test name filter passed after `--` for targeted inner-loop runs.",
    )
    parser.add_argument(
        "--release",
        action="store_true",
        help="Run Cargo in --release mode (default uses fast dev profile with opt-level=2 deps).",
    )
    parser.add_argument(
        "--runner",
        choices=("auto", "nextest", "cargo"),
        default="auto",
        help="Select test runner (`auto` prefers `cargo-nextest` if installed, fallback `cargo`).",
    )
    parser.add_argument(
        "--no-unit",
        action="store_true",
        help="Skip unit test binaries (--lib / opendash-core / opendash-plugin-sdk) for fast integration-test iteration.",
    )
    parser.add_argument(
        "--no-fast-test",
        action="store_true",
        help="Disable OPENDASH_DEBUG_FAST_TEST and OPENDASH_TEST_TEMPLATE_DB in debug test runs.",
    )
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Print selected groups and Cargo commands without executing them.",
    )
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv if argv is not None else sys.argv[1:])

    if args.self_test:
        return run_self_test()

    if args.check:
        if not args.dry_run and not ADMIN_DIST_INDEX.is_file():
            print(
                "ERROR: cms/admin/dist/index.html is missing (required by opendash-embedded-assets).\n"
                "Run first: npm --prefix cms/admin ci && npm --prefix cms/admin run build",
                file=sys.stderr,
            )
            return 1
        cmd = [
            "cargo",
            "check",
            "--manifest-path",
            str(CARGO_MANIFEST),
            "--locked",
            "--workspace",
            "--bins",
            "--lib",
        ]
        if args.release:
            cmd.append("--release")
        profile_label = "release" if args.release else "fast-dev (check)"
        print(f"Profile : {profile_label}")
        print(f"> {' '.join(cmd)}")
        if args.dry_run:
            return 0
        env = test_runner_env(dict(os.environ))
        started = time.monotonic()
        proc = subprocess.run(cmd, cwd=str(ROOT), env=env, check=False)
        elapsed = time.monotonic() - started
        if proc.returncode != 0:
            print(f"FAILED (exit {proc.returncode}) after {elapsed:.1f}s", file=sys.stderr)
            return proc.returncode
        print(f"PASS ({elapsed:.1f}s)")
        return 0

    all_tests = discover_integration_tests()

    if args.list:
        return print_group_listing(all_tests)

    if args.files:
        plan = build_plan_from_files(args.files, all_tests, no_unit=args.no_unit)
    elif args.changed:
        changed = detect_git_changed_files(args.base)
        wiring_only = detect_wiring_only_files(changed, args.base)
        plan = build_plan_from_files(
            changed, all_tests, wiring_only_files=wiring_only, no_unit=args.no_unit
        )
    elif args.group:
        requested = [item.strip() for item in args.group.split(",") if item.strip()]
        valid = {"core", "all", *ALL_GROUP_NAMES}
        unknown = [item for item in requested if item not in valid]
        if unknown:
            print(
                f"ERROR: unknown group(s): {', '.join(unknown)}. Valid: {', '.join(sorted(valid))}",
                file=sys.stderr,
            )
            return 2
        plan = build_plan_from_groups(requested, all_tests, no_unit=args.no_unit)
    else:
        print("Specify one of --list, --check, --group <name>, --changed, --files <paths>, or --self-test.", file=sys.stderr)
        return 2

    try:
        runner = resolve_test_runner(args.runner)
    except RuntimeError as err:
        print(f"ERROR: {err}", file=sys.stderr)
        return 2
    commands = (
        build_nextest_commands(
            plan,
            release=args.release,
            test_filter=args.filter,
            test_threads=default_nextest_threads(os.environ),
        )
        if runner == "nextest"
        else build_cargo_commands(plan, release=args.release, test_filter=args.filter)
    )
    profile_label = "release" if args.release else "fast-dev (deps opt-level=2)"
    fast_label = "disabled (--release/--no-fast-test)" if (args.release or args.no_fast_test) else "enabled (debug fast test + template DB)"

    print(f"Profile : {profile_label}")
    print(f"Runner  : {runner} (fast-test={fast_label})")
    print(f"Groups  : {', '.join(plan.groups) if plan.groups else ('core' if plan.run_core else 'none')}")
    if plan.reasons:
        print("Routing :")
        for line in plan.reasons[:25]:
            print(f"  - {line}")
        if len(plan.reasons) > 25:
            print(f"  - ... (+{len(plan.reasons) - 25} more)")
    print(
        f"Targets : core={plan.run_core}, plugin_sdk={plan.run_plugin_sdk}, "
        f"unit_filters={len(plan.unit_filters)}, integration_tests={len(plan.integration_tests)}"
    )

    if not commands:
        if plan.admin_only_note:
            print("Admin-only changes detected; skip Rust tests. Run:")
            print("  node cms/scripts/check-i18n.mjs --strict")
            print("  npm --prefix cms/admin run typecheck && npm --prefix cms/admin run build")
        else:
            print("No Rust test targets affected; skipping Cargo.")
        return 0

    unit_crates = {crate for crate, _ in partition_unit_filters(plan.unit_filters)}
    needs_server = (
        plan.run_all_workspace
        or bool(plan.integration_tests)
        or "opendash-engine" in unit_crates
        or "opendash-server" in unit_crates
    )
    if needs_server and not args.dry_run and not ADMIN_DIST_INDEX.is_file():
        print(
            "ERROR: cms/admin/dist/index.html is missing (required by opendash-embedded-assets).\n"
            "Run first: npm --prefix cms/admin ci && npm --prefix cms/admin run build",
            file=sys.stderr,
        )
        return 1

    env = test_runner_env(dict(os.environ))
    fast_tpl_dir: Path | None = None
    try:
        if not args.release and not args.no_fast_test and not args.dry_run:
            env_tmp = env.get("TMPDIR") or env.get("TEMP") or env.get("TMP") or None
            created = Path(tempfile.mkdtemp(prefix="od-fast-test-", dir=env_tmp))
            if os.name != "nt":
                os.chmod(created, 0o700)
            fast_tpl_dir = created
        env = prepare_fast_test_env(
            env,
            release=args.release,
            no_fast_test=args.no_fast_test,
            template_dir=fast_tpl_dir,
        )
        started = time.monotonic()
        for cmd in commands:
            printable = " ".join(cmd)
            print(f"\n> {printable}", flush=True)
            if args.dry_run:
                continue
            step_start = time.monotonic()
            proc = subprocess.run(cmd, cwd=str(ROOT), env=env, check=False)
            elapsed = time.monotonic() - step_start
            if proc.returncode != 0:
                print(f"FAILED (exit {proc.returncode}) after {elapsed:.1f}s: {printable}", file=sys.stderr)
                return proc.returncode
            print(f"PASS ({elapsed:.1f}s)")

        if not args.dry_run:
            print(f"\nAll selected test commands PASSED in {time.monotonic() - started:.1f}s.")
        return 0
    finally:
        if fast_tpl_dir is not None:
            shutil.rmtree(fast_tpl_dir, ignore_errors=True)


if __name__ == "__main__":
    raise SystemExit(main())
