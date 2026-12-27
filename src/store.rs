use crate::model::*;
use std::io;
use serde::{Serialize, de::DeserializeOwned};
use std::path::{Path, PathBuf};

pub const HISTORY_LIMIT: usize = 200;

pub struct Workspace {
    pub root: PathBuf,
    pub collections: Vec<Collection>,
    pub environments: Vec<Environment>,
    pub history: Vec<HistoryEntry>,
    pub state: AppState,
    pub warnings: Vec<String>,
    /// File stems in collections/ and environments/ that failed to load. Their names stay
    /// reserved so a later save can never overwrite them.
    pub skipped_collections: Vec<String>,
    pub skipped_environments: Vec<String>,
}

impl Workspace {
    /// A collection name for `wanted` whose file collides with no other collection on disk.
    /// `except` is the collection being renamed (its own file is free to reuse).
    pub fn collection_name(&self, wanted: &str, except: Option<&str>) -> String {
        let names = self.collections.iter().map(|c| c.name.as_str());
        free_name(names, &self.skipped_collections, wanted, except)
    }

    pub fn environment_name(&self, wanted: &str, except: Option<&str>) -> String {
        let names = self.environments.iter().map(|e| e.name.as_str());
        free_name(names, &self.skipped_environments, wanted, except)
    }
}

fn free_name<'a>(loaded: impl Iterator<Item = &'a str>, skipped: &'a [String], wanted: &str, except: Option<&str>) -> String {
    let taken: Vec<&str> = loaded.filter(|n| Some(*n) != except).chain(skipped.iter().map(String::as_str)).collect();
    unique_name(&taken, wanted)
}

pub fn default_root() -> PathBuf {
    directories::ProjectDirs::from("", "", "apirils")
        .map(|d| d.data_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from(".apirils"))
}

fn file_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() || matches!(c, '-' | '_' | ' ') { c } else { '_' })
        .collect();
    let clean = clean.trim();
    let clean = if clean.is_empty() { "_" } else { clean };
    // Device names Windows will not create as files, whatever the extension. Applied on every
    // OS so the data folder stays portable.
    let upper = clean.to_ascii_uppercase();
    let reserved = matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (upper.len() == 4
            && (upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper.as_bytes()[3].is_ascii_digit()
            && upper.as_bytes()[3] != b'0');
    if reserved { format!("{clean}_.json") } else { format!("{clean}.json") }
}

/// Writes `value` as pretty JSON via a temp file + rename, so a crash never leaves a half-written file.
fn write_json<T: Serialize + ?Sized>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    let data = serde_json::to_vec_pretty(value).map_err(io::Error::other)?;
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Loads every `*.json` in `dir`. Each item's name is made to match its own file, so saving
/// writes back to the file it came from (a copied `Demo.json` → `Other.json` loads as "Other").
/// Returns the loaded items and the stems of files that failed to parse.
fn load_dir<T: DeserializeOwned>(
    dir: &Path,
    name: fn(&mut T) -> &mut String,
    warnings: &mut Vec<String>,
) -> (Vec<T>, Vec<String>) {
    let mut paths: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(rd) => rd
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect(),
        Err(e) => {
            warnings.push(format!("{}: {e}", dir.display()));
            return (Vec::new(), Vec::new());
        }
    };
    paths.sort();
    let (mut items, mut skipped) = (Vec::new(), Vec::new());
    for p in &paths {
        let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        match read_json::<T>(p) {
            Ok(mut item) => {
                let n = name(&mut item);
                if !same_file(n, &stem) {
                    *n = stem;
                }
                items.push(item);
            }
            Err(e) => {
                warnings.push(format!("Dilewati, file rusak: {e}"));
                skipped.push(stem);
            }
        }
    }
    (items, skipped)
}

/// Loads a single optional file. A corrupt file is moved aside to `<file>.corrupt`
/// so later saves cannot destroy it, and the default is used.
fn load_single<T: DeserializeOwned + Default>(path: &Path, warnings: &mut Vec<String>) -> T {
    if !path.exists() {
        return T::default();
    }
    match read_json(path) {
        Ok(v) => v,
        Err(e) => {
            let backup = path.with_extension("json.corrupt");
            let moved = std::fs::rename(path, &backup).is_ok();
            warnings.push(if moved {
                format!("File rusak dipindah ke {}: {e}", backup.display())
            } else {
                format!("File rusak: {e}")
            });
            T::default()
        }
    }
}

pub fn load(root: &Path) -> Workspace {
    let mut warnings = Vec::new();
    for sub in ["collections", "environments"] {
        if let Err(e) = std::fs::create_dir_all(root.join(sub)) {
            warnings.push(format!("{}: {e}", root.join(sub).display()));
        }
    }
    let (collections, skipped_collections) =
        load_dir(&root.join("collections"), |c: &mut Collection| &mut c.name, &mut warnings);
    let (environments, skipped_environments) =
        load_dir(&root.join("environments"), |e: &mut Environment| &mut e.name, &mut warnings);
    let history = load_single(&root.join("history.json"), &mut warnings);
    let state = load_single(&root.join("state.json"), &mut warnings);
    Workspace {
        root: root.to_path_buf(),
        collections,
        environments,
        history,
        state,
        warnings,
        skipped_collections,
        skipped_environments,
    }
}

pub fn save_collection(root: &Path, c: &Collection) -> io::Result<()> {
    write_json(&root.join("collections").join(file_name(&c.name)), c)
}

pub fn save_environment(root: &Path, e: &Environment) -> io::Result<()> {
    write_json(&root.join("environments").join(file_name(&e.name)), e)
}

pub fn save_history(root: &Path, history: &[HistoryEntry]) -> io::Result<()> {
    write_json(&root.join("history.json"), history)
}

pub fn save_state(root: &Path, state: &AppState) -> io::Result<()> {
    write_json(&root.join("state.json"), state)
}

fn remove_if_exists(path: PathBuf) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// True if both names map to the same file (macOS file names ignore case).
pub fn same_file(a: &str, b: &str) -> bool {
    file_name(a).to_lowercase() == file_name(b).to_lowercase()
}

/// `wanted`, or `wanted (N)` if its file name would collide with one of `existing`.
pub fn unique_name(existing: &[&str], wanted: &str) -> String {
    let taken = |n: &str| existing.iter().any(|e| same_file(e, n));
    if !taken(wanted) {
        return wanted.to_string();
    }
    (2..).map(|i| format!("{wanted} ({i})")).find(|n| !taken(n)).unwrap()
}

/// Before saving `new` over a collection/environment that was called `old` (in `kind`:
/// "collections" or "environments"): when the two names differ only in case, renames the file.
/// On case-insensitive disks (macOS, Windows) that is the only way to change its case; on
/// case-sensitive ones (Linux) it keeps a second file from being left behind.
pub fn rename_case(root: &Path, kind: &str, old: &str, new: &str) -> io::Result<()> {
    let (from, to) = (file_name(old), file_name(new));
    if from == to || !same_file(old, new) {
        return Ok(());
    }
    match std::fs::rename(root.join(kind).join(from), root.join(kind).join(to)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

pub fn delete_collection(root: &Path, name: &str) -> io::Result<()> {
    remove_if_exists(root.join("collections").join(file_name(name)))
}

pub fn delete_environment(root: &Path, name: &str) -> io::Result<()> {
    remove_if_exists(root.join("environments").join(file_name(name)))
}

pub fn push_history(history: &mut Vec<HistoryEntry>, e: HistoryEntry) {
    history.insert(0, e);
    history.truncate(HISTORY_LIMIT);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(n: u64) -> HistoryEntry {
        HistoryEntry { at_unix: n, request: Request::default(), status: Some(200), elapsed_ms: 1 }
    }

    #[test]
    fn save_then_load_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let c = Collection { name: "Demo".into(), items: vec![Node::Request(Request::default())] };
        let e = Environment { name: "dev".into(), vars: vec![KeyValue::new("base", "http://x")] };
        let st = AppState { active_env: Some("dev".into()), open_request: None, draft: None, timeout_secs: None };
        save_collection(dir.path(), &c).unwrap();
        save_environment(dir.path(), &e).unwrap();
        save_state(dir.path(), &st).unwrap();
        let h = vec![entry(1)];
        save_history(dir.path(), &h).unwrap();
        let ws = load(dir.path());
        assert!(ws.warnings.is_empty(), "{:?}", ws.warnings);
        assert_eq!(ws.collections, vec![c]);
        assert_eq!(ws.environments, vec![e]);
        assert_eq!(ws.state, st);
        assert_eq!(ws.history, h);
    }

    #[test]
    fn load_creates_missing_root() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("nested/ws");
        let ws = load(&root);
        assert!(ws.warnings.is_empty());
        assert!(root.join("collections").is_dir());
        assert!(root.join("environments").is_dir());
    }

    #[test]
    fn corrupt_file_is_skipped_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        load(dir.path());
        let bad = dir.path().join("collections/bad.json");
        std::fs::write(&bad, "{not json").unwrap();
        let ws = load(dir.path());
        assert_eq!(ws.warnings.len(), 1);
        assert!(ws.collections.is_empty());
        assert_eq!(std::fs::read_to_string(&bad).unwrap(), "{not json");
    }

    #[test]
    fn new_name_never_takes_a_skipped_corrupt_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("collections")).unwrap();
        std::fs::write(dir.path().join("collections/Koleksi saya.json"), "{broken").unwrap();
        let ws = load(dir.path());
        assert_eq!(ws.collection_name("Koleksi saya", None), "Koleksi saya (2)");
        assert_eq!(ws.collection_name("koleksi SAYA", None), "koleksi SAYA (2)");
    }

    #[test]
    fn copied_file_gets_its_own_name_and_file() {
        let dir = tempfile::tempdir().unwrap();
        save_collection(dir.path(), &Collection { name: "Demo".into(), items: vec![] }).unwrap();
        std::fs::copy(dir.path().join("collections/Demo.json"), dir.path().join("collections/Other.json")).unwrap();
        let ws = load(dir.path());
        let mut names: Vec<_> = ws.collections.iter().map(|c| c.name.clone()).collect();
        names.sort();
        assert_eq!(names, vec!["Demo", "Other"]);
        for c in &ws.collections {
            save_collection(dir.path(), c).unwrap();
        }
        assert_eq!(load(dir.path()).collections.len(), 2, "no file was overwritten");
    }

    #[test]
    fn renaming_keeps_own_name_available() {
        let dir = tempfile::tempdir().unwrap();
        save_environment(dir.path(), &Environment { name: "Dev".into(), vars: vec![] }).unwrap();
        let ws = load(dir.path());
        assert_eq!(ws.environment_name("dev", Some("Dev")), "dev");
        assert_eq!(ws.environment_name("Dev", None), "Dev (2)");
    }

    #[test]
    fn unique_name_avoids_file_collisions() {
        let existing = ["Demo", "a/b"];
        assert_eq!(unique_name(&existing, "New"), "New");
        assert_eq!(unique_name(&existing, "Demo"), "Demo (2)");
        assert_eq!(unique_name(&existing, "a_b"), "a_b (2)");
        assert_eq!(unique_name(&["X", "X (2)"], "X"), "X (3)");
        assert_eq!(unique_name(&existing, "demo"), "demo (2)");
    }

    #[test]
    fn same_file_is_case_insensitive() {
        assert!(same_file("Dev", "dev"));
        assert!(same_file("a/b", "a_b"));
        assert!(!same_file("Dev", "Prod"));
    }

    #[test]
    fn corrupt_history_moved_aside() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("history.json"), "[oops").unwrap();
        let ws = load(dir.path());
        assert_eq!(ws.warnings.len(), 1);
        assert!(ws.history.is_empty());
        assert_eq!(std::fs::read_to_string(dir.path().join("history.json.corrupt")).unwrap(), "[oops");
    }

    #[test]
    fn atomic_save_leaves_no_tmp() {
        let dir = tempfile::tempdir().unwrap();
        save_collection(dir.path(), &Collection { name: "A".into(), items: vec![] }).unwrap();
        let tmp: Vec<_> = std::fs::read_dir(dir.path().join("collections"))
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().is_some_and(|x| x == "tmp"))
            .collect();
        assert!(tmp.is_empty());
    }

    #[test]
    fn case_only_rename_leaves_one_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = Collection { name: "Dev".into(), items: vec![] };
        save_collection(dir.path(), &c).unwrap();
        rename_case(dir.path(), "collections", "Dev", "dev").unwrap();
        c.name = "dev".into();
        save_collection(dir.path(), &c).unwrap();
        let files: Vec<String> = std::fs::read_dir(dir.path().join("collections"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".json"))
            .collect();
        assert_eq!(files, ["dev.json"]);
    }

    #[test]
    fn file_names_valid_on_windows() {
        // Windows refuses these device names (with any extension) and trailing dots.
        for (name, want) in [("CON", "CON_.json"), ("nul", "nul_.json"), ("com1", "com1_.json"), ("lpt9", "lpt9_.json"), ("a.", "a_.json")] {
            assert_eq!(file_name(name), want, "{name}");
        }
        assert_eq!(file_name("Console"), "Console.json");
    }

    #[test]
    fn history_capped_at_200() {
        let mut h = Vec::new();
        for n in 0..205 {
            push_history(&mut h, entry(n));
        }
        assert_eq!(h.len(), 200);
        assert_eq!(h[0].at_unix, 204);
    }

    #[test]
    fn name_sanitized() {
        let dir = tempfile::tempdir().unwrap();
        save_collection(dir.path(), &Collection { name: "a/b:c".into(), items: vec![] }).unwrap();
        assert!(dir.path().join("collections/a_b_c.json").is_file());
        delete_collection(dir.path(), "a/b:c").unwrap();
        assert!(!dir.path().join("collections/a_b_c.json").exists());
    }
}
