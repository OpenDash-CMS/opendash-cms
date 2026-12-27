#[path = "ops/api_tokens.rs"]
mod api_tokens;
#[path = "ops/auth_security_reset_sessions.rs"]
mod auth_security_reset_sessions;
#[path = "ops/auth_security_restore_cli.rs"]
mod auth_security_restore_cli;
#[path = "ops/auth_security_totp_policy.rs"]
mod auth_security_totp_policy;
#[path = "ops/backup_admin_jobs.rs"]
mod backup_admin_jobs;
#[path = "ops/backup_codec.rs"]
mod backup_codec;
#[path = "ops/backup_restore_e2e.rs"]
mod backup_restore_e2e;
#[path = "ops/blueprint_apply.rs"]
mod blueprint_apply;
#[path = "ops/blueprint_offline_seeding_v2.rs"]
mod blueprint_offline_seeding_v2;
#[path = "ops/blueprint_reading.rs"]
mod blueprint_reading;
#[path = "ops/blueprint_v1_2.rs"]
mod blueprint_v1_2;
#[path = "ops/blueprint_zip_import.rs"]
mod blueprint_zip_import;
#[path = "ops/cli_dev_test.rs"]
mod cli_dev_test;
#[path = "ops/cli_setup_test.rs"]
mod cli_setup_test;
#[path = "ops/contact_sheets_backup_restore.rs"]
mod contact_sheets_backup_restore;
#[path = "support/current_packages.rs"]
mod current_packages;
#[path = "ops/data_import_commerce.rs"]
mod data_import_commerce;
#[path = "ops/data_import_shopify.rs"]
mod data_import_shopify;
#[path = "ops/data_import_wxr.rs"]
mod data_import_wxr;
#[path = "ops/email_provider_backup_restore.rs"]
mod email_provider_backup_restore;
#[path = "ops/hub_github_sync.rs"]
mod hub_github_sync;
#[path = "ops/hub_monorepo_sync.rs"]
mod hub_monorepo_sync;
#[path = "ops/hub_publisher.rs"]
mod hub_publisher;
#[path = "ops/hub_publisher_support.rs"]
mod hub_publisher_support;
#[path = "ops/legacy_theme_assets.rs"]
mod legacy_theme_assets;
#[path = "ops/macos_jetsam_stress.rs"]
mod macos_jetsam_stress;
#[path = "ops/mcp_stdio.rs"]
mod mcp_stdio;
#[path = "ops/media_delete_quarantine.rs"]
mod media_delete_quarantine;
#[path = "ops/media_reconcile.rs"]
mod media_reconcile;
#[path = "ops/media_replace_and_lifecycle.rs"]
mod media_replace_and_lifecycle;
#[path = "ops/oauth_mcp.rs"]
mod oauth_mcp;
#[path = "ops/official_updates/mod.rs"]
mod official_updates;
#[path = "ops/proxy_and_restore_cancel.rs"]
mod proxy_and_restore_cancel;
#[path = "ops/public_site_search_admin_tools.rs"]
mod public_site_search_admin_tools;
#[path = "ops/restore_admin_safe_mode.rs"]
mod restore_admin_safe_mode;
#[path = "ops/restore_failpoints.rs"]
mod restore_failpoints;
#[path = "ops/restored_startup.rs"]
mod restored_startup;
#[path = "ops/runtime_bind_test.rs"]
mod runtime_bind_test;
#[path = "ops/runtime_config_and_proxy.rs"]
mod runtime_config_and_proxy;
#[path = "ops/security_batch1.rs"]
mod security_batch1;
#[path = "ops/security_batch2.rs"]
mod security_batch2;
#[path = "ops/security_batch4.rs"]
mod security_batch4;
#[path = "ops/site_coordinator.rs"]
mod site_coordinator;
#[path = "ops/snapshot_worker.rs"]
mod snapshot_worker;
#[path = "ops/theme_demo_package.rs"]
mod theme_demo_package;
#[path = "ops/theme_demo_terms.rs"]
mod theme_demo_terms;
#[path = "ops/writer_barrier.rs"]
mod writer_barrier;

#[cfg(unix)]
#[path = "ops/updates_v2.rs"]
mod updates_v2;
#[path = "ops/v1_database_migrator.rs"]
mod v1_database_migrator;
