use rea_policy::enrollment::{App, MAX_APPS};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::{
        fd::AsRawFd,
        unix::fs::{MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
};

pub const MAX_VALUE: usize = 128;
const MAX_FILE: u64 = 4096;
const KEY: &str = "system.label";
const DEFAULT: &str = "REA Linux Mobile";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Invalid,
    Unsupported,
    ReadOnly,
    Unavailable,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct State {
    schema_version: u32,
    label: String,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Grants {
    allowed: Vec<App>,
}

pub struct Store {
    directory: PathBuf,
    _lock: File,
}

fn valid_label(label: &str) -> bool {
    !label.is_empty()
        && label.len() <= MAX_VALUE
        && !label.chars().any(char::is_control)
        && label.trim() == label
}

fn check_file(file: &File) -> io::Result<()> {
    let metadata = file.metadata()?;
    // SAFETY: geteuid does not dereference pointers.
    if !metadata.is_file()
        || metadata.uid() != unsafe { libc::geteuid() }
        || metadata.mode() & 0o077 != 0
        || metadata.nlink() != 1
    {
        return Err(io::Error::other("unsafe config file"));
    }
    Ok(())
}

impl Store {
    pub fn open(directory: &Path) -> io::Result<Self> {
        let metadata = fs::symlink_metadata(directory)?;
        // SAFETY: geteuid does not dereference pointers.
        if !metadata.is_dir()
            || metadata.uid() != unsafe { libc::geteuid() }
            || metadata.mode() & 0o777 != 0o700
        {
            return Err(io::Error::other("unsafe config directory"));
        }
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(directory.join("writer.lock"))?;
        check_file(&lock)?;
        // SAFETY: the owned File keeps the descriptor valid.
        if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let store = Self {
            directory: directory.into(),
            _lock: lock,
        };
        for name in ["config.next", "grants.next"] {
            store.remove_interrupted(name)?;
        }
        if let Ok(Some(state)) = store.load()
            && state.schema_version == 0
        {
            store.save(&State {
                schema_version: 1,
                label: state.label,
            })?;
        }
        Ok(store)
    }

    fn remove_interrupted(&self, name: &str) -> io::Result<()> {
        let stale = self.directory.join(name);
        match OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&stale)
        {
            Ok(file) => {
                check_file(&file)?;
                fs::remove_file(stale)?;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        Ok(())
    }

    fn read_record<T: DeserializeOwned>(&self, name: &str) -> io::Result<Option<T>> {
        let file = match OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(self.directory.join(name))
        {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        check_file(&file)?;
        let mut bytes = Vec::new();
        file.take(MAX_FILE + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_FILE {
            return Err(io::Error::other("config too large"));
        }
        Ok(Some(serde_json::from_slice(&bytes)?))
    }

    fn load(&self) -> io::Result<Option<State>> {
        let Some(result): Option<State> = self.read_record("config.json")? else {
            return Ok(None);
        };
        if result.schema_version > 1 || !valid_label(&result.label) {
            return Err(io::Error::other("unsupported config schema or value"));
        }
        Ok(Some(result))
    }

    fn save(&self, state: &State) -> io::Result<()> {
        self.write_record("config.json", "config.next", state)
    }

    fn write_record<T: Serialize>(&self, name: &str, next: &str, state: &T) -> io::Result<()> {
        let temporary = self.directory.join(next);
        let mut data = serde_json::to_vec(state)?;
        data.push(b'\n');
        if data.len() as u64 > MAX_FILE {
            return Err(io::Error::other("state too large"));
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)?;
        let result = (|| {
            file.write_all(&data)?;
            file.sync_all()?;
            fs::rename(&temporary, self.directory.join(name))?;
            File::open(&self.directory)?.sync_all()
        })();
        if result.is_err() {
            let _ = fs::remove_file(temporary);
        }
        result
    }

    fn grants(&self) -> Result<Grants, Error> {
        let grants: Grants = self
            .read_record("grants.json")
            .map_err(|_| Error::Unavailable)?
            .unwrap_or_default();
        if grants.allowed.len() > MAX_APPS
            || grants.allowed.iter().any(|app| !app.valid())
            || !grants
                .allowed
                .windows(2)
                .all(|pair| pair[0].id < pair[1].id)
        {
            return Err(Error::Unavailable);
        }
        Ok(grants)
    }

    pub fn app_allowed(&self, app: &App) -> Result<bool, Error> {
        Ok(self.grants()?.allowed.contains(app))
    }

    pub fn set_app_allowed(
        &mut self,
        app: &App,
        allowed: bool,
        current: impl Fn(&App) -> bool,
    ) -> Result<(), Error> {
        let mut grants = self.grants()?;
        grants
            .allowed
            .retain(|grant| grant.id != app.id && current(grant));
        if allowed {
            grants.allowed.push(app.clone());
        }
        grants.allowed.sort();
        self.write_record("grants.json", "grants.next", &grants)
            .map_err(|_| Error::Unavailable)
    }

    pub fn healthy(&self) -> bool {
        self.load().is_ok()
    }

    pub fn get(&self, key: &str) -> Result<String, Error> {
        match key {
            "schema.version" => Ok("1".into()),
            KEY => Ok(self
                .load()
                .map_err(|_| Error::Unavailable)?
                .map_or_else(|| DEFAULT.into(), |state| state.label)),
            _ => Err(Error::Unsupported),
        }
    }

    pub fn set(&mut self, key: &str, value: &str) -> Result<(), Error> {
        match key {
            "schema.version" => return Err(Error::ReadOnly),
            KEY if valid_label(value) => {}
            KEY => return Err(Error::Invalid),
            _ => return Err(Error::Unsupported),
        }
        self.load().map_err(|_| Error::Unavailable)?;
        self.save(&State {
            schema_version: 1,
            label: value.into(),
        })
        .map_err(|_| Error::Unavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        os::unix::fs::{PermissionsExt, symlink},
        time::{SystemTime, UNIX_EPOCH},
    };

    fn temp() -> PathBuf {
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("rea-config-{}-{id}", std::process::id()));
        fs::create_dir(&path).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        path
    }

    fn put(path: &Path, value: &[u8]) {
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
            .unwrap()
            .write_all(value)
            .unwrap();
    }

    #[test]
    fn migration_interrupted_write_and_lock() {
        let dir = temp();
        put(
            &dir.join("config.json"),
            br#"{"schema_version":0,"label":"legacy"}"#,
        );
        put(&dir.join("config.next"), b"interrupted");
        let mut store = Store::open(&dir).unwrap();
        assert!(!dir.join("config.next").exists());
        assert!(
            fs::read_to_string(dir.join("config.json"))
                .unwrap()
                .contains("\"schema_version\":1")
        );
        assert!(Store::open(&dir).is_err());
        assert_eq!(store.get(KEY).unwrap(), "legacy");
        store.set(KEY, "new").unwrap();
        drop(store);
        assert_eq!(Store::open(&dir).unwrap().get(KEY).unwrap(), "new");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn grants_are_revocable_and_do_not_follow_a_reenrollment() {
        let dir = temp();
        let original = App {
            id: "reader".into(),
            uid: 901,
            generation: "a".repeat(32),
        };
        let replacement = App {
            generation: "b".repeat(32),
            ..original.clone()
        };
        let mut store = Store::open(&dir).unwrap();
        assert!(!store.app_allowed(&original).unwrap());
        store.set_app_allowed(&original, true, |_| true).unwrap();
        drop(store);
        let mut store = Store::open(&dir).unwrap();
        assert!(store.app_allowed(&original).unwrap());
        assert!(!store.app_allowed(&replacement).unwrap());
        store
            .set_app_allowed(&replacement, false, |_| true)
            .unwrap();
        assert!(!store.app_allowed(&original).unwrap());
        assert!(!store.app_allowed(&replacement).unwrap());
        let path = dir.join("grants.json");
        fs::remove_file(&path).unwrap();
        symlink("writer.lock", &path).unwrap();
        assert_eq!(store.app_allowed(&replacement), Err(Error::Unavailable));
        assert_eq!(
            store.set_app_allowed(&replacement, true, |_| true),
            Err(Error::Unavailable)
        );
        assert!(fs::symlink_metadata(&path).unwrap().is_symlink());
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn invalid_writes_and_corruption_leave_state_unchanged() {
        let dir = temp();
        let path = dir.join("config.json");
        let bad = br#"{"schema_version":1,"label":"safe","extra":"corruption"}"#;
        put(&path, bad);
        let mut store = Store::open(&dir).unwrap();
        assert!(!store.healthy());
        assert_eq!(store.get(KEY), Err(Error::Unavailable));
        assert_eq!(store.set(KEY, "safe"), Err(Error::Unavailable));
        assert_eq!(store.set("../config.json", "safe"), Err(Error::Unsupported));
        assert_eq!(store.set(KEY, &"x".repeat(129)), Err(Error::Invalid));
        assert_eq!(store.set("schema.version", "2"), Err(Error::ReadOnly));
        assert_eq!(fs::read(&path).unwrap(), bad);
        fs::remove_file(&path).unwrap();
        symlink("writer.lock", &path).unwrap();
        assert_eq!(store.set(KEY, "safe"), Err(Error::Unavailable));
        assert!(fs::symlink_metadata(&path).unwrap().is_symlink());
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }
}
