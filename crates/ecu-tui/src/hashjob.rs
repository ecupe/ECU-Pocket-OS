//! Background hashing so the UI stays responsive on large files.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::JoinHandle;

use ecu_core::hash::{Algorithm, FileDigest, hash_file};

pub struct HashJob {
    pub path: PathBuf,
    pub algo: Algorithm,
    pub total: u64,
    done: Arc<AtomicU64>,
    cancel: Arc<AtomicBool>,
    handle: Option<JoinHandle<std::io::Result<FileDigest>>>,
}

pub enum Poll {
    Running { done: u64, total: u64 },
    Finished(Result<FileDigest, String>),
}

impl HashJob {
    pub fn start(path: PathBuf, algo: Algorithm) -> Result<Self, String> {
        let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
        if meta.is_dir() {
            return Err("that is a folder — choose a file".into());
        }
        let done = Arc::new(AtomicU64::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let (d, c, p) = (done.clone(), cancel.clone(), path.clone());
        let handle = std::thread::Builder::new()
            .name("ecu-hash".into())
            .spawn(move || {
                hash_file(&p, algo, |n| {
                    d.store(n, Ordering::Relaxed);
                    !c.load(Ordering::Relaxed)
                })
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            path,
            algo,
            total: meta.len(),
            done,
            cancel,
            handle: Some(handle),
        })
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn poll(&mut self) -> Poll {
        let finished = self.handle.as_ref().is_some_and(JoinHandle::is_finished);
        if finished {
            let h = self.handle.take().expect("handle present");
            let r = match h.join() {
                Ok(Ok(d)) => Ok(d),
                Ok(Err(e)) if e.kind() == std::io::ErrorKind::Interrupted => {
                    Err("cancelled".into())
                }
                Ok(Err(e)) => Err(e.to_string()),
                Err(_) => Err("hashing thread failed".into()),
            };
            return Poll::Finished(r);
        }
        Poll::Running {
            done: self.done.load(Ordering::Relaxed),
            total: self.total,
        }
    }
}

impl Drop for HashJob {
    fn drop(&mut self) {
        self.cancel();
    }
}
