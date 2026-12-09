//! Repeatable mock dashboard benchmark (no hardware control).
use ratatui::{backend::TestBackend, Terminal};
use rogtui::{app::AppState, backend::mock::MockBackend, ui::render_ui};
use std::{
    hash::{Hash, Hasher},
    hint::black_box,
    time::Instant,
};

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    let mut app = AppState::new(MockBackend::new()).await?;
    app.cpu_temp_history = (0..60).map(|i| 45 + (i * 7 % 35)).collect();
    app.gpu_temp_history = (0..60).map(|i| 40 + (i * 3 % 30)).collect();
    for (w, h) in [(80, 24), (104, 30), (200, 50)] {
        let mut term = Terminal::new(TestBackend::new(w, h))?;
        term.draw(|f| render_ui(f, &app))?;
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for cell in term.backend().buffer().content() {
            cell.symbol().hash(&mut hasher);
            format!("{:?}", cell.style()).hash(&mut hasher);
        }
        println!("size={w}x{h} buffer_hash={:016x}", hasher.finish());
        let mut times = Vec::with_capacity(5);
        for _ in 0..5 {
            let now = Instant::now();
            for _ in 0..300 {
                term.draw(|f| render_ui(f, black_box(&app)))?;
            }
            times.push(now.elapsed().as_micros());
        }
        times.sort_unstable();
        println!("300 frames us: {times:?}; median={}", times[2]);
    }
    Ok(())
}
