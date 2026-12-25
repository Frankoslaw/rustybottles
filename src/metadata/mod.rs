//! Independent metadata stages operating on an extracted game tree.

pub mod engine;
pub mod executable;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetadataValue {
    Text(String),
    TextList(Vec<String>),
    /// A path relative to the context root.
    Path(PathBuf),
}

#[derive(Debug, Clone)]
pub struct MetadataContext {
    root: PathBuf,
    pub values: HashMap<String, MetadataValue>,
}

impl MetadataContext {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            values: HashMap::new(),
        }
    }

    pub(crate) fn set_root(&mut self, root: PathBuf) {
        self.root = root;
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
}

