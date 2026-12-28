mod clean;
mod disks;
mod duplicates;
mod history;
mod junk;
mod projects;
mod scan;
mod titlebar;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(scan::ScanState::default())
        .manage(projects::Listing::default())
        .manage(junk::Listing::default())
        .manage(duplicates::Duplicates::default())
        .invoke_handler(tauri::generate_handler![
            disks::list_disks,
            scan::start_scan,
            scan::cancel_scan,
            scan::get_node,
            scan::reveal,
            scan::biggest_files,
            scan::search_files,
            scan::full_path,
            scan::bin::remove_node,
            duplicates::find_duplicates,
            duplicates::cancel_duplicates,
            duplicates::remove_duplicates,
            duplicates::reveal_duplicate,
            projects::find_projects,
            projects::remove_items,
            clean::removed_items,
            history::list_scans,
            history::compare_scans,
            junk::find_junk,
            junk::remove_junk,
            projects::reveal_item,
            titlebar::set_titlebar,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start Diskpan");
}
