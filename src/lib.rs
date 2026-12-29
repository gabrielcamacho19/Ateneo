pub mod calendar;
pub mod db;
pub mod error;
pub mod models;
pub mod nlp;
pub mod notifications;
pub mod routes;
pub mod schedule_parser;
pub mod study;

use std::path::PathBuf;
use tokio::sync::broadcast;

use crate::db::Database;
use crate::models::NotificationItem;
use crate::routes::{build_router, AppState};

pub fn create_app(db: Database, data_dir: PathBuf, static_dir: PathBuf) -> (axum::Router, broadcast::Sender<NotificationItem>) {
    let (notif_tx, _) = broadcast::channel::<NotificationItem>(128);
    let state = AppState {
        db,
        notif_tx: notif_tx.clone(),
        data_dir,
        static_dir,
    };
    (build_router(state), notif_tx)
}
