//! The first launch listens for show requests before opening any player or window.

use crate::AppResult;
use platform::Event;
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
};

pub struct Instance {
    event: Arc<Event>,
    stopping: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Instance {
    /// Keep the guard until exit. A second launch wakes the owner and returns None.
    pub fn acquire(
        directory: &Path,
        show: impl Fn() + Send + Sync + 'static,
    ) -> AppResult<Option<Self>> {
        let Some(event) = Event::acquire(directory)? else {
            return Ok(None);
        };
        let event = Arc::new(event);
        let stopping = Arc::new(AtomicBool::new(false));
        let worker = {
            let event = event.clone();
            let stopping = stopping.clone();
            thread::Builder::new()
                .name("liver-instance".into())
                .spawn(move || {
                    while event.wait() && !stopping.load(Ordering::Acquire) {
                        show();
                    }
                })?
        };
        Ok(Some(Self {
            event,
            stopping,
            worker: Some(worker),
        }))
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::Release);
        let _ = self.event.signal();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(windows)]
mod platform {
    use std::{
        fs,
        hash::{DefaultHasher, Hash, Hasher},
        io,
        os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
        path::Path,
    };
    use windows_sys::Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, GetLastError, WAIT_OBJECT_0},
        System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject},
    };

    pub(super) struct Event(OwnedHandle);

    impl Event {
        pub(super) fn acquire(directory: &Path) -> io::Result<Option<Self>> {
            fs::create_dir_all(directory)?;
            let mut key = DefaultHasher::new();
            directory.canonicalize()?.hash(&mut key);
            let name: Vec<_> = format!("Local\\LiveR-{:016x}\0", key.finish())
                .encode_utf16()
                .collect();
            // SAFETY: name is NUL-terminated. Create-or-open elects one owner atomically.
            let raw = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };
            if raw.is_null() {
                return Err(io::Error::last_os_error());
            }
            let exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
            // SAFETY: CreateEventW returned a fresh handle owned by this caller.
            let event = Self(unsafe { OwnedHandle::from_raw_handle(raw) });
            if exists {
                event.signal()?;
                return Ok(None);
            }
            Ok(Some(event))
        }

        pub(super) fn signal(&self) -> io::Result<()> {
            // SAFETY: the owned event remains open throughout the call.
            if unsafe { SetEvent(self.0.as_raw_handle()) } == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        }

        pub(super) fn wait(&self) -> bool {
            // SAFETY: the worker holds the event until the wait completes.
            unsafe { WaitForSingleObject(self.0.as_raw_handle(), INFINITE) == WAIT_OBJECT_0 }
        }
    }
}

#[cfg(unix)]
mod platform {
    use std::{
        fs::{self, File, TryLockError},
        io::{self, ErrorKind},
        os::unix::{
            fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt},
            net::UnixDatagram,
        },
        path::{Path, PathBuf},
    };

    pub(super) struct Event {
        path: PathBuf,
        inode: u64,
        receiver: UnixDatagram,
        sender: UnixDatagram,
        _owner: File,
    }

    impl Event {
        pub(super) fn acquire(directory: &Path) -> io::Result<Option<Self>> {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(directory)?;
            // Hold the directory lock until the elected owner has bound its socket.
            let gate = File::open(directory)?;
            gate.lock()?;
            let owner = File::options()
                .create(true)
                .append(true)
                .mode(0o600)
                .open(directory.join("instance.lock"))?;
            let path = directory.join("show.sock");
            let sender = UnixDatagram::unbound()?;
            sender.set_nonblocking(true)?;
            match owner.try_lock() {
                Err(TryLockError::WouldBlock) => {
                    // A full queue already has a wake pending.
                    if let Err(e) = sender.send_to(b"show", &path)
                        && e.kind() != ErrorKind::WouldBlock
                    {
                        return Err(e);
                    }
                    return Ok(None);
                }
                Err(TryLockError::Error(e)) => return Err(e),
                Ok(()) => {}
            }
            if path
                .symlink_metadata()
                .is_ok_and(|m| m.file_type().is_socket())
            {
                fs::remove_file(&path)?;
            }
            let receiver = UnixDatagram::bind(&path)?;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
            sender.connect(&path)?;
            Ok(Some(Self {
                inode: path.symlink_metadata()?.ino(),
                path,
                receiver,
                sender,
                _owner: owner,
            }))
        }

        pub(super) fn signal(&self) -> io::Result<()> {
            self.sender.send(b"show").map(|_| ())
        }

        pub(super) fn wait(&self) -> bool {
            loop {
                match self.receiver.recv(&mut [0; 4]) {
                    Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                    result => return result.is_ok(),
                }
            }
        }
    }

    impl Drop for Event {
        fn drop(&mut self) {
            if self
                .path
                .symlink_metadata()
                .is_ok_and(|m| m.file_type().is_socket() && m.ino() == self.inode)
            {
                let _ = fs::remove_file(&self.path);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Instance;
    use std::{
        env,
        path::Path,
        process::Command,
        sync::{Barrier, mpsc},
        thread,
        time::Duration,
    };

    #[test]
    fn second_process_wakes_manager_then_exit_allows_relaunch() {
        const CHILD: &str = "LIVER_TEST_SECONDARY_DIRECTORY";
        if let Some(directory) = env::var_os(CHILD) {
            assert!(
                Instance::acquire(Path::new(&directory), || {})
                    .unwrap()
                    .is_none()
            );
            return;
        }

        let temp = tempfile::tempdir().unwrap();
        let directory = temp.path().join("Hình nền");
        let (tx, rx) = mpsc::channel();
        let primary = Instance::acquire(&directory, move || tx.send(()).unwrap())
            .unwrap()
            .unwrap();
        let output = Command::new(env::current_exe().unwrap())
            .args([
                "--exact",
                "instance::tests::second_process_wakes_manager_then_exit_allows_relaunch",
            ])
            .env(CHILD, &directory)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        rx.recv_timeout(Duration::from_secs(3)).unwrap();
        drop(primary);
        assert!(rx.try_recv().is_err());
        assert!(Instance::acquire(&directory, || {}).unwrap().is_some());
    }

    #[test]
    fn simultaneous_launches_elect_one_manager_and_wake_it() {
        let temp = tempfile::tempdir().unwrap();
        let start = Barrier::new(8);
        let (tx, rx) = mpsc::channel();
        let managers = thread::scope(|scope| {
            let launches: Vec<_> = (0..8)
                .map(|_| {
                    scope.spawn(|| {
                        let tx = tx.clone();
                        start.wait();
                        Instance::acquire(temp.path(), move || tx.send(()).unwrap()).unwrap()
                    })
                })
                .collect();
            launches
                .into_iter()
                .filter_map(|t| t.join().unwrap())
                .collect::<Vec<_>>()
        });
        assert_eq!(managers.len(), 1);
        rx.recv_timeout(Duration::from_secs(3)).unwrap();
    }

    #[test]
    fn separate_profiles_do_not_wake_each_other() {
        let temp = tempfile::tempdir().unwrap();
        let (tx, rx) = mpsc::channel();
        let first = Instance::acquire(temp.path(), move || tx.send(()).unwrap())
            .unwrap()
            .unwrap();
        let _other = Instance::acquire(&temp.path().join("other"), || {})
            .unwrap()
            .unwrap();
        drop(first);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn abandoned_instance_does_not_block_startup() {
        const CHILD: &str = "LIVER_TEST_ABANDONED_DIRECTORY";
        if let Some(directory) = env::var_os(CHILD) {
            let owner = Instance::acquire(Path::new(&directory), || {})
                .unwrap()
                .unwrap();
            std::mem::forget(owner); // Let the child exit without running the guard's destructor.
            return;
        }
        let temp = tempfile::tempdir().unwrap();
        let output = Command::new(env::current_exe().unwrap())
            .args([
                "--exact",
                "instance::tests::abandoned_instance_does_not_block_startup",
            ])
            .env(CHILD, temp.path())
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(Instance::acquire(temp.path(), || {}).unwrap().is_some());
    }

    #[cfg(unix)]
    #[test]
    fn cleanup_preserves_a_file_replacing_the_socket() {
        let temp = tempfile::tempdir().unwrap();
        let owner = Instance::acquire(temp.path(), || {}).unwrap().unwrap();
        let path = temp.path().join("show.sock");
        std::fs::remove_file(&path).unwrap();
        assert!(Instance::acquire(temp.path(), || {}).is_err());
        std::fs::write(&path, b"user data").unwrap();
        drop(owner);
        assert!(Instance::acquire(temp.path(), || {}).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"user data");
    }
}
