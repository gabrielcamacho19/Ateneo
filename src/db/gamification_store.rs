use std::collections::{HashMap, HashSet};

use chrono::{Datelike, Duration, NaiveDate, Utc};
use chrono_tz::Tz;
use rusqlite::{params, OptionalExtension};
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::models::{
    AchievementItem, BuyShopItemRequest, CheckinDayReward, DailyCheckinState, DailyWordleState,
    EquipItemRequest, FinishMinigameRequest, GamificationOverview, GamificationProfile,
    MinigameBestScore, QuestItem, RecordActivityRequest, RewardEventResult, ShopCatalogItem,
    SquadChallengeState, StreakMilestone, WeeklyWrappedSummary,
};

use super::Database;

const DAILY_ARCADE_FULL_CAP: i32 = 6;
const SQUAD_WEEKLY_TARGET_MINS: i32 = 240; // 4 horas entre todo el parche

struct CatalogDef {
    id: &'static str,
    category: &'static str,
    name: &'static str,
    description: &'static str,
    price: i32,
    icon: &'static str,
    preview_meta: &'static str,
    starter: bool,
    stackable: bool,
}

const SHOP_CATALOG: &[CatalogDef] = &[
    // Mascotas Lofi
    CatalogDef {
        id: "gato",
        category: "pet",
        name: "Mochi el Gatito",
        description: "Ronronea suave mientras estudias y se acurruca en tus descansos.",
        price: 0,
        icon: "🐱",
        preview_meta: "#E15B44",
        starter: true,
        stackable: false,
    },
    CatalogDef {
        id: "plantita",
        category: "pet",
        name: "Brote Mágico",
        description: "Una suculenta universitaria que florece con cada sesión de enfoque.",
        price: 90,
        icon: "🪴",
        preview_meta: "#2A8C6B",
        starter: false,
        stackable: false,
    },
    CatalogDef {
        id: "buho",
        category: "pet",
        name: "Sabio el Búho",
        description: "Tu mejor aliado para maratones de parciales y lecturas nocturnas.",
        price: 120,
        icon: "🦉",
        preview_meta: "#7C3AED",
        starter: false,
        stackable: false,
    },
    CatalogDef {
        id: "zorro",
        category: "pet",
        name: "Canela el Zorrito",
        description: "Fan del café tibio y de resolver talleres sin estrés.",
        price: 180,
        icon: "🦊",
        preview_meta: "#D97706",
        starter: false,
        stackable: false,
    },
    CatalogDef {
        id: "capybara",
        category: "pet",
        name: "Chiguiro Zen",
        description: "Calma absoluta incluso en semana de finales. Cero pánico.",
        price: 240,
        icon: "🦫",
        preview_meta: "#A16207",
        starter: false,
        stackable: false,
    },
    // Accesorios para la mascota
    CatalogDef {
        id: "none",
        category: "accessory",
        name: "Natural",
        description: "Sin accesorio puesto, estilo relajado.",
        price: 0,
        icon: "✨",
        preview_meta: "none",
        starter: true,
        stackable: false,
    },
    CatalogDef {
        id: "headphones",
        category: "accessory",
        name: "Audífonos Vintage",
        description: "Aislamiento total con beats cálidos para concentrarte al máximo.",
        price: 70,
        icon: "🎧",
        preview_meta: "headphones",
        starter: false,
        stackable: false,
    },
    CatalogDef {
        id: "glasses",
        category: "accessory",
        name: "Gafitas de Biblioteca",
        description: "Aura instantánea de promedio sobresaliente.",
        price: 85,
        icon: "👓",
        preview_meta: "glasses",
        starter: false,
        stackable: false,
    },
    CatalogDef {
        id: "coffee",
        category: "accessory",
        name: "Taza Humeante",
        description: "Un cafecito caliente siempre listo junto a tus apuntes.",
        price: 95,
        icon: "☕",
        preview_meta: "coffee",
        starter: false,
        stackable: false,
    },
    CatalogDef {
        id: "beanie",
        category: "accessory",
        name: "Gorrito Tejido",
        description: "Perfecto para mañanas frías en el campus.",
        price: 100,
        icon: "🧶",
        preview_meta: "beanie",
        starter: false,
        stackable: false,
    },
    CatalogDef {
        id: "scarf",
        category: "accessory",
        name: "Bufanda Otoñal",
        description: "Calidez y estilo acogedor para estudiar bajo la lluvia.",
        price: 110,
        icon: "🧣",
        preview_meta: "scarf",
        starter: false,
        stackable: false,
    },
    CatalogDef {
        id: "lamp",
        category: "accessory",
        name: "Lámpara Ámbar",
        description: "Ilumina el escritorio con una luz cálida de atardecer.",
        price: 130,
        icon: "🛋️",
        preview_meta: "lamp",
        starter: false,
        stackable: false,
    },
    CatalogDef {
        id: "crown",
        category: "accessory",
        name: "Corona de Parciales",
        description: "Para quienes dominan cada corte con elegancia.",
        price: 260,
        icon: "👑",
        preview_meta: "crown",
        starter: false,
        stackable: false,
    },
    // Marcos de avatar
    CatalogDef {
        id: "none",
        category: "frame",
        name: "Marco Clásico",
        description: "Borde limpio y minimalista.",
        price: 0,
        icon: "⭕",
        preview_meta: "none",
        starter: true,
        stackable: false,
    },
    CatalogDef {
        id: "sunset",
        category: "frame",
        name: "Atardecer Terracota",
        description: "Degradado cálido de durazno, coral y violeta.",
        price: 110,
        icon: "🌅",
        preview_meta: "sunset",
        starter: false,
        stackable: false,
    },
    CatalogDef {
        id: "botanical",
        category: "frame",
        name: "Salvia Botánica",
        description: "Halo verde hoja fresca y menta suave.",
        price: 130,
        icon: "🌿",
        preview_meta: "botanical",
        starter: false,
        stackable: false,
    },
    CatalogDef {
        id: "lavender",
        category: "frame",
        name: "Bruma Lavanda",
        description: "Brillo suave en violetas pastel y rosa atardecer.",
        price: 150,
        icon: "🪻",
        preview_meta: "lavender",
        starter: false,
        stackable: false,
    },
    CatalogDef {
        id: "amber_glow",
        category: "frame",
        name: "Ámbar Miel",
        description: "Aro dorado cálido con destello suave.",
        price: 180,
        icon: "🍯",
        preview_meta: "amber_glow",
        starter: false,
        stackable: false,
    },
    CatalogDef {
        id: "cosmos",
        category: "frame",
        name: "Constelación Lofi",
        description: "Aura estelar animada visible para todo tu parche.",
        price: 280,
        icon: "🌌",
        preview_meta: "cosmos",
        starter: false,
        stackable: false,
    },
    // Títulos visibles
    CatalogDef {
        id: "none",
        category: "title",
        name: "Rango Automático",
        description: "Muestra tu rango según tu nivel actual.",
        price: 0,
        icon: "🎓",
        preview_meta: "",
        starter: true,
        stackable: false,
    },
    CatalogDef {
        id: "title_parciales",
        category: "title",
        name: "Sobreviviente de Parciales",
        description: "Insignia de honor tras sobrevivir a semanas intensas.",
        price: 90,
        icon: "🛡️",
        preview_meta: "Sobreviviente de Parciales",
        starter: false,
        stackable: false,
    },
    CatalogDef {
        id: "title_buho",
        category: "title",
        name: "Búho Nocturno",
        description: "Cuando el silencio de la noche es tu mejor aliado.",
        price: 100,
        icon: "🌙",
        preview_meta: "Búho Nocturno",
        starter: false,
        stackable: false,
    },
    CatalogDef {
        id: "title_cafe",
        category: "title",
        name: "Rey del Café Lofi",
        description: "Ritmo constante, música suave y mente clara.",
        price: 120,
        icon: "☕",
        preview_meta: "Rey del Café Lofi",
        starter: false,
        stackable: false,
    },
    CatalogDef {
        id: "title_arquitecto",
        category: "title",
        name: "Arquitecto del Semestre",
        description: "Cada clase, hueco y entrega encaja como reloj.",
        price: 150,
        icon: "📐",
        preview_meta: "Arquitecto del Semestre",
        starter: false,
        stackable: false,
    },
    CatalogDef {
        id: "title_leyenda",
        category: "title",
        name: "Leyenda del Campus",
        description: "El título más codiciado del parche universitario.",
        price: 220,
        icon: "🏆",
        preview_meta: "Leyenda del Campus",
        starter: false,
        stackable: false,
    },
    // Escenas Lofi inmersivas
    CatalogDef {
        id: "sunset_window",
        category: "scene",
        name: "Ventana al Atardecer",
        description: "Cielo naranja pastel, nubes lentas y escritorio cálido.",
        price: 0,
        icon: "🌇",
        preview_meta: "sunset_window",
        starter: true,
        stackable: false,
    },
    CatalogDef {
        id: "rainy_window",
        category: "scene",
        name: "Ventana con Lluvia",
        description: "Gotas cayendo por el cristal con ambiente acogedor.",
        price: 100,
        icon: "🌧️",
        preview_meta: "rainy_window",
        starter: false,
        stackable: false,
    },
    CatalogDef {
        id: "night_cafe",
        category: "scene",
        name: "Cafetería Nocturna",
        description: "Luces cálidas colgantes, vapor de café y paz total.",
        price: 140,
        icon: "🏮",
        preview_meta: "night_cafe",
        starter: false,
        stackable: false,
    },
    CatalogDef {
        id: "old_library",
        category: "scene",
        name: "Librería Antigua",
        description: "Estanterías de madera, lámparas verdes y olor a libros.",
        price: 170,
        icon: "📚",
        preview_meta: "old_library",
        starter: false,
        stackable: false,
    },
    CatalogDef {
        id: "balcony_dusk",
        category: "scene",
        name: "Balcón Dorado",
        description: "Vista al cielo estrellado con guirnaldas y plantas.",
        price: 200,
        icon: "✨",
        preview_meta: "balcony_dusk",
        starter: false,
        stackable: false,
    },
    // Consumibles
    CatalogDef {
        id: "consumable_freeze",
        category: "consumable",
        name: "Escudo de Racha",
        description: "Protege tu racha automáticamente si un día no logras entrar (máx. 5).",
        price: 80,
        icon: "❄️",
        preview_meta: "freeze",
        starter: false,
        stackable: true,
    },
    CatalogDef {
        id: "consumable_xp_boost",
        category: "consumable",
        name: "Poción Doble XP",
        description: "Duplica el XP ganado en tus próximas 3 actividades académicas.",
        price: 65,
        icon: "⚡",
        preview_meta: "xp_boost",
        starter: false,
        stackable: true,
    },
];

struct AchievementDef {
    code: &'static str,
    title: &'static str,
    description: &'static str,
    icon: &'static str,
    rarity: &'static str,
    target: i32,
    reward_coins: i32,
}

const ACHIEVEMENTS: &[AchievementDef] = &[
    AchievementDef {
        code: "first_focus",
        title: "Primer Foco",
        description: "Completa tu primera sesión de estudio Pomodoro.",
        icon: "🍅",
        rarity: "comun",
        target: 1,
        reward_coins: 25,
    },
    AchievementDef {
        code: "focus_5",
        title: "Ritmo Constante",
        description: "Completa 5 sesiones Pomodoro de concentración.",
        icon: "🎧",
        rarity: "raro",
        target: 5,
        reward_coins: 55,
    },
    AchievementDef {
        code: "focus_20",
        title: "Maestro del Enfoque",
        description: "Acumula 20 sesiones de estudio enfocado.",
        icon: "🧘",
        rarity: "epico",
        target: 20,
        reward_coins: 120,
    },
    AchievementDef {
        code: "task_1",
        title: "Primera Entrega",
        description: "Marca tu primera tarea universitaria como entregada.",
        icon: "✅",
        rarity: "comun",
        target: 1,
        reward_coins: 20,
    },
    AchievementDef {
        code: "task_10",
        title: "Sin Pendientes",
        description: "Completa 10 tareas o talleres en tu tablero.",
        icon: "📋",
        rarity: "raro",
        target: 10,
        reward_coins: 70,
    },
    AchievementDef {
        code: "cards_10",
        title: "Memoria Fresca",
        description: "Repasa 10 tarjetas de estudio inteligente.",
        icon: "🃏",
        rarity: "comun",
        target: 10,
        reward_coins: 30,
    },
    AchievementDef {
        code: "cards_50",
        title: "Mente Brillante",
        description: "Repasa 50 tarjetas de memoria en total.",
        icon: "💡",
        rarity: "epico",
        target: 50,
        reward_coins: 100,
    },
    AchievementDef {
        code: "streak_3",
        title: "Chispa Encendida",
        description: "Alcanza una racha de 3 días seguidos.",
        icon: "🔥",
        rarity: "comun",
        target: 3,
        reward_coins: 40,
    },
    AchievementDef {
        code: "streak_7",
        title: "Semana en Llamas",
        description: "Mantén tu racha viva durante 7 días seguidos.",
        icon: "⚡",
        rarity: "raro",
        target: 7,
        reward_coins: 90,
    },
    AchievementDef {
        code: "streak_14",
        title: "Hábito de Acero",
        description: "Sostén 14 días consecutivos de constancia.",
        icon: "🛡️",
        rarity: "epico",
        target: 14,
        reward_coins: 160,
    },
    AchievementDef {
        code: "streak_30",
        title: "Leyenda del Semestre",
        description: "Llega a 30 días de racha imparable.",
        icon: "👑",
        rarity: "legendario",
        target: 30,
        reward_coins: 300,
    },
    AchievementDef {
        code: "arcade_1",
        title: "Primer Descanso Pro",
        description: "Juega tu primera partida en el Arcade Estudiantil.",
        icon: "🕹️",
        rarity: "comun",
        target: 1,
        reward_coins: 20,
    },
    AchievementDef {
        code: "arcade_10",
        title: "As del Arcade",
        description: "Completa 10 partidas en los minijuegos del campus.",
        icon: "👾",
        rarity: "raro",
        target: 10,
        reward_coins: 65,
    },
    AchievementDef {
        code: "combo_5",
        title: "En Racha x5",
        description: "Consigue un combo de 5 aciertos seguidos en Duelo de Tarjetas.",
        icon: "⚡",
        rarity: "raro",
        target: 5,
        reward_coins: 55,
    },
    AchievementDef {
        code: "memory_master",
        title: "Memoria Fotográfica",
        description: "Logra al menos 220 puntos en Memoria Lofi.",
        icon: "🧠",
        rarity: "raro",
        target: 220,
        reward_coins: 60,
    },
    AchievementDef {
        code: "sprint_pro",
        title: "Cálculo Relámpago",
        description: "Supera 140 puntos en Sprint Mental.",
        icon: "🔢",
        rarity: "raro",
        target: 140,
        reward_coins: 60,
    },
    AchievementDef {
        code: "typing_zen",
        title: "Dedos de Seda",
        description: "Alcanza 95% de precisión en Café Typing Lofi.",
        icon: "☕",
        rarity: "raro",
        target: 95,
        reward_coins: 55,
    },
    AchievementDef {
        code: "wordle_win",
        title: "Palabra del Campus",
        description: "Resuelve correctamente un reto diario de Palabra del Campus.",
        icon: "🧩",
        rarity: "raro",
        target: 1,
        reward_coins: 50,
    },
    AchievementDef {
        code: "collector_5",
        title: "Estilo Lofi",
        description: "Colecciona 5 artículos distintos de la Tienda Lofi.",
        icon: "🛍️",
        rarity: "epico",
        target: 5,
        reward_coins: 85,
    },
    AchievementDef {
        code: "checkin_7",
        title: "Cofre Dorado",
        description: "Completa un ciclo de 7 días en el Cofre Diario.",
        icon: "🎁",
        rarity: "epico",
        target: 7,
        reward_coins: 110,
    },
    AchievementDef {
        code: "level_5",
        title: "Veterano del Campus",
        description: "Alcanza el Nivel 5 de experiencia estudiantil.",
        icon: "🌟",
        rarity: "legendario",
        target: 5,
        reward_coins: 150,
    },
    AchievementDef {
        code: "squad_hero",
        title: "Espíritu de Parche",
        description: "Reclama el cofre de un Reto Cooperativo semanal con amigos.",
        icon: "🤝",
        rarity: "legendario",
        target: 1,
        reward_coins: 120,
    },
];

const MILESTONE_DEFS: &[(i32, &str, &str, i32)] = &[
    (3, "3 días · Primer impulso", "🔥", 35),
    (7, "7 días · Semana completa", "⚡", 75),
    (14, "14 días · Ritmo imparable", "🌟", 140),
    (30, "30 días · Mes legendario", "🏆", 260),
    (60, "60 días · Maestro del hábito", "💎", 420),
    (100, "100 días · Leyenda eterna", "👑", 750),
];

fn compute_level_info(xp: i32) -> (i32, i32, i32, i32, String) {
    let safe_xp = xp.max(0);
    // Progressive curve: Level 1 needs 180 XP, +55 XP per level
    let mut level = 1;
    let mut remaining = safe_xp;
    loop {
        let needed = 180 + (level - 1) * 55;
        if remaining < needed || level >= 50 {
            let pct = ((remaining as f64 / needed.max(1) as f64) * 100.0).round() as i32;
            let titles = [
                "Explorador del Campus",
                "Estudiante Curioso",
                "Ritmo en Marcha",
                "Estratega del Tiempo",
                "Arquitecto del Semestre",
                "Maestro del Enfoque",
                "Guardián de la Racha",
                "Sabio de Biblioteca",
                "Leyenda Universitaria",
                "Mente Imparable",
            ];
            let title = titles[(level as usize - 1).min(titles.len() - 1)].to_string();
            return (level, remaining, needed, pct.clamp(0, 100), title);
        }
        remaining -= needed;
        level += 1;
    }
}

fn title_label_for(title_id: &str, auto_rank: &str) -> String {
    if title_id == "none" || title_id.is_empty() {
        return auto_rank.to_string();
    }
    SHOP_CATALOG
        .iter()
        .find(|c| c.category == "title" && c.id == title_id)
        .map(|c| c.preview_meta.to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| auto_rank.to_string())
}

fn checkin_reward_for_day(day: i32) -> (i32, i32, bool, &'static str) {
    match day {
        1 => (20, 25, false, "Día 1"),
        2 => (25, 30, false, "Día 2"),
        3 => (35, 40, false, "Día 3"),
        4 => (40, 45, false, "Día 4"),
        5 => (50, 55, false, "Día 5"),
        6 => (60, 65, false, "Día 6"),
        _ => (120, 120, true, "Cofre Dorado"),
    }
}

#[derive(Debug, Clone)]
struct RawGamRow {
    xp: i32,
    coins: i32,
    streak_days: i32,
    longest_streak: i32,
    last_active_date: Option<String>,
    streak_freezes: i32,
    streak_frozen_dates: Vec<String>,
    arcade_bonus_tokens: i32,
    daily_arcade_date: Option<String>,
    daily_arcade_full_plays: i32,
    xp_boost_remaining: i32,
    equipped_pet: String,
    equipped_accessory: String,
    equipped_frame: String,
    equipped_title: String,
    equipped_scene: String,
    total_pomodoros: i32,
    total_tasks_done: i32,
    total_flashcards_reviewed: i32,
    total_games_played: i32,
    squad_claimed_week: Option<String>,
}

impl Database {
    fn local_today(&self) -> NaiveDate {
        let tz: Tz = self
            .get_notification_prefs()
            .ok()
            .and_then(|p| p.timezone.parse().ok())
            .unwrap_or(chrono_tz::America::Bogota);
        Utc::now().with_timezone(&tz).date_naive()
    }

    fn iso_week_key(today: NaiveDate) -> String {
        let iso = today.iso_week();
        format!("{}-W{:02}", iso.year(), iso.week())
    }

    fn ensure_gamification_initialized(&self) -> AppResult<()> {
        let now = Utc::now().to_rfc3339();
        let conn = self.lock()?;
        conn.execute(
            r#"INSERT OR IGNORE INTO user_gamification
               (user_id, xp, coins, streak_days, longest_streak, streak_freezes, arcade_bonus_tokens, updated_at)
               VALUES (?1, 0, 80, 0, 0, 1, 1, ?2)"#,
            params![self.user_id, now],
        )?;
        for item in SHOP_CATALOG.iter().filter(|c| c.starter) {
            let key = format!("{}:{}", item.category, item.id);
            conn.execute(
                r#"INSERT OR IGNORE INTO user_inventory (user_id, item_id, category, quantity, acquired_at)
                   VALUES (?1, ?2, ?3, 1, ?4)"#,
                params![self.user_id, key, item.category, now],
            )?;
        }
        Ok(())
    }

    fn load_raw_gam_row(&self, today: NaiveDate) -> AppResult<RawGamRow> {
        self.ensure_gamification_initialized()?;
        let today_str = today.format("%Y-%m-%d").to_string();
        let conn = self.lock()?;
        let mut row: RawGamRow = conn.query_row(
            r#"SELECT xp, coins, streak_days, longest_streak, last_active_date,
                      streak_freezes, streak_frozen_dates_json, arcade_bonus_tokens,
                      daily_arcade_date, daily_arcade_full_plays, xp_boost_remaining,
                      equipped_pet, equipped_accessory, equipped_frame, equipped_title, equipped_scene,
                      total_pomodoros, total_tasks_done, total_flashcards_reviewed, total_games_played,
                      squad_claimed_week
               FROM user_gamification WHERE user_id = ?1"#,
            params![self.user_id],
            |r| {
                let frozen_json: String = r.get(6)?;
                let frozen: Vec<String> = serde_json::from_str(&frozen_json).unwrap_or_default();
                Ok(RawGamRow {
                    xp: r.get(0)?,
                    coins: r.get(1)?,
                    streak_days: r.get(2)?,
                    longest_streak: r.get(3)?,
                    last_active_date: r.get(4)?,
                    streak_freezes: r.get(5)?,
                    streak_frozen_dates: frozen,
                    arcade_bonus_tokens: r.get(7)?,
                    daily_arcade_date: r.get(8)?,
                    daily_arcade_full_plays: r.get(9)?,
                    xp_boost_remaining: r.get(10)?,
                    equipped_pet: r.get(11)?,
                    equipped_accessory: r.get(12)?,
                    equipped_frame: r.get(13)?,
                    equipped_title: r.get(14)?,
                    equipped_scene: r.get(15)?,
                    total_pomodoros: r.get(16)?,
                    total_tasks_done: r.get(17)?,
                    total_flashcards_reviewed: r.get(18)?,
                    total_games_played: r.get(19)?,
                    squad_claimed_week: r.get(20)?,
                })
            },
        )?;

        let mut dirty = false;

        // Reset daily arcade play counter on new calendar day
        if row.daily_arcade_date.as_deref() != Some(today_str.as_str()) {
            row.daily_arcade_date = Some(today_str.clone());
            row.daily_arcade_full_plays = 0;
            dirty = true;
        }

        // Check streak gap & automatic streak freeze protection
        if let Some(ref last_s) = row.last_active_date {
            if let Ok(last_dt) = NaiveDate::parse_from_str(last_s, "%Y-%m-%d") {
                let gap = (today - last_dt).num_days();
                if gap == 2 && row.streak_days > 0 && row.streak_freezes > 0 {
                    // Automatically protect yesterday with 1 Streak Freeze!
                    let yesterday = (today - Duration::days(1)).format("%Y-%m-%d").to_string();
                    row.streak_freezes -= 1;
                    if !row.streak_frozen_dates.contains(&yesterday) {
                        row.streak_frozen_dates.push(yesterday.clone());
                        if row.streak_frozen_dates.len() > 30 {
                            let excess = row.streak_frozen_dates.len() - 30;
                            row.streak_frozen_dates.drain(0..excess);
                        }
                    }
                    row.last_active_date = Some(yesterday);
                    dirty = true;
                } else if gap > 1 && row.streak_days > 0 {
                    // Gap exceeded freeze coverage -> reset active streak (keep longest_streak!)
                    row.streak_days = 0;
                    dirty = true;
                }
            }
        }

        if dirty {
            let now = Utc::now().to_rfc3339();
            let frozen_json = serde_json::to_string(&row.streak_frozen_dates).unwrap_or_else(|_| "[]".into());
            conn.execute(
                r#"UPDATE user_gamification
                   SET streak_days=?1, last_active_date=?2, streak_freezes=?3,
                       streak_frozen_dates_json=?4, daily_arcade_date=?5,
                       daily_arcade_full_plays=?6, updated_at=?7
                   WHERE user_id=?8"#,
                params![
                    row.streak_days,
                    row.last_active_date,
                    row.streak_freezes,
                    frozen_json,
                    row.daily_arcade_date,
                    row.daily_arcade_full_plays,
                    now,
                    self.user_id
                ],
            )?;
        }

        Ok(row)
    }

    fn ensure_period_quests(&self, today: NaiveDate) -> AppResult<()> {
        let day_key = today.format("%Y-%m-%d").to_string();
        let week_key = Self::iso_week_key(today);
        let now = Utc::now().to_rfc3339();

        let daily_defs = [
            (
                "daily_pomo",
                "Enfoque del día",
                "Completa 1 sesión de estudio Pomodoro (o mini-sprint).",
                "🍅",
                1,
                50,
                30,
            ),
            (
                "daily_cards_or_task",
                "Avance académico",
                "Repasa 5 tarjetas de memoria o entrega 1 tarea.",
                "📚",
                5,
                45,
                25,
            ),
            (
                "daily_arcade",
                "Descanso en el Arcade",
                "Juega 1 partida en cualquiera de los 5 minijuegos.",
                "🕹️",
                1,
                40,
                25,
            ),
        ];

        let weekly_defs = [
            (
                "weekly_focus_4",
                "Maratón semanal Lofi",
                "Completa 4 sesiones de enfoque durante esta semana.",
                "🎧",
                4,
                140,
                85,
            ),
            (
                "weekly_tasks_3",
                "Semestre al día",
                "Entrega 3 tareas o juega 5 partidas del Arcade esta semana.",
                "🚀",
                3,
                120,
                75,
            ),
        ];

        let conn = self.lock()?;
        for (code, title, desc, icon, target, rxp, rcoins) in daily_defs {
            conn.execute(
                r#"INSERT OR IGNORE INTO daily_quests
                   (id, user_id, period, period_key, code, title, description, icon, target, progress, reward_xp, reward_coins, claimed, created_at)
                   VALUES (?1, ?2, 'daily', ?3, ?4, ?5, ?6, ?7, ?8, 0, ?9, ?10, 0, ?11)"#,
                params![
                    Uuid::new_v4().to_string(),
                    self.user_id,
                    day_key,
                    code,
                    title,
                    desc,
                    icon,
                    target,
                    rxp,
                    rcoins,
                    now
                ],
            )?;
        }

        for (code, title, desc, icon, target, rxp, rcoins) in weekly_defs {
            conn.execute(
                r#"INSERT OR IGNORE INTO daily_quests
                   (id, user_id, period, period_key, code, title, description, icon, target, progress, reward_xp, reward_coins, claimed, created_at)
                   VALUES (?1, ?2, 'weekly', ?3, ?4, ?5, ?6, ?7, ?8, 0, ?9, ?10, 0, ?11)"#,
                params![
                    Uuid::new_v4().to_string(),
                    self.user_id,
                    week_key,
                    code,
                    title,
                    desc,
                    icon,
                    target,
                    rxp,
                    rcoins,
                    now
                ],
            )?;
        }
        Ok(())
    }

    fn bump_quest_progress(&self, today: NaiveDate, codes: &[(&str, i32)]) -> AppResult<()> {
        self.ensure_period_quests(today)?;
        let day_key = today.format("%Y-%m-%d").to_string();
        let week_key = Self::iso_week_key(today);
        let conn = self.lock()?;
        for (code, delta) in codes {
            if *delta <= 0 {
                continue;
            }
            conn.execute(
                r#"UPDATE daily_quests
                   SET progress = MIN(target, progress + ?1)
                   WHERE user_id = ?2 AND code = ?3 AND (period_key = ?4 OR period_key = ?5)"#,
                params![delta, self.user_id, code, day_key, week_key],
            )?;
        }
        Ok(())
    }

    fn touch_streak_and_milestones(
        &self,
        today: NaiveDate,
    ) -> AppResult<(bool, Option<StreakMilestone>, i32)> {
        let mut row = self.load_raw_gam_row(today)?;
        let today_str = today.format("%Y-%m-%d").to_string();
        if row.last_active_date.as_deref() == Some(today_str.as_str()) {
            return Ok((false, None, 0));
        }

        let yesterday_str = (today - Duration::days(1)).format("%Y-%m-%d").to_string();
        let new_streak = if row.last_active_date.as_deref() == Some(yesterday_str.as_str()) {
            row.streak_days + 1
        } else {
            1
        };
        let new_longest = row.longest_streak.max(new_streak);

        let mut milestone_hit: Option<StreakMilestone> = None;
        let mut milestone_coins = 0;
        for (days, title, icon, rcoins) in MILESTONE_DEFS {
            if new_streak == *days {
                milestone_coins = *rcoins;
                milestone_hit = Some(StreakMilestone {
                    days: *days,
                    title: (*title).to_string(),
                    icon: (*icon).to_string(),
                    reward_coins: *rcoins,
                    reached: true,
                });
                break;
            }
        }

        row.streak_days = new_streak;
        row.longest_streak = new_longest;
        let now = Utc::now().to_rfc3339();
        let conn = self.lock()?;
        conn.execute(
            r#"UPDATE user_gamification
               SET streak_days = ?1, longest_streak = ?2, last_active_date = ?3,
                   coins = coins + ?4, updated_at = ?5
               WHERE user_id = ?6"#,
            params![
                new_streak,
                new_longest,
                today_str,
                milestone_coins,
                now,
                self.user_id
            ],
        )?;

        Ok((true, milestone_hit, milestone_coins))
    }

    fn apply_xp_and_coins(
        &self,
        raw_xp: i32,
        raw_coins: i32,
        use_xp_boost: bool,
    ) -> AppResult<(i32, i32, bool, i32, String)> {
        let now = Utc::now().to_rfc3339();
        let conn = self.lock()?;
        let (cur_xp, cur_boost): (i32, i32) = conn.query_row(
            "SELECT xp, xp_boost_remaining FROM user_gamification WHERE user_id = ?1",
            params![self.user_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let (old_level, _, _, _, _) = compute_level_info(cur_xp);

        let (final_xp, next_boost) = if use_xp_boost && cur_boost > 0 && raw_xp > 0 {
            (raw_xp * 2, cur_boost - 1)
        } else {
            (raw_xp, cur_boost)
        };

        let new_xp = (cur_xp + final_xp).max(0);
        let (new_level, _, _, _, new_rank_title) = compute_level_info(new_xp);
        let leveled_up = new_level > old_level;
        let level_up_coins = if leveled_up { 35 } else { 0 };
        let total_coins = raw_coins + level_up_coins;

        conn.execute(
            r#"UPDATE user_gamification
               SET xp = ?1, coins = MAX(0, coins + ?2), xp_boost_remaining = ?3, updated_at = ?4
               WHERE user_id = ?5"#,
            params![new_xp, total_coins, next_boost, now, self.user_id],
        )?;

        Ok((final_xp, total_coins, leveled_up, new_level, new_rank_title))
    }

    fn evaluate_and_unlock_achievements(&self, today: NaiveDate) -> AppResult<(Vec<AchievementItem>, i32)> {
        let row = self.load_raw_gam_row(today)?;
        let (level, _, _, _, _) = compute_level_info(row.xp);

        let (unlocked_map, inv_count, checkins_count, best_combo, best_memory, best_sprint, best_typing, wordle_wins) = {
            let conn = self.lock()?;
            let mut ustmt = conn.prepare(
                "SELECT code, unlocked_at FROM user_achievements WHERE user_id = ?1",
            )?;
            let unlocked: HashMap<String, String> = ustmt
                .query_map(params![self.user_id], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<HashMap<_, _>, _>>()?;

            let inv_count: i32 = conn.query_row(
                "SELECT COUNT(*) FROM user_inventory WHERE user_id = ?1 AND item_id NOT LIKE '%:none'",
                params![self.user_id],
                |r| r.get(0),
            )?;

            let max_checkin_day: i32 = conn.query_row(
                "SELECT COALESCE(MAX(cycle_day), 0) FROM daily_checkins WHERE user_id = ?1",
                params![self.user_id],
                |r| r.get(0),
            )?;

            let best_combo: i32 = conn.query_row(
                "SELECT COALESCE(MAX(max_combo), 0) FROM minigame_scores WHERE user_id = ?1 AND game_id = 'combo_rush'",
                params![self.user_id],
                |r| r.get(0),
            )?;
            let best_memory: i32 = conn.query_row(
                "SELECT COALESCE(MAX(score), 0) FROM minigame_scores WHERE user_id = ?1 AND game_id = 'memory_lofi'",
                params![self.user_id],
                |r| r.get(0),
            )?;
            let best_sprint: i32 = conn.query_row(
                "SELECT COALESCE(MAX(score), 0) FROM minigame_scores WHERE user_id = ?1 AND game_id = 'mental_sprint'",
                params![self.user_id],
                |r| r.get(0),
            )?;
            let best_typing: i32 = conn.query_row(
                "SELECT COALESCE(MAX(accuracy), 0) FROM minigame_scores WHERE user_id = ?1 AND game_id = 'cafe_typing'",
                params![self.user_id],
                |r| r.get(0),
            )?;
            let wordle_wins: i32 = conn.query_row(
                "SELECT COUNT(*) FROM daily_wordle_runs WHERE user_id = ?1 AND won = 1",
                params![self.user_id],
                |r| r.get(0),
            )?;
            (
                unlocked,
                inv_count,
                max_checkin_day,
                best_combo,
                best_memory,
                best_sprint,
                best_typing,
                wordle_wins,
            )
        };

        let squad_claimed = if row.squad_claimed_week.is_some() { 1 } else { 0 };
        let best_streak = row.longest_streak.max(row.streak_days);

        let mut newly_unlocked = Vec::new();
        let mut bonus_coins = 0;
        let now = Utc::now().to_rfc3339();

        let conn = self.lock()?;
        for def in ACHIEVEMENTS {
            if unlocked_map.contains_key(def.code) {
                continue;
            }
            let progress = match def.code {
                "first_focus" | "focus_5" | "focus_20" => row.total_pomodoros,
                "task_1" | "task_10" => row.total_tasks_done,
                "cards_10" | "cards_50" => row.total_flashcards_reviewed,
                "streak_3" | "streak_7" | "streak_14" | "streak_30" => best_streak,
                "arcade_1" | "arcade_10" => row.total_games_played,
                "combo_5" => best_combo,
                "memory_master" => best_memory,
                "sprint_pro" => best_sprint,
                "typing_zen" => best_typing,
                "wordle_win" => wordle_wins,
                "collector_5" => inv_count,
                "checkin_7" => checkins_count,
                "level_5" => level,
                "squad_hero" => squad_claimed,
                _ => 0,
            };
            if progress >= def.target {
                conn.execute(
                    "INSERT OR IGNORE INTO user_achievements (user_id, code, unlocked_at) VALUES (?1, ?2, ?3)",
                    params![self.user_id, def.code, now],
                )?;
                bonus_coins += def.reward_coins;
                newly_unlocked.push(AchievementItem {
                    code: def.code.to_string(),
                    title: def.title.to_string(),
                    description: def.description.to_string(),
                    icon: def.icon.to_string(),
                    rarity: def.rarity.to_string(),
                    target: def.target,
                    progress: def.target,
                    unlocked: true,
                    unlocked_at: Some(now.clone()),
                    reward_coins: def.reward_coins,
                });
            }
        }
        if bonus_coins > 0 {
            conn.execute(
                "UPDATE user_gamification SET coins = coins + ?1, updated_at = ?2 WHERE user_id = ?3",
                params![bonus_coins, now, self.user_id],
            )?;
        }

        Ok((newly_unlocked, bonus_coins))
    }

    /// Lightweight summary used by social cards and friend leaderboards.
    pub fn get_gamification_badge(&self) -> (i32, i32, String, String, String) {
        let today = self.local_today();
        let Ok(row) = self.load_raw_gam_row(today) else {
            return (1, 0, "gato".into(), "none".into(), "none".into());
        };
        let (level, _, _, _, _) = compute_level_info(row.xp);
        (
            level,
            row.streak_days,
            row.equipped_pet,
            row.equipped_frame,
            row.equipped_title,
        )
    }

    pub fn get_gamification_overview(&self) -> AppResult<GamificationOverview> {
        let today = self.local_today();
        let today_str = today.format("%Y-%m-%d").to_string();
        let week_key = Self::iso_week_key(today);
        self.ensure_period_quests(today)?;
        let _ = self.evaluate_and_unlock_achievements(today)?;
        let row = self.load_raw_gam_row(today)?;
        let (level, xp_in_level, xp_for_next_level, progress_pct, rank_title) =
            compute_level_info(row.xp);

        let streak_active_today = row.last_active_date.as_deref() == Some(today_str.as_str());
        let streak_at_risk = !streak_active_today && row.streak_days > 0;
        let equipped_title_label = title_label_for(&row.equipped_title, &rank_title);

        let profile = GamificationProfile {
            xp: row.xp,
            level,
            rank_title: rank_title.clone(),
            xp_in_level,
            xp_for_next_level,
            progress_pct,
            coins: row.coins,
            streak_days: row.streak_days,
            longest_streak: row.longest_streak,
            last_active_date: row.last_active_date.clone(),
            streak_active_today,
            streak_at_risk,
            streak_freezes: row.streak_freezes,
            streak_frozen_dates: row.streak_frozen_dates.clone(),
            arcade_bonus_tokens: row.arcade_bonus_tokens,
            daily_arcade_full_plays: row.daily_arcade_full_plays,
            daily_arcade_cap: DAILY_ARCADE_FULL_CAP,
            xp_boost_remaining: row.xp_boost_remaining,
            equipped_pet: row.equipped_pet.clone(),
            equipped_accessory: row.equipped_accessory.clone(),
            equipped_frame: row.equipped_frame.clone(),
            equipped_title: row.equipped_title.clone(),
            equipped_title_label,
            equipped_scene: row.equipped_scene.clone(),
            total_pomodoros: row.total_pomodoros,
            total_tasks_done: row.total_tasks_done,
            total_flashcards_reviewed: row.total_flashcards_reviewed,
            total_games_played: row.total_games_played,
        };

        let best_streak = row.longest_streak.max(row.streak_days);
        let streak_milestones: Vec<StreakMilestone> = MILESTONE_DEFS
            .iter()
            .map(|(days, title, icon, rcoins)| StreakMilestone {
                days: *days,
                title: (*title).to_string(),
                icon: (*icon).to_string(),
                reward_coins: *rcoins,
                reached: best_streak >= *days,
            })
            .collect();

        let (quests, owned_map, unlocked_map, minigame_bests, checkin, wordle_today, stats_tuple) = {
            let conn = self.lock()?;

            // Quests for today & this week
            let mut qstmt = conn.prepare(
                r#"SELECT id, period, period_key, code, title, description, icon, target, progress, reward_xp, reward_coins, claimed
                   FROM daily_quests
                   WHERE user_id = ?1 AND ((period = 'daily' AND period_key = ?2) OR (period = 'weekly' AND period_key = ?3))
                   ORDER BY period ASC, created_at ASC"#,
            )?;
            let quests: Vec<QuestItem> = qstmt
                .query_map(params![self.user_id, today_str, week_key], |r| {
                    let target: i32 = r.get(7)?;
                    let progress: i32 = r.get(8)?;
                    Ok(QuestItem {
                        id: r.get(0)?,
                        period: r.get(1)?,
                        period_key: r.get(2)?,
                        code: r.get(3)?,
                        title: r.get(4)?,
                        description: r.get(5)?,
                        icon: r.get(6)?,
                        target,
                        progress,
                        reward_xp: r.get(9)?,
                        reward_coins: r.get(10)?,
                        completed: progress >= target,
                        claimed: r.get::<_, i32>(11)? != 0,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;

            // Owned inventory
            let mut istmt = conn.prepare(
                "SELECT item_id, quantity FROM user_inventory WHERE user_id = ?1",
            )?;
            let owned_map: HashMap<String, i32> = istmt
                .query_map(params![self.user_id], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<HashMap<_, _>, _>>()?;

            // Unlocked achievements
            let mut astmt = conn.prepare(
                "SELECT code, unlocked_at FROM user_achievements WHERE user_id = ?1",
            )?;
            let unlocked_map: HashMap<String, String> = astmt
                .query_map(params![self.user_id], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<HashMap<_, _>, _>>()?;

            // Minigame best scores
            let mut mstmt = conn.prepare(
                r#"SELECT game_id, MAX(score), MAX(max_combo), MAX(accuracy), COUNT(*),
                          SUM(CASE WHEN won != 0 THEN 1 ELSE 0 END), MAX(played_at)
                   FROM minigame_scores
                   WHERE user_id = ?1
                   GROUP BY game_id"#,
            )?;
            let minigame_bests: Vec<MinigameBestScore> = mstmt
                .query_map(params![self.user_id], |r| {
                    Ok(MinigameBestScore {
                        game_id: r.get(0)?,
                        best_score: r.get(1)?,
                        best_combo: r.get(2)?,
                        best_accuracy: r.get(3)?,
                        plays_count: r.get(4)?,
                        wins_count: r.get(5)?,
                        last_played_at: r.get(6)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;

            // Daily check-in state (7-day progressive cycle)
            let total_checkins: i32 = conn.query_row(
                "SELECT COUNT(*) FROM daily_checkins WHERE user_id = ?1",
                params![self.user_id],
                |r| r.get(0),
            )?;
            let last_checkin: Option<(String, i32)> = conn
                .query_row(
                    r#"SELECT checkin_date, cycle_day FROM daily_checkins
                       WHERE user_id = ?1 ORDER BY checkin_date DESC LIMIT 1"#,
                    params![self.user_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;

            let (claimed_today, cycle_day) = match last_checkin {
                Some((d, cday)) if d == today_str => (true, cday),
                Some((_, cday)) => (false, if cday >= 7 { 1 } else { cday + 1 }),
                None => (false, 1),
            };

            let days: Vec<CheckinDayReward> = (1..=7)
                .map(|day| {
                    let (coins, xp, bonus_freeze, label) = checkin_reward_for_day(day);
                    let claimed = if claimed_today {
                        day <= cycle_day
                    } else {
                        day < cycle_day
                    };
                    CheckinDayReward {
                        day,
                        label: label.to_string(),
                        coins,
                        xp,
                        bonus_freeze,
                        is_golden: day == 7,
                        claimed,
                        is_today_target: !claimed_today && day == cycle_day,
                    }
                })
                .collect();

            let checkin = DailyCheckinState {
                cycle_day,
                claimed_today,
                total_checkins,
                days,
            };

            // Today's Wordle run
            let wordle_today = conn
                .query_row(
                    r#"SELECT completed, won, attempts, guesses_json
                       FROM daily_wordle_runs WHERE user_id = ?1 AND wordle_date = ?2"#,
                    params![self.user_id, today_str],
                    |r| {
                        let gjson: String = r.get(3)?;
                        let guesses: Vec<String> = serde_json::from_str(&gjson).unwrap_or_default();
                        Ok(DailyWordleState {
                            date: today_str.clone(),
                            completed: r.get::<_, i32>(0)? != 0,
                            won: r.get::<_, i32>(1)? != 0,
                            attempts: r.get(2)?,
                            guesses,
                        })
                    },
                )
                .optional()?
                .unwrap_or(DailyWordleState {
                    date: today_str.clone(),
                    completed: false,
                    won: false,
                    attempts: 0,
                    guesses: Vec::new(),
                });

            let inv_count: i32 = conn.query_row(
                "SELECT COUNT(*) FROM user_inventory WHERE user_id = ?1 AND item_id NOT LIKE '%:none'",
                params![self.user_id],
                |r| r.get(0),
            )?;
            let max_checkin_day: i32 = conn.query_row(
                "SELECT COALESCE(MAX(cycle_day), 0) FROM daily_checkins WHERE user_id = ?1",
                params![self.user_id],
                |r| r.get(0),
            )?;
            let wordle_wins: i32 = conn.query_row(
                "SELECT COUNT(*) FROM daily_wordle_runs WHERE user_id = ?1 AND won = 1",
                params![self.user_id],
                |r| r.get(0),
            )?;

            (
                quests,
                owned_map,
                unlocked_map,
                minigame_bests,
                checkin,
                wordle_today,
                (inv_count, max_checkin_day, wordle_wins),
            )
        };

        // Build Shop with owned/equipped flags
        let shop: Vec<ShopCatalogItem> = SHOP_CATALOG
            .iter()
            .map(|c| {
                let key = format!("{}:{}", c.category, c.id);
                let qty = if c.id == "consumable_freeze" {
                    row.streak_freezes
                } else if c.id == "consumable_xp_boost" {
                    row.xp_boost_remaining
                } else {
                    *owned_map.get(&key).unwrap_or(&0)
                };
                let owned = !c.stackable && (c.starter || qty > 0);
                let equipped = match c.category {
                    "pet" => row.equipped_pet == c.id,
                    "accessory" => row.equipped_accessory == c.id,
                    "frame" => row.equipped_frame == c.id,
                    "title" => row.equipped_title == c.id,
                    "scene" => row.equipped_scene == c.id,
                    _ => false,
                };
                ShopCatalogItem {
                    id: c.id.to_string(),
                    category: c.category.to_string(),
                    name: c.name.to_string(),
                    description: c.description.to_string(),
                    price_coins: c.price,
                    icon: c.icon.to_string(),
                    preview_meta: c.preview_meta.to_string(),
                    owned,
                    equipped,
                    stackable: c.stackable,
                    quantity: qty,
                }
            })
            .collect();

        // Build Achievements list with live progress
        let best_by_game: HashMap<&str, &MinigameBestScore> = minigame_bests
            .iter()
            .map(|m| (m.game_id.as_str(), m))
            .collect();
        let (inv_count, max_checkin_day, wordle_wins) = stats_tuple;
        let squad_claimed_int = if row.squad_claimed_week.is_some() { 1 } else { 0 };

        let achievements: Vec<AchievementItem> = ACHIEVEMENTS
            .iter()
            .map(|def| {
                let unlocked_at = unlocked_map.get(def.code).cloned();
                let unlocked = unlocked_at.is_some();
                let raw_prog = match def.code {
                    "first_focus" | "focus_5" | "focus_20" => row.total_pomodoros,
                    "task_1" | "task_10" => row.total_tasks_done,
                    "cards_10" | "cards_50" => row.total_flashcards_reviewed,
                    "streak_3" | "streak_7" | "streak_14" | "streak_30" => best_streak,
                    "arcade_1" | "arcade_10" => row.total_games_played,
                    "combo_5" => best_by_game.get("combo_rush").map(|m| m.best_combo).unwrap_or(0),
                    "memory_master" => best_by_game.get("memory_lofi").map(|m| m.best_score).unwrap_or(0),
                    "sprint_pro" => best_by_game.get("mental_sprint").map(|m| m.best_score).unwrap_or(0),
                    "typing_zen" => best_by_game.get("cafe_typing").map(|m| m.best_accuracy).unwrap_or(0),
                    "wordle_win" => wordle_wins,
                    "collector_5" => inv_count,
                    "checkin_7" => max_checkin_day,
                    "level_5" => level,
                    "squad_hero" => squad_claimed_int,
                    _ => 0,
                };
                AchievementItem {
                    code: def.code.to_string(),
                    title: def.title.to_string(),
                    description: def.description.to_string(),
                    icon: def.icon.to_string(),
                    rarity: def.rarity.to_string(),
                    target: def.target,
                    progress: if unlocked { def.target } else { raw_prog.min(def.target) },
                    unlocked,
                    unlocked_at,
                    reward_coins: def.reward_coins,
                }
            })
            .collect();

        // Cooperative weekly squad challenge
        let squad_challenge = self.compute_squad_challenge(&week_key, row.squad_claimed_week.as_deref())?;

        Ok(GamificationOverview {
            local_date: today_str,
            profile,
            streak_milestones,
            quests,
            achievements,
            shop,
            checkin,
            minigame_bests,
            wordle_today,
            squad_challenge,
        })
    }

    fn compute_squad_challenge(
        &self,
        week_key: &str,
        claimed_week: Option<&str>,
    ) -> AppResult<SquadChallengeState> {
        let week_ago = (Utc::now() - Duration::days(7)).to_rfc3339();
        let sessions_mins: i32 = self
            .list_study_sessions()
            .unwrap_or_default()
            .into_iter()
            .filter(|s| s.completed_at >= week_ago)
            .map(|s| s.duration_minutes.max(0))
            .sum();
        let my_mins = self
            .get_academic_analytics()
            .map(|a| a.weekly_study_minutes)
            .unwrap_or(0)
            .max(sessions_mins);
        let friends = self.list_friends().unwrap_or_default();
        let friend_mins: i32 = friends.iter().map(|f| f.weekly_study_minutes.max(0)).sum();
        let total = my_mins + friend_mins;
        let pct = ((total as f64 / SQUAD_WEEKLY_TARGET_MINS as f64) * 100.0)
            .round()
            .clamp(0.0, 100.0) as i32;
        Ok(SquadChallengeState {
            week_key: week_key.to_string(),
            title: "Reto del Parche: 4 horas de enfoque en equipo".to_string(),
            description: "Suman tus minutos de estudio y los de tus amigos esta semana. Al llegar a 4 horas, todos pueden abrir el Cofre del Parche.".to_string(),
            target_minutes: SQUAD_WEEKLY_TARGET_MINS,
            current_minutes: total,
            progress_pct: pct,
            participants_count: 1 + friends.len(),
            reward_coins: 120,
            reward_xp: 150,
            completed: total >= SQUAD_WEEKLY_TARGET_MINS,
            claimed: claimed_week == Some(week_key),
        })
    }

    /// Automatic academic reward hook called when Pomodoro, Task, Flashcard, Roulette Sprint, or Room Study completes.
    pub fn record_academic_activity(
        &self,
        req: RecordActivityRequest,
    ) -> AppResult<RewardEventResult> {
        let today = self.local_today();
        self.ensure_gamification_initialized()?;
        self.ensure_period_quests(today)?;

        let double_mult = if req.double_reward.unwrap_or(false) { 2 } else { 1 };
        let action = req.action.trim().to_lowercase();

        let (base_xp, base_coins, add_bonus_token, counter_col, quest_bumps, label) = match action.as_str() {
            "pomodoro" => {
                let mins = req.minutes.unwrap_or(25).clamp(5, 180);
                let xp = ((mins as f64 * 1.8).round() as i32).max(20) * double_mult;
                let coins = ((mins / 2).max(12)) * double_mult;
                (
                    xp,
                    coins,
                    1,
                    Some("total_pomodoros"),
                    vec![("daily_pomo", 1), ("weekly_focus_4", 1)],
                    format!("Sesión de {mins} min completada"),
                )
            }
            "sprint_roulette" => {
                let mins = req.minutes.unwrap_or(10).clamp(5, 60);
                let xp = 45 * double_mult;
                let coins = 30 * double_mult;
                (
                    xp,
                    coins,
                    1,
                    Some("total_pomodoros"),
                    vec![("daily_pomo", 1), ("weekly_focus_4", 1)],
                    format!("Mini-Sprint de {mins} min completado (Doble recompensa)"),
                )
            }
            "task" => (
                35 * double_mult,
                22 * double_mult,
                1,
                Some("total_tasks_done"),
                vec![("daily_cards_or_task", 5), ("weekly_tasks_3", 1)],
                "Tarea entregada".to_string(),
            ),
            "flashcard" => (
                8 * double_mult,
                4 * double_mult,
                0,
                Some("total_flashcards_reviewed"),
                vec![("daily_cards_or_task", 1)],
                "Tarjeta repasada".to_string(),
            ),
            "room_study" => (
                30 * double_mult,
                20 * double_mult,
                1,
                Some("total_pomodoros"),
                vec![("daily_pomo", 1), ("weekly_focus_4", 1)],
                "Meta lograda en Sala de Estudio".to_string(),
            ),
            _ => {
                return Err(AppError::BadRequest(format!(
                    "Actividad no reconocida: {}",
                    req.action
                )));
            }
        };

        if let Some(col) = counter_col {
            let now = Utc::now().to_rfc3339();
            let conn = self.lock()?;
            let sql = format!(
                "UPDATE user_gamification SET {col} = {col} + 1, arcade_bonus_tokens = MIN(10, arcade_bonus_tokens + ?1), updated_at = ?2 WHERE user_id = ?3"
            );
            conn.execute(&sql, params![add_bonus_token, now, self.user_id])?;
        }

        self.bump_quest_progress(today, &quest_bumps)?;
        let (streak_extended, milestone_hit, milestone_coins) = self.touch_streak_and_milestones(today)?;
        let (final_xp, awarded_coins, leveled_up, new_level, new_rank_title) =
            self.apply_xp_and_coins(base_xp, base_coins, action != "flashcard")?;
        let (unlocked_achievements, ach_coins) = self.evaluate_and_unlock_achievements(today)?;
        let overview = self.get_gamification_overview()?;

        Ok(RewardEventResult {
            delta_xp: final_xp,
            delta_coins: awarded_coins + milestone_coins + ach_coins,
            bonus_applied: double_mult > 1,
            capped_arcade_reward: false,
            leveled_up,
            new_level,
            new_rank_title,
            streak_extended,
            streak_milestone_hit: milestone_hit,
            unlocked_achievements,
            message: label,
            overview,
        })
    }

    pub fn claim_daily_checkin(&self) -> AppResult<RewardEventResult> {
        let today = self.local_today();
        let today_str = today.format("%Y-%m-%d").to_string();
        self.ensure_gamification_initialized()?;

        let (already, next_day) = {
            let conn = self.lock()?;
            let last: Option<(String, i32)> = conn
                .query_row(
                    "SELECT checkin_date, cycle_day FROM daily_checkins WHERE user_id = ?1 ORDER BY checkin_date DESC LIMIT 1",
                    params![self.user_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            match last {
                Some((d, c)) if d == today_str => (true, c),
                Some((_, c)) => (false, if c >= 7 { 1 } else { c + 1 }),
                None => (false, 1),
            }
        };

        if already {
            return Err(AppError::Conflict("Ya abriste tu Cofre Diario de hoy. ¡Vuelve mañana!".into()));
        }

        let (coins, xp, bonus_freeze, label) = checkin_reward_for_day(next_day);
        let now = Utc::now().to_rfc3339();
        {
            let conn = self.lock()?;
            conn.execute(
                r#"INSERT INTO daily_checkins (user_id, checkin_date, cycle_day, coins_awarded, xp_awarded, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6)"#,
                params![self.user_id, today_str, next_day, coins, xp, now],
            )?;
            if bonus_freeze {
                conn.execute(
                    "UPDATE user_gamification SET streak_freezes = MIN(5, streak_freezes + 1), updated_at = ?1 WHERE user_id = ?2",
                    params![now, self.user_id],
                )?;
            }
        }

        let (final_xp, awarded_coins, leveled_up, new_level, new_rank_title) =
            self.apply_xp_and_coins(xp, coins, false)?;
        let (unlocked_achievements, ach_coins) = self.evaluate_and_unlock_achievements(today)?;
        let overview = self.get_gamification_overview()?;

        Ok(RewardEventResult {
            delta_xp: final_xp,
            delta_coins: awarded_coins + ach_coins,
            bonus_applied: bonus_freeze,
            capped_arcade_reward: false,
            leveled_up,
            new_level,
            new_rank_title,
            streak_extended: false,
            streak_milestone_hit: None,
            unlocked_achievements,
            message: if bonus_freeze {
                "¡Cofre Dorado del Día 7 abierto! +1 Escudo de Racha ❄️".into()
            } else {
                format!("Cofre Diario ({label}) reclamado")
            },
            overview,
        })
    }

    pub fn claim_quest(&self, quest_id: &str) -> AppResult<RewardEventResult> {
        let today = self.local_today();
        self.ensure_gamification_initialized()?;
        let (title, target, progress, reward_xp, reward_coins, claimed): (String, i32, i32, i32, i32, bool) = {
            let conn = self.lock()?;
            conn.query_row(
                r#"SELECT title, target, progress, reward_xp, reward_coins, claimed
                   FROM daily_quests WHERE id = ?1 AND user_id = ?2"#,
                params![quest_id, self.user_id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get::<_, i32>(5)? != 0,
                    ))
                },
            )
            .optional()?
            .ok_or_else(|| AppError::NotFound("Misión no encontrada".into()))?
        };

        if claimed {
            return Err(AppError::Conflict("Esta misión ya fue reclamada".into()));
        }
        if progress < target {
            return Err(AppError::BadRequest("Aún falta completar esta misión".into()));
        }

        {
            let conn = self.lock()?;
            conn.execute(
                "UPDATE daily_quests SET claimed = 1 WHERE id = ?1 AND user_id = ?2",
                params![quest_id, self.user_id],
            )?;
        }

        let (final_xp, awarded_coins, leveled_up, new_level, new_rank_title) =
            self.apply_xp_and_coins(reward_xp, reward_coins, false)?;
        let (unlocked_achievements, ach_coins) = self.evaluate_and_unlock_achievements(today)?;
        let overview = self.get_gamification_overview()?;

        Ok(RewardEventResult {
            delta_xp: final_xp,
            delta_coins: awarded_coins + ach_coins,
            bonus_applied: false,
            capped_arcade_reward: false,
            leveled_up,
            new_level,
            new_rank_title,
            streak_extended: false,
            streak_milestone_hit: None,
            unlocked_achievements,
            message: format!("Misión completada: {title}"),
            overview,
        })
    }

    pub fn buy_shop_item(&self, req: BuyShopItemRequest) -> AppResult<GamificationOverview> {
        let today = self.local_today();
        let row = self.load_raw_gam_row(today)?;
        let item = SHOP_CATALOG
            .iter()
            .find(|c| c.id == req.item_id)
            .ok_or_else(|| AppError::NotFound("Artículo no encontrado en la tienda".into()))?;

        if row.coins < item.price {
            return Err(AppError::BadRequest(format!(
                "Te faltan {} granos de café para desbloquear {}",
                item.price - row.coins,
                item.name
            )));
        }

        let now = Utc::now().to_rfc3339();
        let inv_key = format!("{}:{}", item.category, item.id);

        if item.category == "consumable" {
            let conn = self.lock()?;
            if item.id == "consumable_freeze" {
                if row.streak_freezes >= 5 {
                    return Err(AppError::BadRequest("Ya tienes el máximo de 5 Escudos de Racha".into()));
                }
                conn.execute(
                    "UPDATE user_gamification SET coins = coins - ?1, streak_freezes = streak_freezes + 1, updated_at = ?2 WHERE user_id = ?3",
                    params![item.price, now, self.user_id],
                )?;
            } else if item.id == "consumable_xp_boost" {
                conn.execute(
                    "UPDATE user_gamification SET coins = coins - ?1, xp_boost_remaining = xp_boost_remaining + 3, updated_at = ?2 WHERE user_id = ?3",
                    params![item.price, now, self.user_id],
                )?;
            }
        } else {
            let conn = self.lock()?;
            let owned: i64 = conn.query_row(
                "SELECT COUNT(*) FROM user_inventory WHERE user_id = ?1 AND item_id = ?2",
                params![self.user_id, inv_key],
                |r| r.get(0),
            )?;
            if owned > 0 || item.starter {
                return Err(AppError::Conflict("Ya tienes este artículo en tu colección".into()));
            }
            conn.execute(
                "UPDATE user_gamification SET coins = coins - ?1, updated_at = ?2 WHERE user_id = ?3",
                params![item.price, now, self.user_id],
            )?;
            conn.execute(
                "INSERT INTO user_inventory (user_id, item_id, category, quantity, acquired_at) VALUES (?1, ?2, ?3, 1, ?4)",
                params![self.user_id, inv_key, item.category, now],
            )?;

            // Auto-equip newly purchased cosmetic for instant joy!
            let col = match item.category {
                "pet" => Some("equipped_pet"),
                "accessory" => Some("equipped_accessory"),
                "frame" => Some("equipped_frame"),
                "title" => Some("equipped_title"),
                "scene" => Some("equipped_scene"),
                _ => None,
            };
            if let Some(c) = col {
                let sql = format!("UPDATE user_gamification SET {c} = ?1, updated_at = ?2 WHERE user_id = ?3");
                conn.execute(&sql, params![item.id, now, self.user_id])?;
            }
        }

        let _ = self.evaluate_and_unlock_achievements(today)?;
        self.get_gamification_overview()
    }

    pub fn equip_item(&self, req: EquipItemRequest) -> AppResult<GamificationOverview> {
        self.ensure_gamification_initialized()?;
        let item = SHOP_CATALOG
            .iter()
            .find(|c| c.category == req.category && c.id == req.item_id)
            .ok_or_else(|| AppError::NotFound("Artículo inválido para equipar".into()))?;

        let inv_key = format!("{}:{}", item.category, item.id);
        let now = Utc::now().to_rfc3339();
        let conn = self.lock()?;
        if !item.starter {
            let owned: i64 = conn.query_row(
                "SELECT COUNT(*) FROM user_inventory WHERE user_id = ?1 AND item_id = ?2",
                params![self.user_id, inv_key],
                |r| r.get(0),
            )?;
            if owned == 0 {
                return Err(AppError::BadRequest("Primero desbloquea este artículo en la Tienda Lofi".into()));
            }
        }

        let col = match req.category.as_str() {
            "pet" => "equipped_pet",
            "accessory" => "equipped_accessory",
            "frame" => "equipped_frame",
            "title" => "equipped_title",
            "scene" => "equipped_scene",
            _ => return Err(AppError::BadRequest("Categoría no equipable".into())),
        };
        let sql = format!("UPDATE user_gamification SET {col} = ?1, updated_at = ?2 WHERE user_id = ?3");
        conn.execute(&sql, params![item.id, now, self.user_id])?;
        drop(conn);

        self.get_gamification_overview()
    }

    pub fn activate_streak_freeze_or_buy(&self) -> AppResult<GamificationOverview> {
        self.buy_shop_item(BuyShopItemRequest {
            item_id: "consumable_freeze".to_string(),
        })
    }

    pub fn finish_minigame(&self, req: FinishMinigameRequest) -> AppResult<RewardEventResult> {
        let valid_games = [
            "combo_rush",
            "memory_lofi",
            "mental_sprint",
            "cafe_typing",
            "campus_wordle",
        ];
        if !valid_games.contains(&req.game_id.as_str()) {
            return Err(AppError::BadRequest(format!(
                "Minijuego desconocido: {}",
                req.game_id
            )));
        }

        let today = self.local_today();
        let today_str = today.format("%Y-%m-%d").to_string();
        let row = self.load_raw_gam_row(today)?;
        self.ensure_period_quests(today)?;

        let score = req.score.max(0);
        let accuracy = req.accuracy.unwrap_or(0).clamp(0, 100);
        let max_combo = req.max_combo.unwrap_or(0).max(0);
        let moves = req.moves.unwrap_or(0).max(0);
        let won = req.won.unwrap_or(true);
        let duration_secs = req.duration_secs.unwrap_or(0).max(0);
        let now = Utc::now().to_rfc3339();

        // Determine reward with healthy daily full-reward cap + optional Arcade Bonus x2 Token
        let under_cap = row.daily_arcade_full_plays < DAILY_ARCADE_FULL_CAP;
        let use_token = req.use_bonus_token.unwrap_or(false) && row.arcade_bonus_tokens > 0;

        let (mut xp, mut coins) = match req.game_id.as_str() {
            "combo_rush" => (
                (18 + (score / 12).min(45)).min(65),
                (10 + (score / 18).min(30)).min(42),
            ),
            "memory_lofi" => (
                if won { (25 + (score / 15).min(35)).min(60) } else { 14 },
                if won { (15 + (score / 20).min(25)).min(40) } else { 8 },
            ),
            "mental_sprint" => (
                (16 + (score / 10).min(44)).min(60),
                (10 + (score / 14).min(28)).min(38),
            ),
            "cafe_typing" => (
                (16 + (accuracy / 4)).min(45),
                (10 + (accuracy / 6)).min(28),
            ),
            "campus_wordle" => (
                if won { 55 } else { 20 },
                if won { 35 } else { 12 },
            ),
            _ => (15, 10),
        };

        if !under_cap {
            // Healthy break balance: still fun, chill reduced reward after 6 full plays/day
            xp = (xp / 4).max(5);
            coins = (coins / 4).max(3);
        }
        if use_token {
            xp *= 2;
            coins *= 2;
        }

        {
            let conn = self.lock()?;
            conn.execute(
                r#"INSERT INTO minigame_scores
                   (id, user_id, game_id, score, accuracy, max_combo, moves, won, duration_secs, played_at)
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"#,
                params![
                    Uuid::new_v4().to_string(),
                    self.user_id,
                    req.game_id,
                    score,
                    accuracy,
                    max_combo,
                    moves,
                    if won { 1 } else { 0 },
                    duration_secs,
                    now
                ],
            )?;

            if req.game_id == "campus_wordle" {
                let guesses = req.wordle_guesses.clone().unwrap_or_default();
                let gjson = serde_json::to_string(&guesses).unwrap_or_else(|_| "[]".into());
                conn.execute(
                    r#"INSERT INTO daily_wordle_runs (user_id, wordle_date, completed, won, attempts, guesses_json, updated_at)
                       VALUES (?1, ?2, 1, ?3, ?4, ?5, ?6)
                       ON CONFLICT(user_id, wordle_date) DO UPDATE SET
                         completed = 1, won = excluded.won, attempts = excluded.attempts,
                         guesses_json = excluded.guesses_json, updated_at = excluded.updated_at"#,
                    params![
                        self.user_id,
                        today_str,
                        if won { 1 } else { 0 },
                        guesses.len() as i32,
                        gjson,
                        now
                    ],
                )?;
            }

            let next_tokens = if use_token {
                (row.arcade_bonus_tokens - 1).max(0)
            } else {
                row.arcade_bonus_tokens
            };
            conn.execute(
                r#"UPDATE user_gamification
                   SET total_games_played = total_games_played + 1,
                       daily_arcade_date = ?1,
                       daily_arcade_full_plays = daily_arcade_full_plays + 1,
                       arcade_bonus_tokens = ?2,
                       updated_at = ?3
                   WHERE user_id = ?4"#,
                params![today_str, next_tokens, now, self.user_id],
            )?;
        }

        // Daily Wordle and minigames keep the streak alive and progress quests!
        self.bump_quest_progress(today, &[("daily_arcade", 1), ("weekly_tasks_3", 1)])?;
        let (streak_extended, milestone_hit, milestone_coins) =
            if req.game_id == "campus_wordle" || score >= 40 || won {
                self.touch_streak_and_milestones(today)?
            } else {
                (false, None, 0)
            };

        let (final_xp, awarded_coins, leveled_up, new_level, new_rank_title) =
            self.apply_xp_and_coins(xp, coins, false)?;
        let (unlocked_achievements, ach_coins) = self.evaluate_and_unlock_achievements(today)?;
        let overview = self.get_gamification_overview()?;

        Ok(RewardEventResult {
            delta_xp: final_xp,
            delta_coins: awarded_coins + milestone_coins + ach_coins,
            bonus_applied: use_token,
            capped_arcade_reward: !under_cap,
            leveled_up,
            new_level,
            new_rank_title,
            streak_extended,
            streak_milestone_hit: milestone_hit,
            unlocked_achievements,
            message: if !under_cap {
                "¡Partida registrada! Ya completaste tus recompensas plenas de hoy — toca un Pomodoro para recargar fichas x2.".into()
            } else if use_token {
                "¡Ficha Bonus x2 activada! Doble XP y monedas ganadas.".into()
            } else {
                "¡Gran partida en el Arcade Estudiantil!".into()
            },
            overview,
        })
    }

    pub fn claim_squad_challenge(&self) -> AppResult<RewardEventResult> {
        let today = self.local_today();
        let week_key = Self::iso_week_key(today);
        let row = self.load_raw_gam_row(today)?;
        let squad = self.compute_squad_challenge(&week_key, row.squad_claimed_week.as_deref())?;

        if squad.claimed {
            return Err(AppError::Conflict("Ya abriste el Cofre del Parche esta semana".into()));
        }
        if !squad.completed {
            return Err(AppError::BadRequest(format!(
                "Aún faltan {} minutos de estudio en equipo para abrir el cofre",
                (squad.target_minutes - squad.current_minutes).max(0)
            )));
        }

        let now = Utc::now().to_rfc3339();
        {
            let conn = self.lock()?;
            conn.execute(
                "UPDATE user_gamification SET squad_claimed_week = ?1, updated_at = ?2 WHERE user_id = ?3",
                params![week_key, now, self.user_id],
            )?;
        }

        let (final_xp, awarded_coins, leveled_up, new_level, new_rank_title) =
            self.apply_xp_and_coins(squad.reward_xp, squad.reward_coins, false)?;
        let (unlocked_achievements, ach_coins) = self.evaluate_and_unlock_achievements(today)?;
        let overview = self.get_gamification_overview()?;

        Ok(RewardEventResult {
            delta_xp: final_xp,
            delta_coins: awarded_coins + ach_coins,
            bonus_applied: true,
            capped_arcade_reward: false,
            leveled_up,
            new_level,
            new_rank_title,
            streak_extended: false,
            streak_milestone_hit: None,
            unlocked_achievements,
            message: "¡Cofre Cooperativo del Parche abierto! Gran trabajo en equipo.".into(),
            overview,
        })
    }

    pub fn get_weekly_wrapped(&self) -> AppResult<WeeklyWrappedSummary> {
        let today = self.local_today();
        let ov = self.get_gamification_overview()?;
        let prof = self.get_profile()?;
        let sem = self.get_active_semester()?;
        let analytics = self.get_academic_analytics()?;
        let sessions = self.list_study_sessions()?;

        let week_ago = (Utc::now() - Duration::days(7)).to_rfc3339();
        let mut by_course: HashMap<String, i32> = HashMap::new();
        let mut recent_mins = 0;
        for s in &sessions {
            if s.completed_at >= week_ago {
                recent_mins += s.duration_minutes.max(0);
                let name = if s.course_name.trim().is_empty() {
                    "Estudio general".to_string()
                } else {
                    s.course_name.clone()
                };
                *by_course.entry(name).or_insert(0) += s.duration_minutes.max(0);
            }
        }
        let weekly_study_minutes = analytics.weekly_study_minutes.max(recent_mins);
        let (top_course_name, top_course_minutes) = by_course
            .into_iter()
            .max_by_key(|(_, m)| *m)
            .unwrap_or_else(|| ("Tu semestre en marcha".into(), weekly_study_minutes));

        let (vibe_badge, tagline) = if ov.profile.streak_days >= 7 {
            (
                "🔥 Modo Imparable".to_string(),
                "Tu constancia esta semana merece café infinito y nota perfecta.".to_string(),
            )
        } else if weekly_study_minutes >= 180 {
            (
                "🎧 Alma Lofi Pro".to_string(),
                "Entre beats cálidos y foco profundo, dominaste tu semana sin drama.".to_string(),
            )
        } else if ov.profile.total_games_played >= 3 {
            (
                "🕹️ Genio del Descanso".to_string(),
                "Sabes equilibrar estudio, café y minijuegos como todo un pro.".to_string(),
            )
        } else {
            (
                "☕ Arranque con Estilo".to_string(),
                "Cada minuto enfocado construye un semestre más tranquilo.".to_string(),
            )
        };

        let week_start = today - Duration::days(6);
        let week_label = format!(
            "{} – {}",
            week_start.format("%d/%m"),
            today.format("%d/%m/%Y")
        );

        let mut seen = HashSet::new();
        let student_name = if seen.insert(prof.name.clone()) && !prof.name.trim().is_empty() {
            prof.name
        } else {
            "Estudiante Ateneo".into()
        };

        Ok(WeeklyWrappedSummary {
            student_name,
            semester_name: sem.name,
            week_label,
            weekly_study_minutes,
            streak_days: ov.profile.streak_days.max(analytics.current_streak_days),
            longest_streak: ov.profile.longest_streak.max(analytics.longest_streak_days),
            level: ov.profile.level,
            rank_title: ov.profile.equipped_title_label,
            coins: ov.profile.coins,
            top_course_name,
            top_course_minutes,
            tasks_done_total: ov.profile.total_tasks_done,
            games_played_total: ov.profile.total_games_played,
            equipped_pet: ov.profile.equipped_pet,
            equipped_accessory: ov.profile.equipped_accessory,
            equipped_frame: ov.profile.equipped_frame,
            tagline,
            vibe_badge,
        })
    }
}
