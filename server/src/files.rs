use std::{
    fs::{self, File},
    io::{Read, Write},
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Component, Path, PathBuf},
};

use rustix::fs::{CWD, Mode, OFlags, ResolveFlags, openat2};

use crate::error::{Error, Result};

pub(crate) fn private_dir(path: &Path) -> std::io::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
}

pub(crate) fn open_dir(path: &Path) -> std::io::Result<File> {
    Ok(openat2(
        CWD,
        path,
        OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS,
    )
    .map_err(std::io::Error::from)?
    .into())
}

pub(crate) fn open_regular_at(root: &File, relative: &Path) -> std::io::Result<File> {
    let file = File::from(
        openat2(
            root,
            relative,
            OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
            ResolveFlags::NO_SYMLINKS | ResolveFlags::BENEATH,
        )
        .map_err(std::io::Error::from)?,
    );
    if !file.metadata()?.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Tệp không thường",
        ));
    }
    Ok(file)
}

/// Reads an agent-written text file: no links, non-empty UTF-8, bounded size.
pub(crate) fn read_text_at(root: &File, relative: &Path) -> std::io::Result<String> {
    const LIMIT: u64 = 2 * 1024 * 1024;
    let mut contents = String::new();
    open_regular_at(root, relative)?
        .take(LIMIT + 1)
        .read_to_string(&mut contents)?;
    if contents.len() > LIMIT as usize || contents.trim().is_empty() || contents.contains('\0') {
        return Err(std::io::Error::from(std::io::ErrorKind::InvalidData));
    }
    Ok(contents)
}

pub(crate) fn atomic_write(path: &Path, contents: &[u8]) -> Result<()> {
    let parent = path.parent().expect("path has a parent");
    private_dir(parent)?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    temporary.write_all(contents)?;
    temporary.as_file().sync_all()?;
    temporary.persist(path).map_err(|error| error.error)?;
    File::open(parent)?.sync_all()?;
    Ok(())
}

pub(crate) fn validate_name(name: &str) -> Result<()> {
    if name.trim().is_empty()
        || name.len() > 240
        || matches!(name, "." | "..")
        || name
            .chars()
            .any(|ch| ch.is_control() || matches!(ch, '/' | '\\'))
    {
        return Err(Error::invalid("Tên tệp không hợp lệ."));
    }
    Ok(())
}

pub(crate) fn attachment_path(source: &Path, root: &Path, protected: &[PathBuf]) -> Result<File> {
    let inside = source.strip_prefix(root).ok().filter(|path| {
        !path.as_os_str().is_empty()
            && path
                .components()
                .all(|part| matches!(part, Component::Normal(_)))
            && path
                .components()
                .next()
                .is_some_and(|part| !part.as_os_str().as_encoded_bytes().starts_with(b"."))
    });
    if inside.is_none()
        || protected
            .iter()
            .any(|path| source.starts_with(path) || path.starts_with(source))
    {
        return Err(Error::invalid(
            "Chọn thư mục con trong vùng tài liệu đã cấu hình.",
        ));
    }
    open_dir(source)
        .map_err(|_| Error::invalid("Thư mục không tồn tại hoặc chứa đường dẫn liên kết."))
}

pub(crate) fn secure_data_dir(path: &Path) -> Result<PathBuf> {
    private_dir(path)?;
    let path = fs::canonicalize(path)?;
    let permissions = fs::metadata(&path)?.permissions();
    if permissions.mode() & 0o077 != 0 {
        return Err(Error::invalid("Thư mục dữ liệu Studio cần quyền 0700."));
    }
    Ok(path)
}
