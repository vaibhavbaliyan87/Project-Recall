use std::{thread, time::Duration};
use std::fs;
use tauri::{Manager, AppHandle};
use chrono::Local;
use xcap::Monitor;
use sha2::{Sha256, Digest};

fn start_background_capture(app: &AppHandle) {
    let app_data = app.path().app_data_dir().expect("Failed to get app data directory");
    let storage_path = app_data.join("screenshots");

    if !storage_path.exists() {
        fs::create_dir_all(&storage_path).expect("Failed to create screenshot directory");
    }

    println!("Screenshot capture started with deduplication. Saving to: {:?}", storage_path);

    let path_clone = storage_path.clone();

    thread::spawn(move || {
        let mut last_hash: String = String::new();

        loop {
            thread::sleep(Duration::from_secs(2));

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
                                    println!("New screen saved: {} | Hash: {}...", filename, &current_hash[..8]);
                                    last_hash = current_hash;
                                }
                                Err(e) => eprintln!("Failed to save image: {}", e),
                            }
                        } else {
                            println!("Skipped (duplicate screen)");
                        }
                    }
                    Err(e) => eprintln!("Failed to capture image: {}", e),
                }
            }
        }
    });
}

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! Welcome to Project Recall.", name)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            println!("Project Recall starting...");
            start_background_capture(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![greet])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}