//! Non-UI filesystem engine. Every function in this module is synchronous and
//! is always invoked from `Task::perform` / a worker thread, never from `view`.

use chrono::{DateTime, Local};
use humansize::{DECIMAL, format_size};
use std::collections::{HashMap, HashSet};
use std::ffi::CString;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::SystemTime;

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub size: u64,
    pub size_label: String,
    pub modified: Option<SystemTime>,
    pub modified_label: String,
    pub kind_label: String,
    pub mime: String,
}

#[derive(Debug, Clone)]
pub struct FileDetails {
    pub name: String,
    pub path: PathBuf,
    pub is_symlink: bool,
    pub symlink_target: Option<PathBuf>,
    pub exact_size: u64,
    pub size_label: String,
    pub item_count: Option<u64>,
    pub permissions: String,
    pub mode: u32,
    pub owner: String,
    pub group: String,
    pub mime: String,
    pub kind_label: String,
    pub modified: String,
    pub created: String,
    pub accessed: String,
    pub readonly: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictPolicy {
    Overwrite,
    Skip,
    AutoRename,
}

#[derive(Debug, Clone, Default)]
pub struct PasteReport {
    pub completed: usize,
    pub skipped: usize,
    pub renamed: usize,
}

#[derive(Debug, Clone)]
pub struct MountEntry {
    pub label: String,
    pub path: PathBuf,
    pub fstype: String,
}

/// Runs a synchronous filesystem job on Tokio's blocking pool. Iced's
/// `Task::perform` future stays responsive while the work happens elsewhere.
pub async fn run_blocking<T, F>(job: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tokio::task::spawn_blocking(job)
        .await
        .map_err(|err| format!("Background task failed: {err}"))?
}

// ---------------------------------------------------------------------------
// Directory scanning
// ---------------------------------------------------------------------------

pub fn scan_dir(path: &Path, show_hidden: bool) -> Result<Vec<FileEntry>, String> {
    let read = fs::read_dir(path).map_err(|err| human_io_error(path, &err))?;
    let mut entries = Vec::new();

    for item in read.flatten() {
        let name = item.file_name().to_string_lossy().into_owned();
        if !show_hidden && name.starts_with('.') {
            continue;
        }
        match entry_from_dir(item) {
            Ok(entry) => entries.push(entry),
            Err(_) => continue,
        }
    }

    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(entries)
}

fn entry_from_dir(item: fs::DirEntry) -> Result<FileEntry, io::Error> {
    let path = item.path();
    let name = item.file_name().to_string_lossy().into_owned();
    let meta = fs::symlink_metadata(&path)?;
    let file_type = meta.file_type();
    let is_dir = file_type.is_dir();
    let is_symlink = file_type.is_symlink();
    let size = if is_dir { 0 } else { meta.len() };
    let mime = mime_for(
        &path,
        is_dir,
        is_symlink,
        file_type.is_block_device() || file_type.is_char_device(),
    );
    let kind_label = kind_label(&path, &mime, is_dir, is_symlink);

    Ok(FileEntry {
        name,
        path,
        is_dir,
        is_symlink,
        size,
        size_label: if is_dir {
            "…".to_string()
        } else {
            format_size(size, DECIMAL)
        },
        modified: meta.modified().ok(),
        modified_label: meta
            .modified()
            .ok()
            .map(format_datetime)
            .unwrap_or_else(|| "—".to_string()),
        kind_label,
        mime,
    })
}

pub fn format_datetime(time: SystemTime) -> String {
    let dt: DateTime<Local> = time.into();
    dt.format("%d %b %Y  %H:%M").to_string()
}

pub fn format_bytes(bytes: u64) -> String {
    format_size(bytes, DECIMAL)
}

/// Total size of every regular file below `root`, without following symlinks.
/// Used to show folder sizes in the list view.
pub fn directory_size(root: &Path) -> u64 {
    let mut total = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let file_type = meta.file_type();
            if file_type.is_dir() {
                stack.push(entry.path());
            } else if file_type.is_file() {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}

pub fn permissions_string(mode: u32, is_dir: bool) -> String {
    let mut out = String::with_capacity(10);
    out.push(if is_dir { 'd' } else { '-' });
    let masks = [
        (0o400, 'r'),
        (0o200, 'w'),
        (0o100, 'x'),
        (0o040, 'r'),
        (0o020, 'w'),
        (0o010, 'x'),
        (0o004, 'r'),
        (0o002, 'w'),
        (0o001, 'x'),
    ];
    for (bit, ch) in masks {
        out.push(if mode & bit != 0 { ch } else { '-' });
    }
    out
}

fn mime_for(path: &Path, is_dir: bool, is_symlink: bool, is_device: bool) -> String {
    if is_dir {
        "inode/directory".to_string()
    } else if is_symlink {
        "inode/symlink".to_string()
    } else if is_device {
        "inode/device".to_string()
    } else {
        mime_guess::from_path(path)
            .first_or_octet_stream()
            .essence_str()
            .to_string()
    }
}

fn kind_label(path: &Path, mime: &str, is_dir: bool, is_symlink: bool) -> String {
    if is_dir {
        return "Folder".to_string();
    }
    if is_symlink {
        return "Symbolic link".to_string();
    }
    if mime == "application/pdf" {
        return "PDF document".to_string();
    }
    if mime.starts_with("image/") {
        return "Image".to_string();
    }
    if mime.starts_with("video/") {
        return "Video".to_string();
    }
    if mime.starts_with("audio/") {
        return "Audio".to_string();
    }
    if mime.starts_with("text/") || mime.contains("json") || mime.contains("xml") {
        return "Text document".to_string();
    }
    if mime.contains("zip") || mime.contains("tar") || mime.contains("compressed") {
        return "Archive".to_string();
    }
    match path.extension().and_then(|ext| ext.to_str()) {
        Some(ext) if !ext.is_empty() => format!("{} file", ext.to_uppercase()),
        _ => "File".to_string(),
    }
}

// ---------------------------------------------------------------------------
// Properties
// ---------------------------------------------------------------------------

pub fn file_details(path: &Path) -> Result<FileDetails, String> {
    let meta = fs::symlink_metadata(path).map_err(|err| human_io_error(path, &err))?;
    let file_type = meta.file_type();
    let is_dir = file_type.is_dir();
    let is_symlink = file_type.is_symlink();
    let symlink_target = if is_symlink {
        fs::read_link(path).ok()
    } else {
        None
    };
    let mime = mime_for(
        path,
        is_dir,
        is_symlink,
        file_type.is_block_device() || file_type.is_char_device(),
    );
    let (exact_size, item_count) = if is_dir {
        let (size, count) = recursive_usage(path);
        (size, Some(count))
    } else {
        (meta.len(), None)
    };
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());

    Ok(FileDetails {
        name,
        path: path.to_path_buf(),
        is_symlink,
        symlink_target,
        exact_size,
        size_label: format_size(exact_size, DECIMAL),
        item_count,
        permissions: permissions_string(meta.mode(), is_dir),
        mode: meta.mode(),
        owner: user_name(meta.uid()),
        group: group_name(meta.gid()),
        mime: mime.clone(),
        kind_label: kind_label(path, &mime, is_dir, is_symlink),
        modified: meta
            .modified()
            .ok()
            .map(format_datetime)
            .unwrap_or_else(|| "—".to_string()),
        created: meta
            .created()
            .ok()
            .map(format_datetime)
            .unwrap_or_else(|| "—".to_string()),
        accessed: meta
            .accessed()
            .ok()
            .map(format_datetime)
            .unwrap_or_else(|| "—".to_string()),
        readonly: meta.permissions().readonly(),
    })
}

fn recursive_usage(path: &Path) -> (u64, u64) {
    let mut total = 0u64;
    let mut count = 0u64;
    let mut stack = vec![path.to_path_buf()];
    let mut guard = 0usize;

    while let Some(current) = stack.pop() {
        guard += 1;
        if guard > 250_000 {
            break;
        }
        let Ok(read) = fs::read_dir(&current) else {
            continue;
        };
        for item in read.flatten() {
            let child = item.path();
            let Ok(meta) = fs::symlink_metadata(&child) else {
                continue;
            };
            if meta.file_type().is_dir() {
                count += 1;
                stack.push(child);
            } else {
                count += 1;
                total = total.saturating_add(meta.len());
            }
        }
    }
    (total, count)
}

// ---------------------------------------------------------------------------
// Mutations
// ---------------------------------------------------------------------------

pub fn create_folder(parent: &Path, name: &str) -> Result<PathBuf, String> {
    validate_name(name)?;
    let target = parent.join(name.trim());
    if target.exists() {
        return Err(format!("“{}” already exists.", name.trim()));
    }
    fs::create_dir(&target).map_err(|err| human_io_error(&target, &err))?;
    Ok(target)
}

pub fn create_file(parent: &Path, name: &str) -> Result<PathBuf, String> {
    validate_name(name)?;
    let target = parent.join(name.trim());
    if target.exists() {
        return Err(format!("“{}” already exists.", name.trim()));
    }
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&target)
        .map_err(|err| human_io_error(&target, &err))?;
    Ok(target)
}

pub fn rename(path: &Path, new_name: &str) -> Result<PathBuf, String> {
    validate_name(new_name)?;
    let parent = path
        .parent()
        .ok_or_else(|| "Cannot rename the filesystem root.".to_string())?;
    let target = parent.join(new_name.trim());
    if target == path {
        return Ok(target);
    }
    if target.exists() {
        return Err(format!("“{}” already exists.", new_name.trim()));
    }
    fs::rename(path, &target).map_err(|err| human_io_error(&target, &err))?;
    Ok(target)
}

fn validate_name(name: &str) -> Result<(), String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("The name cannot be empty.".to_string());
    }
    if trimmed == "." || trimmed == ".." || trimmed.contains('/') || trimmed.contains('\0') {
        return Err("The name contains invalid characters.".to_string());
    }
    if trimmed.as_bytes().len() > 255 {
        return Err("The name is too long.".to_string());
    }
    Ok(())
}

pub fn trash_paths(paths: &[PathBuf]) -> Result<(), String> {
    trash::delete_all(paths).map_err(|err| format!("Could not move to Trash: {err}"))
}

pub fn delete_paths(paths: &[PathBuf]) -> Result<(), String> {
    for path in paths {
        let meta = fs::symlink_metadata(path).map_err(|err| human_io_error(path, &err))?;
        let result = if meta.file_type().is_dir() {
            fs::remove_dir_all(path)
        } else {
            fs::remove_file(path)
        };
        result.map_err(|err| human_io_error(path, &err))?;
    }
    Ok(())
}

pub fn conflicts(sources: &[PathBuf], destination: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for source in sources {
        let Some(name) = source.file_name() else {
            continue;
        };
        let target = destination.join(name);
        if target.exists() && target != *source {
            out.push(source.clone());
        }
    }
    out
}

pub fn paste(
    sources: &[PathBuf],
    destination: &Path,
    cut: bool,
    policy: ConflictPolicy,
) -> Result<PasteReport, String> {
    paste_inner(sources, destination, cut, policy)
}

fn paste_inner(
    sources: &[PathBuf],
    destination: &Path,
    cut: bool,
    policy: ConflictPolicy,
) -> Result<PasteReport, String> {
    let mut report = PasteReport::default();
    let dest_meta = fs::metadata(destination)
        .map_err(|_| format!("Destination “{}” is not available.", destination.display()))?;
    if !dest_meta.is_dir() {
        return Err("The paste destination is not a folder.".to_string());
    }

    for source in sources {
        if source == destination || destination.starts_with(source) && source.is_dir() {
            report.skipped += 1;
            continue;
        }
        let Some(name) = source.file_name() else {
            report.skipped += 1;
            continue;
        };
        let mut target = destination.join(name);
        // Pasting inside the source's own folder is a no-op. Without this guard
        // an "overwrite" policy would delete the source and then fail to move it.
        if target == *source {
            report.skipped += 1;
            continue;
        }
        if target.exists() {
            match policy {
                ConflictPolicy::Skip => {
                    report.skipped += 1;
                    continue;
                }
                ConflictPolicy::Overwrite => {
                    remove_existing(&target)?;
                }
                ConflictPolicy::AutoRename => {
                    target = unique_target(destination, &target);
                    report.renamed += 1;
                }
            }
        }

        let result = if cut {
            move_entry(source, &target).or_else(|_| {
                copy_entry(source, &target)?;
                remove_source(source)
            })
        } else {
            copy_entry(source, &target)
        };

        match result {
            Ok(()) => report.completed += 1,
            Err(err) if report.completed > 0 || report.skipped > 0 => {
                return Err(format!(
                    "{} item(s) completed, then failed on “{}”: {err}",
                    report.completed,
                    source.display()
                ));
            }
            Err(err) => return Err(err),
        }
    }
    Ok(report)
}

fn remove_existing(path: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(path).map_err(|err| human_io_error(path, &err))?;
    if meta.file_type().is_dir() {
        fs::remove_dir_all(path).map_err(|err| human_io_error(path, &err))
    } else {
        fs::remove_file(path).map_err(|err| human_io_error(path, &err))
    }
}

fn remove_source(path: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(path).map_err(|err| human_io_error(path, &err))?;
    if meta.file_type().is_dir() {
        fs::remove_dir_all(path).map_err(|err| human_io_error(path, &err))
    } else {
        fs::remove_file(path).map_err(|err| human_io_error(path, &err))
    }
}

fn unique_target(directory: &Path, target: &Path) -> PathBuf {
    let stem = target
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "item".to_string());
    let extension = target.extension().map(|s| s.to_string_lossy().into_owned());
    for index in 1..10_000 {
        let candidate_name = match &extension {
            Some(ext) if !ext.is_empty() => format!("{stem} ({index}).{ext}"),
            _ => format!("{stem} ({index})"),
        };
        let candidate = directory.join(candidate_name);
        if !candidate.exists() {
            return candidate;
        }
    }
    directory.join(format!("{stem} ({})", std::process::id()))
}

fn move_entry(source: &Path, target: &Path) -> Result<(), String> {
    fs::rename(source, target).map_err(|err| human_io_error(target, &err))
}

fn copy_entry(source: &Path, target: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(source).map_err(|err| human_io_error(source, &err))?;
    let file_type = meta.file_type();

    if file_type.is_symlink() {
        let link = fs::read_link(source).map_err(|err| human_io_error(source, &err))?;
        std::os::unix::fs::symlink(link, target).map_err(|err| human_io_error(target, &err))?;
        return Ok(());
    }

    if file_type.is_dir() {
        fs::create_dir(target).map_err(|err| human_io_error(target, &err))?;
        let read = fs::read_dir(source).map_err(|err| human_io_error(source, &err))?;
        for item in read.flatten() {
            let child = item.path();
            let name = item.file_name();
            copy_entry(&child, &target.join(name))?;
        }
        let _ = fs::set_permissions(target, fs::Permissions::from_mode(meta.mode()));
        return Ok(());
    }

    fs::copy(source, target).map_err(|err| human_io_error(target, &err))?;
    let _ = fs::set_permissions(target, fs::Permissions::from_mode(meta.mode()));
    Ok(())
}

// ---------------------------------------------------------------------------
// Launching
// ---------------------------------------------------------------------------

pub fn open_path(path: &Path) -> Result<(), String> {
    open::that_detached(path).map_err(|err| format!("Could not open “{}”: {err}", path.display()))
}

/// Whether `path` is an AppImage bundle (the `.AppImage` extension is
/// case-insensitive, as many downloads and releases use either form).
pub fn is_appimage(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("appimage"))
}

/// Whether the owner/group/other execute bits are already set on `path`.
pub fn is_executable(path: &Path) -> bool {
    fs::metadata(path)
        .map(|meta| meta.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

/// Runs an AppImage, first granting the execute permission it needs. AppImages
/// are ordinary files downloaded from the internet, so they usually arrive as
/// `0644` and cannot be launched until the executable bits are added.
///
/// The bits are set on the file itself (preserving the current mode) and the
/// bundle is spawned directly instead of through `xdg-open`, because desktop
/// openers refuse or mis-handle non-executable files.
pub fn execute_appimage(path: &Path) -> Result<(), String> {
    if !is_appimage(path) {
        return Err(format!("“{}” is not an AppImage.", path.display()));
    }
    let meta = fs::metadata(path).map_err(|err| human_io_error(path, &err))?;
    if !meta.is_file() {
        return Err(format!("“{}” is not a regular file.", path.display()));
    }
    let mode = meta.permissions().mode();
    if mode & 0o111 == 0 {
        fs::set_permissions(path, fs::Permissions::from_mode(mode | 0o111))
            .map_err(|err| human_io_error(path, &err))?;
    }
    let directory = path.parent().unwrap_or_else(|| Path::new("."));
    std::process::Command::new(path)
        .current_dir(directory)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Could not execute “{}”: {err}", path.display()))
}

pub fn open_terminal(directory: &Path) -> Result<(), String> {
    if !directory.is_dir() {
        return Err(format!("“{}” is not a folder.", directory.display()));
    }
    std::process::Command::new("foot")
        .current_dir(directory)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|err| {
            if err.kind() == io::ErrorKind::NotFound {
                "The “foot” terminal is not installed or is not in PATH.".to_string()
            } else {
                format!("Could not launch foot: {err}")
            }
        })
}

pub fn open_with(path: &Path, program: &str) -> Result<(), String> {
    let program = program.trim();
    if program.is_empty() {
        return Err("Enter an application or command name.".to_string());
    }
    std::process::Command::new(program)
        .arg(path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Could not launch “{program}”: {err}"))
}

// ---------------------------------------------------------------------------
// System information
// ---------------------------------------------------------------------------

pub fn free_space(path: &Path) -> Option<u64> {
    let c_path = CString::new(path.as_os_str().as_bytes()).ok()?;
    // SAFETY: `statvfs` is only reading the path; the buffer is fully owned and
    // initialised before use. Linux/libc returns 0 on success.
    unsafe {
        let mut stats: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(c_path.as_ptr(), &mut stats) == 0 {
            Some(stats.f_bavail.saturating_mul(stats.f_frsize))
        } else {
            None
        }
    }
}

pub fn mounted_drives() -> Vec<MountEntry> {
    let Ok(raw) = fs::read_to_string("/proc/mounts") else {
        return vec![MountEntry {
            label: "Root".to_string(),
            path: PathBuf::from("/"),
            fstype: "root".to_string(),
        }];
    };

    let mut seen = HashSet::new();
    let mut mounts = Vec::new();
    for line in raw.lines() {
        let mut fields = line.split_whitespace();
        let device = fields.next().unwrap_or("");
        let Some(mount) = fields.next() else {
            continue;
        };
        let fstype = fields.next().unwrap_or("");
        if !is_real_filesystem(fstype) || !seen.insert(mount.to_string()) {
            continue;
        }
        let path = PathBuf::from(unescape_mount_path(mount));
        if !path.is_dir() {
            continue;
        }
        let label = if path == Path::new("/") {
            "Root".to_string()
        } else {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| device.to_string())
        };
        mounts.push(MountEntry {
            label,
            path,
            fstype: fstype.to_string(),
        });
    }

    if !mounts.iter().any(|mount| mount.path == Path::new("/")) {
        mounts.insert(
            0,
            MountEntry {
                label: "Root".to_string(),
                path: PathBuf::from("/"),
                fstype: "root".to_string(),
            },
        );
    }
    mounts.sort_by(|a, b| {
        (a.path != Path::new("/"))
            .cmp(&(b.path != Path::new("/")))
            .then_with(|| a.label.to_lowercase().cmp(&b.label.to_lowercase()))
    });
    mounts.truncate(12);
    mounts
}

fn is_real_filesystem(fstype: &str) -> bool {
    matches!(
        fstype,
        "ext2"
            | "ext3"
            | "ext4"
            | "btrfs"
            | "xfs"
            | "f2fs"
            | "vfat"
            | "exfat"
            | "ntfs"
            | "ntfs3"
            | "zfs"
            | "bcachefs"
            | "overlay"
            | "nfs"
            | "nfs4"
            | "cifs"
            | "fuseblk"
    )
}

fn unescape_mount_path(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 3 < bytes.len() {
            let oct = &raw[i + 1..i + 4];
            if let Ok(value) = u8::from_str_radix(oct, 8) {
                out.push(value);
                i += 4;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn home_dir() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"))
}

pub fn trash_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| home_dir().join(".local/share"))
        .join("Trash/files")
}

pub fn human_io_error(path: &Path, err: &io::Error) -> String {
    match err.kind() {
        io::ErrorKind::PermissionDenied => {
            format!("Permission denied: “{}”.", path.display())
        }
        io::ErrorKind::NotFound => format!("“{}” no longer exists.", path.display()),
        io::ErrorKind::AlreadyExists => format!("“{}” already exists.", path.display()),
        _ => format!("{}: {err}", path.display()),
    }
}

// ---------------------------------------------------------------------------
// /etc/passwd + /etc/group caches (no libc NSS setup, no extra dependency)
// ---------------------------------------------------------------------------

fn users() -> &'static HashMap<u32, String> {
    static USERS: OnceLock<HashMap<u32, String>> = OnceLock::new();
    USERS.get_or_init(|| parse_id_file("/etc/passwd"))
}

fn groups() -> &'static HashMap<u32, String> {
    static GROUPS: OnceLock<HashMap<u32, String>> = OnceLock::new();
    GROUPS.get_or_init(|| parse_id_file("/etc/group"))
}

fn parse_id_file(path: &str) -> HashMap<u32, String> {
    let Ok(raw) = fs::read_to_string(path) else {
        return HashMap::new();
    };
    let mut map = HashMap::new();
    for line in raw.lines() {
        let mut fields = line.split(':');
        let name = fields.next().unwrap_or("");
        let _password = fields.next();
        let Some(id) = fields.next().and_then(|id| id.parse::<u32>().ok()) else {
            continue;
        };
        if !name.is_empty() {
            map.insert(id, name.to_string());
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let unique = format!(
            "penguimde-files-{tag}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let path = std::env::temp_dir().join(unique);
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn paste_into_same_folder_is_a_noop() {
        let dir = temp_dir("same");
        let file = dir.join("kept.txt");
        fs::write(&file, b"content").unwrap();

        let report = paste(
            std::slice::from_ref(&file),
            &dir,
            true,
            ConflictPolicy::Overwrite,
        )
        .unwrap();

        assert_eq!(report.completed, 0);
        assert_eq!(report.skipped, 1);
        assert!(
            file.exists(),
            "overwrite must never delete the source in-place"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn auto_rename_adds_numeric_suffix() {
        let source_dir = temp_dir("rename-src");
        let destination = temp_dir("rename-dst");
        let source = source_dir.join("report.txt");
        fs::write(&source, b"new").unwrap();
        fs::write(destination.join("report.txt"), b"old").unwrap();

        let report = paste(&[source], &destination, false, ConflictPolicy::AutoRename).unwrap();

        assert_eq!(report.completed, 1);
        assert_eq!(report.renamed, 1);
        assert!(destination.join("report (1).txt").exists());
        assert_eq!(fs::read(destination.join("report.txt")).unwrap(), b"old");
        let _ = fs::remove_dir_all(source_dir);
        let _ = fs::remove_dir_all(destination);
    }

    #[test]
    fn copies_directory_trees_recursively() {
        let source_dir = temp_dir("tree-src");
        let destination = temp_dir("tree-dst");
        let tree = source_dir.join("project");
        fs::create_dir_all(tree.join("src")).unwrap();
        fs::write(tree.join("src/main.rs"), b"fn main() {}").unwrap();

        let report = paste(&[tree], &destination, false, ConflictPolicy::Overwrite).unwrap();

        assert_eq!(report.completed, 1);
        assert_eq!(
            fs::read(destination.join("project/src/main.rs")).unwrap(),
            b"fn main() {}"
        );
        let _ = fs::remove_dir_all(source_dir);
        let _ = fs::remove_dir_all(destination);
    }

    #[test]
    fn permission_strings_are_posix_style() {
        assert_eq!(permissions_string(0o755, true), "drwxr-xr-x");
        assert_eq!(permissions_string(0o644, false), "-rw-r--r--");
    }
}

fn user_name(uid: u32) -> String {
    users()
        .get(&uid)
        .cloned()
        .unwrap_or_else(|| uid.to_string())
}

fn group_name(gid: u32) -> String {
    groups()
        .get(&gid)
        .cloned()
        .unwrap_or_else(|| gid.to_string())
}
