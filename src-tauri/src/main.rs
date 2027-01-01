#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
fn main() {
    if std::env::args().any(|arg| arg == "--background") {
        nebulatrack_lib::run_background();
    } else {
        nebulatrack_lib::run();
    }
}
