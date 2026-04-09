use std::path::PathBuf;
use std::collections::HashMap;
use crate::snapshot::{Snapshot, FileEntry};

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum DiffCategory {
    Added,
    Removed,
    Modified,
    MetadataChanged,
    Unchanged,
    Renamed(PathBuf), 
}

#[derive(Debug, Clone)]
pub struct DiffResult {
    pub path: PathBuf,
    pub category: DiffCategory,
}

pub struct DiffOptions {
    pub track_metadata: bool,
    pub infer_renames: bool,
}

fn is_metadata_different(old: &FileEntry, new: &FileEntry) -> bool {
    old.permissions != new.permissions || old.mtime != new.mtime || old.file_type != new.file_type
}

pub fn compare_snapshots(old: &Snapshot, new: &Snapshot, options: &DiffOptions) -> Vec<DiffResult> {
    let mut results = Vec::new();
    
    let mut added_entries = Vec::new(); 
    let mut removed_entries = Vec::new(); 

    // Sweep strictly comparing existing overlaps correctly initially
    for (old_path, old_entry) in &old.files {
        match new.files.get(old_path) {
            Some(new_entry) => {
                let hash_changed = old_entry.hash != new_entry.hash;

                if hash_changed {
                    results.push(DiffResult {
                        path: old_path.clone(),
                        category: DiffCategory::Modified,
                    });
                } else if options.track_metadata && is_metadata_different(old_entry, new_entry) {
                    results.push(DiffResult {
                        path: old_path.clone(),
                        category: DiffCategory::MetadataChanged,
                    });
                } else {
                    results.push(DiffResult {
                        path: old_path.clone(),
                        category: DiffCategory::Unchanged,
                    });
                }
            }
            None => {
                removed_entries.push(old_path.clone());
            }
        }
    }

    // Capture explicit absolute brand new entries cleanly isolating bounds.
    for new_path in new.files.keys() {
        if !old.files.contains_key(new_path) {
            added_entries.push(new_path.clone());
        }
    }

    // Rename heuristic pipeline
    // Limitation Strategy: Rename inference relies strictly on identical Content Digests (hashes).
    // This is mathematically fast and covers 99% of normal file moves efficiently structurally.
    // However, if multiple files share the exact identical hash (e.g., duplicated exactly empty files)
    // the algorithm strictly bounds sequentially matching 1-to-1 without absolute deterministic deterministic topological footprint mapping guarantees across identical matches linearly!
    if options.infer_renames {
        let mut removed_hashes: HashMap<String, Vec<PathBuf>> = HashMap::new();
        for p in &removed_entries {
            if let Some(entry) = old.files.get(p) {
                if let Some(hash) = entry.hash.as_ref() {
                    removed_hashes.entry(hash.clone()).or_default().push(p.clone());
                }
            }
        }

        let mut next_added = Vec::new();

        for added_path in added_entries {
            let mut renamed_old_path = None;
            
            if let Some(new_entry) = new.files.get(&added_path) {
                if let Some(added_hash) = new_entry.hash.as_ref() {
                    if let Some(removed_candidates) = removed_hashes.get_mut(added_hash) {
                        if !removed_candidates.is_empty() {
                            renamed_old_path = Some(removed_candidates.remove(0));
                        }
                    }
                }
            }

            match renamed_old_path {
                Some(old_path) => {
                    results.push(DiffResult {
                        path: added_path,
                        category: DiffCategory::Renamed(old_path),
                    });
                }
                None => {
                    next_added.push(added_path);
                }
            }
        }

        added_entries = next_added;

        // Verify remaining removed contexts avoiding unwrap crashes mapped seamlessly linearly
        let mut final_removed = Vec::new();
        for p in removed_entries {
            let mut remains = true;
            if let Some(entry) = old.files.get(&p) {
                if let Some(hash) = entry.hash.as_ref() {
                    if let Some(cands) = removed_hashes.get(hash) {
                        if !cands.contains(&p) {
                            remains = false; // Claimed successfully upstream mathematically!
                        }
                    }
                }
            }
            if remains {
                final_removed.push(p);
            }
        }
        removed_entries = final_removed;
    }

    for p in removed_entries {
        results.push(DiffResult { path: p, category: DiffCategory::Removed });
    }

    for p in added_entries {
        results.push(DiffResult { path: p, category: DiffCategory::Added });
    }

    // Ensure completely deterministic output matrices across systems efficiently!
    results.sort_by(|a, b| a.path.cmp(&b.path));

    results
}
