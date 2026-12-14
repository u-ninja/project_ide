// LEARN: lib.rs is the crate's entry module (like index.ts); main.rs just calls run().

// LEARN: `mod` declares a child module (a file or folder next to this one). `pub` makes it
// visible outside the crate, which also stops "unused code" warnings for not-yet-called items.
pub mod code_index;
pub mod fs;

// LEARN: cfg_attr applies the attribute only on mobile builds; no-op on desktop.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
// LEARN: pub = exported (like `export`); items are private by default.
pub fn run() {
    // LEARN: builder chain, like fluent JS. Each call takes ownership of the
    // builder and returns it, so no variable is needed.
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        // LEARN: the process plugin gives the frontend `relaunch()`, used after an update installs.
        .plugin(tauri_plugin_process::init())
        // LEARN: `setup` runs once at startup with the app handle. A closure `|app| { .. }` is an
        // arrow function; `?` returns early on error; `Ok(())` is "success, no value" (void).
        .setup(|app| {
            // LEARN: `#[cfg(desktop)]` compiles the next statement only for desktop targets
            // (like a build-time `if`). The updater does not exist on mobile.
            #[cfg(desktop)]
            app.handle().plugin(tauri_plugin_updater::Builder::new().build())?;
            let _ = app; // silences "unused" on non-desktop builds
            Ok(())
        })
        // LEARN: `manage` stores one shared value; commands ask for it with `State<'_, T>`.
        .manage(fs::state::ProjectState::default())
        // LEARN: the index controller is shared app state too; commands read it with `State<'_, T>`.
        .manage(code_index::state::IndexController::default())
        // LEARN: allow-list of commands the frontend may call (`invoke("read_file", ..)`).
        .invoke_handler(tauri::generate_handler![
            fs::commands::open_project,
            fs::commands::list_dir,
            fs::commands::read_file,
            fs::commands::write_file,
            code_index::commands::index_status,
            code_index::commands::search_text,
            code_index::commands::search_symbols,
            code_index::commands::symbol_usages,
        ])
        // LEARN: no exceptions in Rust; run() returns Result (Ok | Err) as a value.
        // generate_context! embeds tauri.conf.json at compile time.
        .run(tauri::generate_context!())
        // LEARN: expect() = unwrap Ok, or panic with this message on Err.
        // Fine at startup; our own commands return Result and use `?`.
        .expect("error while running tauri application");
}
