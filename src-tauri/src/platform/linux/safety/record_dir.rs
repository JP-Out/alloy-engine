//! A directory of safety records used only through its descriptor (06.6.2).
//!
//! The directory is validated once when it is opened. Every later listing,
//! read, creation, publication and removal is relative to that descriptor, so
//! replacing a directory of the path by a link after the validation changes
//! nothing. Entries are never followed through a symbolic link.

use std::{
    ffi::OsStr,
    fmt,
    fs::File,
    io::{self, Read, Write},
    os::{
        fd::{AsFd, BorrowedFd, OwnedFd},
        unix::ffi::OsStrExt,
    },
    path::Path,
};

use rustix::{
    fs::{
        AtFlags, Dir, FileType, Mode, OFlags, RenameFlags, Stat, fstat, fsync, mkdirat, open,
        openat, renameat_with, statat, unlinkat,
    },
    io::Errno,
};

/// Why an entry was refused although the system call succeeded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unsafe {
    /// A symbolic link or another type where a directory or a regular file was expected.
    Type,
    /// The entry belongs to another user.
    Ownership,
    /// A private directory is open to the group or to other users.
    Permissions,
    /// A record larger than the limit of its kind.
    TooLarge,
}

impl fmt::Display for Unsafe {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "registro de segurança recusado: {self:?}")
    }
}

impl std::error::Error for Unsafe {}

impl Unsafe {
    fn error(self) -> io::Error {
        let kind = match self {
            Self::TooLarge => io::ErrorKind::InvalidData,
            _ => io::ErrorKind::PermissionDenied,
        };
        io::Error::new(kind, self)
    }

    /// The refusal carried by `error`, if it came from this module.
    pub(crate) fn of(error: &io::Error) -> Option<Self> {
        error.get_ref()?.downcast_ref::<Self>().copied()
    }
}

fn errno(error: Errno) -> io::Error {
    io::Error::from_raw_os_error(error.raw_os_error())
}

const DIRECTORY: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

/// One validated directory, owned by `uid`.
pub(crate) struct RecordDir {
    fd: OwnedFd,
    uid: u32,
}

impl AsFd for RecordDir {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.fd.as_fd()
    }
}

impl fmt::Debug for RecordDir {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("RecordDir").finish_non_exhaustive()
    }
}

impl RecordDir {
    /// Validates an open directory descriptor.
    pub(crate) fn from_fd(fd: OwnedFd, uid: u32, forbidden: u32) -> io::Result<Self> {
        let stat = fstat(&fd).map_err(errno)?;
        check(&stat, FileType::Directory, uid)?;
        if stat.st_mode & forbidden != 0 {
            return Err(Unsafe::Permissions.error());
        }
        Ok(Self { fd, uid })
    }

    /// Opens an existing directory named by an explicit path. Only the base of
    /// a legacy identifier or of a fixed test directory is resolved by path.
    pub(crate) fn open(path: &Path, uid: u32) -> io::Result<Self> {
        // The base itself may be a link, as the data directory of earlier versions.
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
        let fd = open(path, flags, Mode::empty()).map_err(errno)?;
        Self::from_fd(fd, uid, 0)
    }

    /// Like [`Self::open`], creating the base and its parents when absent, as
    /// earlier versions did for the data directory of an identifier.
    pub(crate) fn create(path: &Path, uid: u32) -> io::Result<Self> {
        match Self::open(path, uid) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                std::fs::create_dir_all(path)?;
                Self::open(path, uid)
            }
            result => result,
        }
    }

    /// A private child directory (no access for group or others), created with
    /// 0700 when absent. An existing permission is never corrected.
    pub(crate) fn private_child(&self, name: &str) -> io::Result<Self> {
        let fd = match openat(&self.fd, name, DIRECTORY, Mode::empty()) {
            Ok(fd) => fd,
            Err(Errno::NOENT) => {
                match mkdirat(&self.fd, name, Mode::from_raw_mode(0o700)) {
                    Ok(()) | Err(Errno::EXIST) => {}
                    Err(error) => return Err(errno(error)),
                }
                self.sync()?;
                openat(&self.fd, name, DIRECTORY, Mode::empty()).map_err(errno)?
            }
            Err(error) => return Err(errno(error)),
        };
        Self::from_fd(fd, self.uid, 0o077)
    }

    /// An existing child directory, or `None` when absent. A legacy directory
    /// keeps whatever permission earlier versions gave it.
    pub(crate) fn child(&self, name: &str) -> io::Result<Option<Self>> {
        match openat(&self.fd, name, DIRECTORY, Mode::empty()) {
            Ok(fd) => Self::from_fd(fd, self.uid, 0).map(Some),
            Err(Errno::NOENT) => Ok(None),
            Err(error) => Err(errno(error)),
        }
    }

    /// Names of the entries, without `.` and `..`. A name that is not UTF-8 is
    /// an error: no version writes one.
    pub(crate) fn names(&self) -> io::Result<Vec<String>> {
        let mut names = Vec::new();
        for entry in Dir::read_from(&self.fd).map_err(errno)? {
            let entry = entry.map_err(errno)?;
            let bytes = entry.file_name().to_bytes();
            if bytes == b"." || bytes == b".." {
                continue;
            }
            let name = OsStr::from_bytes(bytes)
                .to_str()
                .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidData))?;
            names.push(name.to_owned());
        }
        names.sort();
        Ok(names)
    }

    fn open_file(&self, name: &str) -> io::Result<File> {
        let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
        let fd = openat(&self.fd, name, flags, Mode::empty()).map_err(errno)?;
        check(&fstat(&fd).map_err(errno)?, FileType::RegularFile, self.uid)?;
        Ok(File::from(fd))
    }

    /// The bytes of one regular record of the owner, at most `limit` long.
    pub(crate) fn read(&self, name: &str, limit: u64) -> io::Result<Vec<u8>> {
        let file = self.open_file(name)?;
        if file.metadata()?.len() > limit {
            return Err(Unsafe::TooLarge.error());
        }
        let mut bytes = Vec::new();
        file.take(limit + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > limit {
            return Err(Unsafe::TooLarge.error());
        }
        Ok(bytes)
    }

    /// Whether an entry with this name exists, without following it.
    pub(crate) fn contains(&self, name: &str) -> io::Result<bool> {
        match statat(&self.fd, name, AtFlags::SYMLINK_NOFOLLOW) {
            Ok(_) => Ok(true),
            Err(Errno::NOENT) => Ok(false),
            Err(error) => Err(errno(error)),
        }
    }

    /// Creates an empty record, or syncs the existing one: an earlier attempt
    /// may have created it and failed before its syncs. Then syncs the directory.
    pub(crate) fn create_empty(&self, name: &str) -> io::Result<()> {
        let flags =
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        match openat(&self.fd, name, flags, Mode::from_raw_mode(0o600)) {
            Ok(fd) => fsync(&fd).map_err(errno)?,
            Err(Errno::EXIST) => self.sync_entry(name)?,
            Err(error) => return Err(errno(error)),
        }
        self.sync()
    }

    /// Writes `bytes` to a temporary entry, syncs it and renames it to `name`.
    /// Without `replace`, an existing `name` is kept and `false` is returned.
    /// The directory is synced after the rename.
    pub(crate) fn publish(&self, name: &str, bytes: &[u8], replace: bool) -> io::Result<bool> {
        let temporary = format!(".tmp-{}", uuid::Uuid::new_v4());
        let flags =
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let fd = openat(&self.fd, &temporary, flags, Mode::from_raw_mode(0o600)).map_err(errno)?;
        let mut file = File::from(fd);
        let written = file.write_all(bytes).and_then(|()| file.sync_all());
        let renamed = written.and_then(|()| {
            let flags = if replace {
                RenameFlags::empty()
            } else {
                RenameFlags::NOREPLACE
            };
            match renameat_with(&self.fd, &temporary, &self.fd, name, flags) {
                Ok(()) => Ok(true),
                Err(Errno::EXIST) => Ok(false),
                Err(error) => Err(errno(error)),
            }
        });
        if !matches!(renamed, Ok(true)) {
            let _ = unlinkat(&self.fd, &temporary, AtFlags::empty());
        }
        if renamed? {
            self.sync()?;
            return Ok(true);
        }
        Ok(false)
    }

    /// Syncs one existing regular record.
    pub(crate) fn sync_entry(&self, name: &str) -> io::Result<()> {
        self.open_file(name)?.sync_all()
    }

    /// Removes one entry. The caller syncs the directory.
    pub(crate) fn remove(&self, name: &str) -> io::Result<()> {
        unlinkat(&self.fd, name, AtFlags::empty()).map_err(errno)
    }

    pub(crate) fn sync(&self) -> io::Result<()> {
        fsync(&self.fd).map_err(errno)
    }
}

fn check(stat: &Stat, expected: FileType, uid: u32) -> io::Result<()> {
    if FileType::from_raw_mode(stat.st_mode) != expected {
        return Err(Unsafe::Type.error());
    }
    if stat.st_uid != uid {
        return Err(Unsafe::Ownership.error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn uid() -> u32 {
        rustix::process::getuid().as_raw()
    }

    /// TOCTOU: a directory swapped for a link after it was opened is never
    /// reached. Every operation stays on the validated directory.
    #[test]
    fn a_directory_swapped_after_validation_is_never_used() {
        let base = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let path = base.path().join("records");
        let directory = RecordDir::create(&path, uid()).unwrap();
        let blocked = directory.private_child("blocked").unwrap();
        std::fs::rename(&path, base.path().join("moved")).unwrap();
        symlink(other.path(), &path).unwrap();
        blocked.create_empty("token").unwrap();
        assert!(directory.publish("marker", b"{}", true).unwrap());
        assert!(!directory.publish("marker", b"[]", false).unwrap());
        assert_eq!(directory.read("marker", 16).unwrap(), b"{}");
        assert_eq!(std::fs::read_dir(other.path()).unwrap().count(), 0);
        let moved = base.path().join("moved");
        assert!(moved.join("blocked/token").exists());
        assert_eq!(std::fs::read(moved.join("marker")).unwrap(), b"{}");
        assert_eq!(directory.names().unwrap(), ["blocked", "marker"]);
    }

    #[test]
    fn links_foreign_owners_open_permissions_and_large_records_are_refused() {
        let base = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let directory = RecordDir::create(base.path(), uid()).unwrap();
        symlink(other.path(), base.path().join("link")).unwrap();
        symlink(other.path().join("file"), base.path().join("file")).unwrap();
        std::fs::write(other.path().join("file"), b"x").unwrap();
        assert!(directory.private_child("link").is_err());
        assert!(directory.child("link").is_err());
        assert!(directory.read("file", 16).is_err());
        assert!(directory.contains("file").unwrap());
        std::fs::create_dir(base.path().join("open")).unwrap();
        std::fs::set_permissions(
            base.path().join("open"),
            std::os::unix::fs::PermissionsExt::from_mode(0o750),
        )
        .unwrap();
        let refusal = directory.private_child("open").unwrap_err();
        assert_eq!(Unsafe::of(&refusal), Some(Unsafe::Permissions));
        assert!(directory.child("open").unwrap().is_some());
        assert_eq!(
            Unsafe::of(&RecordDir::open(base.path(), uid() + 1).unwrap_err()),
            Some(Unsafe::Ownership)
        );
        directory.publish("big", &[0; 32], false).unwrap();
        assert_eq!(
            Unsafe::of(&directory.read("big", 16).unwrap_err()),
            Some(Unsafe::TooLarge)
        );
        assert!(directory.child("absent").unwrap().is_none());
    }
}
