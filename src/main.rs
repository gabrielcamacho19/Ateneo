use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use ateneo::{create_app, db::Database, notifications::spawn_notification_scheduler};
use tracing::info;
use tracing_subscriber::EnvFilter;

struct CliOptions {
    port: u16,
    port_explicit: bool,
    host: String,
    data_dir: PathBuf,
    static_dir: PathBuf,
    auto_open: bool,
}

fn parse_cli() -> CliOptions {
    let mut port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);
    let mut port_explicit = std::env::var("PORT").is_ok();

    let is_cloud = std::env::var("K_SERVICE").is_ok();
    let mut host = if is_cloud
        || std::env::var("ATENEO_BIND_ALL")
            .map(|v| v == "1")
            .unwrap_or(false)
    {
        "0.0.0.0".to_string()
    } else {
        "127.0.0.1".to_string()
    };

    let default_data_dir = std::env::var("ATENEO_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            dirs::data_local_dir()
                .map(|d| d.join("Ateneo"))
                .unwrap_or_else(|| PathBuf::from("./data"))
        });
    let mut data_dir = default_data_dir;

    let static_dir = std::env::var("ATENEO_STATIC_DIR")
        .map(PathBuf::from)
        .unwrap_or_default();

    let mut auto_open = !is_cloud
        && std::env::var("ATENEO_NO_OPEN")
            .map(|v| v != "1")
            .unwrap_or(true);

    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => {
                println!(
                    "Ateneo {} — Sistema Académico Personal\n\n\
                     USO:\n  ateneo [OPCIONES]\n\n\
                     OPCIONES:\n\
                       -p, --port <PUERTO>     Puerto HTTP (por defecto 8080, busca libre si está ocupado)\n\
                       --host <DIRECCIÓN>      Dirección de escucha (por defecto 127.0.0.1; usa 0.0.0.0 para red local)\n\
                       --data-dir <RUTA>       Carpeta para la base de datos SQLite y audios\n\
                       --no-open               No abrir el navegador automáticamente al iniciar\n\
                       -v, --version           Mostrar versión\n\
                       -h, --help              Mostrar esta ayuda",
                    env!("CARGO_PKG_VERSION")
                );
                std::process::exit(0);
            }
            "--version" | "-v" => {
                println!("ateneo {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            "--no-open" => {
                auto_open = false;
            }
            "--port" | "-p" if i + 1 < args.len() => {
                if let Ok(p) = args[i + 1].parse::<u16>() {
                    port = p;
                    port_explicit = true;
                }
                i += 1;
            }
            "--host" if i + 1 < args.len() => {
                host = args[i + 1].clone();
                i += 1;
            }
            "--data-dir" if i + 1 < args.len() => {
                data_dir = PathBuf::from(&args[i + 1]);
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }

    CliOptions {
        port,
        port_explicit,
        host,
        data_dir,
        static_dir,
        auto_open,
    }
}

async fn bind_with_fallback(
    host: &str,
    preferred_port: u16,
    strict: bool,
) -> Result<(tokio::net::TcpListener, u16), std::io::Error> {
    let end_port = if strict {
        preferred_port
    } else {
        preferred_port.saturating_add(20)
    };
    let mut last_err = None;
    for p in preferred_port..=end_port {
        let addr_str = format!("{host}:{p}");
        if let Ok(addr) = addr_str.parse::<SocketAddr>() {
            match tokio::net::TcpListener::bind(addr).await {
                Ok(listener) => return Ok((listener, p)),
                Err(e) => last_err = Some(e),
            }
        }
    }
    Err(last_err.unwrap_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::AddrInUse, "No se encontró puerto libre")
    }))
}

fn open_in_browser(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if std::env::var("DISPLAY").is_ok() || std::env::var("WAYLAND_DISPLAY").is_ok() {
            let _ = std::process::Command::new("xdg-open").arg(url).spawn();
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let opts = parse_cli();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("ateneo=info,tower_http=warn")),
        )
        .init();

    let db_path = opts.data_dir.join("ateneo.sqlite");
    let db = Database::open(&db_path)?;

    if let Ok(cat_count) = db.ensure_puj_catalog_loaded() {
        info!("Catálogo oficial Pontificia Universidad Javeriana listo ({cat_count} asignaturas).");
    }

    if db.list_courses(None)?.is_empty() && db.list_schedule_blocks(None)?.is_empty() {
        info!("Primera ejecución detectada — cargando semestre académico inicial de ejemplo...");
        db.seed_demo_semester()?;
    } else {
        db.ensure_initial_social_seed()?;
    }

    let (app, notif_tx) = create_app(db.clone(), opts.data_dir.clone(), opts.static_dir);
    let _scheduler = spawn_notification_scheduler(db, notif_tx);

    let (listener, bound_port) = bind_with_fallback(&opts.host, opts.port, opts.port_explicit).await?;
    let url = format!("http://localhost:{bound_port}");

    println!("============================================================");
    println!("  Ateneo v{} — Sistema Académico Personal", env!("CARGO_PKG_VERSION"));
    println!("  Aplicación lista en:  {url}");
    println!("  Datos guardados en:   {}", opts.data_dir.display());
    println!("  Presiona Ctrl+C para cerrar.");
    println!("============================================================");

    if opts.auto_open {
        let open_url = url.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(300)).await;
            open_in_browser(&open_url);
        });
    }

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    info!("Cerrando servidor Ateneo ordenadamente...");
}
