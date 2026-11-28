use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::{self, Read},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};

pub const ACTION: &str = "app.status.read";
pub const MAX_APPS: usize = 32;

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct App {
    pub id: String,
    pub uid: u32,
    pub generation: String,
}

pub fn valid_id(id: &str) -> bool {
    id.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && id.len() <= 20
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

impl App {
    pub fn valid(&self) -> bool {
        self.uid != 0
            && self.uid != u32::MAX
            && valid_id(&self.id)
            && self.generation.len() == 32
            && self
                .generation
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    }
}

#[derive(Default)]
pub struct Enrollments(BTreeMap<String, App>);

impl Enrollments {
    pub fn load(directory: &Path, admin_uid: u32, daemon_uid: u32) -> io::Result<Self> {
        let dir = fs::symlink_metadata(directory)?;
        if !dir.is_dir() || dir.uid() != 0 || dir.mode() & 0o022 != 0 {
            return Err(io::Error::other("unsafe enrollment directory"));
        }
        let mut result = Self::default();
        for (index, entry) in fs::read_dir(directory)?.enumerate() {
            if index >= MAX_APPS {
                return Err(io::Error::other("too many enrollments"));
            }
            let entry = entry?;
            let id = entry
                .file_name()
                .into_string()
                .map_err(|_| io::Error::other("invalid enrollment name"))?;
            if !valid_id(&id) {
                return Err(io::Error::other("invalid enrollment name"));
            }
            let file = OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(entry.path())?;
            let meta = file.metadata()?;
            if !meta.is_file() || meta.uid() != 0 || meta.mode() & 0o022 != 0 || meta.nlink() != 1 {
                return Err(io::Error::other("unsafe enrollment file"));
            }
            let mut data = String::new();
            file.take(129).read_to_string(&mut data)?;
            if data.len() > 128 {
                return Err(io::Error::other("oversized enrollment"));
            }
            let mut fields = data.split_whitespace();
            let uid = fields
                .next()
                .and_then(|s| s.parse().ok())
                .ok_or_else(|| io::Error::other("invalid UID"))?;
            let generation = fields.next().unwrap_or_default().to_owned();
            if fields.next().is_some() {
                return Err(io::Error::other("unexpected enrollment fields"));
            }
            result.insert(
                App {
                    id,
                    uid,
                    generation,
                },
                admin_uid,
                daemon_uid,
            )?;
        }
        Ok(result)
    }

    fn insert(&mut self, app: App, admin_uid: u32, daemon_uid: u32) -> io::Result<()> {
        if !app.valid()
            || [admin_uid, daemon_uid].contains(&app.uid)
            || self.0.contains_key(&app.id)
            || self.for_uid(app.uid).is_some()
        {
            return Err(io::Error::other("ambiguous or privileged enrollment"));
        }
        self.0.insert(app.id.clone(), app);
        Ok(())
    }

    pub fn for_uid(&self, uid: u32) -> Option<&App> {
        self.0.values().find(|app| app.uid == uid)
    }

    pub fn named(&self, id: &str) -> Option<&App> {
        self.0.get(id)
    }

    pub fn apps(&self) -> impl Iterator<Item = &App> {
        self.0.values()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verified_uid_selects_one_enrollment_and_privileged_uids_are_rejected() {
        let mut set = Enrollments::default();
        let app = |id: &str, uid| App {
            id: id.into(),
            uid,
            generation: "a".repeat(32),
        };
        set.insert(app("reader", 901), 1000, 999).unwrap();
        assert_eq!(set.for_uid(901).unwrap().id, "reader");
        assert!(set.for_uid(902).is_none());
        for (id, uid) in [
            ("writer", 901),
            ("reader", 902),
            ("admin", 1000),
            ("daemon", 999),
            ("root", 0),
            ("../x", 905),
        ] {
            assert!(set.insert(app(id, uid), 1000, 999).is_err());
        }
    }
}
