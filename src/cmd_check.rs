use std::path::{Path, PathBuf};
use crate::config::Config;
use crate::snapshot::{Snapshot, FileType};
use crate::diff::{compare_snapshots, DiffCategory, DiffOptions};
use crate::scanner::scan_directory;
use crate::hashing::calculate_hashes_parallel;
use crate::errors::FimError;
use serde::Serialize;

#[derive(Serialize)]
struct CheckJsonResult<'a> {
    path: &'a std::path::Path,
    category: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    old_path: Option<&'a std::path::Path>,
}

#[derive(Serialize)]
struct CheckSummary {
    violations: usize, 
    added: usize,
    removed: usize,
    modified: usize,
    metadata_changed: usize,
    unchanged: usize,
    possible_renamed: usize,
    total_evaluated: usize,
    warnings: usize,
}

#[derive(Serialize)]
struct FullCheckOutput<'a> {
    summary: CheckSummary,
    details: Vec<CheckJsonResult<'a>>,
    scan_warnings: &'a Vec<String>,
}

pub fn execute(
    directory: &Path,
    snapshot_override: Option<&PathBuf>,
    config: &Config,
    json: bool,
    show_unchanged: bool,
) -> Result<usize, FimError> {
    let out_dir = directory.join(".fim");
    let default_output = out_dir.join("latest.json");
    let prev_path = snapshot_override.unwrap_or(&default_output);

    let old_snap = Snapshot::load_from_file(prev_path)?;

    if old_snap.scan_root != directory {
        if !json {
            println!("Warning: The snapshot was mathematically mapped for {:?} but scanning loosely against {:?}", old_snap.scan_root, directory);
        }
    }

    let mut scan_result = scan_directory(directory, config)?;
    let mut warnings = scan_result.warnings;
    
    let mut paths_to_hash = Vec::new();
    let mut hashes_reused = 0;

    for (rel_path, entry) in scan_result.files.iter_mut() {
        if entry.file_type == FileType::Regular {
            let mut reused = false;
            // Native incremental optimization bounds tracking execution efficiency dynamically 
            if config.incremental && !config.full_rehash {
                if let Some(prev_entry) = old_snap.files.get(rel_path) {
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
    let mut skipped_files = 0;
    let hash_results = calculate_hashes_parallel(&paths_to_hash);

    for (result, abs_path) in hash_results.into_iter().zip(paths_to_hash) {
        let prefix_res = abs_path.strip_prefix(directory);
        let rel_path = match prefix_res {
            Ok(p) => p.to_path_buf(),
            Err(_) => abs_path.clone(), // Fallback bypassing panic unwraps dynamically
        };

        match result {
            Ok(hr) => {
                if let Some(entry) = scan_result.files.get_mut(&rel_path) {
                    entry.hash = Some(hr.hash);
                    hashed_count += 1;
                }
            }
            Err(e) => {
                warnings.push(format!("Failed to dynamically hash {:?}: {}", rel_path, e));
                skipped_files += 1;
            }
        }
    }

    let mut current_snap = Snapshot::new(directory.to_path_buf(), config);
    current_snap.files = scan_result.files;

    let options = DiffOptions {
        track_metadata: config.track_metadata_only_changes,
        infer_renames: config.infer_renames,
    };

    let diff_results = compare_snapshots(&old_snap, &current_snap, &options);

    let mut summary = CheckSummary {
        violations: 0, added: 0, removed: 0, modified: 0, metadata_changed: 0, unchanged: 0, possible_renamed: 0, 
        total_evaluated: diff_results.len(), warnings: warnings.len()
    };

    let mut details = Vec::new();

    for result in &diff_results {
        let (cat_str, is_violation, old_p) = match &result.category {
            DiffCategory::Added => { summary.added += 1; ("added", true, None) },
            DiffCategory::Removed => { summary.removed += 1; ("removed", true, None) },
            DiffCategory::Modified => { summary.modified += 1; ("modified", true, None) },
            DiffCategory::MetadataChanged => { summary.metadata_changed += 1; ("metadata_changed", true, None) },
            DiffCategory::Unchanged => { summary.unchanged += 1; ("unchanged", false, None) },
            DiffCategory::Renamed(old) => { summary.possible_renamed += 1; ("possible_renamed", true, Some(old.as_path())) },
        };

        if is_violation { summary.violations += 1; }

        if is_violation || show_unchanged {
            details.push(CheckJsonResult {
                path: &result.path,
                category: cat_str,
                old_path: old_p,
            });
        }
    }

    let total_violations = summary.violations;

    if json {
        let output = FullCheckOutput { summary, details, scan_warnings: &warnings };
        let json_str = serde_json::to_string_pretty(&output).map_err(FimError::SerializationError)?;
        println!("{}", json_str);
    } else {
        println!("--- Check Summary ---");
        println!("Violations Detected: {}", total_violations);
        println!("Added:             {}", summary.added);
        println!("Removed:           {}", summary.removed);
        println!("Modified:          {}", summary.modified);
        println!("Metadata changed:  {}", summary.metadata_changed);
        println!("Possible Renames:  {}", summary.possible_renamed);
        println!("Unchanged:         {}", summary.unchanged);
        println!("Hash ops (reused: {}, computed: {}, skipped: {})", hashes_reused, hashed_count, skipped_files);
        
        if summary.warnings > 0 {
            println!("! Encountered {} structurally bounded warnings.", summary.warnings);
            for w in warnings.iter().take(5) {
                println!("  - {}", w);
            }
        }

        if !details.is_empty() {
            println!("\n--- Violation Details ---");
            for det in &details {
                if let Some(old) = det.old_path {
                    println!("{:18} | {:?} (from {:?})", det.category, det.path, old);
                } else {
                    println!("{:18} | {:?}", det.category, det.path);
                }
            }
        } else {
            println!("\nIntegrity precisely maintained effectively matching the target snapshot perfectly.");
        }
    }

    Ok(total_violations)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::env;
    use std::time::SystemTime;

    fn get_temp_path(name: &str) -> PathBuf {
        env::temp_dir().join(format!("fim_chk_cmd_{}_{}", name, SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_micros()))
    }

    #[test]
    fn test_execute_no_changes() {
        let root = get_temp_path("no_changes");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("data.txt"), "hello").unwrap();

        let s1_path = get_temp_path("s1.json");
        let config = Config::default();

        let mut initial_snap = Snapshot::new(root.clone(), &config);
        let sr = scan_directory(&root, &config).unwrap();
        for (rel, mut e) in sr.files {
           if e.size > 0 { e.hash = Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into()); }
           initial_snap.files.insert(rel, e);
        }
        initial_snap.save_to_file(&s1_path).unwrap();

        let diffs = execute(&root, Some(&s1_path), &config, false, false).unwrap();
        assert_eq!(diffs, 0);

        fs::remove_dir_all(&root).unwrap();
        fs::remove_file(&s1_path).unwrap();
    }
}
