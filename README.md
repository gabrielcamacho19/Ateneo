<p align="center">
  <img src="static/icons/logo-badge.png" alt="Logo de Ateneo" width="128" height="128">
</p>

<h1 align="center">Ateneo — Sistema Académico Personal</h1>

<p align="center">
  <strong>Organizador universitario full-stack en Rust + PWA</strong><br>
  Lector de horarios con OCR espacial 2D, agenda por voz NLP en español, sincronización nativa de calendarios (PC, Mac, iOS y Android), simulador de promedio ponderado, tablero Kanban y espacio de estudio profundo.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-1.85+-000000?style=flat-square&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/Axum-0.8-1E4D6B?style=flat-square" alt="Axum 0.8">
  <img src="https://img.shields.io/badge/SQLite-WAL%20Embebido-2D6A4F?style=flat-square&logo=sqlite&logoColor=white" alt="SQLite">
  <img src="https://img.shields.io/badge/PWA-Escritorio%20%7C%20iOS%20%7C%20Android-C84B31?style=flat-square" alt="PWA">
  <img src="https://img.shields.io/badge/RFC%205545-.ics%20%2B%20webcal%20%2B%20QR-9A6B2F?style=flat-square" alt="RFC 5545">
</p>

---

## Capacidades principales

### 1. Importador inteligente de horarios (Multi-formato + OCR Espacial 2D)
- **Capturas de pantalla e imágenes (`PNG`, `JPG`, `WebP`)**: ejecuta `tesseract -l spa+eng tsv` con cajas delimitadoras, detecta columnas de días (`Lunes–Domingo`), ajusta una regresión lineal sobre el eje vertical de horas, agrupa bloques de clase y extrae título, franja horaria, salón, código y profesor.
- **PDFs universitarios**: lee tablas espaciales con `pdftotext -layout` y cambia automáticamente a rasterización (`pdftoppm`) + OCR 2D si el PDF es escaneado.
- **Excel (`.xlsx` / `.xls` / `.ods`), CSV, `.ics` y texto copiado**: soporta tanto matrices semanales (fusionando horas consecutivas de la misma materia) como tablas fila-por-clase.
- **Revisión interactiva**: tabla editable con confianza por bloque y detección automática de cruces antes de guardar.

### 2. Agenda por Voz NLP en español → Calendario nativo (PC, Mac, iOS y Android)
- Grabación en vivo con visualización de onda (`Web Audio API`), transcripción en español (`es-CO` / `es-MX` / `es-ES`) y carga de notas de voz (`.mp3`, `.ogg`, `.m4a`, `.wav`, `.webm`).
- Motor determinista de PLN en Rust (`src/nlp/mod.rs`) que interpreta frases naturales como:
  > *«El martes tengo un parcial de Cálculo Diferencial de 9-11 en el salón 302, vale 25%»*
- Resuelve fechas relativas y absolutas, desambigua horas universitarias (`2 a 4` → `14:00–16:00`), detecta recurrencia (`RRULE`), porcentaje de nota, salón/modalidad virtual, vincula materias inscritas y alerta cruces con tu horario.
- **Sincronización nativa en todos los dispositivos**:
  - Archivos **RFC 5545 `.ics`** estrictos (`VTIMEZONE`, `RRULE`, múltiples `VALARM`).
  - Feed en vivo **`webcal://`** para suscripción automática en **Apple Calendar (iOS / macOS)**.
  - Enlaces directos de 1 clic para **Google Calendar (Android)** y **Outlook (Windows)**.
  - **Código QR SVG generado en Rust** para escanear desde el celular.

### 3. Notificaciones en tiempo real
- Planificador en segundo plano sobre Tokio (`src/notifications/mod.rs`) con deduplicación en SQLite, horario *No Molestar* y transmisión en vivo vía **Server-Sent Events (SSE)** hacia la API de Notificaciones del navegador/PWA.

### 4. Suite integral universitaria
- **Hoy**: tarjeta en vivo de clase actual/próxima con cuenta regresiva, barra rápida de voz (`V` / `⌘K`) y agenda del día.
- **Materias, Control de Fallas y Simulador de Promedio Ponderado**: edición inline de cortes, cálculo ponderado por créditos y **«¿Cuánto necesito para pasar / para mi meta?»** en el porcentaje restante.
- **Tareas y Tablero Kanban**: subtareas marcables, prioridades y fechas límite integradas al `.ics`.
- **Espacio de Estudio Profundo**: temporizador Pomodoro / Deep Work, audio ambiental sintetizado (ruido cálido y lluvia suave), apuntes Markdown y tarjetas de repaso con algoritmo **SuperMemo-2 (SM-2)**.

---

## Descarga rápida (Ejecutables autocontenidos)

Descarga el binario de tu sistema en la sección de **[Releases](https://github.com/gabrielcamacho19/Ateneo/releases)** — toda la interfaz web y SQLite van embebidos dentro de un solo archivo:

- **Windows (64-bit)**: descomprime y haz doble clic en `ateneo-windows-x86_64.exe` (sin DLLs externas).
- **Linux (x86_64)**: `chmod +x ateneo-linux-x86_64 && ./ateneo-linux-x86_64`.

```bash
# Opciones de línea de comandos disponibles
./ateneo --help
./ateneo --port 9000            # Elegir puerto manual
./ateneo --host 0.0.0.0         # Exponer en red Wi-Fi local (iOS / Android)
./ateneo --data-dir ./mis-datos # Directorio personalizado para SQLite y audios
```

---

## Desarrollo local y pruebas

```bash
# Ejecutar pruebas unitarias y de integración
cargo test

# Ejecutar en modo desarrollo (recarga archivos de ./static desde disco)
ATENEO_STATIC_DIR=./static cargo run

# Compilar binario portable autocontenido en modo release
cargo build --release
```

### Contenedor Docker

```bash
docker build -t ateneo .
docker run -p 8080:8080 -v ateneo_data:/app/data ateneo
```

---

## Estructura del proyecto

```text
src/
├── main.rs               # Lanzador CLI autocontenido, puerto automático y apertura de navegador
├── lib.rs                # Raíz de librería y ensamblador de aplicación Axum
├── models.rs             # Modelos de dominio, DTOs y paleta académica
├── error.rs              # Errores tipados con respuestas JSON uniformes
├── db/mod.rs             # SQLite WAL, migraciones, cruces, métricas y seed universitario
├── nlp/mod.rs            # Motor determinista de PLN en español para voz → calendario
├── schedule_parser/      # OCR espacial 2D (Tesseract TSV), PDF, Excel/CSV, ICS y texto
├── calendar/mod.rs       # Generador estricto RFC 5545 (.ics), webcal, enlaces y QR SVG
├── notifications/mod.rs  # Planificador Tokio en segundo plano y difusión SSE
├── study/mod.rs          # Calculadora de promedio ponderado y repetición espaciada SM-2
└── routes/mod.rs         # API REST Axum 0.8 + archivos estáticos embebidos con rust-embed
static/                   # Frontend PWA editorial (HTML5, CSS artesanal, ES Modules)
tests/                    # Pruebas de integración end-to-end de la API
```
