//! Authenticated private plans and operation receipts, committed atomically.

use super::{error::Error, private};
use crate::{core::paths::KedvioPaths, state::lock::StateLock};
use hmac::{Hmac, KeyInit, Mac};
use rustix::fs::{self, AtFlags, OFlags};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::Sha256;
use std::{
    fs::File,
    io::{Read, Write},
};

/// Folders of records under `management/`.
pub(crate) const BUCKETS: [&str; 7] = [
    "plans",
    "releases",
    "operations",
    "cancellations",
    "backups",
    "installations",
    "learning",
];

/// Largest record that is read back.
const RECORD_LIMIT: u64 = 2 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct Envelope {
    data: String,
    mac: String,
}

pub(super) struct Store {
    root: File,
    dir: File,
    paths: KedvioPaths,
}
impl Store {
    pub fn open(paths: &KedvioPaths) -> Result<Self, Error> {
        let root = private::directory(&paths.root, true)?;
        let dir = private::child(&root, "management", true)?;
        for name in BUCKETS {
            private::child(&dir, name, true)?;
        }
        Ok(Self {
            root,
            dir,
            paths: paths.clone(),
        })
    }
    pub fn read_only(paths: &KedvioPaths) -> Result<Self, Error> {
        let root = private::directory(&paths.root, false)?;
        let dir = private::child(&root, "management", false)?;
        Ok(Self {
            root,
            dir,
            paths: paths.clone(),
        })
    }
    pub fn operation_ids(&self) -> Result<Vec<String>, Error> {
        let _directory = private::child(&self.dir, "operations", false)?;
        let entries = std::fs::read_dir(self.paths.root.join("management/operations"))
            .map_err(|_| Error::Storage)?;
        let mut ids = Vec::new();
        for (index, entry) in entries.take(257).enumerate() {
            if index >= 256 {
                return Err(Error::Storage);
            }
            let entry = entry.map_err(|_| Error::Storage)?;
            let name = entry.file_name();
            let name = name.to_str().ok_or(Error::InvalidPlan)?;
            if let Some(id) = name.strip_suffix(".json") {
                valid_id(id)?;
                ids.push(id.to_owned());
            }
        }
        Ok(ids)
    }
    pub fn lock(&self) -> Result<StateLock, Error> {
        let file = private::file(&self.root, "lock", OFlags::RDWR | OFlags::CREATE)?;
        let lock = StateLock::acquire_open_file(file).map_err(|_| Error::Busy)?;
        crate::clients::folders::remember(&self.paths).map_err(|_| Error::Storage)?;
        Ok(lock)
    }
    fn key(&self, create: bool) -> Result<Vec<u8>, Error> {
        match fs::statat(&self.dir, "key", AtFlags::SYMLINK_NOFOLLOW) {
            Err(rustix::io::Errno::NOENT) if create => {
                let mut key = [0u8; 32];
                getrandom::fill(&mut key).map_err(|_| Error::Storage)?;
                let temporary = format!("key-{}", random_id()?);
                let mut file = private::file(
                    &self.dir,
                    &temporary,
                    OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL,
                )?;
                let result = (|| {
                    file.write_all(&key)
                        .and_then(|_| file.sync_all())
                        .map_err(|_| Error::Storage)?;
                    fs::renameat(&self.dir, temporary.as_str(), &self.dir, "key")
                        .map_err(|_| Error::Storage)?;
                    self.dir.sync_all().map_err(|_| Error::Storage)
                })();
                if result.is_err() {
                    let _ = fs::unlinkat(&self.dir, temporary.as_str(), AtFlags::empty());
                }
                result?;
            }
            Ok(_) => (),
            Err(_) => return Err(Error::Storage),
        }
        let mut bytes = Vec::new();
        private::file(&self.dir, "key", OFlags::RDONLY)?
            .take(33)
            .read_to_end(&mut bytes)
            .map_err(|_| Error::Storage)?;
        if bytes.len() != 32 {
            return Err(Error::Storage);
        }
        Ok(bytes)
    }
    pub fn read<T: DeserializeOwned>(&self, bucket: &str, id: &str) -> Result<Option<T>, Error> {
        valid_id(id)?;
        let dir = private::child(&self.dir, bucket, false)?;
        let name = format!("{id}.json");
        match fs::statat(&dir, name.as_str(), AtFlags::SYMLINK_NOFOLLOW) {
            Err(rustix::io::Errno::NOENT) => return Ok(None),
            Ok(_) => (),
            Err(_) => return Err(Error::Storage),
        }
        let mut bytes = Vec::new();
        private::file(&dir, &name, OFlags::RDONLY)?
            .take(RECORD_LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Error::Storage)?;
        if bytes.len() as u64 > RECORD_LIMIT {
            return Err(Error::InvalidPlan);
        }
        let envelope: Envelope = serde_json::from_slice(&bytes).map_err(|_| Error::InvalidPlan)?;
        let mut mac =
            Hmac::<Sha256>::new_from_slice(&self.key(false)?).map_err(|_| Error::Storage)?;
        mac.update(bucket.as_bytes());
        mac.update(id.as_bytes());
        mac.update(envelope.data.as_bytes());
        let signature = hex::decode(envelope.mac).map_err(|_| Error::InvalidPlan)?;
        mac.verify_slice(&signature)
            .map_err(|_| Error::InvalidPlan)?;
        serde_json::from_str(&envelope.data)
            .map(Some)
            .map_err(|_| Error::InvalidPlan)
    }
    pub fn write<T: Serialize>(&self, bucket: &str, id: &str, value: &T) -> Result<(), Error> {
        valid_id(id)?;
        let data = serde_json::to_string(value).map_err(|_| Error::Storage)?;
        let mut mac =
            Hmac::<Sha256>::new_from_slice(&self.key(true)?).map_err(|_| Error::Storage)?;
        mac.update(bucket.as_bytes());
        mac.update(id.as_bytes());
        mac.update(data.as_bytes());
        let envelope = Envelope {
            data,
            mac: hex::encode(mac.finalize().into_bytes()),
        };
        let bytes = serde_json::to_vec(&envelope).map_err(|_| Error::Storage)?;
        if bucket == "plans" && bytes.len() as u64 > RECORD_LIMIT {
            return Err(Error::PlanTooLarge);
        }
        self.bytes(bucket, &format!("{id}.json"), &bytes)
    }
    pub fn bytes(&self, bucket: &str, name: &str, bytes: &[u8]) -> Result<(), Error> {
        private::safe_name(name)?;
        let dir = private::child(&self.dir, bucket, false)?;
        let temp = format!("tmp-{}", random_id()?);
        let mut file = private::file(&dir, &temp, OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL)?;
        let result = (|| {
            file.write_all(bytes)
                .and_then(|_| file.sync_all())
                .map_err(|_| Error::Storage)?;
            fs::renameat(&dir, temp.as_str(), &dir, name).map_err(|_| Error::Storage)?;
            dir.sync_all().map_err(|_| Error::Storage)
        })();
        if result.is_err() {
            let _ = fs::unlinkat(&dir, temp.as_str(), AtFlags::empty());
        }
        result
    }
}

pub(super) fn random_id() -> Result<String, Error> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| Error::Storage)?;
    Ok(hex::encode(bytes))
}
fn valid_id(id: &str) -> Result<(), Error> {
    if id.len() != 32
        || !id
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    {
        return Err(Error::InvalidPlan);
    }
    Ok(())
}
