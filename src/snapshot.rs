use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use chrono::{DateTime, Utc};
use std::fs;
use crate::errors::FimError;
use crate::config::Config;

pub const CURRENT_SCHEMA_VERSION: u32 = 1;
pub const CURRENT_TOOL_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum FileType {
    Regular,
    Directory,
    Symlink,
    Other,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct FileEntry {
    pub relative_path: PathBuf,
    pub file_type: FileType,
    pub size: u64,
    pub mtime: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permissions: Option<u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra_metadata: BTreeMap<String, String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct ConfigSummary {
    pub ignore_patterns: Vec<String>,
    pub max_file_size: Option<u64>,
    pub incremental: bool,
    pub follow_symlinks: bool,
}

impl From<&Config> for ConfigSummary {
    fn from(c: &Config) -> Self {
        Self {
            ignore_patterns: c.ignore_patterns.clone(),
            max_file_size: c.max_file_size,
            incremental: c.incremental,
            follow_symlinks: c.follow_symlinks,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct SnapshotStats {
    pub files_processed: u64,
    pub bytes_read: u64,
    pub time_elapsed_ms: u64,
    #[serde(default)]
    pub hashes_computed: u64,
    #[serde(default)]
    pub hashes_reused: u64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Snapshot {
    pub schema_version: u32,
    pub tool_version: String,
    pub scan_timestamp: DateTime<Utc>,
    pub scan_root: PathBuf,
    pub hash_algorithm: String,
    pub config_summary: ConfigSummary,
    pub statistics: SnapshotStats,
    pub warnings: Vec<String>,
    pub files: BTreeMap<PathBuf, FileEntry>,
}

impl Snapshot {
    pub fn new(root: PathBuf, config: &Config) -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            tool_version: CURRENT_TOOL_VERSION.to_string(),
            scan_timestamp: Utc::now(),
            scan_root: root,
            hash_algorithm: "SHA-256".to_string(),
            config_summary: config.into(),
            statistics: SnapshotStats {
                files_processed: 0,
                bytes_read: 0,
                time_elapsed_ms: 0,
                hashes_computed: 0,
                hashes_reused: 0,
            },
            warnings: Vec::new(),
            files: BTreeMap::new(),
        }
    }

    pub fn save_to_file(&self, path: &Path) -> Result<(), FimError> {
        let file = fs::File::create(path).map_err(|e| FimError::IoError { 
            path: path.to_path_buf(), 
            source: e 
        })?;
        serde_json::to_writer_pretty(file, self)?;
        Ok(())
    }

    pub fn load_from_file(path: &Path) -> Result<Self, FimError> {
        let file = fs::File::open(path).map_err(|e| FimError::IoError { 
            path: path.to_path_buf(), 
            source: e 
        })?;
        
        let snapshot: Snapshot = serde_json::from_reader(file).map_err(|e| {
            if e.is_syntax() || e.is_data() || e.is_eof() {
                FimError::MalformedSnapshot(e.to_string())
            } else {
                FimError::SerializationError(e)
            }
        })?;
        
        if snapshot.schema_version != CURRENT_SCHEMA_VERSION {
            return Err(FimError::UnsupportedSchemaVersion {
                expected: CURRENT_SCHEMA_VERSION,
                found: snapshot.schema_version,
            });
        }
        
        Ok(snapshot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_config() -> Config {
        Config::default()
    }

    #[test]
    fn test_snapshot_roundtrip() {
        let mut snap = Snapshot::new(PathBuf::from("/test"), &dummy_config());
        snap.files.insert(PathBuf::from("a.txt"), FileEntry {
            relative_path: PathBuf::from("a.txt"),
            file_type: FileType::Regular,
            size: 100,
            mtime: 123456,
            hash: Some("abcdef".to_string()),
            permissions: Some(0o644),
            extra_metadata: BTreeMap::new(),
        });

        let json = serde_json::to_string(&snap).unwrap();
        let loaded: Snapshot = serde_json::from_str(&json).unwrap();
        
        assert_eq!(loaded.schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(loaded.files.len(), 1);
        assert_eq!(loaded.files.get(&PathBuf::from("a.txt")).unwrap().size, 100);
    }

    #[test]
    fn test_unsupported_schema() {
        let json = r#"{
            "schema_version": 999,
            "tool_version": "0.1.0",
            "scan_timestamp": "2023-10-25T12:00:00Z",
            "scan_root": "/test",
            "hash_algorithm": "SHA-256",
            "config_summary": {
                "ignore_patterns": [],
                "max_file_size": null,
                "incremental": true,
                "follow_symlinks": false
            },
            "statistics": { "files_processed": 0, "bytes_read": 0, "time_elapsed_ms": 0 },
            "warnings": [],
            "files": {}
        }"#;

        let path = std::env::temp_dir().join("test_unsupported_schema.json");
        std::fs::write(&path, json).unwrap();

        match Snapshot::load_from_file(&path) {
            Err(FimError::UnsupportedSchemaVersion { expected, found }) => {
                assert_eq!(expected, CURRENT_SCHEMA_VERSION);
                assert_eq!(found, 999);
            }
            _ => panic!("Expected UnsupportedSchemaVersion error"),
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn test_stable_ordering() {
        let mut snap = Snapshot::new(PathBuf::from("/"), &dummy_config());
        snap.files.insert(PathBuf::from("z.txt"), FileEntry {
            relative_path: PathBuf::from("z.txt"),
            file_type: FileType::Regular,
            size: 1, mtime: 1, hash: None, permissions: None, extra_metadata: BTreeMap::new(),
        });
        snap.files.insert(PathBuf::from("a.txt"), FileEntry {
            relative_path: PathBuf::from("a.txt"),
            file_type: FileType::Regular,
            size: 1, mtime: 1, hash: None, permissions: None, extra_metadata: BTreeMap::new(),
        });

        let json = serde_json::to_string(&snap).unwrap();
        assert!(json.find("a.txt").unwrap() < json.find("z.txt").unwrap());
    }
}
