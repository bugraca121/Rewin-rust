#![windows_subsystem = "windows"]
mod app;
mod audio;
mod capture;
#[cfg(test)]
mod check;
mod cloud;
mod cs2;
mod denoise;
mod draw;
mod games;
mod i18n;
mod library;
mod markers;
mod player;
mod social;
mod ui;
mod upload;
mod youtube;

fn wide(t: &str) -> Vec<u16> {
    t.encode_utf16().chain(Some(0)).collect()
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--social-worker") {
        if social::worker().is_err() {
            std::process::exit(1);
        }
        return;
    }
    if let Err(e) = ui::run() {
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::*;
            MessageBoxW(
                std::ptr::null_mut(),
                wide(&format!("{e:#}")).as_ptr(),
                wide("Rewin").as_ptr(),
                MB_ICONERROR,
            );
        }
    }
}
