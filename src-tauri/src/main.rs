#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod features;

fn main() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("failed to run Worktree");
}
