mod leg_sim;
mod optimizer;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .manage(optimizer::OptimizerState::default())
        .manage(leg_sim::LegSimState::default())
        .invoke_handler(tauri::generate_handler![
            optimizer::optimizer_open,
            optimizer::optimizer_current,
            optimizer::optimizer_close,
            optimizer::optimizer_mesh,
            optimizer::optimizer_orient,
            optimizer::optimizer_export,
            optimizer::analysis::optimizer_screen,
            optimizer::analysis::optimizer_apply_candidate,
            optimizer::analysis::optimizer_suggest,
            optimizer::analysis::optimizer_overhang,
            optimizer::analysis::optimizer_symmetry,
            optimizer::native::optimizer_native_status,
            optimizer::native::optimizer_open_native,
            leg_sim::leg_sim_start,
            leg_sim::leg_sim_poll,
            leg_sim::leg_sim_stop,
            leg_sim::leg_sim_evaluate,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Dhorix Prints");
}
