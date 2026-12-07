//! Notificações do macOS: lidas do banco do Central de Notificações, que o sistema só abre para
//! apps com Acesso Total ao Disco. Não há API pública para fechar ou silenciar as de outro app,
//! então dispensar é só do Pier e o silêncio fica nos Ajustes.

use std::collections::HashMap;
use std::fs::File;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use objc2::rc::autoreleasepool;
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSFileManager, NSProcessInfo, NSString};
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags};

use super::{FeedRecord, READ_LINES};

/// Segundos entre 1970-01-01 e 2001-01-01, a época das datas da Apple.
const APPLE_EPOCH: i64 = 978_307_200;

enum Database {
    Found(PathBuf),
    NeedsAccess,
    Missing,
}

/// Do macOS 15 em diante o banco fica no Group Container; antes, na pasta por usuário do Darwin.
fn candidates() -> &'static [PathBuf] {
    static PATHS: OnceLock<Vec<PathBuf>> = OnceLock::new();
    PATHS.get_or_init(|| {
        let mut paths = Vec::new();
        if let Some(home) = dirs::home_dir() {
            paths.push(home.join("Library/Group Containers/group.com.apple.usernoted/db2/db"));
        }
        if let Ok(output) = Command::new("/usr/bin/getconf").arg("DARWIN_USER_DIR").output() {
            let dir = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !dir.is_empty() {
                paths.push(Path::new(&dir).join("com.apple.notificationcenter/db2/db"));
            }
        }
        paths
    })
}

/// Abre de fato o arquivo: sem a permissão, o `exists` responderia como se ele não existisse.
fn locate() -> Database {
    for path in candidates() {
        match File::open(path) {
            Ok(_) => return Database::Found(path.clone()),
            Err(err) if err.kind() == ErrorKind::PermissionDenied => return Database::NeedsAccess,
            Err(_) => {}
        }
    }
    Database::Missing
}

pub fn has_access() -> bool {
    !matches!(locate(), Database::NeedsAccess)
}

type Stamp = (Option<SystemTime>, Option<SystemTime>);

/// O sistema grava primeiro no WAL, então os dois arquivos contam como mudança.
fn stamp(path: &Path) -> Stamp {
    let modified = |p: &Path| p.metadata().and_then(|m| m.modified()).ok();
    (modified(path), modified(&path.with_file_name("db-wal")))
}

/// Do mais antigo para o mais novo, como o log do Linux. `None` quando falta o acesso.
pub fn records() -> Option<Vec<FeedRecord>> {
    static CACHE: Mutex<Option<(Stamp, Vec<FeedRecord>)>> = Mutex::new(None);
    let path = match locate() {
        Database::Found(path) => path,
        Database::NeedsAccess => return None,
        Database::Missing => return Some(Vec::new()),
    };
    let current = stamp(&path);
    let mut cache = CACHE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some((seen, records)) = cache.as_ref() {
        if *seen == current {
            return Some(records.clone());
        }
    }
    match read(&path) {
        Ok(records) => {
            *cache = Some((current, records.clone()));
            Some(records)
        }
        // O banco pode estar ocupado no meio de uma escrita: mantém a última leitura.
        Err(err) => {
            eprintln!("[pier] notification database: {err}");
            Some(cache.as_ref().map(|(_, records)| records.clone()).unwrap_or_default())
        }
    }
}

fn read(path: &Path) -> rusqlite::Result<Vec<FeedRecord>> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    query(&db)
}

fn query(db: &Connection) -> rusqlite::Result<Vec<FeedRecord>> {
    let mut statement = db.prepare(
        "SELECT r.rec_id, r.uuid, a.identifier, r.data, r.delivered_date \
         FROM record r JOIN app a ON a.app_id = r.app_id \
         WHERE r.delivered_date IS NOT NULL \
         ORDER BY r.delivered_date DESC LIMIT ?1",
    )?;
    let mut names: HashMap<String, String> = HashMap::new();
    let mut records = Vec::new();
    let mut rows = statement.query([READ_LINES as i64])?;
    while let Some(row) = rows.next()? {
        let id = match row.get_ref(1)? {
            ValueRef::Blob(bytes) | ValueRef::Text(bytes) if !bytes.is_empty() => stable_id(bytes),
            _ => stable_id(&row.get::<_, i64>(0)?.to_le_bytes()),
        };
        let identifier: String = row.get(2)?;
        let Some(content) = row.get_ref(3)?.as_blob_or_null()?.and_then(parse_content) else {
            continue;
        };
        let delivered: f64 = row.get(4)?;
        let bundle_id = bundle_id(&identifier).to_string();
        let app = names.entry(bundle_id.clone()).or_insert_with(|| display_name(&bundle_id)).clone();
        records.push(FeedRecord {
            id,
            app,
            app_id: bundle_id.clone(),
            title: content.title,
            body: content.body,
            icon: bundle_id,
            urgency: "NORMAL".to_string(),
            received: delivered as i64 + APPLE_EPOCH,
            source: String::new(),
        });
    }
    records.reverse();
    Ok(records)
}

/// O `rec_id` pode ser reaproveitado pelo SQLite, o que esconderia uma notificação nova como já
/// dispensada. O id sai do `uuid` (FNV-1a) e cabe nos 52 bits que o JavaScript guarda sem perda.
fn stable_id(bytes: &[u8]) -> i64 {
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    });
    (hash & ((1 << 52) - 1)) as i64
}

struct Content {
    title: String,
    body: String,
}

fn parse_content(data: &[u8]) -> Option<Content> {
    let value = plist::Value::from_reader(std::io::Cursor::new(data)).ok()?;
    let request = value.as_dictionary()?.get("req")?.as_dictionary()?;
    let text = |key: &str| request.get(key).and_then(|v| v.as_string()).unwrap_or_default().trim();
    let title = text("titl").to_string();
    let body = [text("subt"), text("body")]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    (!title.is_empty() || !body.is_empty()).then_some(Content { title, body })
}

/// Avisos do sistema vêm como `_system_center_:com.apple.x`.
fn bundle_id(identifier: &str) -> &str {
    match identifier.split_once(':') {
        Some((prefix, id)) if prefix.starts_with('_') => id,
        _ => identifier,
    }
}

fn display_name(bundle_id: &str) -> String {
    autoreleasepool(|_| {
        let path = NSWorkspace::sharedWorkspace()
            .URLForApplicationWithBundleIdentifier(&NSString::from_str(bundle_id))
            .and_then(|url| url.path());
        match path {
            Some(path) => {
                let name = NSFileManager::defaultManager().displayNameAtPath(&path).to_string();
                name.strip_suffix(".app").unwrap_or(&name).to_string()
            }
            None => bundle_id.to_string(),
        }
    })
}

fn settings_url(bundle_id: &str, major: isize) -> Result<String, String> {
    let valid = !bundle_id.is_empty() && bundle_id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    if !valid {
        return Err(format!("bundle id inválido: {bundle_id}"));
    }
    let pane = if major >= 13 {
        "com.apple.Notifications-Settings.extension"
    } else {
        "com.apple.preference.notifications"
    };
    Ok(format!("x-apple.systempreferences:{pane}?id={bundle_id}"))
}

pub fn open_app_settings(bundle_id: &str) -> Result<(), String> {
    let major = NSProcessInfo::processInfo().operatingSystemVersion().majorVersion;
    crate::util::spawn_detached("/usr/bin/open", &[&settings_url(bundle_id, major)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload(fields: &[(&str, &str)]) -> Vec<u8> {
        let request: plist::Dictionary = fields
            .iter()
            .map(|(key, value)| (key.to_string(), plist::Value::from(*value)))
            .collect();
        let root: plist::Dictionary = [("req".to_string(), plist::Value::Dictionary(request))].into_iter().collect();
        let mut out = Vec::new();
        plist::Value::Dictionary(root).to_writer_binary(&mut out).unwrap();
        out
    }

    #[test]
    fn reads_records_oldest_first() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE app (app_id INTEGER PRIMARY KEY, identifier TEXT);
             CREATE TABLE record (rec_id INTEGER PRIMARY KEY, app_id INTEGER, uuid BLOB, data BLOB, delivered_date REAL);
             INSERT INTO app VALUES (1, '_system_center_:dev.pier.missing');",
        )
        .unwrap();
        let insert = "INSERT INTO record (app_id, uuid, data, delivered_date) VALUES (1, ?1, ?2, ?3)";
        let newer = payload(&[("titl", "Newer"), ("subt", "Sub"), ("body", "Body")]);
        db.execute(insert, rusqlite::params![vec![2_u8; 16], newer, 20.5]).unwrap();
        db.execute(insert, rusqlite::params![vec![1_u8; 16], payload(&[("titl", "Older")]), 10.0]).unwrap();
        db.execute(insert, rusqlite::params![vec![3_u8; 16], payload(&[("titl", "Scheduled")]), None::<f64>]).unwrap();

        let records = query(&db).unwrap();
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].title, "Older");
        assert_eq!(records[1].title, "Newer");
        assert_eq!(records[1].body, "Sub\nBody");
        assert_eq!(records[1].app_id, "dev.pier.missing");
        assert_eq!(records[1].app, "dev.pier.missing");
        assert_eq!(records[1].received, APPLE_EPOCH + 20);
    }

    #[test]
    fn ids_are_stable_and_safe_for_javascript() {
        let id = stable_id(&[7; 16]);
        assert_eq!(id, stable_id(&[7; 16]));
        assert_ne!(id, stable_id(&[8; 16]));
        assert!((0..1_i64 << 53).contains(&id));
    }

    #[test]
    fn empty_payloads_are_skipped() {
        assert!(parse_content(&payload(&[])).is_none());
        assert!(parse_content(b"not a plist").is_none());
    }

    #[test]
    fn settings_url_follows_the_system_version() {
        assert!(settings_url("com.apple.mail", 15).unwrap().contains("Notifications-Settings.extension?id=com.apple.mail"));
        assert!(settings_url("com.apple.mail", 12).unwrap().contains("com.apple.preference.notifications?id="));
        assert!(settings_url("a&b", 15).is_err());
    }
}
