//! Which tracks database (`.dba`) stores a CAF: the archive's own index, `Animations/Animations.img`.
//!
//! The index has one record per CAF of the archive: its path and the CRC32 of the database that
//! stores its keys, 0 for a loose file. The game plays a CAF from the database its record names,
//! whichever rig file lists that database (`StarCitizen.exe 4.10.201.48085`: record reader
//! `sub_146a420b0`, start of a clip `sub_1469fa090`, database by CRC `sub_1469d7840`). So a rig
//! file may name an entry of a database that only another rig file lists, and a CAF stored in two
//! databases plays from the one named here.
//!
//! Layout: IVO chunk [`INDEX_CHUNK`], version 0x902: a u32 record count, then records of
//! [`RECORD_SIZE`] bytes: u32 flags, `char[260]` NUL-terminated path, u32 CRC32 of the database's
//! engine path in lower case; the rest (key counts, length) is not read here.
use super::matching::caf_path_key;
use crate::error::Error;
use starbreaker_chunks::ChunkFile;
use starbreaker_p4k::MappedP4k;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

const INDEX_PATH: &str = "Data\\Animations\\Animations.img";
const INDEX_CHUNK: u32 = 0x3702_75B7;
const INDEX_VERSION: u32 = 0x902;
const RECORD_SIZE: usize = 308;
const RECORD_PATH: std::ops::Range<usize> = 4..264;
const RECORD_DATABASE: std::ops::Range<usize> = 264..268;

/// The CAFs that a tracks database stores, each with that database.
#[derive(Debug, Default)]
pub(crate) struct CafIndex {
    /// Engine paths as the archive spells them (`Animations/.../x.dba`).
    databases: Vec<String>,
    database_of: HashMap<String, usize>,
}

impl CafIndex {
    /// The database that stores the CAF at `caf_path`; `None` for a loose CAF and one the archive has not.
    pub(crate) fn database_of(&self, caf_path: &str) -> Option<&str> {
        self.database_of.get(&caf_path_key(caf_path)).map(|&index| self.databases[index].as_str())
    }

    /// The index of an open archive, read once per archive: an entity's rigs ask for it one after the
    /// other. Empty, with a warning, when the archive has none that can be read.
    pub(crate) fn of(p4k: &MappedP4k) -> Arc<Self> {
        type Identity = (PathBuf, usize, u32, u64);
        static LAST: Mutex<Option<(Identity, Arc<CafIndex>)>> = Mutex::new(None);
        let Some(entry) = p4k.entry_case_insensitive(INDEX_PATH) else { return Arc::default() };
        let identity = (p4k.path().to_owned(), p4k.len(), entry.crc32, entry.uncompressed_size);
        let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, index)) = last.as_ref().filter(|(known, _)| *known == identity) {
            return index.clone();
        }
        let databases = p4k.entries().iter().map(|entry| entry.name.as_str())
            .filter(|name| name.len() > 4 && name.as_bytes()[name.len() - 4..].eq_ignore_ascii_case(b".dba"))
            .map(|name| name.strip_prefix("Data\\").unwrap_or(name).replace('\\', "/"));
        let index = p4k.read(entry).map_err(|error| Error::Other(error.to_string()))
            .and_then(|data| Self::parse(&data, databases))
            .unwrap_or_else(|error| {
                log::warn!("[anim] {INDEX_PATH}: {error}; clips of other rigs' tracks databases are not found");
                Self::default()
            });
        let index = Arc::new(index);
        *last = Some((identity, index.clone()));
        index
    }

    /// `databases`: the engine paths of the archive's databases; the index names each by its CRC32.
    fn parse(data: &[u8], databases: impl IntoIterator<Item = String>) -> Result<Self, Error> {
        let ChunkFile::Ivo(ivo) = ChunkFile::from_bytes(data)? else { return Err(Error::UnsupportedFormat) };
        let chunk = ivo.chunks().iter().find(|chunk| chunk.chunk_type == INDEX_CHUNK)
            .ok_or_else(|| Error::Other("no animation index chunk".into()))?;
        if chunk.version != INDEX_VERSION {
            return Err(Error::Other(format!("animation index version {:#x}, known is {INDEX_VERSION:#x}", chunk.version)));
        }
        let (count, records) = ivo.chunk_data(chunk).split_first_chunk::<4>()
            .ok_or_else(|| Error::Other("animation index without a record count".into()))?;
        let count = u32::from_le_bytes(*count) as usize;
        if records.len() / RECORD_SIZE < count {
            return Err(Error::Other(format!("animation index has {count} records in {} bytes", records.len())));
        }
        let databases: Vec<String> = databases.into_iter().collect();
        let by_crc: HashMap<u32, usize> = databases.iter().enumerate()
            .map(|(index, path)| (crc32fast::hash(caf_path_key(path).as_bytes()), index))
            .collect();
        let database_of = records.chunks_exact(RECORD_SIZE).take(count)
            .filter_map(|record| {
                let crc = u32::from_le_bytes(record[RECORD_DATABASE].try_into().ok()?);
                let &database = by_crc.get(&crc).filter(|_| crc != 0)?;
                let path = record[RECORD_PATH].split(|&byte| byte == 0).next()?;
                Some((caf_path_key(std::str::from_utf8(path).ok()?), database))
            })
            .collect();
        Ok(Self { databases, database_of })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `records` after a count of `count`, as the archive stores the index.
    fn image(version: u32, count: u32, records: &[(&str, u32)]) -> Vec<u8> {
        let mut data = b"#ivo".to_vec();
        for word in [0x900, 1, 16, INDEX_CHUNK, version, 32, 0, count] {
            data.extend(u32::to_le_bytes(word));
        }
        for (path, database) in records {
            let mut record = vec![0; RECORD_SIZE];
            record[RECORD_PATH][..path.len()].copy_from_slice(path.as_bytes());
            record[RECORD_DATABASE].copy_from_slice(&database.to_le_bytes());
            data.extend(record);
        }
        data
    }

    #[test]
    fn a_record_names_its_database_by_the_checksum_of_the_lower_case_path() {
        let ship = crc32fast::hash(b"animations/synthetic/ship.dba");
        let data = image(INDEX_VERSION, 3, &[("animations/a.caf", ship), ("animations/loose.caf", 0), ("animations/gone.caf", 7)]);
        let index = CafIndex::parse(&data, ["Animations/Synthetic/Ship.dba".to_owned()]).unwrap();
        assert_eq!(index.database_of("Animations\\A.caf"), Some("Animations/Synthetic/Ship.dba"));
        assert_eq!(index.database_of("animations/loose.caf"), None);
        assert_eq!(index.database_of("animations/gone.caf"), None, "no database of that checksum is stored");
        assert_eq!(index.database_of("animations/other.caf"), None);
    }

    #[test]
    fn an_index_of_another_version_or_with_missing_records_is_refused() {
        let error = CafIndex::parse(&image(0x903, 0, &[]), []).unwrap_err().to_string();
        assert!(error.contains("0x903"), "{error}");
        assert!(CafIndex::parse(&image(INDEX_VERSION, 2, &[("a.caf", 1)]), []).is_err());
        assert!(CafIndex::parse(b"not an index at all", []).is_err());
    }
}
