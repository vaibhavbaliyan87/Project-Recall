mod ai;
use ai::LocalAI;
use std::{thread, time::Duration};
use std::fs;
use std::sync::{Arc, Mutex};
use tauri::{Manager, AppHandle, Emitter};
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

    println!("Full pipeline initialized");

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
            if state.is_ai_busy.load(Ordering::Acquire) {
                thread::sleep(Duration::from_millis(500));
                continue;
            }

            if !state.is_model_ready.load(Ordering::Acquire) {
                thread::sleep(Duration::from_millis(500));
                continue;
            }

            thread::sleep(Duration::from_secs(2));

            if state.is_ai_busy.load(Ordering::Acquire) {
                continue;
            }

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
                    if let Some(ref mut model) = *model_lock {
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
async fn init_ai(state: tauri::State<'_, Arc<AppState>>) -> Result<String, String> {
    let state_arc = state.inner().clone();
    state_arc.is_ai_busy.store(true, Ordering::Release);
    state_arc.is_recording_video.store(false, Ordering::Release);

    let settings_path = state_arc.base_path.join("settings.json");
    let settings = load_settings_from_path(&settings_path);
    
    let model_path = std::path::PathBuf::from(&settings.model_name);

    if !model_path.exists() {
        state_arc.is_ai_busy.store(false, Ordering::Release);
        return Err(format!("Model file not found at: {:?}\n\nPlease go to Settings and select a valid .gguf model file.", model_path));
    }

    println!("Initializing AI from: {:?}", model_path);

    let result = thread::spawn(move || {
        let load_result = LocalAI::load(model_path);
        state_arc.is_ai_busy.store(false, Ordering::Release);

        match load_result {
            Ok(brain) => {
                let mut llm_guard = state_arc.llm.lock().unwrap();
                *llm_guard = Some(brain);
                Ok("AI Loaded Successfully!".to_string())
            }
            Err(e) => Err(format!("Failed to load AI: {}", e)),
        }
    }).join();

    match result {
        Ok(inner_result) => inner_result,
        Err(_) => {
            state.is_ai_busy.store(false, Ordering::Release);
            Err("Thread panic during AI load".to_string())
        }
    }
}

fn extract_keywords(text: &str) -> Vec<String> {
    let stop_words = ["the", "a", "an", "is", "are", "was", "were", "be", "been", "being",
        "have", "has", "had", "do", "does", "did", "will", "would", "could", "should",
        "may", "might", "must", "shall", "can", "need", "dare", "ought", "used",
        "to", "of", "in", "for", "on", "with", "at", "by", "from", "as", "into",
        "through", "during", "before", "after", "above", "below", "between",
        "under", "again", "further", "then", "once", "here", "there", "when",
        "where", "why", "how", "all", "each", "few", "more", "most", "other",
        "some", "such", "no", "nor", "not", "only", "own", "same", "so", "than",
        "too", "very", "just", "and", "but", "if", "or", "because", "until",
        "while", "this", "that", "these", "those", "am", "it", "its", "i", "me",
        "my", "you", "your", "he", "him", "his", "she", "her", "we", "us", "our",
        "they", "them", "their", "what", "which", "who", "whom", "about", "did",
        "was", "looking", "searching", "watching", "reading", "recently", "today"];
    
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 2 && !stop_words.contains(&w.as_ref()))
        .map(|s| s.to_string())
        .collect()
}

#[tauri::command]
async fn ask_ai(app_handle: tauri::AppHandle, prompt: String, state: tauri::State<'_, Arc<AppState>>) -> Result<(), String> {
    let state_arc = state.inner().clone();

    println!("RAG Pipeline Started...");
    state_arc.is_ai_busy.store(true, Ordering::Release);
    state_arc.is_recording_video.store(false, Ordering::Release);

    let db_path = state_arc.base_path.join("history.db");

    thread::spawn(move || {
        let mut context_text = String::new();
        
        if let Ok(conn) = Connection::open(db_path) {
            let keywords = extract_keywords(&prompt);
            println!("Keywords: {:?}", keywords);
            
            let mut matches: Vec<(f32, String, String, String)> = Vec::new();
            let now = Local::now();

            let mut stmt = conn.prepare(
                "SELECT ocr_text, timestamp FROM screenshots 
                 WHERE ocr_text != '' AND LENGTH(ocr_text) > 20
                 ORDER BY timestamp DESC LIMIT 50"
            ).unwrap();

            if let Ok(rows) = stmt.query_map([], |row| {
                let text: String = row.get(0)?;
                let time: String = row.get(1)?;
                Ok((text, time))
            }) {
                for row in rows {
                    if let Ok((text, time)) = row {
                        let text_lower = text.to_lowercase();
                        
                        let mut keyword_score: f32 = 0.0;
                        let mut matched_keywords: Vec<String> = Vec::new();
                        
                        for kw in &keywords {
                            if text_lower.contains(kw) {
                                keyword_score += 0.25;
                                matched_keywords.push(kw.clone());
                            }
                        }

                        let recency_score = if let Ok(parsed_time) = chrono::NaiveDateTime::parse_from_str(&time, "%Y-%m-%d %H:%M:%S%.3f") {
                            let age_minutes = (now.naive_local() - parsed_time).num_minutes();
                            if age_minutes < 5 { 0.50 }
                            else if age_minutes < 15 { 0.40 }
                            else if age_minutes < 30 { 0.30 }
                            else if age_minutes < 60 { 0.20 }
                            else if age_minutes < 180 { 0.10 }
                            else { 0.0 }
                        } else { 0.0 };

                        let final_score = keyword_score + recency_score;

                        if final_score > 0.10 {
                            let match_info = if matched_keywords.is_empty() {
                                "recent".to_string()
                            } else {
                                matched_keywords.join(", ")
                            };
                            matches.push((final_score, text, time, match_info));
                        }
                    }
                }
            }

            if matches.len() < 3 && !keywords.is_empty() {
                println!("Text search found few results, trying vector search...");
                
                let query_vector: Option<Vec<f32>> = {
                    let mut model_lock = state_arc.model.lock().unwrap();
                    if let Some(model) = model_lock.as_mut() {
                        match model.embed(vec![prompt.clone()], None) {
                            Ok(embeddings) => embeddings.first().cloned(),
                            Err(_) => None
                        }
                    } else {
                        None
                    }
                };

                if let Some(q_vec) = query_vector {
                    let mut stmt_vec = conn.prepare(
                        "SELECT ocr_text, vector_json, timestamp FROM screenshots 
                         WHERE vector_json != '' AND ocr_text != '' 
                         ORDER BY timestamp DESC LIMIT 30"
                    ).unwrap();

                    let rows: Vec<(String, String, String)> = stmt_vec.query_map([], |row| {
                        let text: String = row.get(0)?;
                        let vec_json: String = row.get(1)?;
                        let time: String = row.get(2)?;
                        Ok((text, vec_json, time))
                    }).unwrap().filter_map(|r| r.ok()).collect();

                    for (text, vec_json, time) in rows {
                        if text.len() < 20 { continue; }
                        let already_exists = matches.iter().any(|(_, t, _, _)| t == &text);
                        if already_exists { continue; }

                        if let Ok(db_vec) = serde_json::from_str::<Vec<f32>>(&vec_json) {
                            let semantic_score = cosine_similarity(&q_vec, &db_vec);
                            
                            let recency_boost = if let Ok(parsed_time) = chrono::NaiveDateTime::parse_from_str(&time, "%Y-%m-%d %H:%M:%S%.3f") {
                                let age_minutes = (now.naive_local() - parsed_time).num_minutes();
                                if age_minutes < 30 { 0.15 } else { 0.0 }
                            } else { 0.0 };

                            let final_score = semantic_score + recency_boost;
                            if final_score > 0.35 {
                                matches.push((final_score, text, time, "semantic".to_string()));
                            }
                        }
                    }
                }
            }

            matches.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

            if !matches.is_empty() {
                context_text.push_str("\n--- SCREEN HISTORY ---\n");
                for (i, (_score, text, time, match_type)) in matches.iter().take(3).enumerate() {
                    let clean_text = text.replace("\n", " ").replace("  ", " ");
                    let truncate_len = clean_text.len().min(250);
                    context_text.push_str(&format!("{}. [{}] {}: \"{}\"\n", 
                        i+1, time, match_type, &clean_text[..truncate_len]));
                }
                context_text.push_str("----------------------\n");
                println!("Found {} matches. Top: {} ({:.0}%)", matches.len(), matches[0].3, matches[0].0 * 100.0);
            } else {
                println!("No relevant memories found.");
            }
        }

        let mut llm_guard = state_arc.llm.lock().unwrap();

        if let Some(brain) = llm_guard.as_mut() {
            let final_prompt = if context_text.is_empty() {
                prompt
            } else {
                format!(
                    "Based on the user's screen history below, provide a detailed and helpful answer.\n{}\nQuestion: {}\nAnswer:",
                    context_text,
                    prompt
                )
            };

            let _ = brain.generate_response(&final_prompt, |token| {
                let _ = app_handle.emit("ai_token", token);
            });
        } else {
            let _ = app_handle.emit("ai_token", "Error: AI not loaded. Please initialize first.");
        }

        println!("AI done, resuming screenshots.");
        state_arc.is_ai_busy.store(false, Ordering::Release);
        let _ = app_handle.emit("ai_done", true);
    });

    Ok(())
}

fn load_settings_from_path(path: &std::path::Path) -> AppSettings {
    if path.exists() {
        if let Ok(content) = fs::read_to_string(path) {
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
            println!("  Project Recall v0.13.0");
            println!("  Now with RAG Pipeline!");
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
            search_screenshots,
            get_settings,
            save_settings,
            init_ai,
            ask_ai
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}