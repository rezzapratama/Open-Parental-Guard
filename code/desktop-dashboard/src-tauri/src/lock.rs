//! sec3: the dashboard's own passphrase. The check runs in the command
//! dispatcher (see `command_allowed`), not in the page: hiding the screen alone
//! could be undone from the webview's developer tools.
//!
//! What it guards: the dashboard window, e.g. on a parent's computer left
//! unlocked. Not the data folder: whoever can read or delete files there gets
//! past any check made by this app, so that is left to the computer's own login.

use argon2::Argon2;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const MIN_PASSPHRASE_CHARS: usize = 6;
/// Wrong passphrases allowed before the first wait.
const FREE_ATTEMPTS: u32 = 5;
const FIRST_LOCKOUT_SECS: u64 = 30;
const MAX_LOCKOUT_SECS: u64 = 3600;

/// The commands the page may call while the dashboard is locked.
const OPEN_COMMANDS: &[&str] = &[
    "lock_status",
    "create_passphrase",
    "unlock_dashboard",
    "recovery_status",
    "recover_dashboard",
];

pub fn command_allowed(command: &str, unlocked: bool) -> bool {
    unlocked || OPEN_COMMANDS.contains(&command)
}

/// What is kept on disk: the hash, never the passphrase, and the failure
/// count, so quitting the dashboard doesn't reset the wait.
#[derive(Serialize, Deserialize, Default)]
struct Stored {
    hash: Option<String>,
    #[serde(default)]
    failed_attempts: u32,
    #[serde(default)]
    locked_until: u64,
    /// Hash of the one-time recovery code. Cleared when the code is used.
    #[serde(default)]
    recovery_hash: Option<String>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct LockStatus {
    pub configured: bool,
    pub unlocked: bool,
    pub retry_after_secs: u64,
}

pub struct DashboardLock {
    file: PathBuf,
    stored: Stored,
    // In memory only: every start of the dashboard begins locked.
    unlocked: bool,
    // The file exists but could not be read: refuse to create or unlock, so a damaged
    // file never silently turns the lock into a first run.
    corrupt: bool,
}

/// The 5th wrong passphrase in a row costs 30 s; each one after it doubles the wait, up to an hour.
fn lockout_secs(failed_attempts: u32) -> u64 {
    let doublings = failed_attempts.saturating_sub(FREE_ATTEMPTS).min(16);
    (FIRST_LOCKOUT_SECS << doublings).min(MAX_LOCKOUT_SECS)
}

impl DashboardLock {
    pub fn load(file: PathBuf) -> Self {
        let mut corrupt = false;
        let stored = match std::fs::read_to_string(&file) {
            Ok(json) => match serde_json::from_str(&json) {
                Ok(stored) => stored,
                Err(e) => {
                    eprintln!("dashboard lock file {} is unreadable: {e}", file.display());
                    corrupt = true;
                    Stored::default()
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Stored::default(),
            Err(e) => {
                eprintln!("could not read {}: {e}", file.display());
                corrupt = true;
                Stored::default()
            }
        };
        Self {
            file,
            stored,
            unlocked: false,
            corrupt,
        }
    }

    fn save(&self) -> Result<(), String> {
        crate::persist::save_json(&self.file, &self.stored)
    }

    /// Saves a new passphrase hash, or puts the old one back: a passphrase kept
    /// only in memory would be gone at the next start, letting anyone set one.
    fn store_hash(&mut self, hash: String) -> Result<(), String> {
        let old = self.stored.hash.replace(hash);
        self.save().map_err(|_| {
            self.stored.hash = old;
            "Could not save the passphrase. Check the disk and try again.".to_string()
        })
    }

    pub fn is_unlocked(&self) -> bool {
        self.unlocked
    }

    pub fn status(&self, now: u64) -> LockStatus {
        LockStatus {
            // A corrupt file still means "a passphrase was set": the page must offer
            // unlock, not first-run setup.
            configured: self.stored.hash.is_some() || self.corrupt,
            unlocked: self.unlocked,
            retry_after_secs: self.stored.locked_until.saturating_sub(now),
        }
    }

    fn hash(passphrase: &str) -> Result<String, String> {
        if passphrase.chars().count() < MIN_PASSPHRASE_CHARS {
            return Err(format!("Use at least {MIN_PASSPHRASE_CHARS} characters."));
        }
        Argon2::default()
            .hash_password(passphrase.as_bytes())
            .map(|hash| hash.to_string())
            .map_err(|_| "Could not store the passphrase.".to_string())
    }

    /// First run only: afterwards the passphrase changes through `change`, which asks for the old one.
    pub fn create(&mut self, passphrase: &str) -> Result<(), String> {
        if self.corrupt {
            return Err(
                "The dashboard lock file is unreadable. Restore it, or delete it if you accept losing the passphrase."
                    .to_string(),
            );
        }
        if self.stored.hash.is_some() {
            return Err("A passphrase is already set.".to_string());
        }
        self.store_hash(Self::hash(passphrase)?)?;
        self.unlocked = true;
        Ok(())
    }

    /// Checks the passphrase, counting failures. During a wait the passphrase
    /// isn't even checked, so guessing on doesn't tell anything.
    fn check(&mut self, passphrase: &str, now: u64) -> Result<(), String> {
        if self.corrupt {
            return Err(
                "The dashboard lock file is unreadable. Restore it, or delete it if you accept losing the passphrase."
                    .to_string(),
            );
        }
        let Some(hash) = self.stored.hash.as_deref() else {
            return Err("No passphrase is set yet.".to_string());
        };
        if now < self.stored.locked_until {
            return Err(format!(
                "Too many wrong passphrases. Try again in {} s.",
                self.stored.locked_until - now
            ));
        }
        if Argon2::default()
            .verify_password(passphrase.as_bytes(), hash)
            .is_ok()
        {
            self.stored.failed_attempts = 0;
            self.stored.locked_until = 0;
            let _ = self.save();
            return Ok(());
        }
        self.stored.failed_attempts += 1;
        if self.stored.failed_attempts >= FREE_ATTEMPTS {
            self.stored.locked_until = now + lockout_secs(self.stored.failed_attempts);
        }
        let _ = self.save(); // the wait still applies in memory
        Err("Wrong passphrase.".to_string())
    }

    pub fn unlock(&mut self, passphrase: &str, now: u64) -> Result<(), String> {
        self.check(passphrase, now)?;
        self.unlocked = true;
        Ok(())
    }

    pub fn lock(&mut self) {
        self.unlocked = false;
    }

    pub fn change(&mut self, current: &str, replacement: &str, now: u64) -> Result<(), String> {
        if !self.unlocked {
            return Err("The dashboard is locked.".to_string());
        }
        let hash = Self::hash(replacement)?;
        self.check(current, now)?;
        self.store_hash(hash)
    }

    pub fn recovery_available(&self) -> bool {
        self.stored.recovery_hash.is_some()
    }

    /// Creates a one-time recovery code. Returns it once; only the hash is kept.
    pub fn create_recovery(&mut self) -> Result<String, String> {
        if !self.unlocked {
            return Err("The dashboard is locked.".to_string());
        }
        let mut raw = [0u8; 8];
        getrandom::fill(&mut raw).map_err(|_| "Could not create a recovery code.".to_string())?;
        let code = raw
            .chunks(2)
            .map(|pair| format!("{:02X}{:02X}", pair[0], pair[1]))
            .collect::<Vec<_>>()
            .join("-");
        let hash = Argon2::default()
            .hash_password(code.as_bytes())
            .map(|hash| hash.to_string())
            .map_err(|_| "Could not store the recovery code.".to_string())?;
        self.stored.recovery_hash = Some(hash);
        self.save()
            .map_err(|_| "Could not save the recovery code.".to_string())?;
        Ok(code)
    }

    /// Sets a new passphrase with the one-time recovery code. The code is spent.
    pub fn recover(&mut self, code: &str, new_passphrase: &str, now: u64) -> Result<(), String> {
        if self.corrupt {
            return Err(
                "The dashboard lock file is unreadable. Restore it, or delete it if you accept losing the passphrase."
                    .to_string(),
            );
        }
        if now < self.stored.locked_until {
            return Err(format!(
                "Too many wrong attempts. Try again in {} s.",
                self.stored.locked_until - now
            ));
        }
        let Some(recovery_hash) = self.stored.recovery_hash.clone() else {
            return Err("No recovery code was created.".to_string());
        };
        let hash = Self::hash(new_passphrase)?;
        if Argon2::default()
            .verify_password(code.as_bytes(), recovery_hash.as_str())
            .is_err()
        {
            self.stored.failed_attempts += 1;
            if self.stored.failed_attempts >= FREE_ATTEMPTS {
                self.stored.locked_until = now + lockout_secs(self.stored.failed_attempts);
            }
            let _ = self.save();
            return Err("Wrong recovery code.".to_string());
        }
        self.stored.recovery_hash = None;
        self.stored.failed_attempts = 0;
        self.stored.locked_until = 0;
        self.store_hash(hash)?;
        self.unlocked = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_000_000;

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("opg-lock-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("dashboard-lock.json")
    }

    fn with_passphrase(name: &str) -> (PathBuf, DashboardLock) {
        let file = temp_file(name);
        let mut lock = DashboardLock::load(file.clone());
        lock.create("correct horse").unwrap();
        (file, lock)
    }

    #[test]
    fn a_new_dashboard_stays_locked_until_a_passphrase_is_created() {
        let mut lock = DashboardLock::load(temp_file("new"));
        assert_eq!(
            lock.status(NOW),
            LockStatus {
                configured: false,
                unlocked: false,
                retry_after_secs: 0
            }
        );
        assert!(lock.unlock("anything", NOW).is_err());
        lock.create("correct horse").unwrap();
        assert_eq!(
            lock.status(NOW),
            LockStatus {
                configured: true,
                unlocked: true,
                retry_after_secs: 0
            }
        );
    }

    #[test]
    fn granting_an_exception_needs_the_unlocked_dashboard() {
        assert!(!command_allowed("grant_app_exception", false));
        assert!(!command_allowed("decide_exception_request", false));
        assert!(!command_allowed("set_silent_mode", false));
        assert!(!command_allowed("set_chat_evidence", false));
        assert!(!command_allowed("wipe_chat_evidence", false));
        assert!(!command_allowed("request_message_content", false));
        assert!(!command_allowed("set_message_content_consent", false));
        assert!(!command_allowed("set_remote_session_consent", false));
        assert!(!command_allowed("start_remote_session", false));
        assert!(command_allowed("grant_app_exception", true));
    }

    #[test]
    fn short_passphrases_are_refused() {
        let mut lock = DashboardLock::load(temp_file("short"));
        assert!(lock.create("12345").is_err());
        assert!(!lock.status(NOW).configured);
        assert!(lock.create("123456").is_ok());
    }

    #[test]
    fn a_passphrase_is_created_only_once() {
        let (_, mut lock) = with_passphrase("once");
        assert!(lock.create("someone else").is_err());
        lock.lock();
        assert!(lock.unlock("correct horse", NOW).is_ok());
    }

    #[test]
    fn a_restart_starts_locked_and_only_the_passphrase_unlocks() {
        let (file, _) = with_passphrase("restart");
        let mut lock = DashboardLock::load(file);
        assert!(!lock.is_unlocked());
        assert!(lock.unlock("correct horsE", NOW).is_err());
        assert!(!lock.is_unlocked());
        assert!(lock.unlock("correct horse", NOW).is_ok());
        assert!(lock.is_unlocked());
    }

    #[test]
    fn the_file_holds_a_hash_not_the_passphrase() {
        let (file, _) = with_passphrase("hash");
        let json = std::fs::read_to_string(file).unwrap();
        assert!(!json.contains("correct horse"));
        assert!(json.contains("$argon2id$"));
    }

    #[test]
    fn wrong_passphrases_lead_to_growing_waits() {
        let (_, mut lock) = with_passphrase("waits");
        lock.lock();
        for _ in 0..4 {
            assert!(lock.unlock("wrong", NOW).is_err());
        }
        assert_eq!(lock.status(NOW).retry_after_secs, 0);
        assert!(lock.unlock("wrong", NOW).is_err());
        assert_eq!(lock.status(NOW).retry_after_secs, 30);
        // Even the right passphrase waits.
        assert!(lock.unlock("correct horse", NOW + 29).is_err());
        assert!(!lock.is_unlocked());
        assert!(lock.unlock("wrong", NOW + 30).is_err());
        assert_eq!(lock.status(NOW + 30).retry_after_secs, 60);
        assert!(lock.unlock("correct horse", NOW + 90).is_ok());
        // Success starts the count over.
        lock.lock();
        assert!(lock.unlock("wrong", NOW + 90).is_err());
        assert_eq!(lock.status(NOW + 90).retry_after_secs, 0);
    }

    #[test]
    fn the_wait_is_capped_at_an_hour() {
        assert_eq!(lockout_secs(5), 30);
        assert_eq!(lockout_secs(6), 60);
        assert_eq!(lockout_secs(12), 3600);
        assert_eq!(lockout_secs(500), 3600);
    }

    #[test]
    fn a_restart_does_not_end_the_wait() {
        let (file, mut lock) = with_passphrase("persist");
        lock.lock();
        for _ in 0..5 {
            let _ = lock.unlock("wrong", NOW);
        }
        let reloaded = DashboardLock::load(file);
        assert_eq!(reloaded.status(NOW).retry_after_secs, 30);
    }

    #[test]
    fn changing_needs_an_unlocked_dashboard_and_the_current_passphrase() {
        let (_, mut lock) = with_passphrase("change");
        lock.lock();
        assert!(lock.change("correct horse", "battery staple", NOW).is_err());
        assert!(lock.unlock("correct horse", NOW).is_ok());
        assert!(lock.change("wrong", "battery staple", NOW).is_err());
        assert!(lock.change("correct horse", "short", NOW).is_err());
        assert!(lock.change("correct horse", "battery staple", NOW).is_ok());
        lock.lock();
        assert!(lock.unlock("correct horse", NOW).is_err());
        assert!(lock.unlock("battery staple", NOW).is_ok());
    }

    #[test]
    fn only_the_lock_screen_commands_pass_while_locked() {
        for open in ["lock_status", "create_passphrase", "unlock_dashboard"] {
            assert!(command_allowed(open, false));
        }
        for guarded in [
            "unpair_device",
            "get_pairing_info",
            "set_blocked_apps",
            "change_passphrase",
            "lock_dashboard",
        ] {
            assert!(!command_allowed(guarded, false), "{guarded}");
            assert!(command_allowed(guarded, true), "{guarded}");
        }
    }

    /// A folder where the file goes: every later save fails at the rename.
    fn break_saves(file: &std::path::Path) {
        let _ = std::fs::remove_file(file);
        std::fs::create_dir(file).unwrap();
    }

    #[test]
    fn a_passphrase_that_cannot_be_saved_is_refused_and_not_kept() {
        let file = temp_file("unsaved-create");
        break_saves(&file);
        let mut lock = DashboardLock::load(file);
        assert!(lock.create("correct horse").is_err());
        // The unreadable path still counts as configured: the lock must not fall back
        // to first run, even though nothing new was kept.
        assert_eq!(
            lock.status(NOW),
            LockStatus {
                configured: true,
                unlocked: false,
                retry_after_secs: 0
            }
        );
    }

    #[test]
    fn a_new_passphrase_that_cannot_be_saved_leaves_the_old_one_working() {
        let (file, mut lock) = with_passphrase("unsaved-change");
        break_saves(&file);
        assert!(lock.change("correct horse", "battery staple", NOW).is_err());
        lock.lock();
        assert!(lock.unlock("battery staple", NOW).is_err());
        assert!(lock.unlock("correct horse", NOW).is_ok());
    }

    #[test]
    fn a_recovery_code_resets_the_passphrase_once() {
        let (file, mut lock) = with_passphrase("recovery");
        let code = lock.create_recovery().unwrap();
        assert!(lock.recovery_available());
        lock.lock();
        assert_eq!(
            lock.recover("SALAH-SALAH", "frasa baru", NOW),
            Err("Wrong recovery code.".to_string())
        );
        lock.recover(&code, "frasa baru", NOW).unwrap();
        assert!(!lock.recovery_available());
        assert!(lock.unlock("frasa baru", NOW).is_ok());
        lock.lock();
        assert!(lock.recover(&code, "frasa lain", NOW).is_err());
        drop(lock);
        let reloaded = DashboardLock::load(file);
        assert!(!reloaded.recovery_available());
    }

    #[test]
    fn a_corrupt_lock_file_never_becomes_a_first_run() {
        let file = temp_file("corrupt-lock");
        std::fs::write(&file, "{not json").unwrap();
        let mut lock = DashboardLock::load(file);
        assert!(lock.status(NOW).configured);
        assert!(lock.create("correct horse").is_err());
        assert!(lock.unlock("correct horse", NOW).is_err());
    }
}
