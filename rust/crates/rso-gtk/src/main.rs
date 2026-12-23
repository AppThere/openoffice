//! `rso-writer`: Writer in a GTK 4 window.

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    rso_gtk::app::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("rso-writer: the GTK front end is built on Linux only.");
    std::process::exit(1);
}
