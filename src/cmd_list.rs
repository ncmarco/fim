use std::path::{Path, PathBuf};
use crate::snapshot::Snapshot;
use crate::errors::FimError;
use serde::Serialize;
use chrono::{DateTime, Utc};

#[derive(Serialize)]
struct ListSummary<'a> {
    schema_version: u32,
    tool_version: &'a str,
    scan_root: &'a PathBuf,
    scan_timestamp: &'a DateTime<Utc>,
    hash_algorithm: &'a str,
    total_files: usize, 
    total_bytes_hashed: u64, 
}

#[derive(Serialize)]
struct FullListOutput<'a> {
    summary: ListSummary<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    entries: Option<Vec<&'a PathBuf>>,
}

pub fn execute(snapshot_path: &Path, show_entries: bool, json: bool) -> Result<(), FimError> {
    let snap = Snapshot::load_from_file(snapshot_path)?;
    
    let summary = ListSummary {
        schema_version: snap.schema_version,
        tool_version: &snap.tool_version,
        scan_root: &snap.scan_root,
        scan_timestamp: &snap.scan_timestamp,
        hash_algorithm: &snap.hash_algorithm,
        total_files: snap.files.len(),
        total_bytes_hashed: snap.statistics.bytes_read,
    };

    let entries = if show_entries {
        Some(snap.files.keys().collect())
    } else {
        None
    };

    if json {
        let output = FullListOutput { summary, entries };
        let json_str = serde_json::to_string_pretty(&output).map_err(FimError::SerializationError)?;
        println!("{}", json_str);
    } else {
        println!("--- Snapshot Information ---");
        println!("Schema Version:  v{}", summary.schema_version);
        println!("Tool Version:    {}", summary.tool_version);
        println!("Scan Root:       {:?}", summary.scan_root);
        println!("Scan Timestamp:  {}", summary.scan_timestamp);
        println!("Hash Algorithm:  {}", summary.hash_algorithm);
        println!("Total Files Tracked: {}", summary.total_files);
        println!("Volume Context:      {} bytes", summary.total_bytes_hashed);

        if let Some(list) = entries {
            println!("\n--- File Entries ---");
            for p in list {
                println!("{:?}", p);
            }
        } else {
            println!("\n(Use --entries to list all bounding structural files cleanly)");
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::env;
    use std::time::SystemTime;
    use crate::config::Config;
    use crate::snapshot::{FileEntry, FileType};
    use std::collections::BTreeMap;

    fn get_temp_path(name: &str) -> PathBuf {
        env::temp_dir().join(format!("fim_lst_cmd_{}_{}", name, SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_micros()))
    }

    #[test]
    fn test_list_orchestrations_clean_execution() {
        let s_path = get_temp_path("s1.json");
        let config = Config::default();
        let mut snap = Snapshot::new(PathBuf::from("/"), &config);
        
        snap.files.insert(PathBuf::from("a.txt"), FileEntry {
            relative_path: PathBuf::from("a.txt"), file_type: FileType::Regular, size: 5, mtime: 0,
            hash: Some("xyz".into()), permissions: None, extra_metadata: BTreeMap::new(),
        });
        snap.statistics.bytes_read += 5;
        snap.save_to_file(&s_path).unwrap();

        assert!(execute(&s_path, true, true).is_ok());
        assert!(execute(&s_path, false, false).is_ok());

        fs::remove_file(&s_path).unwrap();
    }
}
