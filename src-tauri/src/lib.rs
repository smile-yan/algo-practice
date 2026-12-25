mod problems;
mod runner;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            problems::list_problems,
            problems::get_problem,
            runner::run_problem,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
