use std::path::PathBuf;
use crate::config::Config;
use crate::snapshot::Snapshot;
use crate::diff::{compare_snapshots, DiffCategory, DiffOptions};
use crate::errors::FimError;
use serde::Serialize;

#[derive(Serialize)]
struct DiffJsonResult<'a> {
    path: &'a std::path::Path,
    category: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    old_path: Option<&'a std::path::Path>,
}

#[derive(Serialize)]
struct DiffSummary {
    added: usize,
    removed: usize,
    modified: usize,
    metadata_changed: usize,
    unchanged: usize,
    possible_renamed: usize,
    total_evaluated: usize,
}

#[derive(Serialize)]
struct FullDiffOutput<'a> {
    summary: DiffSummary,
    details: Vec<DiffJsonResult<'a>>,
}

pub fn execute(
    snapshot1: &PathBuf,
    snapshot2: &PathBuf,
    config: &Config,
    json: bool,
    show_unchanged: bool,
) -> Result<(), FimError> {
    // Underlying `load_from_file` schema strictly isolates unsupported compatibility states natively
    // throwing explicitly clean mapped `UnsupportedSchemaVersion` limits natively upstream into console bounds without panicking.
    let snap1 = Snapshot::load_from_file(snapshot1)?;
    let snap2 = Snapshot::load_from_file(snapshot2)?;

    let options = DiffOptions {
        track_metadata: config.track_metadata_only_changes,
        infer_renames: config.infer_renames,
    };

    let diff_results = compare_snapshots(&snap1, &snap2, &options);

    let mut summary = DiffSummary {
        added: 0, removed: 0, modified: 0, metadata_changed: 0, unchanged: 0, possible_renamed: 0, total_evaluated: diff_results.len(),
    };

    let mut details = Vec::new();

    for result in &diff_results {
        let (cat_str, old_p) = match &result.category {
            DiffCategory::Added => { summary.added += 1; ("added", None) },
            DiffCategory::Removed => { summary.removed += 1; ("removed", None) },
            DiffCategory::Modified => { summary.modified += 1; ("modified", None) },
            DiffCategory::MetadataChanged => { summary.metadata_changed += 1; ("metadata_changed", None) },
            DiffCategory::Unchanged => { summary.unchanged += 1; ("unchanged", None) },
            DiffCategory::Renamed(old) => { summary.possible_renamed += 1; ("possible_renamed", Some(old.as_path())) },
        };

        if result.category != DiffCategory::Unchanged || show_unchanged {
            details.push(DiffJsonResult {
                path: &result.path,
                category: cat_str,
                old_path: old_p,
            });
        }
    }

    if json {
        let output = FullDiffOutput { summary, details };
        // Clean JSON emission mapping perfectly logically without breaking standard pipelines dynamically
        let json_str = serde_json::to_string_pretty(&output).map_err(FimError::SerializationError)?;
        println!("{}", json_str);
    } else {
        if !details.is_empty() {
            println!("--- Comparison Details ---");
        }
        for det in &details {
            if let Some(old) = det.old_path {
                println!("{:18} | {:?} (from {:?})", det.category, det.path, old);
            } else {
                println!("{:18} | {:?}", det.category, det.path);
            }
        }
        
        println!("\n--- Diff Summary ---");
        println!("Total evaluated:   {}", summary.total_evaluated);
        println!("Added:             {}", summary.added);
        println!("Removed:           {}", summary.removed);
        println!("Modified:          {}", summary.modified);
        println!("Metadata changed:  {}", summary.metadata_changed);
        println!("Possible Renames:  {}", summary.possible_renamed);
        println!("Unchanged:         {}", summary.unchanged);
        
        if summary.unchanged > 0 && !show_unchanged {
            println!("(Use --show-unchanged to display untouched files details organically)");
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

    fn get_temp_path(name: &str) -> PathBuf {
        env::temp_dir().join(format!("fim_diff_cmd_{}_{}", name, SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_micros()))
    }

    #[test]
    fn test_diff_orch_json_generation_capabilities() {
        let config = Config::default();
        let snap1_path = get_temp_path("s1.json");
        let snap2_path = get_temp_path("s2.json");

        let s1 = Snapshot::new(PathBuf::from("/"), &config);
        let s2 = Snapshot::new(PathBuf::from("/"), &config);
        
        s1.save_to_file(&snap1_path).unwrap();
        s2.save_to_file(&snap2_path).unwrap();

        assert!(execute(&snap1_path, &snap2_path, &config, true, false).is_ok());
        assert!(execute(&snap1_path, &snap2_path, &config, false, false).is_ok());

        fs::remove_file(&snap1_path).unwrap();
        fs::remove_file(&snap2_path).unwrap();
    }
}
