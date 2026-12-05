#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod befund;
mod commands;
mod config;
mod ladung;

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::read_all,
            commands::test_connection,
            commands::vehicle_status,
            commands::tyre_pressures,
            commands::cell_values,
            commands::clear_dtc,
            commands::clear_all,
            commands::read_times,
            ladung::charge_sessions,
            ladung::charge_fetch,
            config::load_config,
            config::save_config,
            config::load_notice,
            config::save_notice,
            config::load_vehicle,
            config::save_vehicle,
            config::quit_app
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
