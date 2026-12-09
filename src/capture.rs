//! Lifecycle of a single worker-owned capture subprocess.
//! Stop can terminate a blocked reader without using a raw PID.
use std::{
    io::{self, Read},
    process::{Child, ChildStdout, Command, ExitStatus, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

#[derive(Clone, Default)]
pub(crate) struct CaptureProcess(Arc<Mutex<Option<Child>>>);

impl CaptureProcess {
    pub(crate) fn spawn(
        &self,
        running: &AtomicBool,
        command: &mut Command,
    ) -> io::Result<ChildStdout> {
        let mut slot = self
            .0
            .lock()
            .map_err(|_| io::Error::other("capture lock poisoned"))?;
        if !running.load(Ordering::Relaxed) || slot.is_some() {
            return Err(io::Error::other("capture stopped or already active"));
        }
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::other("missing capture stdout"));
        };
        *slot = Some(child);
        Ok(stdout)
    }

    pub(crate) fn terminate(&self) {
        if let Ok(mut slot) = self.0.lock() {
            if let Some(mut child) = slot.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    // Never hold the lock during a blocking wait. Stop remains able to kill
    // a child which has closed stdout but is still alive.
    fn finish(&self, running: &AtomicBool) -> io::Result<ExitStatus> {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            {
                let mut slot = self
                    .0
                    .lock()
                    .map_err(|_| io::Error::other("capture lock poisoned"))?;
                let child = slot
                    .as_mut()
                    .ok_or_else(|| io::Error::other("capture stopped"))?;
                if let Some(status) = child.try_wait()? {
                    *slot = None;
                    return Ok(status);
                }
            }
            if !running.load(Ordering::Relaxed) || Instant::now() >= deadline {
                self.terminate();
                return Err(io::Error::other("capture did not exit"));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    pub(crate) fn read_frame(
        &self,
        running: &AtomicBool,
        command: &mut Command,
        buffer: &mut Vec<u8>,
    ) -> io::Result<()> {
        const MAX_FRAME_BYTES: u64 = 1024 * 1024;
        buffer.clear();
        let stdout = self.spawn(running, command)?;
        let result = stdout.take(MAX_FRAME_BYTES + 1).read_to_end(buffer);
        if result.is_err() || buffer.len() as u64 > MAX_FRAME_BYTES {
            self.terminate();
            return Err(io::Error::other("capture failed or exceeded frame limit"));
        }
        match self.finish(running) {
            Ok(status) if status.success() => Ok(()),
            _ => {
                self.terminate();
                Err(io::Error::other("capture command failed"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn termination_unblocks_reader_and_reaps_child() {
        let running = AtomicBool::new(true);
        let capture = CaptureProcess::default();
        let mut stdout = capture
            .spawn(&running, Command::new("sleep").arg("30"))
            .unwrap();
        let reader = std::thread::spawn(move || {
            let mut bytes = [0; 1];
            stdout.read(&mut bytes).unwrap()
        });
        let start = Instant::now();
        running.store(false, Ordering::Relaxed);
        capture.terminate();
        assert_eq!(reader.join().unwrap(), 0);
        assert!(start.elapsed() < Duration::from_secs(2));
        assert!(capture.0.lock().unwrap().is_none());
    }
    #[test]
    fn frame_capture_reuses_buffer_and_reports_failure() {
        let running = AtomicBool::new(true);
        let capture = CaptureProcess::default();
        let mut buffer = Vec::with_capacity(128);
        capture
            .read_frame(&running, Command::new("printf").arg("abc"), &mut buffer)
            .unwrap();
        assert_eq!(buffer, b"abc");
        let cap = buffer.capacity();
        capture
            .read_frame(&running, Command::new("printf").arg("d"), &mut buffer)
            .unwrap();
        assert_eq!(buffer, b"d");
        assert_eq!(buffer.capacity(), cap);
        assert!(capture
            .read_frame(&running, &mut Command::new("false"), &mut buffer)
            .is_err());
        assert!(capture.0.lock().unwrap().is_none());
    }
}
