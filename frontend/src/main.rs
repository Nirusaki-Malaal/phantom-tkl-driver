mod device;
mod model;
mod playback;
mod ui;

fn main() -> std::process::ExitCode {
    let code = ui::run();
    std::process::ExitCode::from(u8::from(code))
}
