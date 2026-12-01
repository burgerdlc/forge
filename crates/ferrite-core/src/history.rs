//! Persistent local snapshots, independent of Git. The first snapshot is never pruned.
use std::{fs::{self, OpenOptions}, io::{self, Write}, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};

pub struct History { root: PathBuf }
#[derive(Clone)]
pub struct Revision { pub id: String, pub bytes: u64 }
impl History {
    pub fn new(root: PathBuf) -> Self { Self { root } }
    fn directory(&self, path: &Path) -> io::Result<PathBuf> {
        let path = path.canonicalize().or_else(|_| {
            if path.is_absolute() { Ok(path.to_path_buf()) } else { std::env::current_dir().map(|d| d.join(path)) }
        })?;
        // Full, lossless path encoding avoids collisions and handles non-UTF8 names.
        let key: String = path.as_os_str().as_encoded_bytes().iter().map(|b| format!("{b:02x}")).collect();
        let mut dir = self.root.clone();
        for chunk in key.as_bytes().chunks(120) { dir.push(std::str::from_utf8(chunk).unwrap()); }
        Ok(dir.join("versions"))
    }
    pub fn list(&self, path: &Path) -> io::Result<Vec<Revision>> {
        let dir = self.directory(path)?;
        let entries = match fs::read_dir(dir) { Ok(v) => v, Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]), Err(e) => return Err(e) };
        let mut revisions = Vec::new();
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            if let Some(id) = name.to_str().and_then(|n| n.strip_suffix(".snapshot")) {
                if id.len() == 32 && id.bytes().all(|b| b.is_ascii_digit()) {
                    revisions.push(Revision { id: id.into(), bytes: entry.metadata()?.len() });
                }
            }
        }
        revisions.sort_by(|a,b| a.id.cmp(&b.id));
        Ok(revisions)
    }
    pub fn read(&self, path: &Path, id: &str) -> io::Result<Vec<u8>> {
        if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_digit()) { return Err(io::Error::new(io::ErrorKind::InvalidInput,"Invalid revision")); }
        fs::read(self.directory(path)?.join(format!("{id}.snapshot")))
    }
    pub fn record(&self, path: &Path, content: &[u8]) -> io::Result<()> {
        if let Some(last) = self.list(path)?.last() {
            if self.read(path, &last.id)? == content { return Ok(()); }
        }
        let dir = self.directory(path)?;
        fs::create_dir_all(&dir)?;
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_micros();
        for suffix in 0..1000 {
            let id = format!("{stamp:026}{suffix:06}");
            // Publish only fully written snapshots. Concurrent writers use exclusive temporary files.
            let tmp = dir.join(format!("{id}.pending"));
            let mut file = match OpenOptions::new().write(true).create_new(true).open(&tmp) {
                Ok(f) => f, Err(e) if e.kind()==io::ErrorKind::AlreadyExists => continue, Err(e)=>return Err(e)
            };
            if dir.join(format!("{id}.snapshot")).exists() { drop(file); let _=fs::remove_file(&tmp); continue; }
            let result = (|| { file.write_all(content)?; file.sync_all()?; drop(file); fs::rename(&tmp,dir.join(format!("{id}.snapshot"))) })();
            if result.is_err() { let _=fs::remove_file(tmp); }
            return result;
        }
        Err(io::Error::new(io::ErrorKind::AlreadyExists,"Cannot allocate history revision"))
    }
    /// Preserve both the disk version and any unsaved buffer before overwriting.
    pub fn restore(&self, path: &Path, id: &str, current: &[u8]) -> io::Result<()> {
        let target = self.read(path,id)?;
        match fs::read(path) {
            Ok(disk) => self.record(path,&disk)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {},
            Err(e) => return Err(e),
        }
        self.record(path,current)?;
        self.record(path,&target)?;
        fs::write(path,&target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn persistent_history_preserves_original_and_unsaved_restore() {
        let dir=std::env::temp_dir().join(format!("forge-history-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir_all(&dir).unwrap();
        let file=dir.join("Класс.java"); fs::write(&file,"original\r\n").unwrap();
        let store=History::new(dir.join("history"));
        store.record(&file,b"original\r\n").unwrap();
        store.record(&file,b"original\r\n").unwrap();
        store.record(&file,b"second").unwrap(); fs::write(&file,b"second").unwrap();
        let store=History::new(dir.join("history")); // reopen persisted history
        let versions=store.list(&file).unwrap(); assert_eq!(versions.len(),2);
        store.restore(&file,&versions[0].id,"unsaved ✓".as_bytes()).unwrap();
        assert_eq!(fs::read(&file).unwrap(),b"original\r\n");
        let all=store.list(&file).unwrap(); assert_eq!(all.len(),4);
        assert_eq!(store.read(&file,&all[2].id).unwrap(),"unsaved ✓".as_bytes());
        let other=dir.join("Other.java"); fs::write(&other,b"other").unwrap();
        assert!(store.list(&other).unwrap().is_empty());
        assert!(store.read(&file,"../bad").is_err());
        assert!(store.restore(&file,"00000000000000000000000000000000",b"buffer").is_err());
        assert_eq!(fs::read(&file).unwrap(),b"original\r\n");
        // Restoring the pre-rollback unsaved version also survives another reopen.
        let store=History::new(dir.join("history"));
        store.restore(&file,&all[2].id,b"original\r\n").unwrap();
        assert_eq!(fs::read(&file).unwrap(),"unsaved ✓".as_bytes());
        fs::remove_dir_all(dir).unwrap();
    }
}
