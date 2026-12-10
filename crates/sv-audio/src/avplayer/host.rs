//! Process hooks the integrator supplies: how worker threads are created and how a title
//! path is mapped to a host file.
//!
//! Workers call exactly one kind of title code: the file replacement's `read_offset` (the
//! demuxer). Every other title callback (allocator, deallocator, open/close/size, events)
//! runs on the calling title thread. Under Kyty the stock AvPlayer runs its demuxer on a
//! guest pthread (`LibKernel::PthreadCreate`), so a title `read_offset` that touches guest
//! thread state needs a guest-capable thread: register a [`WorkerHost`] that creates one.
//! The default host uses `std::thread`, which is enough when the title passes no file
//! replacement or its reader is thread-agnostic.

use std::path::PathBuf;
use std::sync::OnceLock;

/// A worker body.
pub type WorkerBody = Box<dyn FnOnce() + Send + 'static>;

/// A joinable worker.
pub trait WorkerJoin: Send {
    fn join(self: Box<Self>);
}

/// Creates worker threads.
pub trait WorkerHost: Send + Sync {
    fn spawn(&self, name: &'static str, body: WorkerBody) -> Result<Box<dyn WorkerJoin>, String>;
}

struct StdHost;
struct StdJoin(std::thread::JoinHandle<()>);

impl WorkerJoin for StdJoin {
    fn join(self: Box<Self>) {
        if self.0.join().is_err() {
            eprintln!("[avplayer-native] worker panicked");
        }
    }
}

impl WorkerHost for StdHost {
    fn spawn(&self, name: &'static str, body: WorkerBody) -> Result<Box<dyn WorkerJoin>, String> {
        std::thread::Builder::new()
            .name(name.into())
            .spawn(body)
            .map(|h| Box::new(StdJoin(h)) as Box<dyn WorkerJoin>)
            .map_err(|e| format!("spawn {name}: {e}"))
    }
}

static WORKER_HOST: OnceLock<Box<dyn WorkerHost>> = OnceLock::new();

/// Install the worker host. Must happen before the first `sceAvPlayerStart`; returns the host
/// back if one is already installed.
pub fn set_worker_host(host: Box<dyn WorkerHost>) -> Result<(), Box<dyn WorkerHost>> {
    WORKER_HOST.set(host)
}

pub(crate) fn worker_host() -> &'static dyn WorkerHost {
    WORKER_HOST.get_or_init(|| Box::new(StdHost)).as_ref()
}

/// Maps a title path (for example `/app0/movies/x.mp4`) to a host path. Used only when the
/// title passes no file replacement.
pub type PathResolver = fn(&str) -> Option<PathBuf>;

static PATH_RESOLVER: OnceLock<PathResolver> = OnceLock::new();

/// Install the title-path resolver (the executing base's mount table).
pub fn set_path_resolver(resolver: PathResolver) -> Result<(), PathResolver> {
    PATH_RESOLVER.set(resolver)
}

/// Default resolution: `SV_AVPLAYER_APP0` replaces a leading `/app0`; any other path is used
/// as given.
pub(crate) fn resolve_path(title_path: &str) -> Option<PathBuf> {
    if let Some(r) = PATH_RESOLVER.get() {
        return r(title_path);
    }
    if let Some(rest) = title_path.strip_prefix("/app0")
        && let Some(root) = std::env::var_os("SV_AVPLAYER_APP0")
    {
        let mut p = PathBuf::from(root);
        p.extend(rest.split('/').filter(|s| !s.is_empty()));
        return Some(p);
    }
    Some(PathBuf::from(title_path))
}
