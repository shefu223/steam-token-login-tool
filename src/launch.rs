use std::sync::Mutex;
use std::time::{Duration, Instant};

const BUSY: &str = "Steam is already opening.";
const COOLDOWN: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct LaunchGate(Mutex<Option<Instant>>);

impl LaunchGate {
    pub fn run(&self, open: impl FnOnce() -> Result<(), &'static str>) -> Result<(), &'static str> {
        let mut last = self.0.try_lock().map_err(|_| BUSY)?;
        if last.is_some_and(|time| time.elapsed() < COOLDOWN) {
            return Err(BUSY);
        }
        open()?;
        *last = Some(Instant::now());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_overlap_and_fast_repeats() {
        let gate = LaunchGate::default();
        gate.run(|| {
            assert_eq!(gate.run(|| panic!()), Err(BUSY));
            Ok(())
        })
        .unwrap();
        assert_eq!(gate.run(|| panic!()), Err(BUSY));
        *gate.0.lock().unwrap() = Some(Instant::now() - COOLDOWN);
        assert!(gate.run(|| Ok(())).is_ok());
    }

    #[test]
    fn allows_retry_after_failure() {
        let gate = LaunchGate::default();
        assert_eq!(gate.run(|| Err("missing")), Err("missing"));
        assert!(gate.run(|| Ok(())).is_ok());
    }
}
