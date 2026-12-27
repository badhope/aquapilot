//! Service bootstrap: open the queue, recover interrupted work, start the
//! worker, and serve HTTP.

use std::error::Error;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

use tokio::net::TcpListener;

use crate::api::build_router_with;
use crate::calibration::spawn_calibration_worker;
use crate::field_watchdog::FieldDeadmanWatchdog;
use crate::security::Security;
use crate::store::Store;
use crate::watchdog::Watchdog;
use crate::worker::spawn_worker;

#[derive(Debug, Clone)]
pub struct ServiceConfig {
    pub bind: String,
    pub db_path: String,
    pub queue_capacity: usize,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            bind: "127.0.0.1:5173".to_owned(),
            db_path: "aquapilot.sqlite".to_owned(),
            queue_capacity: 32,
        }
    }
}

/// Resolve a database path before deriving its lock file. Two paths that
/// point at the same SQLite file through a symlink must contend for one lock,
/// otherwise both instances can recover and mutate the same queue.
fn lock_path(db_path: &str) -> PathBuf {
    let path = PathBuf::from(db_path);
    let normalized = std::fs::canonicalize(&path).or_else(|_| {
        // The database may not exist yet; canonicalize its parent instead.
        let parent = path.parent().unwrap_or_else(|| std::path::Path::new("."));
        std::fs::canonicalize(parent)
            .map(|parent| parent.join(path.file_name().unwrap_or_default()))
    });
    let normalized = normalized.unwrap_or(path);
    PathBuf::from(format!("{}.lock", normalized.display()))
}

#[cfg(unix)]
struct InstanceLock {
    file: std::fs::File,
    path: PathBuf,
}

#[cfg(unix)]
impl InstanceLock {
    fn acquire(db_path: &str) -> Result<Self, Box<dyn Error + Send + Sync>> {
        use std::os::unix::io::AsRawFd;

        let path = lock_path(db_path);
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)?;
        // flock is released automatically when the process dies, so a SIGKILL
        // or crash cannot leave a lock that blocks the next start. The lock file
        // itself is intentionally left in place: unlinking a locked file would
        // let a second process lock a fresh inode at the same path.
        let acquired = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        if acquired != 0 {
            let error = std::io::Error::last_os_error();
            return Err(format!(
                "another AquaPilot instance is using this database (lock {}: {error})",
                path.display()
            )
            .into());
        }
        file.set_len(0)?;
        writeln!(file, "{}", std::process::id())?;
        file.flush()?;
        Ok(Self { file, path })
    }
}

#[cfg(unix)]
impl Drop for InstanceLock {
    fn drop(&mut self) {
        use std::os::unix::io::AsRawFd;
        // `file` is still open here; closing it releases the lock. Explicitly
        // unlocking first keeps this deterministic for tests.
        let _ = unsafe { libc::flock(self.file.as_raw_fd(), libc::LOCK_UN) };
        let _ = &self.path;
    }
}

#[cfg(not(unix))]
struct InstanceLock {
    path: PathBuf,
    pid: u32,
}

#[cfg(not(unix))]
impl InstanceLock {
    fn acquire(db_path: &str) -> Result<Self, Box<dyn Error + Send + Sync>> {
        let path = lock_path(db_path);
        let pid = std::process::id();
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|error| {
                format!(
                    "could not create database lock {}: {error}; remove it only after confirming no service is running",
                    path.display()
                )
            })?;
        writeln!(file, "{pid}")?;
        file.flush()?;
        Ok(Self { path, pid })
    }
}

#[cfg(not(unix))]
impl Drop for InstanceLock {
    fn drop(&mut self) {
        if let Ok(contents) = std::fs::read_to_string(&self.path) {
            if contents
                .lines()
                .next()
                .and_then(|line| line.parse::<u32>().ok())
                == Some(self.pid)
            {
                let _ = std::fs::remove_file(&self.path);
            }
        }
    }
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut terminate) => {
                tokio::select! {
                    _ = tokio::signal::ctrl_c() => {}
                    _ = terminate.recv() => {}
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not install SIGTERM handler; listening for Ctrl-C only");
                let _ = tokio::signal::ctrl_c().await;
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

/// Maximum time to drain in-flight HTTP connections after SIGINT/SIGTERM.
/// Long-lived SSE streams cannot pin container shutdown forever; after this
/// bound the process exits and the next start recovers queued/running work.
const SHUTDOWN_GRACE: Duration = Duration::from_secs(10);

pub fn serve(config: ServiceConfig) -> Result<(), Box<dyn Error + Send + Sync>> {
    let _instance_lock = InstanceLock::acquire(&config.db_path)?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        // Bind before touching the database. If the port is already in use,
        // a failed `serve` must not recover/claim experiments or mutate the
        // queue on its way out.
        let listener = TcpListener::bind(&config.bind).await?;
        let store = Store::open(&config.db_path, config.queue_capacity)?;
        store.recover()?;
        let _worker = spawn_worker(store.clone());
        spawn_calibration_worker(store.clone());
        let watchdog = Watchdog::new(store.clone());
        watchdog.spawn();
        FieldDeadmanWatchdog::new(store.clone()).spawn();
        let security = Security::from_env();
        tracing::info!(bind = %config.bind, db = %config.db_path, "aquapilot service listening");

        let (signal_tx, mut signal_rx) = tokio::sync::watch::channel(false);
        let shutdown = async move {
            shutdown_signal().await;
            tracing::info!(
                grace_seconds = SHUTDOWN_GRACE.as_secs(),
                "shutdown signal received; draining HTTP connections"
            );
            let _ = signal_tx.send(true);
        };
        let drain_timeout = async move {
            let _ = signal_rx.wait_for(|signalled| *signalled).await;
            tokio::time::sleep(SHUTDOWN_GRACE).await;
        };
        let app = build_router_with(store, security, Some(watchdog));
        let server = axum::serve(listener, app).with_graceful_shutdown(shutdown);
        tokio::select! {
            result = server => {
                result?;
            }
            _ = drain_timeout => {
                tracing::warn!(
                    grace_seconds = SHUTDOWN_GRACE.as_secs(),
                    "graceful shutdown timed out; exiting with in-flight work recoverable on restart"
                );
            }
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_instance_cannot_lock_the_same_database() {
        let base = std::env::temp_dir().join(format!(
            "aquapilot-lock-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or_default()
        ));
        let path = base.to_str().expect("utf8 temp path");
        let first = InstanceLock::acquire(path).expect("first lock");
        assert!(
            InstanceLock::acquire(path).is_err(),
            "second lock must fail"
        );
        drop(first);
        let third = InstanceLock::acquire(path).expect("lock after release");
        drop(third);
        let _ = std::fs::remove_file(format!("{path}.lock"));
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_database_paths_share_one_lock() {
        let base = std::env::temp_dir().join(format!(
            "aquapilot-lock-symlink-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or_default()
        ));
        let real = base.join("queue.sqlite");
        let link = base.join("queue-link.sqlite");
        std::fs::create_dir_all(&base).expect("temp directory");
        std::fs::write(&real, b"").expect("placeholder db");
        std::os::unix::fs::symlink(&real, &link).expect("symlink");
        let first = InstanceLock::acquire(real.to_str().expect("utf8")).expect("first lock");
        assert!(
            InstanceLock::acquire(link.to_str().expect("utf8")).is_err(),
            "symlink must contend for the real database lock"
        );
        drop(first);
        let _ = std::fs::remove_file(lock_path(real.to_str().expect("utf8")));
        let _ = std::fs::remove_dir_all(&base);
    }
}
