use std::collections::HashMap;
use std::path::Path;
use std::process::Command;

use regex::Regex;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::models::{
    pick_course_color, weekday_name_es, ParsedScheduleCandidate, ScheduleParseResponse,
    ScheduleParseStats,
};
use crate::schedule_parser::text_parser::{
    clean_class_title, detect_block_type, extract_room_and_code, extract_time_pair, parse_day_token,
    parse_schedule_text,
};

#[derive(Debug, Clone)]
struct OcrWord {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    conf: f32,
    text: String,
}

impl OcrWord {
    fn cx(&self) -> f64 {
        self.left as f64 + self.width as f64 / 2.0
    }
    fn cy(&self) -> f64 {
        self.top as f64 + self.height as f64 / 2.0
    }
    fn bottom(&self) -> i32 {
        self.top + self.height
    }
}

/// Checks whether Windows 10/11 built-in WinRT OCR is available (cached once per process).
/// Runs 100% locally with zero AI tokens and zero external installs.
pub fn windows_native_ocr_available() -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::sync::OnceLock;
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        *AVAILABLE.get_or_init(|| {
            let script = r#"[Windows.Media.Ocr.OcrEngine,Windows.Foundation,ContentType=WindowsRuntime] | Out-Null; if ([Windows.Media.Ocr.OcrEngine]::AvailableRecognizerLanguages.Count -gt 0) { Write-Output 'OK' }"#;
            Command::new("powershell")
                .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
                .output()
                .map(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).contains("OK"))
                .unwrap_or(false)
        })
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Runs local OCR (Tesseract if installed, otherwise built-in Windows WinRT OCR on Windows)
/// with 2D spatial bounding-box reconstruction (day columns + Y-axis hour regression +
/// vertical bounding-box clustering). Uses ZERO AI tokens — 100% local inside Ateneo.
pub fn parse_image_bytes(bytes: &[u8], filename: &str) -> AppResult<ScheduleParseResponse> {
    let ext = filename
        .rsplit('.')
        .next()
        .filter(|e| e.len() <= 5 && e.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or("png");
    let tmp_path = std::env::temp_dir().join(format!("ateneo_ocr_{}.{ext}", Uuid::new_v4()));
    std::fs::write(&tmp_path, bytes)
        .map_err(|e| AppError::Internal(format!("No se pudo escribir imagen temporal: {e}")))?;

    let ocr_res = run_tesseract_ocr(&tmp_path)
        .or_else(|tess_err| {
            #[cfg(target_os = "windows")]
            {
                run_windows_native_ocr(&tmp_path).map_err(|win_err| {
                    AppError::Internal(format!(
                        "No se pudo procesar la imagen con OCR local (Tesseract: {tess_err}; Windows OCR: {win_err})"
                    ))
                })
            }
            #[cfg(not(target_os = "windows"))]
            {
                Err(AppError::Internal(format!(
                    "No se encontró Tesseract OCR instalado en el sistema ({tess_err}). Instálalo localmente (tesseract-ocr + tesseract-ocr-spa); Ateneo no requiere APIs externas ni tokens de IA."
                )))
            }
        });

    let _ = std::fs::remove_file(&tmp_path);

    let (engine_tag, words, plain_text) = ocr_res?;
    let mut warnings = Vec::new();

    // Try 2D Spatial Timetable Grid Reconstruction first
    let mut blocks = reconstruct_2d_timetable(&words);
    let mut mode = format!("image_ocr_{engine_tag}_2d_grid");

    // Fallback to plain-text schedule parser if image wasn't a 2D weekly grid
    if blocks.is_empty() && !plain_text.trim().is_empty() {
        mode = format!("image_ocr_{engine_tag}_text");
        let fallback = parse_schedule_text(&plain_text, &mode);
        blocks = fallback.blocks;
        warnings.extend(fallback.warnings);
    }

    if blocks.is_empty() {
        warnings.push(
            "OCR local completado (0 tokens de IA), pero no se distinguieron bloques horarios claros. Verifica que la captura tenga buena nitidez y que se vean los días (Lunes–Sábado) y las horas.".into(),
        );
    }

    Ok(ScheduleParseResponse {
        source_format: mode,
        raw_text_preview: plain_text.chars().take(1500).collect(),
        blocks,
        warnings,
        detected_days: Vec::new(),
        stats: ScheduleParseStats {
            total_blocks: 0,
            unique_subjects: 0,
            total_weekly_hours: 0.0,
            avg_confidence: 0.0,
            conflict_count: 0,
        },
    })
}

fn run_tesseract_ocr(img_path: &Path) -> Result<(&'static str, Vec<OcrWord>, String), String> {
    let tsv_output = Command::new("tesseract")
        .arg(img_path)
        .arg("stdout")
        .args(["-l", "spa+eng", "--psm", "6", "tsv"])
        .output()
        .map_err(|e| format!("tesseract no disponible: {e}"))?;

    if !tsv_output.status.success() {
        return Err(String::from_utf8_lossy(&tsv_output.stderr).trim().to_string());
    }

    let tsv_out = String::from_utf8_lossy(&tsv_output.stdout).to_string();
    let plain_text = Command::new("tesseract")
        .arg(img_path)
        .arg("stdout")
        .args(["-l", "spa+eng", "--psm", "6"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();

    let words = parse_tsv_words(&tsv_out);
    Ok(("tesseract", words, plain_text))
}

#[cfg(target_os = "windows")]
fn run_windows_native_ocr(img_path: &Path) -> Result<(&'static str, Vec<OcrWord>, String), String> {
    let ps_script = r#"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$asTaskGeneric = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
    $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'
})[0]
function Await($WinRtTask, $ResultType) {
    $asTask = $asTaskGeneric.MakeGenericMethod($ResultType)
    $netTask = $asTask.Invoke($null, @($WinRtTask))
    $netTask.Wait(-1) | Out-Null
    $netTask.Result
}
[Windows.Storage.StorageFile,Windows.Storage,ContentType=WindowsRuntime] | Out-Null
[Windows.Graphics.Imaging.BitmapDecoder,Windows.Graphics.Imaging,ContentType=WindowsRuntime] | Out-Null
[Windows.Media.Ocr.OcrEngine,Windows.Foundation,ContentType=WindowsRuntime] | Out-Null
[Windows.Globalization.Language,Windows.Globalization,ContentType=WindowsRuntime] | Out-Null

$path = $env:ATENEO_OCR_PATH
$file = Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($path)) ([Windows.Storage.StorageFile])
$stream = Await ($file.OpenAsync([Windows.Storage.FileAccessMode]::Read)) ([Windows.Storage.Streams.IRandomAccessStream])
try {
    $decoder = Await ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($stream)) ([Windows.Graphics.Imaging.BitmapDecoder])
    $sbmp = Await ($decoder.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap])
    $langs = [Windows.Media.Ocr.OcrEngine]::AvailableRecognizerLanguages
    $es = $langs | Where-Object { $_.LanguageTag -like 'es*' } | Select-Object -First 1
    $engine = if ($es) {
        [Windows.Media.Ocr.OcrEngine]::TryCreateFromLanguage($es)
    } else {
        [Windows.Media.Ocr.OcrEngine]::TryCreateFromUserProfileLanguages()
    }
    if (-not $engine) {
        throw 'No hay paquete de idioma OCR disponible en Windows.'
    }
    $res = Await ($engine.RecognizeAsync($sbmp)) ([Windows.Media.Ocr.OcrResult])
    foreach ($line in $res.Lines) {
        $lt = ($line.Text -replace "[\r\n\t]+", ' ').Trim()
        if ($lt) { Write-Output ("L`t" + $lt) }
        foreach ($w in $line.Words) {
            $r = $w.BoundingRect
            $wt = ($w.Text -replace "[\r\n\t]+", ' ').Trim()
            if ($wt) {
                Write-Output ("W`t{0}`t{1}`t{2}`t{3}`t{4}" -f [int][Math]::Round($r.X), [int][Math]::Round($r.Y), [int][Math]::Round($r.Width), [int][Math]::Round($r.Height), $wt)
            }
        }
    }
} finally {
    $stream.Dispose()
}
"#;

    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            ps_script,
        ])
        .env("ATENEO_OCR_PATH", img_path)
        .output()
        .map_err(|e| format!("Error ejecutando Windows OCR: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "Windows OCR terminó con error".into()
        } else {
            stderr
        });
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut words = Vec::new();
    let mut lines = Vec::new();

    for raw_line in stdout.lines() {
        if let Some(rest) = raw_line.strip_prefix("L\t") {
            lines.push(rest.trim().to_string());
        } else if let Some(rest) = raw_line.strip_prefix("W\t") {
            let cols: Vec<&str> = rest.splitn(5, '\t').collect();
            if cols.len() < 5 {
                continue;
            }
            let Ok(left) = cols[0].parse::<i32>() else { continue };
            let Ok(top) = cols[1].parse::<i32>() else { continue };
            let Ok(width) = cols[2].parse::<i32>() else { continue };
            let Ok(height) = cols[3].parse::<i32>() else { continue };
            let text = cols[4].trim();
            if text.is_empty() {
                continue;
            }
            words.push(OcrWord {
                left,
                top,
                width: width.max(1),
                height: height.max(1),
                conf: 88.0,
                text: text.to_string(),
            });
        }
    }

    Ok(("windows", words, lines.join("\n")))
}

fn parse_tsv_words(tsv: &str) -> Vec<OcrWord> {
    let mut words = Vec::new();
    for line in tsv.lines().skip(1) {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 12 {
            continue;
        }
        let text = cols[11].trim();
        if text.is_empty() {
            continue;
        }
        let conf: f32 = cols[10].parse().unwrap_or(-1.0);
        if conf < 20.0 {
            continue;
        }
        let Ok(left) = cols[6].parse::<i32>() else { continue };
        let Ok(top) = cols[7].parse::<i32>() else { continue };
        let Ok(width) = cols[8].parse::<i32>() else { continue };
        let Ok(height) = cols[9].parse::<i32>() else { continue };
        words.push(OcrWord {
            left,
            top,
            width,
            height,
            conf,
            text: text.to_string(),
        });
    }
    words
}

fn reconstruct_2d_timetable(words: &[OcrWord]) -> Vec<ParsedScheduleCandidate> {
    // Step 1: Locate weekday column headers aligned on a similar Y row
    let mut day_candidates: Vec<(u8, &OcrWord)> = Vec::new();
    for w in words {
        if let Some(d) = parse_day_token(&w.text) {
            day_candidates.push((d, w));
        }
    }
    if day_candidates.len() < 3 {
        return Vec::new();
    }

    // Find the Y-band containing the maximum number of distinct weekdays
    let mut best_header: Vec<(u8, &OcrWord)> = Vec::new();
    for &(_, anchor) in &day_candidates {
        let band_tol = (anchor.height * 2).max(28);
        let mut group: HashMap<u8, &OcrWord> = HashMap::new();
        for &(d, w) in &day_candidates {
            if (w.top - anchor.top).abs() <= band_tol {
                group.entry(d).or_insert(w);
            }
        }
        if group.len() > best_header.len() {
            best_header = group.into_iter().collect();
        }
    }
    if best_header.len() < 3 {
        return Vec::new();
    }

    best_header.sort_by(|a, b| a.1.left.cmp(&b.1.left));
    let header_bottom = best_header
        .iter()
        .map(|(_, w)| w.bottom())
        .max()
        .unwrap_or(0);

    // Compute horizontal column boundaries (Voronoi midpoints)
    let first_col_cx = best_header[0].1.cx();
    let avg_col_width = if best_header.len() >= 2 {
        (best_header.last().unwrap().1.cx() - first_col_cx) / (best_header.len() - 1) as f64
    } else {
        160.0
    };
    let time_axis_right = first_col_cx - avg_col_width * 0.52;

    let mut col_bounds: Vec<(f64, f64, u8)> = Vec::new();
    for i in 0..best_header.len() {
        let x_start = if i == 0 {
            time_axis_right
        } else {
            (best_header[i - 1].1.cx() + best_header[i].1.cx()) / 2.0
        };
        let x_end = if i + 1 < best_header.len() {
            (best_header[i].1.cx() + best_header[i + 1].1.cx()) / 2.0
        } else {
            best_header[i].1.cx() + avg_col_width * 0.60
        };
        col_bounds.push((x_start, x_end, best_header[i].0));
    }

    // Step 2: Detect Y-axis time anchors to the left of the first day column
    // Group words on the same horizontal line first so "7:00" + "AM" or "2:00" + "PM" combine cleanly.
    let median_height = median_word_height(words).max(12) as i32;
    let mut left_words: Vec<&OcrWord> = words
        .iter()
        .filter(|w| w.top > header_bottom && w.cx() <= time_axis_right + 16.0)
        .collect();
    left_words.sort_by(|a, b| a.top.cmp(&b.top).then_with(|| a.left.cmp(&b.left)));

    let mut left_lines: Vec<Vec<&OcrWord>> = Vec::new();
    for w in left_words {
        if let Some(last) = left_lines.last_mut() {
            let avg_top = last.iter().map(|lw| lw.top).sum::<i32>() / last.len() as i32;
            if (w.top - avg_top).abs() <= (median_height as f32 * 0.85) as i32 {
                last.push(w);
                continue;
            }
        }
        left_lines.push(vec![w]);
    }

    let time_single_re =
        Regex::new(r"(?i)^(\d{1,2})(?::(\d{2}))?\s*(am|pm|a\.?m\.?|p\.?m\.?)?").unwrap();
    let mut y_time_anchors: Vec<(f64, f64)> = Vec::new(); // (y_center, minutes)
    for line in &left_lines {
        let joined = line
            .iter()
            .map(|w| w.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let cleaned = joined.replace('O', "0").replace('o', "0");
        let cy = line.iter().map(|w| w.cy()).sum::<f64>() / line.len() as f64;

        if let Some(cap) = time_single_re.captures(cleaned.trim()) {
            if let Ok(mut h) = cap[1].parse::<i32>() {
                let m: i32 = cap.get(2).and_then(|v| v.as_str().parse().ok()).unwrap_or(0);
                let ap = cap.get(3).map(|v| v.as_str().to_lowercase());
                if let Some(ref a) = ap {
                    if a.starts_with('p') && h < 12 {
                        h += 12;
                    } else if a.starts_with('a') && h == 12 {
                        h = 0;
                    }
                }
                if (6..=22).contains(&h) && m <= 59 && (cap.get(2).is_some() || ap.is_some()) {
                    y_time_anchors.push((cy, (h * 60 + m) as f64));
                }
            }
        }
    }

    // Linear regression: minutes = slope * y + intercept
    let y_to_minutes = fit_linear_regression(&y_time_anchors);

    // Step 3: Partition body words into day columns and cluster vertically into class cards
    let mut results = Vec::new();

    for &(x_start, x_end, day) in &col_bounds {
        let mut col_words: Vec<&OcrWord> = words
            .iter()
            .filter(|w| w.top > header_bottom + 4 && w.cx() >= x_start && w.cx() < x_end)
            .collect();
        if col_words.is_empty() {
            continue;
        }
        col_words.sort_by(|a, b| a.top.cmp(&b.top).then_with(|| a.left.cmp(&b.left)));

        // Group into lines first (same Y band)
        let mut lines: Vec<Vec<&OcrWord>> = Vec::new();
        for w in col_words {
            if let Some(last_line) = lines.last_mut() {
                let avg_top =
                    last_line.iter().map(|lw| lw.top).sum::<i32>() / last_line.len() as i32;
                if (w.top - avg_top).abs() <= (median_height as f32 * 0.85) as i32 {
                    last_line.push(w);
                    continue;
                }
            }
            lines.push(vec![w]);
        }
        for line in &mut lines {
            line.sort_by_key(|w| w.left);
        }

        // Cluster adjacent lines into class blocks using vertical gap threshold
        let block_gap_threshold = (median_height as f32 * 1.9).max(24.0) as i32;
        let mut clusters: Vec<Vec<Vec<&OcrWord>>> = Vec::new();
        for line in lines {
            let line_top = line.iter().map(|w| w.top).min().unwrap_or(0);
            let should_merge = clusters.last().map(|prev_cluster| {
                let prev_bottom = prev_cluster
                    .last()
                    .unwrap()
                    .iter()
                    .map(|w| w.bottom())
                    .max()
                    .unwrap_or(0);
                (line_top - prev_bottom) <= block_gap_threshold
            });
            if should_merge == Some(true) {
                clusters.last_mut().unwrap().push(line);
            } else {
                clusters.push(vec![line]);
            }
        }

        for cluster in clusters {
            let flat_words: Vec<&OcrWord> = cluster.iter().flat_map(|l| l.iter().copied()).collect();
            let text = cluster
                .iter()
                .map(|l| l.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "))
                .collect::<Vec<_>>()
                .join(" ");

            if text.trim().len() < 3 {
                continue;
            }

            let min_top = flat_words.iter().map(|w| w.top).min().unwrap_or(0) as f64;
            let max_bottom = flat_words.iter().map(|w| w.bottom()).max().unwrap_or(0) as f64;
            let avg_conf = flat_words.iter().map(|w| w.conf).sum::<f32>()
                / (flat_words.len().max(1) as f32)
                / 100.0;

            // Prefer explicit time inside block text; fallback to Y-axis regression!
            let (start_time, end_time) = if let Some(tp) = extract_time_pair(&text) {
                tp
            } else if let Some((slope, intercept)) = y_to_minutes {
                let s_raw = slope * min_top + intercept;
                let e_raw = (slope * max_bottom + intercept).max(s_raw + 60.0);
                let s_snap = snap_minutes(s_raw, 30);
                let e_snap = snap_minutes(e_raw, 30).max(s_snap + 60);
                (
                    format!("{:02}:{:02}", (s_snap / 60).clamp(6, 22), s_snap % 60),
                    format!("{:02}:{:02}", (e_snap / 60).clamp(7, 23), e_snap % 60),
                )
            } else {
                continue;
            };

            let (code, room, prof) = extract_room_and_code(&text);
            let title = clean_class_title(&text, &code, &room, &prof);
            if title.len() < 3 {
                continue;
            }

            results.push(ParsedScheduleCandidate {
                title: title.clone(),
                course_code: code,
                day_of_week: day,
                day_name: weekday_name_es(day).into(),
                start_time,
                end_time,
                room,
                professor: prof,
                block_type: detect_block_type(&text),
                color: pick_course_color(&title),
                confidence: (0.55 + avg_conf * 0.42).clamp(0.45, 0.98),
                source_snippet: text,
                conflict_warning: None,
            });
        }
    }

    results
}

fn fit_linear_regression(points: &[(f64, f64)]) -> Option<(f64, f64)> {
    if points.len() < 2 {
        return None;
    }
    let n = points.len() as f64;
    let sum_x: f64 = points.iter().map(|(x, _)| x).sum();
    let sum_y: f64 = points.iter().map(|(_, y)| y).sum();
    let sum_xx: f64 = points.iter().map(|(x, _)| x * x).sum();
    let sum_xy: f64 = points.iter().map(|(x, y)| x * y).sum();
    let denom = n * sum_xx - sum_x * sum_x;
    if denom.abs() < 1e-6 {
        return None;
    }
    let slope = (n * sum_xy - sum_x * sum_y) / denom;
    if slope <= 0.05 || slope > 20.0 {
        return None;
    }
    let intercept = (sum_y - slope * sum_x) / n;
    Some((slope, intercept))
}

fn snap_minutes(mins: f64, step: i32) -> i32 {
    let rounded = ((mins / step as f64).round() as i32) * step;
    rounded.clamp(6 * 60, 23 * 60)
}

fn median_word_height(words: &[OcrWord]) -> usize {
    if words.is_empty() {
        return 16;
    }
    let mut heights: Vec<i32> = words.iter().map(|w| w.height).collect();
    heights.sort();
    heights[heights.len() / 2].max(10) as usize
}
