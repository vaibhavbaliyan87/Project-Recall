use std::{thread, time::Duration};
use std::fs;
use std::sync::Arc;
use tauri::{Manager, AppHandle};
use chrono::Local;
use xcap::Monitor;
use sha2::{Sha256, Digest};
use std::sync::atomic::{AtomicBool, Ordering};

struct AppState {
    is_recording_video: AtomicBool,
}

fn start_background_capture(app: &AppHandle, state: Arc<AppState>) {
    let app_data = app.path().app_data_dir().expect("Failed to get app data directory");
    let storage_path = app_data.join("screenshots");

    if !storage_path.exists() {
        fs::create_dir_all(&storage_path).expect("Failed to create screenshot directory");
    }

    println!("Screenshot capture started with state management. Saving to: {:?}", storage_path);

    let path_clone = storage_path.clone();

    thread::spawn(move || {
        let mut last_hash: String = String::new();
        let mut was_paused = false;

        loop {
            thread::sleep(Duration::from_secs(2));

            let is_paused = state.is_recording_video.load(Ordering::Relaxed);
            
            if is_paused {
                if !was_paused {
                    println!("Video is recording. Screenshots paused.");
                    was_paused = true;
                }
                continue;
            }

            if was_paused {
                println!("Recording stopped. Resuming screenshots.");
                was_paused = false;
            }

            let monitors = Monitor::all().unwrap_or_else(|e| {
                eprintln!("Failed to list monitors: {}", e);
                vec![]
            });

            if let Some(monitor) = monitors.first() {
                match monitor.capture_image() {
                    Ok(raw_image) => {
                        let mut hasher = Sha256::new();
                        hasher.update(raw_image.as_raw());
                        let result = hasher.finalize();
                        let current_hash = format!("{:x}", result);

                        if current_hash != last_hash {
                            let now = Local::now();
                            let filename = format!("{}.png", now.format("%Y-%m-%d_%H-%M-%S-%3f"));
                            let file_path = path_clone.join(&filename);

                            match raw_image.save(&file_path) {
                                Ok(_) => {
                                    println!("Saved: {} | Hash: {}...", filename, &current_hash[..8]);
                                    last_hash = current_hash;
                                }
                                Err(e) => eprintln!("Failed to save image: {}", e),
                            }
                        } else {
                            println!("Skipped (duplicate)");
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
    let current = state.is_recording_video.load(Ordering::Relaxed);
    let new_state = !current;
    state.is_recording_video.store(new_state, Ordering::Relaxed);
    
    if new_state {
        println!("VIDEO MODE ON - Screenshots paused");
    } else {
        println!("VIDEO MODE OFF - Screenshots resumed");
    }
    
    new_state
}

#[tauri::command]
fn get_recording_state(state: tauri::State<Arc<AppState>>) -> bool {
    state.is_recording_video.load(Ordering::Relaxed)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            println!("Project Recall starting with State Manager...");

            let state = Arc::new(AppState {
                is_recording_video: AtomicBool::new(false),
            });

            app.manage(state.clone());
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