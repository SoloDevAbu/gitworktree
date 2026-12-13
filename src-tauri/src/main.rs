#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod features;

fn main() {
    tauri::Builder::default()
        .manage(std::sync::Mutex::new(features::Workspace::default()))
        .invoke_handler(tauri::generate_handler![
            features::workspace,
            features::cancel_scan
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Worktree");
}
