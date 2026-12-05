//! Kernel directory witnesses for a live enumeration. No device node is opened.
use std::{
    fs::{self, File},
    os::unix::fs::MetadataExt,
    path::Path,
};

use rustix::fs::{Mode, OFlags, open};

#[derive(Debug, PartialEq, Eq)]
pub(super) struct DirectoryId(u64, u64);

pub(super) struct DirectoryWitness {
    pub(super) id: DirectoryId,
    // Keep the inode alive so a new directory at the same path cannot look like this one.
    _directory: File,
}

impl DirectoryWitness {
    pub(super) fn open(path: &Path) -> Option<Self> {
        let directory = File::from(
            open(
                path,
                OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC,
                Mode::empty(),
            )
            .ok()?,
        );
        let metadata = directory.metadata().ok()?;
        let witness = Self {
            id: DirectoryId(metadata.dev(), metadata.ino()),
            _directory: directory,
        };
        witness.matches(path).then_some(witness)
    }

    pub(super) fn matches(&self, path: &Path) -> bool {
        fs::metadata(path).is_ok_and(|current| self.id == DirectoryId(current.dev(), current.ino()))
    }
}

pub(super) struct UsbWitness {
    pub(super) token: String,
    pub(super) directory: DirectoryWitness,
}

impl UsbWitness {
    pub(super) fn open(usb: &udev::Device) -> Option<Self> {
        let path = usb.syspath();
        let directory = DirectoryWitness::open(path)?;
        let bus: u32 = fs::read_to_string(path.join("busnum"))
            .ok()?
            .trim()
            .parse()
            .ok()?;
        let address: u32 = fs::read_to_string(path.join("devnum"))
            .ok()?
            .trim()
            .parse()
            .ok()?;
        if !directory.matches(path) {
            return None;
        }
        let DirectoryId(filesystem, inode) = directory.id;
        Some(Self {
            token: format!("{bus}:{address}:{filesystem}:{inode}"),
            directory,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recreated_sysfs_directory_cannot_match_a_retained_witness() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("card");
        fs::create_dir(&path).unwrap();
        let first = DirectoryWitness::open(&path).unwrap();
        assert!(first.matches(&path));
        fs::remove_dir(&path).unwrap();
        assert!(!first.matches(&path));
        fs::create_dir(&path).unwrap();
        let second = DirectoryWitness::open(&path).unwrap();
        assert_ne!(first.id, second.id);
        assert!(!first.matches(&path));
    }
}
