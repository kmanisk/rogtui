//! Read-only live telemetry benchmark. Does not change any hardware settings.
use rogtui::backend::{real::RealBackend, Backend};
use std::{
    hint::black_box,
    time::{Duration, Instant},
};

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    let backend = RealBackend::connect().await?;
    // Warm the read path; the subsequent one-second spacing matches the TUI.
    black_box(backend.read_sensors().await?);
    let mut durations = Vec::with_capacity(8);
    for _ in 0..8 {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let started = Instant::now();
        let sensors = black_box(backend.read_sensors().await?);
        let elapsed = started.elapsed().as_micros();
        durations.push(elapsed);
        println!(
            "sample_us={elapsed} overdrive={:?} auto_brightness={:?}",
            sensors.panel_overdrive, sensors.screen_auto_brightness
        );
    }
    durations.sort_unstable();
    let median = (durations[3] + durations[4]) / 2;
    println!(
        "min_us={} median_us={} max_us={}",
        durations[0], median, durations[7]
    );
    Ok(())
}
