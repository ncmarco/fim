use std::path::{Path, PathBuf};
use std::fs;
use crate::config::Config;
use crate::scanner::scan_directory;
use crate::hashing::calculate_hashes_parallel;
use crate::snapshot::{Snapshot, FileType};
use crate::errors::FimError;
use serde::Serialize;

#[derive(Serialize)]
struct ScanJsonSummary {
    files_processed: u64,
    bytes_evaluated: u64,
    hashes_computed: u64,
    hashes_reused: u64,
    hashed_volume: u64,
    skipped_files: u64,
    warnings: usize,
}

#[derive(Serialize)]
struct FullScanOutput<'a> {
    summary: ScanJsonSummary,
    output_path: &'a PathBuf,
    warnings: &'a Vec<String>,
}

pub fn execute(directory: &Path, output: Option<&PathBuf>, config: &Config, json: bool) -> Result<(), FimError> {
    let out_dir = directory.join(".fim");
    if output.is_none() && !out_dir.exists() {
        let _ = fs::create_dir_all(&out_dir); 
    }

    let default_output = out_dir.join("latest.json");
    let output_path = match output {
        Some(p) => p.clone(),
        None => default_output.clone(),
    };

    if !json {
        println!("Scanning directory: {:?}", directory);
    }

    let mut prev_snap: Option<Snapshot> = None;
    if config.incremental && !config.full_rehash {
        let prev_path = config.snapshot_path.as_ref().unwrap_or(&default_output);
        if prev_path.exists() {
            match Snapshot::load_from_file(prev_path) {
                Ok(s) => prev_snap = Some(s),
                Err(e) => {
                    if !json {
                        println!("Notice: Could not load previous snapshot for incremental reuse: {}", e);
                    }
                }
            }
        }
    }

    let mut scan_result = scan_directory(directory, config)?;
    let mut warnings = scan_result.warnings;
    
    let mut paths_to_hash = Vec::new();
    let mut hashes_reused = 0;

    for (rel_path, entry) in scan_result.files.iter_mut() {
        if entry.file_type == FileType::Regular {
            let mut reused = false;
            // Incremental Optimization Pipeline
            // Strategy: Reusing Hashes
            // This strictly bounds execution speed perfectly avoiding O(n) block reads for massive files by evaluating:
            // 1) Same file type 2) Exact original size 3) Identical Modified Timestamps.
            // Limitation: An attacker directly overwriting a file precisely matching byte lengths and manually rolling back the MTime exclusively using `touch` or similar POSIX commands will effectively bypass this bounds heuristic dynamically.
            // For rigorous audits combating actively forged OS timestamps, users must actively inject `--full-rehash` bypassing this optimization perfectly.
            if let Some(prev) = &prev_snap {
                if let Some(prev_entry) = prev.files.get(rel_path) {
                    if prev_entry.file_type == FileType::Regular 
                        && prev_entry.size == entry.size 
                        && prev_entry.mtime == entry.mtime 
                        && prev_entry.hash.is_some() 
                    {
                        entry.hash = prev_entry.hash.clone();
                        reused = true;
                        hashes_reused += 1;
                    }
                }
            }

            if !reused {
                paths_to_hash.push(directory.join(rel_path));
            }
        }
    }

    let mut hashed_count = 0;
    let mut hashed_bytes = 0;
    let mut skipped_files = 0;

    let hash_results = calculate_hashes_parallel(&paths_to_hash);

    for (result, abs_path) in hash_results.into_iter().zip(paths_to_hash) {
        let rel_path_res = abs_path.strip_prefix(directory);
        let rel_path = match rel_path_res {
            Ok(p) => p.to_path_buf(),
            Err(_) => abs_path.clone(),
        };

        match result {
            Ok(hr) => {
                if let Some(entry) = scan_result.files.get_mut(&rel_path) {
                    entry.hash = Some(hr.hash);
                    hashed_count += 1;
                    hashed_bytes += entry.size;
                }
            }
            Err(e) => {
                warnings.push(format!("Failed to hash {:?}: {}", rel_path, e));
                skipped_files += 1;
            }
        }
    }

    let mut snapshot = Snapshot::new(directory.to_path_buf(), config);
    snapshot.files = scan_result.files;
    snapshot.statistics = scan_result.stats;
    snapshot.statistics.hashes_computed = hashed_count;
    snapshot.statistics.hashes_reused = hashes_reused;
    snapshot.warnings = warnings.clone();

    snapshot.save_to_file(&output_path)?;

    if json {
        let stats = ScanJsonSummary {
            files_processed: snapshot.statistics.files_processed,
            bytes_evaluated: snapshot.statistics.bytes_read,
            hashes_computed: hashed_count,
            hashes_reused,
            hashed_volume: hashed_bytes,
            skipped_files,
            warnings: warnings.len()
        };
        let wrapper = FullScanOutput { summary: stats, warnings: &warnings, output_path: &output_path };
        let json_str = serde_json::to_string_pretty(&wrapper).map_err(FimError::SerializationError)?;
        println!("{}", json_str);
    } else {
        println!("--- Scan Summary ---");
        println!("Total files processed: {}", snapshot.statistics.files_processed);
        println!("Total bytes evaluated: {}", snapshot.statistics.bytes_read);
        println!("Hashes uniquely computed: {}", hashed_count);
        println!("Hashes incrementally reused: {}", hashes_reused);
        println!("Hashed volume dynamically: {} bytes", hashed_bytes);
        println!("Files skipped (errors): {}", skipped_files);
        
        let error_count = warnings.len();
        if error_count > 0 {
            println!("Warnings/Errors encountered: {}", error_count);
            for w in warnings.iter().take(5) {
                println!("  - {}", w);
            }
            if error_count > 5 {
                println!("  ... and {} more. Check the snapshot for details.", error_count - 5);
            }
        } else {
            println!("Warnings/Errors: 0");
        }

        println!("Snapshot saved to: {:?}", output_path);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::time::SystemTime;

    fn get_temp_path(name: &str) -> PathBuf {
        env::temp_dir().join(format!("fim_scan_cmd_{}_{}", name, SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_micros()))
    }

    #[test]
    fn test_scan_orchestration_json_struct() {
        let root = get_temp_path("root");
        fs::create_dir_all(&root).unwrap();
        
        fs::write(root.join("file1.txt"), "content1").unwrap();

        let output = get_temp_path("snapshot.json");
        let config = Config::default();

        let result = execute(&root, Some(&output), &config, true);
        assert!(result.is_ok());

        assert!(output.exists());
        fs::remove_dir_all(root).unwrap();
        fs::remove_file(output).unwrap();
    }
}
