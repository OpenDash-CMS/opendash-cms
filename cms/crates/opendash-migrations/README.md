# OpenDash Migrations (`opendash-migrations`)

Micro-crate isolating `sqlx::migrate!("../../migrations")` (`0001`–`0081`) behind `pub fn migrator()`.

Keeping compile-time SQLite migration embedding inside this dedicated crate prevents migration edits or cache invalidations from forcing unnecessary recompiles across unrelated crates.
