#[cfg(target_os = "horizon")]
mod ui;

fn main() {
    #[cfg(target_os = "horizon")]
    ui::run();
    #[cfg(not(target_os = "horizon"))]
    eprintln!("This program runs on a Nintendo 3DS. Build it with ./build.sh");
}
