use std::{thread, time::Duration};
use std::fs;
use std::sync::{Arc, Mutex};
use tauri::{Manager, AppHandle};
use chrono::Local;
use xcap::Monitor;
use sha2::{Sha256, Digest};
use std::sync::atomic::{AtomicBool, Ordering};
use image::imageops::FilterType;
use rusqlite::{params, Connection};
use rusty_tesseract::{Args, Image};
use fastembed::{TextEmbedding, InitOptions, EmbeddingModel};
use serde::Serialize;
use serde_json;
use std::process::{Command, Child};
use base64::{Engine as _, engine::general_purpose};
mod ai;
use ai::LocalAI;

struct AppState {
    is_recording_video: AtomicBool,
    is_ai_busy: AtomicBool,
    is_model_ready: AtomicBool,
    base_path: std::path::PathBuf,
    model: Arc<Mutex<Option<TextEmbedding>>>,
    recording_process: Arc<Mutex<Option<Child>>>,
    llm: Arc<Mutex<Option<LocalAI>>>,
}
#[derive(Serialize)]
struct ScreenshotData {
    id: i32,
    file_path: String,
    timestamp: String,
    ocr_text: Option<String>,
    score: f32,
    image_base64: Option<String>,
}

#[derive(Serialize, serde::Deserialize, Clone)]
struct AppSettings {
    model_name: String,
    prompt_style: String,
}

fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    let dot_product: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let magnitude_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let magnitude_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();

    if magnitude_a == 0.0 || magnitude_b == 0.0 {
        return 0.0;
    }
    dot_product / (magnitude_a * magnitude_b)
}

fn start_background_capture(_app: &AppHandle, state: Arc<AppState>) {
    let storage_path = state.base_path.join("screenshots");
    let db_path = state.base_path.join("history.db");

    if !storage_path.exists() {
        fs::create_dir_all(&storage_path).expect("Failed to create screenshot directory");
    }

    println!("Full pipeline with video support initialized");

    let path_clone = storage_path.clone();
    let model_ref = state.model.clone();

    thread::spawn(move || {
        let conn = Connection::open(&db_path).expect("Failed to open database");

        conn.execute(
            "CREATE TABLE IF NOT EXISTS screenshots (
                id INTEGER PRIMARY KEY,
                file_path TEXT NOT NULL,
                hash TEXT NOT NULL,
                timestamp TEXT NOT NULL,
                ocr_text TEXT,
                vector_json TEXT
            )",
            []
        ).expect("Failed to create table");

        let columns: Vec<String> = conn
            .prepare("PRAGMA table_info(screenshots)")
            .unwrap()
            .query_map([], |row| row.get::<_, String>(1))
            .unwrap()
            .filter_map(|r| r.ok())
            .collect();

        if !columns.contains(&"vector_json".to_string()) {
            conn.execute("ALTER TABLE screenshots ADD COLUMN vector_json TEXT", [])
                .expect("Failed to add vector_json column");
            println!("Migrated database: added vector_json column");
        }

        let mut last_hash: String = String::new();
        let mut was_paused = false;

        loop {
            thread::sleep(Duration::from_secs(2));

            if !state.is_model_ready.load(Ordering::Acquire) {
                continue;
            }

            let is_paused = state.is_recording_video.load(Ordering::Acquire);
            
            if is_paused {
                if !was_paused {
                    println!("Screenshots paused (video recording active)");
                    was_paused = true;
                }
                continue;
            }

            if was_paused {
                println!("Screenshots resumed");
                was_paused = false;
            }

            let start = std::time::Instant::now();
            
            let monitors = Monitor::all().unwrap_or_else(|e| {
                eprintln!("Monitor enumeration failed: {}", e);
                vec![]
            });

            if let Some(monitor) = monitors.first() {
                match monitor.capture_image() {
                    Ok(raw_image) => {
                        let resized = image::imageops::resize(&raw_image, 1920, 1080, FilterType::Lanczos3);
                        let processed = image::DynamicImage::ImageRgba8(resized).grayscale();

                        let mut hasher = Sha256::new();
                        hasher.update(processed.as_bytes());
                        let current_hash = format!("{:x}", hasher.finalize());

                        if current_hash != last_hash {
                            let now = Local::now();
                            let timestamp_str = now.format("%Y-%m-%d %H:%M:%S.%3f").to_string();
                            let filename = format!("{}.jpg", now.format("%Y-%m-%d_%H-%M-%S-%3f"));
                            let file_path = path_clone.join(&filename);
                            let file_path_str = file_path.to_string_lossy().to_string();

                            match processed.save(&file_path) {
                                Ok(_) => {
                                    let mut ocr_text = String::new();
                                    let mut vector_json = String::new();
                                    
                                    let args = Args {
                                        lang: "eng".to_string(),
                                        ..Default::default()
                                    };

                                    if let Ok(img) = Image::from_path(&file_path_str) {
                                        if let Ok(text) = rusty_tesseract::image_to_string(&img, &args) {
                                            ocr_text = text.trim().to_string();

                                            if !ocr_text.is_empty() {
                                                let documents = vec![ocr_text.clone()];
                                                let mut model_lock = model_ref.lock().unwrap();

                                                if let Some(ref mut model) = *model_lock {
                                                    match model.embed(documents, None) {
                                                        Ok(embeddings) => {
                                                            if let Some(vector) = embeddings.first() {
                                                                match serde_json::to_string(&vector) {
                                                                    Ok(json_str) => vector_json = json_str,
                                                                    Err(e) => eprintln!("JSON Error: {}", e),
                                                                }
                                                            }
                                                        }
                                                        Err(e) => eprintln!("Embedding Error: {}", e),
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    match conn.execute(
                                        "INSERT INTO screenshots (file_path, hash, timestamp, ocr_text, vector_json) VALUES (?1, ?2, ?3, ?4, ?5)",
                                        params![file_path_str, current_hash, timestamp_str, ocr_text, vector_json]
                                    ) {
                                        Ok(_) => {
                                            let elapsed = start.elapsed();
                                            println!("{} ({:?})", filename, elapsed);
                                        }
                                        Err(e) => eprintln!("DB Error: {}", e),
                                    }

                                    last_hash = current_hash;
                                }
                                Err(e) => eprintln!("Save failed: {}", e),
                            }
                        }
                    }
                    Err(e) => eprintln!("Capture failed: {}", e),
                }
            }
        }
    });
}

#[tauri::command]
fn search_screenshots(query: String, state: tauri::State<Arc<AppState>>) -> Vec<ScreenshotData> {
    println!("Searching for: '{}'", query);

    let db_path = state.base_path.join("history.db");
    let conn = match Connection::open(db_path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Failed to open DB: {}", e);
            return vec![];
        }
    };

    let query_vector: Vec<f32>;
    {
        let mut model_lock = state.model.lock().unwrap();
        if let Some(ref mut model) = *model_lock {
            match model.embed(vec![query], None) {
                Ok(embeddings) => {
                    if let Some(v) = embeddings.first() {
                        query_vector = v.clone();
                    } else {
                        return vec![];
                    }
                }
                Err(e) => {
                    eprintln!("Embedding failed: {}", e);
                    return vec![];
                }
            }
        } else {
            eprintln!("Model not loaded");
            return vec![];
        }
    }

    let mut stmt = match conn.prepare(
        "SELECT id, file_path, timestamp, ocr_text, vector_json FROM screenshots WHERE vector_json != ''"
    ) {
        Ok(s) => s,
        Err(_) => return vec![],
    };

    let rows = stmt.query_map([], |row| {
        let id: i32 = row.get(0)?;
        let file_path: String = row.get(1)?;
        let timestamp: String = row.get(2)?;
        let ocr_text: Option<String> = row.get(3)?;
        let vector_json: String = row.get(4)?;
        Ok((id, file_path, timestamp, ocr_text, vector_json))
    });

    let mut results: Vec<ScreenshotData> = Vec::new();

    if let Ok(row_iter) = rows {
        for row_result in row_iter {
            if let Ok((id, path, time, text, vec_json)) = row_result {
                if let Ok(db_vector) = serde_json::from_str::<Vec<f32>>(&vec_json) {
                    let similarity = cosine_similarity(&query_vector, &db_vector);

                    if similarity > 0.3 {
                        let mut base64_string = None;
                        if std::path::Path::new(&path).exists() {
                            if let Ok(image_bytes) = fs::read(&path) {
                                let b64 = general_purpose::STANDARD.encode(&image_bytes);
                                base64_string = Some(format!("data:image/jpeg;base64,{}", b64));
                            }
                        }

                        results.push(ScreenshotData {
                            id,
                            file_path: path,
                            timestamp: time,
                            ocr_text: text,
                            score: similarity,
                            image_base64: base64_string,
                        });
                    }
                }
            }
        }

        results.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
        let top_results: Vec<ScreenshotData> = results.into_iter().take(20).collect();
        println!("Found {} relevant results", top_results.len());
        top_results
    } else {
        vec![]
    }
}

#[tauri::command]
fn toggle_recording_state(state: tauri::State<Arc<AppState>>) -> bool {
    let current = state.is_recording_video.load(Ordering::Acquire);
    let new_state = !current;
    state.is_recording_video.store(new_state, Ordering::Release);
    
    let mut process_guard = state.recording_process.lock().unwrap();

    if new_state {
        println!("Starting video recording...");

        let now = Local::now();
        let filename = format!("video_{}.mp4", now.format("%Y-%m-%d_%H-%M-%S"));
        let video_path = state.base_path.join("videos");

        if !video_path.exists() {
            let _ = fs::create_dir_all(&video_path);
        }

        let file_path = video_path.join(filename);
        let file_path_str = file_path.to_string_lossy().to_string();

        let child = Command::new("ffmpeg")
            .args(&[
                "-f", "gdigrab",
                "-framerate", "30",
                "-i", "desktop",
                "-c:v", "libx264",
                "-preset", "ultrafast",
                "-y", &file_path_str,
            ])
            .spawn();

        match child {
            Ok(process) => {
                *process_guard = Some(process);
                println!("FFmpeg started: {}", file_path_str);

                let video_text = "Video Recording MP4";
                let mut video_vector_json = "[]".to_string();

                if let Ok(mut model_lock) = state.model.lock() {
                    if let Some(model) = model_lock.as_mut() {
                        if let Ok(embeddings) = model.embed(vec![video_text.to_string()], None) {
                            if let Some(vec) = embeddings.first() {
                                if let Ok(json) = serde_json::to_string(&vec) {
                                    video_vector_json = json;
                                }
                            }
                        }
                    }
                }

                let db_path = state.base_path.join("history.db");
                if let Ok(conn) = Connection::open(db_path) {
                    let timestamp_str = now.format("%Y-%m-%d %H:%M:%S.%3f").to_string();
                    let _ = conn.execute(
                        "INSERT INTO screenshots (file_path, hash, timestamp, ocr_text, vector_json) VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![file_path_str, "VIDEO_HASH", timestamp_str, video_text, video_vector_json]
                    );
                    println!("Video logged to database");
                }
            }
            Err(e) => {
                eprintln!("Failed to start FFmpeg: {}", e);
                state.is_recording_video.store(false, Ordering::Release);
                return false;
            }
        }
    } else {
        println!("Stopping video recording...");
        if let Some(mut child) = process_guard.take() {
            let _ = child.kill();
            println!("Video saved");
        }
    }

    new_state
}

#[tauri::command]
fn get_recording_state(state: tauri::State<Arc<AppState>>) -> bool {
    state.is_recording_video.load(Ordering::Acquire)
}

#[tauri::command]
fn get_settings(state: tauri::State<Arc<AppState>>) -> AppSettings {
    let path = state.base_path.join("settings.json");

    if path.exists() {
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(settings) = serde_json::from_str(&content) {
                return settings;
            }
        }
    }

    AppSettings {
        model_name: "Llama-3.2-3B-Instruct.Q4_K_M.gguf".to_string(),
        prompt_style: "default".to_string(),
    }
}

#[tauri::command]
fn save_settings(settings: AppSettings, state: tauri::State<Arc<AppState>>) -> bool {
    let path = state.base_path.join("settings.json");

    if let Ok(json) = serde_json::to_string_pretty(&settings) {
        if fs::write(path, json).is_ok() {
            println!("Settings saved");
            return true;
        }
    }
    eprintln!("Failed to save settings");
    false
}

#[tauri::command]
fn load_settings_from_path(path: &std::path::Path) -> AppSettings {
    if path.exists() {
        if let Ok(content) = std::fs::read_to_string(path) {
            if let Ok(settings) = serde_json::from_str(&content) {
                return settings;
            }
        }
    }
    AppSettings {
        model_name: "models/Llama-3.2-1B-Instruct-Q4_K_M.gguf".to_string(),
        prompt_style: "default".to_string(),
    }
}

#[tauri::command]
async fn init_ai(state: tauri::State<'_, Arc<AppState>>) -> Result<String, String> {
    let state_arc = state.inner().clone();
    state_arc.is_ai_busy.store(true, Ordering::Relaxed);

    let settings_path = state_arc.base_path.join("settings.json");
    let settings = load_settings_from_path(&settings_path);
    
    let model_path = std::path::PathBuf::from(&settings.model_name);

    if !model_path.exists() {
        state_arc.is_ai_busy.store(false, Ordering::Relaxed);
        return Err(format!("Model not found: {:?}", model_path));
    }

    println!("Loading AI from: {:?}", model_path);

    let result = std::thread::spawn(move || {
        match LocalAI::load(model_path) {
            Ok(brain) => {
                *state_arc.llm.lock().unwrap() = Some(brain);
                state_arc.is_ai_busy.store(false, Ordering::Relaxed);
                Ok("AI Brain loaded!".to_string())
            }
            Err(e) => {
                state_arc.is_ai_busy.store(false, Ordering::Relaxed);
                Err(format!("Failed to load AI: {}", e))
            }
        }
    }).join();

    match result {
        Ok(inner) => inner,
        Err(_) => Err("Thread panic during AI load".to_string())
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let base_path = app.path().app_data_dir()
                .expect("Failed to get AppData directory");
            
            if !base_path.exists() {
                fs::create_dir_all(&base_path).expect("Failed to create app data directory");
            }
            
            println!("═══════════════════════════════════════");
            println!("  Project Recall v0.12.0");
            println!("  Now with Video Recording!");
            println!("  Data Path: {:?}", base_path);
            println!("═══════════════════════════════════════");

            let state = Arc::new(AppState {
                is_recording_video: AtomicBool::new(false),
                is_ai_busy: AtomicBool::new(false),
                is_model_ready: AtomicBool::new(false),
                base_path: base_path,
                model: Arc::new(Mutex::new(None)),
                recording_process: Arc::new(Mutex::new(None)),
                llm: Arc::new(Mutex::new(None)),
            });

            app.manage(state.clone());
            start_background_capture(app.handle(), state.clone());

            let state_for_model = state.clone();
            println!("Loading embedding model in background...");
            thread::spawn(move || {
                let mut options = InitOptions::default();
                options.model_name = EmbeddingModel::AllMiniLML6V2;
                options.show_download_progress = true;
                
                match TextEmbedding::try_new(options) {
                    Ok(model) => {
                        *state_for_model.model.lock().unwrap() = Some(model);
                        state_for_model.is_model_ready.store(true, Ordering::Release);
                        println!("Embedding model ready!");
                    }
                    Err(e) => eprintln!("Failed to load embedding model: {}", e),
                }
            });
            
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            toggle_recording_state,
            get_recording_state,
            search_screenshots,
            get_settings,
            save_settings,
            init_ai
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}