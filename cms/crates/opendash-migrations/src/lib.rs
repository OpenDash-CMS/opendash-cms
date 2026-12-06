static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../../migrations");

/// Returns the static SQLx migrator embedding all `cms/migrations/*.sql` files.
pub fn migrator() -> &'static sqlx::migrate::Migrator {
    &MIGRATOR
}
