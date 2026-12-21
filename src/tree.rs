use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub(crate) struct TreeEntry {
    pub(crate) path: PathBuf,
    pub(crate) name: String,
    pub(crate) depth: usize,
    pub(crate) is_dir: bool,
    pub(crate) expanded: bool,
}

pub(crate) struct FileTree {
    pub(crate) root: PathBuf,
    pub(crate) expanded: HashSet<PathBuf>,
    pub(crate) entries: Vec<TreeEntry>,
    pub(crate) selected: usize,
    pub(crate) scroll: usize,
}

impl FileTree {
    pub(crate) fn new(root: PathBuf) -> Self {
        let mut expanded = HashSet::new();
        expanded.insert(root.clone());
        let mut tree = Self {
            root,
            expanded,
            entries: Vec::new(),
            selected: 0,
            scroll: 0,
        };
        tree.refresh();
        tree
    }

    pub(crate) fn refresh(&mut self) {
        self.entries.clear();
        let root = self.root.clone();
        self.walk_dir(&root, 0);
        if !self.entries.is_empty() {
            self.selected = self.selected.min(self.entries.len() - 1);
        } else {
            self.selected = 0;
        }
    }

    fn walk_dir(&mut self, dir: &Path, depth: usize) {
        if depth > 8 || self.entries.len() >= 2000 {
            return;
        }
        let Ok(read) = fs::read_dir(dir) else {
            return;
        };
        let mut children: Vec<PathBuf> = read.filter_map(Result::ok).map(|e| e.path()).collect();
        children.sort_by_key(|p| {
            (
                !p.is_dir(),
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase(),
            )
        });

        for path in children {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if name == ".git" || name == "target" || name == "node_modules" {
                continue;
            }
            let is_dir = path.is_dir();
            let expanded = is_dir && self.expanded.contains(&path);
            self.entries.push(TreeEntry {
                path: path.clone(),
                name,
                depth,
                is_dir,
                expanded,
            });
            if expanded {
                self.walk_dir(&path, depth + 1);
            }
        }
    }

    pub(crate) fn toggle_expand(&mut self) -> Option<PathBuf> {
        let entry = self.entries.get(self.selected)?.clone();
        if entry.is_dir {
            if self.expanded.contains(&entry.path) {
                self.expanded.remove(&entry.path);
            } else {
                self.expanded.insert(entry.path);
            }
            self.refresh();
            None
        } else {
            Some(entry.path)
        }
    }

    pub(crate) fn collapse_or_parent(&mut self) {
        let Some(entry) = self.entries.get(self.selected).cloned() else {
            return;
        };
        if entry.is_dir && self.expanded.contains(&entry.path) {
            self.expanded.remove(&entry.path);
            self.refresh();
        } else if let Some(parent) = entry.path.parent() {
            if let Some(idx) = self.entries.iter().position(|e| e.path == parent) {
                self.selected = idx;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn tree_lists_and_expands_directories() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("dvim-tree-{nonce}"));
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/lib.rs"), "").unwrap();
        fs::write(root.join("Cargo.toml"), "").unwrap();

        let mut tree = FileTree::new(root.clone());
        assert_eq!(tree.entries.len(), 2);
        assert!(tree.entries[0].is_dir);
        assert_eq!(tree.entries[0].name, "src");

        tree.selected = 0;
        assert!(tree.toggle_expand().is_none());
        assert_eq!(tree.entries.len(), 3);
        assert_eq!(tree.entries[1].name, "lib.rs");

        tree.selected = 1;
        assert_eq!(tree.toggle_expand(), Some(root.join("src/lib.rs")));

        fs::remove_dir_all(root).unwrap();
    }
}
