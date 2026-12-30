<p align="center">
  <img src="static/icons/logo-badge.png" alt="Logo de Ateneo" width="128" height="128">
</p>

<h1 align="center">Ateneo — Tu Compañero Universitario Lofi</h1>

<p align="center">
  <strong>Organizador universitario full-stack en Rust + PWA en estética Cozy Lofi</strong><br>
  Horarios inteligentes con lectura de capturas/PDF/Excel, agenda por voz, Arcade Estudiantil, sistema de rachas y recompensas con mascota Lofi, sincronización de calendarios, simulador de promedio What-If, catálogo oficial PUJ y salas en vivo con tu parche.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-1.85+-000000?style=flat-square&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/Axum-0.8-7C3AED?style=flat-square&logo=rust&logoColor=white" alt="Axum 0.8">
  <img src="https://img.shields.io/badge/SQLite-Embebido-2A8C6B?style=flat-square&logo=sqlite&logoColor=white" alt="SQLite">
  <img src="https://img.shields.io/badge/Estética-Cozy%20Lofi-E15B44?style=flat-square" alt="Cozy Lofi">
  <img src="https://img.shields.io/badge/PWA-Windows%20%7C%20macOS%20%7C%20Linux%20%7C%20Móvil-D97706?style=flat-square" alt="Multiplataforma">
</p>

---

## Capacidades principales

### 1. Identidad Cozy Lofi y Mezclador de Estudio
- Estética cálida **100% Modo Lofi** con iluminación ambiental sutil según la hora del día (*mañana de café, tarde dorada y noche de biblioteca*).
- **Mini-Deck Lofi persistente (Web Audio API)** con 4 presets y 5 capas mezclables: *acordes Lofi, lluvia en ventana, cafetería/biblioteca, textura de vinilo y teclas suaves*.
- **🎧 Rincón Lofi Pantalla Completa**: modo enfoque inmersivo con escenas animadas desbloqueables, temporizador minimalista, mascota estudiando contigo y contador en vivo de monedas.

### 2. Arcade Estudiantil (5 Minijuegos de Descanso Inteligente)
- **⚡ Duelo de Tarjetas**: contrarreloj de 60s usando tus propias tarjetas de estudio o retos universitarios, con combos hasta `x5` y barra de fiebre.
- **🧠 Memoria Lofi**: parejas 3D con conceptos y definiciones de tus materias.
- **🔢 Sprint Mental**: calentamiento cerebral de 45s con dificultad progresiva.
- **☕ Café Typing Lofi**: descanso zen con sonidos suaves de teclado mecánico, PPM y precisión.
- **🧩 Palabra del Campus**: reto diario estilo Wordle compartible en cuadrícula de emojis para WhatsApp o tu sala.

### 3. Rachas, Mascota Interactiva, Tienda Lofi y Extras
- **Rachas blindadas con Escudos ❄️**, hitos (3, 7, 14, 30, 60 y 100 días), **Cofre Diario de 7 días** y **Misiones Diarias y Semanales**.
- **5 Mascotas Lofi SVG animadas** (*Mochi el Gatito, Brote Mágico, Sabio el Búho, Canela el Zorrito y Chiguiro Zen*) con accesorios equipables, marcos de avatar, títulos, escenas Lofi y **22 logros** por rareza.
- **🎯 Ruleta Anti-Procrastinación** con Mini-Sprint de 10 minutos a doble recompensa y **✨ Ateneo Wrapped** exportable en tarjeta PNG HD (1080×1920).

### 4. Suite Académica y Social Completa
- **Importador inteligente de horarios**: sube capturas de pantalla (`Ctrl+V`, PNG/JPG/WebP), PDF, Excel, CSV, `.ics` o texto copiado.
- **Agenda por voz en español → Calendario**: dicta parciales y sincronízalos en Apple Calendar, Google Calendar, Outlook y QR.
- **Catálogo oficial PUJ (7,846 asignaturas)**, **Multiusuario con privacidad de horarios**, **Círculo de Amigos**, **Huecos Libres en Común**, **Salas Pomodoro en Vivo**, **Reto Cooperativo en Parche**, **Simulador What-If de promedio** y **Tablero Kanban Drag & Drop**.

---

## Descarga rápida y versión portable para compartir con amigos

Descarga el paquete de tu sistema en **[Releases](https://github.com/gabrielcamacho19/Ateneo/releases)** — toda la interfaz Lofi, el catálogo PUJ y SQLite van embebidos en un solo archivo ejecutable:

- **Windows (64-bit, listo para enviar a un amigo)**: descarga `Ateneo-Windows-x86_64-Portable.zip`, descomprime y haz doble clic en `Probar-Ateneo-Portable.bat` (o directamente en `Ateneo.exe`).
- **macOS (Apple Silicon / Intel)**: descarga `Ateneo-macOS-arm64.tar.gz` o `Ateneo-macOS-x86_64.tar.gz`, descomprime y ejecuta `./ateneo`.
- **Linux (x86_64)**: descarga `Ateneo-Linux-x86_64.tar.gz`, descomprime y ejecuta `./ateneo`.

```bash
# Opciones de línea de comandos disponibles
./ateneo --help
./ateneo --port 9000              # Elegir puerto manual
./ateneo --host 0.0.0.0           # Compartir en tu red Wi-Fi local (celular o amigos)
./ateneo --data-dir ./mis-datos   # Carpeta portable para guardar datos localmente
```

---

## Desarrollo local y pruebas

```bash
# Ejecutar pruebas unitarias y de integración
cargo test

# Ejecutar en modo desarrollo (recarga archivos de ./static desde disco)
ATENEO_STATIC_DIR=./static cargo run

# Compilar ejecutable portable autocontenido en modo release
cargo build --release
```

### Contenedor Docker

```bash
docker build -t ateneo .
docker run -p 8080:8080 -v ateneo_data:/app/data ateneo
```
