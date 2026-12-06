//! The application. Features live in `features/<name>/` and are wired up in
//! [`build`]. See docs/northstack.md (the guide) and AGENTS.md for conventions.

pub mod db;
pub mod features;
pub mod state;

pub use state::AppState;

use northstack::{Admin, App, BackupConfig, Realtime};
use sqlx::migrate::Migrator;

/// App migrations from `server/migrations`.
pub static MIGRATOR: Migrator = sqlx::migrate!();

/// The frontend, built by Vite into `web/dist` and embedded in release builds.
#[derive(rust_embed::RustEmbed)]
#[folder = "../web/dist"]
struct Assets;

/// Wire up every feature. Add new features here.
pub fn build() -> App<AppState> {
    let admin = if cfg!(debug_assertions) {
        Admin::new().allow_localhost()
    } else {
        Admin::new()
    };

    App::new()
        .migrations(&MIGRATOR)
        .frontend::<Assets>()
        .admin(admin)
        .backups(BackupConfig::from_env())
        .realtime(Realtime::new())
        .rpc(features::sync::rpc())
        .jobs(features::sync::jobs())
        .cron(features::sync::cron())
        .rpc(features::gov::rpc())
    // northstack:features (new features are registered above this line)
}
