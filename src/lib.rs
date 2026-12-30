pub mod auth;
pub mod calendar;
pub mod db;
pub mod error;
pub mod models;
pub mod nlp;
pub mod notifications;
pub mod routes;
pub mod schedule_parser;
pub mod social;
pub mod study;

use std::path::PathBuf;
use tokio::sync::broadcast;

use crate::db::Database;
use crate::models::{NotificationItem, SocialRealtimeEvent};
use crate::routes::{build_router, AppState};

pub fn create_app(
    db: Database,
    data_dir: PathBuf,
    static_dir: PathBuf,
) -> (axum::Router, broadcast::Sender<NotificationItem>) {
    let (notif_tx, _) = broadcast::channel::<NotificationItem>(128);
    let (social_tx, _) = broadcast::channel::<SocialRealtimeEvent>(256);
    let state = AppState {
        db,
        notif_tx: notif_tx.clone(),
        social_tx,
        data_dir,
        static_dir,
    };
    (build_router(state), notif_tx)
}
