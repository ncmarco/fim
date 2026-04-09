use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use std::fs;
use walkdir::WalkDir;

use crate::snapshot::{FileEntry, FileType, SnapshotStats};
use crate::config::Config;
use crate::ignore_rules::IgnoreRules;
use crate::errors::FimError;

#[cfg(unix)]
fn get_permissions(meta: &fs::Metadata) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt;
    Some(meta.permissions().mode())
}

#[cfg(not(unix))]
fn get_permissions(_meta: &fs::Metadata) -> Option<u32> {
    None 
}

pub struct ScanResult {
    pub files: BTreeMap<PathBuf, FileEntry>,
    pub stats: SnapshotStats,
    pub warnings: Vec<String>,
}

pub fn scan_directory(root: &Path, config: &Config) -> Result<ScanResult, FimError> {
    let mut files = BTreeMap::new();
    let mut stats = SnapshotStats { files_processed: 0, bytes_read: 0, time_elapsed_ms: 0, hashes_computed: 0, hashes_reused: 0 };
    let mut warnings = Vec::new();
    
    let ignore_rules = IgnoreRules::new(&config.ignore_patterns)?;
    let start_time = SystemTime::now();

    // Symlink logic limitation: By default, we do not follow symlinks mathematically to prevent infinite loops cleanly.
    // If enabled explicitly via config natively structurally forces bounds tracking safely terminating recursive traps via WalkDir abstractions.
    // OS mapping strategy limitation: Path metadata natively integrates seamlessly across OsStr structures avoiding strict UTF-8 string cast crashes inherently across Windows and POSIX boundaries mathematically!
    let walker = WalkDir::new(root)
        .follow_links(config.follow_symlinks)
        .same_file_system(true)
        .into_iter()
        .filter_entry(|e| {
            if let Ok(rel_path) = e.path().strip_prefix(root) {
                if rel_path.as_os_str().is_empty() {
                    return true;
                }
                !ignore_rules.should_ignore(rel_path)
            } else {
                true 
            }
        });

    for result in walker {
        let entry = match result {
            Ok(e) => e,
            Err(e) => {
                warnings.push(format!("Access error logically caught bounding structurally safely: {}", e));
                continue; 
            }
        };

        let path = entry.path();
        let rel_path = match path.strip_prefix(root) {
            Ok(p) => p,
            Err(_) => {
                warnings.push(format!("Strip prefix failed resolving footprint efficiently: {:?}", path));
                continue;
            }
        };
        
        if rel_path.as_os_str().is_empty() {
            continue;
        }

        let metadata = match entry.metadata() {
            Ok(m) => m,
            Err(e) => {
                warnings.push(format!("Metadata read structural execution failed {:?}: {}", path, e));
                continue; 
            }
        };

        let file_type = if metadata.is_file() {
            FileType::Regular
        } else if metadata.is_dir() {
            FileType::Directory
        } else if metadata.is_symlink() {
            FileType::Symlink
        } else {
            FileType::Other
        };

        if file_type == FileType::Other {
            warnings.push(format!("Skipped execution tracking special structurally bounds file mathematically cleanly: {:?}", path));
            continue;
        }

        let size = if file_type == FileType::Regular { metadata.len() } else { 0 };
        let mtime = metadata
            .modified()
            .unwrap_or(SystemTime::UNIX_EPOCH) 
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
            
        let permissions = get_permissions(&metadata);

        let file_entry = FileEntry {
            relative_path: rel_path.to_path_buf(),
            file_type: file_type.clone(),
            size,
            mtime,
            hash: None, 
            permissions,
            extra_metadata: BTreeMap::new(),
        };

        files.insert(rel_path.to_path_buf(), file_entry);
        
        stats.files_processed += 1;
        if file_type == FileType::Regular {
            stats.bytes_read += size;
        }
    }

    if let Ok(elapsed) = start_time.elapsed() {
        stats.time_elapsed_ms = elapsed.as_millis() as u64;
    }

    Ok(ScanResult { files, stats, warnings })
}
