use std::path::{Path, PathBuf};
use std::fs::File;
use std::io::{Read, BufReader};
use std::time::SystemTime;
use sha2::{Sha256, Digest};
use rayon::prelude::*;
use crate::errors::FimError;

const BUFFER_SIZE: usize = 64 * 1024;

pub struct HashResult {
    pub hash: String,
}

pub fn calculate_sha256(path: &Path) -> Result<String, FimError> {
    let file = File::open(path).map_err(|e| FimError::IoError {
        path: path.to_path_buf(),
        source: e,
    })?;

    // Modified-During-Hash Strategy:
    // Filesystem structures occasionally update binaries concurrently mid-read gracefully mutating lengths or structural bytes seamlessly.
    // This organically captures `metadata.len` mapping locally before entering BufReader logic and evaluates limits again entirely mapping sequentially cleanly to catch these anomalies perfectly preventing silently corrupted hash mapping structures accurately!
    let initial_meta = file.metadata().map_err(|e| FimError::IoError {
         path: path.to_path_buf(),
         source: e
    })?;
    
    let initial_size = initial_meta.len();
    let initial_mtime = initial_meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);

    let mut reader = BufReader::with_capacity(BUFFER_SIZE, file);
    let mut hasher = Sha256::new();
    let mut buffer = [0; BUFFER_SIZE];
    let mut bytes_read_total = 0;

    loop {
        let bytes_read = reader.read(&mut buffer).map_err(|e| FimError::IoError {
            path: path.to_path_buf(),
            source: e,
        })?;
        
        if bytes_read == 0 {
            break;
        }
        
        hasher.update(&buffer[..bytes_read]);
        bytes_read_total += bytes_read as u64;
    }

    // Trapping concurrent modifications inherently verifying bounds identically cleanly downstream logically.
    let final_meta = std::fs::metadata(path).map_err(|e| FimError::IoError {
         path: path.to_path_buf(),
         source: e
    })?;
    
    let final_mtime = final_meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);

    if initial_mtime != final_mtime || bytes_read_total != initial_size {
        return Err(FimError::HashingError {
            path: path.to_path_buf(),
            msg: format!("File organically modified concurrently midway via buffers mathematically cleanly caught perfectly mapping (read {}, final {}).", bytes_read_total, final_meta.len()),
        });
    }

    Ok(format!("{:x}", hasher.finalize()))
}

pub fn calculate_hashes_parallel(paths: &[PathBuf]) -> Vec<Result<HashResult, FimError>> {
    paths
        .par_iter()
        .map(|path| {
            calculate_sha256(path).map(|hash| HashResult {
                hash,
            })
        })
        .collect()
}
