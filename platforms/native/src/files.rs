//! What the player leaves on this device: one small file for each name, never half written.

use std::{collections::HashMap, fs, path::{Path, PathBuf}, sync::mpsc::{Sender, channel}, thread};

enum Job { Write(PathBuf, Option<Vec<u8>>), Flush(Sender<()>) }
pub struct Files { dir: PathBuf, known: HashMap<String, Option<Vec<u8>>>, jobs: Sender<Job> }

/// Writes beside the old file and then takes its place, so that a crash leaves one of the two.
fn write(to: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let new = to.with_extension("new");
    let mut f = fs::File::create(&new)?;
    f.write_all(data)?;
    f.sync_all()?;
    drop(f);
    fs::rename(&new, to)
}
/// Only debuggable Android survey launches set INFINITY_SURVEY. The two
/// drivers replay the same task on one installation. A real fallback must
/// instead keep the player's whole profile, including their collected spark.
#[cfg(any(target_os = "android", test))]
pub fn android_dir(root: PathBuf, survey: bool, paper: bool) -> PathBuf {
    if survey {
        root.join("survey").join(if paper { "paper" } else { "hardware" })
    } else {
        root
    }
}

impl Files {
    pub fn new(dir: PathBuf) -> Files {
        if let Err(e) = fs::create_dir_all(&dir) { log::warn!("无法建立存档目录 {}：{e}", dir.display()) }
        let (jobs, todo) = channel();
        let work = move || for j in todo {
            match j {
                Job::Write(p, Some(d)) => if let Err(e) = write(&p, &d) { log::warn!("无法保存 {}：{e}", p.display()) },
                Job::Write(p, None) => { let _ = fs::remove_file(p); }
                Job::Flush(done) => { let _ = done.send(()); }
            }
        };
        if let Err(e) = thread::Builder::new().name("files".into()).spawn(work) { log::warn!("没有写入线程：{e}") }
        Files { dir, known: HashMap::new(), jobs }
    }
    fn path(&self, key: &str) -> PathBuf { self.dir.join(format!("{}.save", key.replace(|c: char| !c.is_ascii_alphanumeric(), "_"))) }
    pub fn load(&self, key: &str) -> Option<Vec<u8>> { match self.known.get(key) { Some(d) => d.clone(), None => fs::read(self.path(key)).ok() } }
    pub fn save(&mut self, key: &str, data: Option<&[u8]>) {
        let d = data.map(<[u8]>::to_vec);
        if self.known.get(key) == Some(&d) { return }
        let _ = self.jobs.send(Job::Write(self.path(key), d.clone()));
        self.known.insert(key.into(), d);
    }
    /// Waits until everything is on the disk: the system may stop the game after this.
    pub fn flush(&self) { let (a, b) = channel(); if self.jobs.send(Job::Flush(a)).is_ok() { let _ = b.recv_timeout(std::time::Duration::from_secs(2)); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn debug_windows_replay_independently_and_real_fallback_resumes() {
        let root = std::env::temp_dir().join(format!("infinity-survey-{}", std::process::id()));
        let open = |survey, paper| Files::new(android_dir(root.clone(), survey, paper));
        assert_eq!(android_dir(root.clone(), false, false), root);
        for (survey, paper, spark) in [(false, false, 1), (true, false, 2), (true, true, 3)] {
            let mut f = open(survey, paper);
            assert_eq!(f.load("courier"), None);
            f.save("courier", Some(&[spark]));
            f.flush();
        }
        assert_eq!(open(false, true).load("courier"), Some(vec![1]));
        assert_eq!(open(true, false).load("courier"), Some(vec![2]));
        assert_eq!(open(true, true).load("courier"), Some(vec![3]));
        fs::remove_dir_all(root).unwrap();
    }

    #[test] fn what_is_kept_is_still_there_afterwards() {
        let dir = std::env::temp_dir().join(format!("infinity-files-{}", std::process::id()));
        let mut f = Files::new(dir.clone());
        assert_eq!(f.load("visit"), None);
        f.save("visit", Some(&[1, 2, 3]));
        f.save("../odd name", Some(b"x"));
        assert_eq!(f.load("visit"), Some(vec![1, 2, 3]));
        f.flush();
        let mut g = Files::new(dir.clone());
        assert_eq!((g.load("visit"), g.load("../odd name")), (Some(vec![1, 2, 3]), Some(b"x".to_vec())));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        g.save("visit", None);
        g.flush();
        assert_eq!(Files::new(dir.clone()).load("visit"), None);
        fs::remove_dir_all(dir).unwrap();
    }
}
