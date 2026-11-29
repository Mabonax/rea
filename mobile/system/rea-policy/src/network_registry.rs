//! Read-only network grant registry. The trusted caller holds the enrollment
//! lock across loading and use. No IPC, write authority or network activation.
use crate::{
    enrollment::{App, Enrollments, MAX_APPS, valid_id},
    network::{NetworkAction, NetworkGrant},
};
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::{self, Read},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};

#[derive(Default)]
pub struct NetworkRegistry(BTreeMap<String, NetworkGrant>);

fn parse(id: &str, data: &str) -> io::Result<NetworkGrant> {
    let invalid = || io::Error::other("invalid network grant");
    let mut fields = data.split_whitespace();
    let uid = fields
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(invalid)?;
    let generation = fields.next().ok_or_else(invalid)?.to_owned();
    let destination = fields
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(invalid)?;
    let port = fields
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(invalid)?;
    if fields.next() != Some("connect-tcp") || fields.next().is_some() {
        return Err(invalid());
    }
    let grant = NetworkGrant {
        enrollment: crate::enrollment::App {
            id: id.into(),
            uid,
            generation,
        },
        destination,
        port,
        action: NetworkAction::ConnectTcp,
    };
    if !grant.valid() {
        return Err(invalid());
    }
    Ok(grant)
}

impl NetworkRegistry {
    /// Missing or unsafe storage is an error, not a partially trusted snapshot.
    /// Valid but stale records cannot authorize any replacement enrollment.
    pub fn load(directory: &Path) -> io::Result<Self> {
        let dir = fs::symlink_metadata(directory)?;
        if !dir.is_dir() || dir.uid() != 0 || dir.mode() & 0o777 != 0o700 {
            return Err(io::Error::other("unsafe network grant directory"));
        }
        let mut result = Self::default();
        for (index, entry) in fs::read_dir(directory)?.enumerate() {
            if index >= MAX_APPS {
                return Err(io::Error::other("too many network grants"));
            }
            let entry = entry?;
            let id = entry
                .file_name()
                .into_string()
                .map_err(|_| io::Error::other("invalid grant name"))?;
            if !valid_id(&id) {
                return Err(io::Error::other("invalid grant name"));
            }
            let file = OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(entry.path())?;
            let meta = file.metadata()?;
            if !meta.is_file()
                || meta.uid() != 0
                || meta.mode() & 0o777 != 0o600
                || meta.nlink() != 1
            {
                return Err(io::Error::other("unsafe network grant file"));
            }
            let mut data = String::new();
            file.take(257).read_to_string(&mut data)?;
            if data.len() > 256 {
                return Err(io::Error::other("oversized network grant"));
            }
            result.0.insert(id.clone(), parse(&id, &data)?);
        }
        Ok(result)
    }

    /// Reload the two trusted registries for a supervisor bound to one app.
    /// The caller must hold the existing enrollment lock throughout the
    /// operation. Paths are trusted configuration, not application input.
    pub fn reload_authorization(
        base: &Path,
        id: &str,
        verified_uid: Option<u32>,
        admin_uid: u32,
        daemon_uid: u32,
    ) -> io::Result<(App, NetworkGrant)> {
        let enrollments = Enrollments::load(&base.join("apps"), admin_uid, daemon_uid)?;
        let registry = Self::load(&base.join("network-grants"))?;
        let grant = registry
            .authorization(&enrollments, id, verified_uid)
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::PermissionDenied, "network grant denied")
            })?;
        Ok((grant.enrollment.clone(), grant))
    }

    /// Resolve exclusively against the current trusted enrollment snapshot.
    pub fn authorization(
        &self,
        enrollments: &Enrollments,
        id: &str,
        verified_uid: Option<u32>,
    ) -> Option<NetworkGrant> {
        let current = enrollments.named(id)?;
        let grant = self.0.get(id)?;
        grant
            .permits(
                current,
                verified_uid,
                grant.destination,
                grant.port,
                NetworkAction::ConnectTcp,
            )
            .then(|| grant.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const VALID: &str = "42001 aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa 10.77.20.2 8443 connect-tcp";

    #[test]
    fn strict_record_validation() {
        let grant = parse("reader", VALID).unwrap();
        assert_eq!(grant.enrollment.uid, 42001);
        assert_eq!(grant.port, 8443);
        for data in [
            VALID.replace("42001", "0"),
            VALID.replace("8443", "0"),
            VALID.replace("10.77.20.2", "8.8.8.8"),
            VALID.replace("connect-tcp", "connect-udp"),
            format!("{VALID} extra"),
            VALID.replace("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "bad"),
        ] {
            assert!(parse("reader", &data).is_err());
        }
        assert!(parse("../reader", VALID).is_err());
    }

    #[test]
    fn absent_enrollment_never_authorizes() {
        let mut registry = NetworkRegistry::default();
        registry
            .0
            .insert("reader".into(), parse("reader", VALID).unwrap());
        assert!(
            registry
                .authorization(&Enrollments::default(), "reader", Some(42001))
                .is_none()
        );
    }
}
