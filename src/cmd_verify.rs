use std::path::Path;
use crate::snapshot::Snapshot;
use crate::errors::FimError;

pub fn execute(snapshot_path: &Path) -> Result<(), FimError> {
    // The load bounds natively encompass serde JSON deserialization tracking enforcing required fields safely internally,
    // explicitly comparing mapped limits mathematically extracting constraints logically catching all EOF mapping anomalies safely!
    match Snapshot::load_from_file(snapshot_path) {
        Ok(snap) => {
            println!("Success Phase! Snapshot {:?} represents structurally sound mappings.", snapshot_path);
            println!("Tracking bounded limits containing exactly {} target footprint entries logically inside schema format v{}.", snap.files.len(), snap.schema_version);
            Ok(())
        }
        Err(e) => {
            println!("Verification Structurally Failed! Snapshot {:?} explicitly tracks logical corruptions.", snapshot_path);
            println!("Reason Tracked: {}", e);
            Err(e) // Passes strictly upward integrating standard exit pipelines mapped structurally
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::time::SystemTime;
    use crate::snapshot::Snapshot;
    use crate::errors::FimError;
    use crate::config::Config;

    fn get_temp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("fim_ver_cmd_{}_{}", name, SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_micros()))
    }

    #[test]
    fn test_valid_snapshot_verification() {
        let path = get_temp_path("valid.json");
        let config = Config::default();
        let snap = Snapshot::new(std::path::PathBuf::from("/"), &config);
        snap.save_to_file(&path).unwrap();

        assert!(execute(&path).is_ok());

        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn test_malformed_snapshot_rejection() {
        let path = get_temp_path("malformed.json");
        fs::write(&path, "{ \"schema_version\": 1, \"tool_version\": ").unwrap(); 

        let res = execute(&path);
        assert!(matches!(res, Err(FimError::MalformedSnapshot(_))));

        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn test_unsupported_schema_rejection() {
        let json = r#"{
            "schema_version": 9999,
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
        
        let path = get_temp_path("unsupported.json");
        fs::write(&path, json).unwrap(); 

        let res = execute(&path);
        assert!(matches!(res, Err(FimError::UnsupportedSchemaVersion { .. })));

        fs::remove_file(&path).unwrap();
    }
}
