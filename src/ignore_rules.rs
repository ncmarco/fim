use std::path::Path;
use globset::{Glob, GlobSet, GlobSetBuilder};
use crate::errors::FimError;

pub struct IgnoreRules {
    matcher: GlobSet,
}

impl IgnoreRules {
    pub fn new(patterns: &[String]) -> Result<Self, FimError> {
        let mut builder = GlobSetBuilder::new();
        
        for pat in patterns {
            match Glob::new(pat) {
                Ok(g) => { builder.add(g); },
                Err(e) => return Err(FimError::ConfigError(format!("Invalid glob '{}': {}", pat, e))),
            }
        }
        
        match builder.build() {
            Ok(m) => Ok(Self { matcher: m }),
            Err(e) => Err(FimError::ConfigError(format!("Failed to compile ignore rules: {}", e))),
        }
    }

    pub fn should_ignore(&self, path: &Path) -> bool {
        self.matcher.is_match(path) 
    }
}
