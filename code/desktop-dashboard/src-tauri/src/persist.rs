//! Saving state so a crash can't leave a half-written file: the loaders read a
//! damaged file as empty, so a truncated rules.json would push an empty block
//! list to every phone, and a truncated dashboard-lock.json would drop the passphrase.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static WRITES: AtomicU64 = AtomicU64::new(0);

/// Writes `bytes` to a temp file beside `path`, flushes it to disk, then renames it
/// over `path`: the file holds the old content or the new, never a mix. The temp
/// name is unique per write, so two writers of one file (a second dashboard
/// window) never write into the same temp file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(
        ".{}-{}.tmp",
        std::process::id(),
        WRITES.fetch_add(1, Ordering::Relaxed)
    ));
    let tmp = PathBuf::from(tmp);
    let result = std::fs::File::create(&tmp).and_then(|mut file| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, path)
    });
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
        return result;
    }
    // The rename itself must survive a power cut, or the old value comes back.
    // Windows cannot open a directory; there the rename stays best effort.
    #[cfg(unix)]
    if let Some(dir) = path.parent() {
        std::fs::File::open(dir)?.sync_all()?;
    }
    result
}

/// Saves `value` as indented JSON. Logs a failure itself; the Err is for callers
/// that must not carry on as if it were saved.
pub fn save_json<T: serde::Serialize + ?Sized>(path: &Path, value: &T) -> Result<(), String> {
    save(path, serde_json::to_vec_pretty(value))
}

/// As `save_json`, without indentation, for the logs that grow.
pub fn save_json_compact<T: serde::Serialize + ?Sized>(
    path: &Path,
    value: &T,
) -> Result<(), String> {
    save(path, serde_json::to_vec(value))
}

fn save(path: &Path, json: serde_json::Result<Vec<u8>>) -> Result<(), String> {
    let result = json
        .map_err(|e| e.to_string())
        .and_then(|b| write_atomic(path, &b).map_err(|e| e.to_string()));
    if let Err(e) = &result {
        eprintln!("could not save {}: {e}", path.display());
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("opg-persist-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn names(d: &Path) -> Vec<String> {
        let mut n: Vec<String> = std::fs::read_dir(d)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        n.sort();
        n
    }

    #[test]
    fn a_save_replaces_the_file_and_leaves_no_temp_file() {
        let d = dir("ok");
        let path = d.join("rules.json");
        std::fs::write(&path, "[\"old\"]").unwrap();
        save_json(&path, &vec!["new"]).unwrap();
        let back: Vec<String> =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(back, vec!["new"]);
        assert_eq!(names(&d), vec!["rules.json"]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_save_that_fails_leaves_the_old_file_untouched() {
        use std::os::unix::fs::PermissionsExt;
        let d = dir("fail");
        let path = d.join("rules.json");
        std::fs::write(&path, "[\"com.blocked.app\"]").unwrap();
        // A folder no file can be created in: the save fails before anything is renamed.
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o555)).unwrap();
        let result = save_json(&path, &Vec::<String>::new());
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(result.is_err());
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "[\"com.blocked.app\"]"
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_save_that_cannot_be_renamed_leaves_no_temp_file() {
        let d = dir("no-rename");
        std::fs::create_dir(d.join("rules.json")).unwrap(); // a folder where the file goes
        assert!(save_json(&d.join("rules.json"), &vec!["x"]).is_err());
        assert_eq!(names(&d), vec!["rules.json"]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn writers_saving_one_file_at_once_leave_one_whole_value() {
        let d = dir("race");
        let path = d.join("rules.json");
        let values: Vec<Vec<String>> = (1..=8).map(|n| vec!["com.app".repeat(n * 40); n]).collect();
        std::thread::scope(|s| {
            for v in &values {
                let path = &path;
                s.spawn(move || (0..50).for_each(|_| save_json(path, v).unwrap()));
            }
        });
        let back: Vec<String> =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert!(values.contains(&back));
        assert_eq!(names(&d), vec!["rules.json"]);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
