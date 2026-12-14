#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod features;

fn main() {
    tauri::Builder::default()
        .manage(std::sync::Mutex::new(features::Workspace::default()))
        .on_window_event(|window, event| {
            use tauri::Manager;
            if window.label() == "main" && matches!(event, tauri::WindowEvent::Destroyed) {
                if let Ok(mut w) = window
                    .state::<std::sync::Mutex<features::Workspace>>()
                    .lock()
                {
                    w.lock()
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            features::workspace,
            features::cancel_scan
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Worktree");
}
