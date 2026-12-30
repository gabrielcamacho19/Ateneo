use axum::{extract::Path, Json};

use crate::error::AppResult;
use crate::models::{
    BuyShopItemRequest, EquipItemRequest, FinishMinigameRequest, GamificationOverview,
    RecordActivityRequest, RewardEventResult, WeeklyWrappedSummary,
};

use super::auth_routes::ScopedDb;

pub async fn get_overview(ScopedDb(db): ScopedDb) -> AppResult<Json<GamificationOverview>> {
    Ok(Json(db.get_gamification_overview()?))
}

pub async fn daily_checkin(ScopedDb(db): ScopedDb) -> AppResult<Json<RewardEventResult>> {
    Ok(Json(db.claim_daily_checkin()?))
}

pub async fn claim_quest(
    ScopedDb(db): ScopedDb,
    Path(id): Path<String>,
) -> AppResult<Json<RewardEventResult>> {
    Ok(Json(db.claim_quest(&id)?))
}

pub async fn buy_shop_item(
    ScopedDb(db): ScopedDb,
    Json(req): Json<BuyShopItemRequest>,
) -> AppResult<Json<GamificationOverview>> {
    Ok(Json(db.buy_shop_item(req)?))
}

pub async fn equip_item(
    ScopedDb(db): ScopedDb,
    Json(req): Json<EquipItemRequest>,
) -> AppResult<Json<GamificationOverview>> {
    Ok(Json(db.equip_item(req)?))
}

pub async fn streak_freeze(ScopedDb(db): ScopedDb) -> AppResult<Json<GamificationOverview>> {
    Ok(Json(db.activate_streak_freeze_or_buy()?))
}

pub async fn finish_minigame(
    ScopedDb(db): ScopedDb,
    Json(req): Json<FinishMinigameRequest>,
) -> AppResult<Json<RewardEventResult>> {
    Ok(Json(db.finish_minigame(req)?))
}

pub async fn record_activity(
    ScopedDb(db): ScopedDb,
    Json(req): Json<RecordActivityRequest>,
) -> AppResult<Json<RewardEventResult>> {
    Ok(Json(db.record_academic_activity(req)?))
}

pub async fn claim_squad_challenge(ScopedDb(db): ScopedDb) -> AppResult<Json<RewardEventResult>> {
    Ok(Json(db.claim_squad_challenge()?))
}

pub async fn get_weekly_wrapped(ScopedDb(db): ScopedDb) -> AppResult<Json<WeeklyWrappedSummary>> {
    Ok(Json(db.get_weekly_wrapped()?))
}
