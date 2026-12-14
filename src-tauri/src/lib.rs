// LEARN: lib.rs is the crate's entry module (like index.ts); main.rs just calls run().

// LEARN: `mod` declares a child module (a file or folder next to this one). `pub` makes it
// visible outside the crate, which also stops "unused code" warnings for not-yet-called items.
pub mod fs;

// LEARN: #[...] is an attribute, like a decorator. This one is a compile-time macro
// that wraps greet so React can call invoke("greet", { name }).
#[tauri::command]
// LEARN: &str = borrowed, read-only string view (no copy, caller keeps it).
// String = owned, heap-allocated text. We borrow input, return owned output.
fn greet(name: &str) -> String {
    // LEARN: `!` marks a macro (compile-time code gen), here like a template literal.
    // No `return` or `;`: the last expression is the return value.
    format!("Hello, {}! You've been greeted from Rust!", name)
}

// LEARN: cfg_attr applies the attribute only on mobile builds; no-op on desktop.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
// LEARN: pub = exported (like `export`); items are private by default.
pub fn run() {
    // LEARN: builder chain, like fluent JS. Each call takes ownership of the
    // builder and returns it, so no variable is needed.
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        // LEARN: allow-list of commands the frontend may call.
        .invoke_handler(tauri::generate_handler![greet])
        // LEARN: no exceptions in Rust; run() returns Result (Ok | Err) as a value.
        // generate_context! embeds tauri.conf.json at compile time.
        .run(tauri::generate_context!())
        // LEARN: expect() = unwrap Ok, or panic with this message on Err.
        // Fine at startup; our own commands will return Result and use `?`.
        .expect("error while running tauri application");
}
