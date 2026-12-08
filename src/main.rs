#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod core;
mod hymnal;
mod operator;
mod outputs;
mod sample;
mod scripture;

use std::path::PathBuf;

use eframe::egui;

fn main() {
    if let Err(error) = run() {
        eprintln!("ShowSure could not start: {error}");
        let _ = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("ShowSure could not start")
            .set_description(error.to_string())
            .show();
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut data_root = None;
    let mut load_sample = false;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--data-dir") => {
                let path = args.next().ok_or("--data-dir requires a folder path")?;
                data_root = Some(std::path::absolute(PathBuf::from(path))?);
            }
            Some("--sample") => load_sample = true,
            _ => return Err(format!("Unrecognized argument {}", arg.to_string_lossy()).into()),
        }
    }
    if load_sample {
        sample::install(data_root.as_deref())?;
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 720.0])
            .with_min_inner_size([760.0, 480.0]),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "ShowSure",
        options,
        Box::new(move |cc| Ok(Box::new(operator::Operator::new(cc, data_root)))),
    )?;
    Ok(())
}
