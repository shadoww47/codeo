// Windows: no console window behind the GUI.
#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    if let Err(e) = kryptx::run_desktop() {
        eprintln!("Kryptx could not start: {e}");
    }
}
