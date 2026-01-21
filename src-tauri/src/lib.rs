use std::{thread, time::Duration};
use std::fs;
use std::sync::{Arc, Mutex};
use tauri::{Manager, AppHandle};
use chrono::Local;
use xcap::Monitor;
use sha2::{Sha256, Digest};
use std::sync::atomic::{AtomicBool, Ordering};
use image::imageops::FilterType;
use rusty_tesseract::{Args, Image};
use rusqlite::{params, Connection};
use fastembed::{TextEmbedding, InitOptions, EmbeddingModel};
use serde_json;

struct AppState {
    is_recording_video: AtomicBool,
    is_model_ready: AtomicBool,
    base_path: std::path::PathBuf,
    model: Arc<Mutex<Option<TextEmbedding>>>,
}

fn start_background_capture(_app: &AppHandle, state: Arc<AppState>) {
    let storage_path = state.base_path.join("screenshots");
    let db_path = state.base_path.join("history.db");

    if !storage_path.exists() {
        fs::create_dir_all(&storage_path).expect("Failed to create screenshot directory");
    }

    println!("Full pipeline initialized: Capture -> OCR -> Embed -> Store");
    println!("   Screenshots: {:?}", storage_path);
    println!("   Database: {:?}", db_path);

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
            println!("Migrating database: Adding vector_json column...");
            conn.execute("ALTER TABLE screenshots ADD COLUMN vector_json TEXT", [])
                .expect("Failed to add vector_json column");
            println!("Database migration complete!");
        }

        println!("Database ready with vector support!");

        let mut last_hash: String = String::new();
        let mut was_paused = false;

        loop {
            thread::sleep(Duration::from_secs(2));

            let is_paused = state.is_recording_video.load(Ordering::Acquire);
            
            if is_paused {
                if !was_paused {
                    println!("Screenshots paused");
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
                        let resized = image::imageops::resize(
                            &raw_image, 
                            1920, 
                            1080, 
                            FilterType::Lanczos3
                        );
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

                                            if !ocr_text.is_empty() && state.is_model_ready.load(Ordering::Acquire) {
                                                let documents = vec![ocr_text.clone()];
                                                let mut model_lock = model_ref.lock().unwrap();

                                                if let Some(ref mut model) = *model_lock {
                                                    match model.embed(documents, None) {
                                                        Ok(embeddings) => {
                                                            if let Some(vector) = embeddings.first() {
                                                                match serde_json::to_string(&vector) {
                                                                    Ok(json_str) => {
                                                                        vector_json = json_str;
                                                                        println!("Generated {} dim vector", vector.len());
                                                                    }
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
fn toggle_recording_state(state: tauri::State<Arc<AppState>>) -> bool {
    let current = state.is_recording_video.load(Ordering::Acquire);
    let new_state = !current;
    state.is_recording_video.store(new_state, Ordering::Release);
    
    println!("{}", if new_state { "Video mode: ON" } else { "Video mode: OFF" });
    new_state
}

#[tauri::command]
fn get_recording_state(state: tauri::State<Arc<AppState>>) -> bool {
    state.is_recording_video.load(Ordering::Acquire)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let base_path = app.path().app_data_dir()
                .expect("Failed to get AppData directory");
            
            if !base_path.exists() {
                fs::create_dir_all(&base_path).expect("Failed to create app data directory");
            }
            
            println!("═══════════════════════════════════════");
            println!("  Project Recall v0.8.0");
            println!("  Now with Vector Embeddings!");
            println!("  Data Path: {:?}", base_path);
            println!("═══════════════════════════════════════");

            let state = Arc::new(AppState {
                is_recording_video: AtomicBool::new(false),
                is_model_ready: AtomicBool::new(false),
                base_path: base_path,
                model: Arc::new(Mutex::new(None)),
            });

            app.manage(state.clone());

            let state_for_model = state.clone();
            thread::spawn(move || {
                println!("Loading embedding model in background...");
                let mut options = InitOptions::default();
                options.model_name = EmbeddingModel::AllMiniLML6V2;
                options.show_download_progress = true;
                
                match TextEmbedding::try_new(options) {
                    Ok(model) => {
                        let mut model_guard = state_for_model.model.lock().unwrap();
                        *model_guard = Some(model);
                        state_for_model.is_model_ready.store(true, Ordering::Release);
                        println!("Embedding model ready!");
                    }
                    Err(e) => {
                        eprintln!("Failed to load embedding model: {}", e);
                    }
                }
            });

            start_background_capture(app.handle(), state);
            
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            toggle_recording_state,
            get_recording_state
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}