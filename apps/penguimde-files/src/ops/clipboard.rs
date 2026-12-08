//! Internal cut/copy clipboard. File contents never live here — only paths.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Clipboard {
    #[default]
    Empty,
    Copy(Vec<PathBuf>),
    Cut(Vec<PathBuf>),
}

impl Clipboard {
    pub fn copy(paths: Vec<PathBuf>) -> Self {
        if paths.is_empty() {
            Self::Empty
        } else {
            Self::Copy(paths)
        }
    }

    pub fn cut(paths: Vec<PathBuf>) -> Self {
        if paths.is_empty() {
            Self::Empty
        } else {
            Self::Cut(paths)
        }
    }

    pub fn paths(&self) -> &[PathBuf] {
        match self {
            Self::Empty => &[],
            Self::Copy(paths) | Self::Cut(paths) => paths,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.paths().is_empty()
    }

    pub fn is_cut(&self, path: &Path) -> bool {
        match self {
            Self::Cut(paths) => paths.iter().any(|p| p == path),
            _ => false,
        }
    }

    pub fn clear(&mut self) {
        *self = Self::Empty;
    }
}
