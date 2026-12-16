//! Only store file paths. Reload on each change to pick up other Nodepad windows.
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

const LIMIT: usize = 10;

pub struct RecentFiles {
    store: Option<PathBuf>,
    pub paths: Vec<PathBuf>,
}

impl RecentFiles {
    pub fn new() -> Self {
        let store = if cfg!(test) {
            None
        } else {
            dirs::data_local_dir().map(|dir| dir.join("Nodepad").join("recent.json"))
        };
        Self::load(store)
    }

    fn load(store: Option<PathBuf>) -> Self {
        let mut recent = Self {
            store,
            paths: Vec::new(),
        };
        recent.refresh();
        recent
    }

    pub fn refresh(&mut self) {
        let Some(store) = &self.store else { return };
        if let Ok(data) = fs::read(store)
            && let Ok(mut paths) = serde_json::from_slice::<Vec<PathBuf>>(&data)
        {
            paths.retain(|path| path.is_absolute());
            paths.truncate(LIMIT);
            self.paths = paths;
        }
    }

    pub fn record(&mut self, path: &Path) {
        self.record_many(std::iter::once(path));
    }

    pub fn record_many<'a>(&mut self, paths: impl Iterator<Item = &'a Path>) {
        self.refresh();
        let mut changed = false;
        for path in paths {
            let Ok(path) = std::path::absolute(path) else {
                continue;
            };
            if path.to_str().is_none()
                || self.store.as_ref() == Some(&path)
                || self.paths.first() == Some(&path)
            {
                continue;
            }
            self.paths.retain(|other| !same_path(other, &path));
            self.paths.insert(0, path);
            self.paths.truncate(LIMIT);
            changed = true;
        }
        if !changed {
            return;
        }
        if let Err(err) = self.persist() {
            eprintln!("无法写入最近文件记录，{}", err);
        }
    }

    pub fn clear(&mut self) -> io::Result<()> {
        self.paths.clear();
        self.persist()
    }

    fn persist(&self) -> io::Result<()> {
        let Some(store) = &self.store else {
            return Ok(());
        };
        let dir = store.parent().expect("history has a parent directory");
        fs::create_dir_all(dir)?;
        let mut tmp = NamedTempFile::new_in(dir)?;
        serde_json::to_writer(tmp.as_file_mut(), &self.paths)?;
        tmp.persist(store)?;
        Ok(())
    }
}

fn same_path(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (std::path::absolute(a), std::path::absolute(b)) {
        (Ok(a), Ok(b)) => {
            a == b || (cfg!(windows) && a.as_os_str().eq_ignore_ascii_case(b.as_os_str()))
        }
        _ => false,
    }
}

#[test]
fn recent_files_are_bounded_persistent_and_can_be_cleared() {
    let tmp = tempfile::tempdir().unwrap();
    let store = tmp.path().join("prefs/recent.json");
    let mut recent = RecentFiles::load(Some(store.clone()));
    let path = |n| tmp.path().join(format!("第 {n} 份.txt"));
    for i in 0..12 {
        recent.record(&path(i));
    }
    recent.record(&path(3));
    let mut restored = RecentFiles::load(Some(store.clone()));
    assert_eq!(restored.paths.len(), 10);
    assert_eq!(restored.paths[..2], [path(3), path(11)]);
    assert!(!restored.paths.contains(&path(0)));
    assert_eq!(restored.paths.iter().filter(|p| **p == path(3)).count(), 1);
    restored.clear().unwrap();
    assert!(RecentFiles::load(Some(store)).paths.is_empty());
}
