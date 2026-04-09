use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::fs;
use crate::errors::FimError;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    #[default]
    Text,
    Json,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct Config {
    pub root_path: Option<PathBuf>,
    pub snapshot_path: Option<PathBuf>,
    pub ignore_patterns: Vec<String>,
    pub follow_symlinks: bool,
    pub track_metadata_only_changes: bool,
    pub infer_renames: bool,
    pub incremental: bool,
    pub full_rehash: bool,
    pub max_file_size: Option<u64>,
    pub output_format: OutputFormat,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            root_path: None,
            snapshot_path: None,
            ignore_patterns: vec![".fim/**".to_string(), "**/.DS_Store".to_string()],
            follow_symlinks: false,
            track_metadata_only_changes: true,
            infer_renames: true,
            incremental: true,
            full_rehash: false,
            max_file_size: None,
            output_format: OutputFormat::default(),
        }
    }
}

impl Config {
    pub fn load_from_file(path: &Path) -> Result<Self, FimError> {
        let content = fs::read_to_string(path).map_err(|e| FimError::IoError {
            path: path.to_path_buf(),
            source: e,
        })?;
        let config: Config = serde_json::from_str(&content)?;
        Ok(config)
    }

    pub fn save_to_file(&self, path: &Path) -> Result<(), FimError> {
        let content = serde_json::to_string_pretty(self)?;
        fs::write(path, content).map_err(|e| FimError::IoError {
            path: path.to_path_buf(),
            source: e,
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_load() {
        let json = r#"{
            "incremental": false,
            "max_file_size": 1048576,
            "output_format": "json"
        }"#;
        let config: Config = serde_json::from_str(json).unwrap();
        assert_eq!(config.incremental, false);
        assert_eq!(config.max_file_size, Some(1048576));
        assert_eq!(config.output_format, OutputFormat::Json);
        assert_eq!(config.infer_renames, true);
    }
}
