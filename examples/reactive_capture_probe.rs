//! On-demand live capture probe: no hardware writes, raw audio or image output.
use rogtui::app::{AmbientCaptureService, AudioCaptureService};
use std::time::{Duration, Instant};

fn main() -> anyhow::Result<()> {
    let mut audio = AudioCaptureService::new();
    let mut ambient = AmbientCaptureService::new();
    let monitor = AudioCaptureService::find_preferred_monitor_source();
    let start = Instant::now();
    audio.start(&monitor);
    ambient.start();
    let deadline = start + Duration::from_secs(4);
    let mut first_frame = None;
    while Instant::now() < deadline {
        if first_frame.is_none() && ambient.get_color().is_some() {
            first_frame = Some(start.elapsed());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    anyhow::ensure!(audio.is_monitoring(), "Audio monitor capture not running");
    anyhow::ensure!(first_frame.is_some(), "No valid ambient frame");
    println!(
        "Monitor worker running; first ambient frame in {} ms",
        first_frame.unwrap().as_millis()
    );
    let stop = Instant::now();
    audio.stop();
    let audio_ms = stop.elapsed().as_millis();
    let stop = Instant::now();
    ambient.stop();
    let ambient_ms = stop.elapsed().as_millis();
    anyhow::ensure!(!audio.is_monitoring() && ambient.get_color().is_none());
    println!("Worker stop: audio {audio_ms} ms, ambient {ambient_ms} ms");
    Ok(())
}
