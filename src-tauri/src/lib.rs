use std::{thread, time::Duration};
use std::fs;
use tauri::{Manager, AppHandle};
use chrono::Local;
use xcap::Monitor;

fn start_background_capture(app: &AppHandle) {
    let app_data = app.path().app_data_dir().expect("Failed to get app data directory");
    let storage_path = app_data.join("screenshots");

    if !storage_path.exists() {
        fs::create_dir_all(&storage_path).expect("Failed to create screenshot directory");
    }

    println!("Screenshot capture started. Saving to: {:?}", storage_path);

    let path_clone = storage_path.clone();

    thread::spawn(move || {
        loop {
            thread::sleep(Duration::from_secs(2));

            let monitors = Monitor::all().unwrap_or_else(|e| {
                eprintln!("Failed to list monitors: {}", e);
                vec![]
            });

            if let Some(monitor) = monitors.first() {
                match monitor.capture_image() {
                    Ok(raw_image) => {
                        let now = Local::now();
                        let filename = format!("{}.png", now.format("%Y-%m-%d_%H-%M-%S-%3f"));
                        let file_path = path_clone.join(&filename);

                        match raw_image.save(&file_path) {
                            Ok(_) => println!("Saved: {}", filename),
                            Err(e) => eprintln!("Failed to save image: {}", e),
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