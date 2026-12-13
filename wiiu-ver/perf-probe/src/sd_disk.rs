//! The app folder's files on the SD card as `c2_core::save_file` takes them,
//! through C (`c2_sd_*` in main.c). A path starting `card:` is from the
//! card's root instead (a recovery copy's folder).
use crate::menu::profile::folders;
use alloc::{format, string::String, vec::Vec};
use c2_core::save_file::Disk;

extern "C" {
    /// 0: the file is there; 1: it is not; otherwise the system's error.
    fn c2_sd_stat(path: *const u8, len: usize) -> i32;
    fn c2_sd_write(path: *const u8, len: usize, data: *const u8, size: u32) -> i32;
    fn c2_sd_rename(from: *const u8, from_len: usize, to: *const u8, to_len: usize) -> i32;
    fn c2_sd_remove(path: *const u8, len: usize) -> i32;
    fn c2_sd_mkdir(path: *const u8, len: usize) -> i32;
}

/// A line of the save diagnostics, to the log (the startup or lifecycle log).
pub fn diag(line: &str) {
    unsafe { super::c2_checkpoint(line.as_ptr(), line.len()) }
}

/// The file's own name: the logs carry no folders.
fn leaf(path: &str) -> &str {
    path.rsplit(['/', ':']).next().unwrap_or(path)
}

/// FNV-1a: enough to tell two copies of a small file apart.
fn hash(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5, |h, &b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

fn done(status: i32) -> Result<(), String> {
    match status {
        0 => Ok(()),
        s => Err(format!("SD card error {s}")),
    }
}

pub struct SdDisk;

impl SdDisk {
    /// Diagnostics only: after a write the card reported done, reads the file
    /// back and logs whether it holds what was written. Changes nothing.
    fn read_back(&mut self, path: &str, bytes: &[u8]) {
        let size = unsafe { super::c2_sd_size(path.as_ptr(), path.len()) };
        let name = leaf(path);
        let Ok(len) = u32::try_from(size) else {
            diag(&format!("save-diag: readback {name}: READBACK-ERROR no size ({size})"));
            return;
        };
        let mut data = alloc::vec![0u8; len as usize];
        let status = unsafe { super::c2_sd_load(path.as_ptr(), path.len(), data.as_mut_ptr(), len) };
        if status != 0 {
            diag(&format!("save-diag: readback {name}: READBACK-ERROR load {status}"));
        } else if data == bytes {
            diag(&format!("save-diag: readback {name}: MATCH {len} bytes hash {:08x}", hash(bytes)));
        } else {
            diag(&format!(
                "save-diag: readback {name}: MISMATCH wrote {} bytes hash {:08x}, read {len} bytes hash {:08x}",
                bytes.len(),
                hash(bytes),
                hash(&data)
            ));
        }
    }
}

impl Disk for SdDisk {
    fn read(&mut self, path: &str) -> Result<Option<Vec<u8>>, String> {
        if !self.exists(path)? {
            return Ok(None);
        }
        let size = unsafe { super::c2_sd_size(path.as_ptr(), path.len()) };
        let len = u32::try_from(size).map_err(|_| String::from("SD card: no size"))?;
        let mut data = alloc::vec![0u8; len as usize];
        done(unsafe { super::c2_sd_load(path.as_ptr(), path.len(), data.as_mut_ptr(), len) })?;
        Ok(Some(data))
    }

    fn exists(&mut self, path: &str) -> Result<bool, String> {
        let status = unsafe { c2_sd_stat(path.as_ptr(), path.len()) };
        diag(&format!("save-diag: sd stat {} = {status}", leaf(path)));
        match status {
            0 => Ok(true),
            1 => Ok(false),
            s => done(s).map(|()| false),
        }
    }

    fn write(&mut self, path: &str, bytes: &[u8]) -> Result<(), String> {
        let size = u32::try_from(bytes.len()).map_err(|_| String::from("the file is too large"))?;
        let status = unsafe { c2_sd_write(path.as_ptr(), path.len(), bytes.as_ptr(), size) };
        diag(&format!("save-diag: sd write {} {} bytes -> {status}", leaf(path), bytes.len()));
        done(status)?;
        self.read_back(path, bytes);
        Ok(())
    }

    fn rename(&mut self, from: &str, to: &str) -> Result<(), String> {
        let status = unsafe { c2_sd_rename(from.as_ptr(), from.len(), to.as_ptr(), to.len()) };
        diag(&format!("save-diag: sd rename {} -> {} = {status}", leaf(from), leaf(to)));
        done(status)
    }

    fn remove(&mut self, path: &str) -> Result<(), String> {
        let status = unsafe { c2_sd_remove(path.as_ptr(), path.len()) };
        diag(&format!("save-diag: sd remove {} = {status}", leaf(path)));
        done(status)
    }

    fn make_dir(&mut self, dir: &str) -> Result<(), String> {
        // Parents first; only the folder itself must succeed.
        folders(dir)
            .map(|f| done(unsafe { c2_sd_mkdir(f.as_ptr(), f.len()) }))
            .last()
            .unwrap_or(Ok(()))
    }
}
