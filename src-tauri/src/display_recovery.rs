use std::path::{Path, PathBuf};
use std::io::{ErrorKind, Write};

/// Caller must hold APP_ACTIVITY so no game can replace this recovery record.
/// Persist an exclusive backup before clearing recovery; never apply an old mode.
pub fn override_pending(marker: &Path) -> Result<Option<PathBuf>, String> {
    let bytes = match std::fs::read(marker) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("No se pudo leer el respaldo de pantalla: {e}")),
    };
    for index in 1u64.. {
        let backup = marker.with_file_name(format!("display-changed.overridden-{index}.bak"));
        let mut file = match std::fs::OpenOptions::new().write(true).create_new(true).open(&backup) {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("No se pudo archivar el respaldo de pantalla: {e}")),
        };
        file.write_all(&bytes).and_then(|()| file.sync_all())
            .map_err(|e| format!("No se pudo guardar el respaldo de pantalla; se conserva la recuperación pendiente: {e}"))?;
        drop(file);
        std::fs::remove_file(marker)
            .map_err(|e| format!("Se archivó el respaldo, pero no se pudo quitar la recuperación pendiente: {e}"))?;
        return Ok(Some(backup));
    }
    Err("No se encontró un nombre disponible para archivar el respaldo".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rythmfun-recovery-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&dir).unwrap();
        dir
    }

    #[test]
    fn override_archives_exact_record_and_allows_a_fresh_session() {
        let dir = test_dir();
        let marker = dir.join("display-changed");
        let original = b"{old monitor recovery, even if invalid JSON}";
        std::fs::write(&marker, original).unwrap();
        let backup = override_pending(&marker).unwrap().unwrap();
        assert!(!marker.exists());
        assert_eq!(std::fs::read(&backup).unwrap(), original);
        std::fs::write(&marker, b"new monitor recovery").unwrap();
        let second = override_pending(&marker).unwrap().unwrap();
        assert_ne!(backup, second);
        assert_eq!(std::fs::read(backup).unwrap(), original);
        assert_eq!(std::fs::read(second).unwrap(), b"new monitor recovery");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn override_without_a_pending_record_does_nothing() {
        let dir = test_dir();
        assert_eq!(override_pending(&dir.join("display-changed")).unwrap(), None);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn override_read_failure_preserves_pending_record() {
        let dir = test_dir();
        let marker = dir.join("display-changed");
        std::fs::create_dir(&marker).unwrap();
        assert!(override_pending(&marker).is_err());
        assert!(marker.is_dir());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
