use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static LOG_PATH: OnceLock<PathBuf> = OnceLock::new();

/// Initialise le journal dans le dossier OFX sélectionné.
/// Efface le fichier précédent au démarrage de chaque session.
pub fn init(folder: &Path) {
    let path = folder.join("copro-comptes.log");
    let _ = std::fs::write(
        &path,
        format!(
            "=== Copro-Comptes — session du {} ===\n",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S")
        ),
    );
    let _ = LOG_PATH.set(path);
}

/// Écrit un événement horodaté dans le journal.
pub fn event(msg: &str) {
    if let Some(path) = LOG_PATH.get() {
        if let Ok(mut file) = OpenOptions::new().append(true).open(path) {
            let ts = chrono::Local::now().format("%H:%M:%S%.3f");
            let _ = writeln!(file, "[{}] {}", ts, msg);
        }
    }
}

/// Macro pratique : `log!("msg {}", val)`
#[macro_export]
macro_rules! clog {
    ($($arg:tt)*) => {
        $crate::log::event(&format!($($arg)*))
    };
}
