//! Cooperative pause only at a recoverable draw omission. Never returns
//! a dispatch status or changes the engine's next operation.
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io,
    path::PathBuf,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};
use sv_core::startup_guard_log::{log_now, observe_once};

struct Session {
    dir: PathBuf,
    filter: String,
    timeout: Duration,
    sequence: u64,
    armed: bool,
}

impl Session {
    fn open() -> Option<Mutex<Self>> {
        let dir = PathBuf::from(std::env::var_os("SV_DRAW_BREAK_DIR")?);
        let filter = std::env::var("SV_DRAW_BREAK").ok()?;
        let seconds = std::env::var("SV_DRAW_BREAK_SECONDS")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(30)
            .clamp(1, 300);
        Some(Mutex::new(Self {
            dir,
            filter,
            timeout: Duration::from_secs(seconds),
            sequence: 0,
            armed: true,
        }))
    }

    fn pause(&mut self, line: &str) -> io::Result<()> {
        if !self.armed || (self.filter != "*" && !line.contains(&self.filter)) {
            return Ok(());
        }
        // Fail open on diagnostic I/O errors or timeout. Only step re-arms.
        self.armed = false;
        self.sequence += 1;
        let ticket = format!("{}-{}", std::process::id(), self.sequence);
        let path = |suffix: &str| self.dir.join(format!("{ticket}.{suffix}"));
        let detail = line.chars().take(4096).collect::<String>();
        fs::write(path("tmp"), format!("{ticket}\n{detail}\n"))?;
        fs::rename(path("tmp"), self.dir.join("hit.txt"))?;
        log_now(&format!("SkylineVice draw paused {ticket} {detail}"));
        let start = Instant::now();
        let resume = path("continue");
        let step = path("step");
        let action = loop {
            if resume.try_exists()? {
                break "continue";
            }
            if step.try_exists()? {
                break "step";
            }
            if start.elapsed() >= self.timeout {
                break "timeout";
            }
            std::thread::sleep(Duration::from_millis(25));
        };
        fs::write(path("done"), action)?;
        self.armed = action == "step";
        log_now(&format!("SkylineVice draw resumed {ticket} {action}"));
        Ok(())
    }
}

pub(crate) fn skipped(site: &'static str, key: impl Hash, describe: impl FnOnce() -> String) {
    static SESSION: OnceLock<Option<Mutex<Session>>> = OnceLock::new();
    let mut hash = DefaultHasher::new();
    key.hash(&mut hash);
    observe_once(site, hash.finish(), || {
        let detail = describe();
        if let Some(session) = SESSION.get_or_init(Session::open) {
            if let Ok(mut session) = session.lock() {
                if let Err(e) = session.pause(&format!("{site} {detail}")) {
                    log_now(&format!("SkylineVice draw pause disabled {e}"));
                }
            }
        }
        detail
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ticket_scope_step_continue_and_timeout() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!(
            "sv-hit-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir)?;
        let mut session = Session {
            dir: dir.clone(),
            filter: "caster".into(),
            timeout: Duration::ZERO,
            sequence: 0,
            armed: true,
        };
        let file = |suffix: &str| dir.join(format!("{}-{suffix}", std::process::id()));
        session.pause("other")?;
        assert_eq!(session.sequence, 0);
        fs::write(file("1.step"), "")?;
        session.pause("caster one")?;
        assert!(session.armed);
        session.pause("caster two")?;
        assert_eq!(fs::read_to_string(file("2.done"))?, "timeout");
        assert!(!session.armed);
        session.armed = true;
        fs::write(file("3.continue"), "")?;
        session.pause("caster three")?;
        session.pause("caster four")?;
        assert_eq!(session.sequence, 3);
        assert_eq!(fs::read_to_string(file("3.done"))?, "continue");
        fs::remove_dir_all(dir)
    }
}
