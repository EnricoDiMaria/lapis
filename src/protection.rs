//! Finds PDFs that Lapis must not overwrite, and makes editable copies of them.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::Path;

use mupdf::pdf::{Encryption, PdfDocument, PdfWriteOptions, Permission};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Protection {
    /// Encrypted PDFs cannot be saved, whatever changes their permissions allow.
    Encrypted { restricted: bool },
    NoWriteAccess,
    InUse,
    /// Saving replaces the file, so its folder must be writable too.
    FolderNotWritable,
}

impl Protection {
    pub(crate) fn reason(self) -> &'static str {
        match self {
            Self::Encrypted { restricted: true } => "The PDF is encrypted and does not allow changes.",
            Self::Encrypted { restricted: false } => "The PDF is encrypted.",
            Self::NoWriteAccess => "You do not have permission to write to this file.",
            Self::InUse => "Another program has locked this file.",
            Self::FolderNotWritable => "The folder that contains this file is not writable.",
        }
    }
}

fn denied(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem
    )
}

/// `None` if the file looks writable. Other problems are left for the save to report.
pub(crate) fn detect(path: &Path) -> Option<Protection> {
    if let Some(doc) = path.to_str().and_then(|p| PdfDocument::open(p).ok())
        && let Ok(Some(encrypt)) = doc.trailer().and_then(|t| t.get_dict("Encrypt"))
    {
        // Read /P directly: MuPDF's `permissions()` reports everything as allowed once it
        // has opened the file with the empty password.
        let flags = encrypt.get_dict("P").ok().flatten().and_then(|p| p.as_int().ok());
        let restricted = flags.is_some_and(|p| p & Permission::MODIFY.bits() as i32 == 0);
        return Some(Protection::Encrypted { restricted });
    }
    if fs::metadata(path).is_ok_and(|m| m.permissions().readonly()) {
        return Some(Protection::NoWriteAccess);
    }
    // Opening for writing changes nothing. Windows errors 32 and 33 mean a sharing or lock conflict.
    match OpenOptions::new().write(true).open(path) {
        Err(e) if cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33)) => {
            return Some(Protection::InUse);
        }
        Err(e) if denied(&e) => return Some(Protection::NoWriteAccess),
        _ => {}
    }
    if let Ok(file) = File::open(path)
        && matches!(file.try_lock_shared(), Err(TryLockError::WouldBlock))
    {
        return Some(Protection::InUse);
    }
    let probe = path.with_file_name(format!(".lapis-write-test-{}", std::process::id()));
    match OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            None
        }
        Err(e) if denied(&e) => Some(Protection::FolderNotWritable),
        Err(_) => None,
    }
}

/// Writes a writable, unencrypted copy of `source` to `dest`.
pub(crate) fn write_unprotected_copy(source: &Path, dest: &Path) -> io::Result<()> {
    if !matches!(detect(source), Some(Protection::Encrypted { .. })) {
        // Not `fs::copy`, which would carry over the read-only permission.
        return crate::paths::write_atomic(dest, &fs::read(source)?);
    }
    let invalid = || io::Error::new(io::ErrorKind::InvalidInput, "Invalid file path");
    let staged = dest.with_extension(format!("{}.tmp", std::process::id()));
    let mut options = PdfWriteOptions::default();
    options.set_encryption(Encryption::None);
    let result = PdfDocument::open(source.to_str().ok_or_else(invalid)?)
        .and_then(|doc| doc.save_with_options(staged.to_str().unwrap_or_default(), options))
        .map_err(|e| io::Error::other(e.to_string()))
        .and_then(|()| fs::rename(&staged, dest));
    if result.is_err() {
        let _ = fs::remove_file(&staged);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::isolated_dir;

    fn encrypt(plain: &Path, dest: &Path, permissions: Permission) {
        let doc = PdfDocument::open(plain.to_str().unwrap()).unwrap();
        let mut options = PdfWriteOptions::default();
        options
            .set_encryption(Encryption::Rc4_128)
            .set_owner_password("owner")
            .set_permissions(permissions);
        doc.save_with_options(dest.to_str().unwrap(), options).unwrap();
    }

    #[test]
    fn detects_protection_and_copies_to_an_editable_file() {
        let root = isolated_dir!(detects_protection_and_copies_to_an_editable_file);
        let plain = root.join("plain.pdf");
        crate::notes::tests::write_save_fixture_pdf(&plain, 2, 0, false);
        assert_eq!(detect(&plain), None);

        let locked = root.join("locked.pdf");
        encrypt(&plain, &locked, Permission::PRINT | Permission::ANNOTATE);
        assert_eq!(detect(&locked), Some(Protection::Encrypted { restricted: true }));
        let copy = root.join("copy.pdf");
        write_unprotected_copy(&locked, &copy).unwrap();
        assert_eq!(detect(&copy), None);

        // An encrypted file whose permissions allow changes still cannot be saved.
        let open = root.join("open.pdf");
        encrypt(&plain, &open, Permission::all());
        assert_eq!(detect(&open), Some(Protection::Encrypted { restricted: false }));

        let holder = File::open(&plain).unwrap();
        holder.lock().unwrap();
        assert_eq!(detect(&plain), Some(Protection::InUse));
        drop(holder);

        let mut permissions = fs::metadata(&plain).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&plain, permissions).unwrap();
        assert_eq!(detect(&plain), Some(Protection::NoWriteAccess));
        let writable = root.join("writable.pdf");
        write_unprotected_copy(&plain, &writable).unwrap();
        assert_eq!(detect(&writable), None);
    }
}
