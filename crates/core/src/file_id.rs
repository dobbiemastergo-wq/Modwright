//! Tells whether two names lead to the same file on the disk.

use std::{fs::File, io, path::Path};

/// The same for every name of a file, and different for any other file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FileId {
    drive: u64,
    number: u64,
}

/// Which file this is, and how many names it has.
#[cfg(windows)]
pub fn identify(path: &Path) -> io::Result<(FileId, u64)> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };
    let file = File::open(path)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the file stays open during the call, and `info` is large enough.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let id = FileId {
        drive: info.dwVolumeSerialNumber.into(),
        number: (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow),
    };
    Ok((id, info.nNumberOfLinks.into()))
}

#[cfg(unix)]
pub fn identify(path: &Path) -> io::Result<(FileId, u64)> {
    use std::os::unix::fs::MetadataExt;
    let info = File::open(path)?.metadata()?;
    let id = FileId {
        drive: info.dev(),
        number: info.ino(),
    };
    Ok((id, info.nlink()))
}
