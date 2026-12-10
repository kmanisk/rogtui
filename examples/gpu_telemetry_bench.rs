//! Read-only NVIDIA telemetry and lifecycle check. Run only with the GPU already active.
use rogtui::backend::{real::RealBackend, Backend};
use std::time::{Duration, Instant};

fn nvml_mapped() -> anyhow::Result<bool> {
    Ok(std::fs::read_to_string("/proc/self/maps")?.contains("libnvidia-ml.so"))
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    let resident =
        std::env::var_os("ROGTUI_NVML_RESIDENT").as_deref() == Some(std::ffi::OsStr::new("1"));
    let backend = RealBackend::connect().await?;
    anyhow::ensure!(!nvml_mapped()?, "NVML loaded during connection");
    let quiet = backend.read_sensors_with_gpu(false).await?;
    anyhow::ensure!(!nvml_mapped()?, "NVML loaded when telemetry not requested");
    anyhow::ensure!(quiet.gpu_temp_c.is_none(), "Unexpected GPU temperature");
    anyhow::ensure!(
        quiet.dgpu_power_state == "active",
        "GPU is not already active"
    );
    for i in 0..4 {
        let start = Instant::now();
        let s = backend.read_sensors().await?;
        anyhow::ensure!(s.gpu_temp_c.is_some(), "No GPU temperature");
        anyhow::ensure!(s.gpu_usage_percent.is_some(), "No GPU utilization");
        anyhow::ensure!(s.gpu_power_w.is_some(), "No GPU power");
        anyhow::ensure!(nvml_mapped()? == resident, "Unexpected NVML mapping");
        println!(
            "sample {i}: temp={:?} usage={:?} power={:?} read_us={} resident={resident}",
            s.gpu_temp_c,
            s.gpu_usage_percent,
            s.gpu_power_w,
            start.elapsed().as_micros()
        );
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    backend.release_gpu_telemetry();
    anyhow::ensure!(!nvml_mapped()?, "NVML still mapped after release");
    println!("PASS: lazy startup, valid telemetry, release on demand");
    Ok(())
}
