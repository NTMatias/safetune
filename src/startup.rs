use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
use winreg::RegKey;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const DISABLED_KEY: &str = r"Software\SafeTune\DisabledRun";

#[derive(Debug, Clone)]
pub struct StartupEntry {
    pub name: String,
    pub command: String,
    pub enabled: bool,
}

pub fn list_startup_entries() -> Vec<StartupEntry> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let mut entries = Vec::new();

    if let Ok(key) = hkcu.open_subkey_with_flags(RUN_KEY, KEY_READ) {
        for (name, val) in key.enum_values().flatten() {
            entries.push(StartupEntry {
                name,
                command: val.to_string(),
                enabled: true,
            });
        }
    }

    if let Ok(key) = hkcu.open_subkey_with_flags(DISABLED_KEY, KEY_READ) {
        for (name, val) in key.enum_values().flatten() {
            entries.push(StartupEntry {
                name,
                command: val.to_string(),
                enabled: false,
            });
        }
    }

    entries.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    entries
}

pub fn toggle_startup_entry(entry: &StartupEntry) -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (src_path, dst_path) = if entry.enabled {
        (RUN_KEY, DISABLED_KEY)
    } else {
        (DISABLED_KEY, RUN_KEY)
    };

    let src = hkcu
        .open_subkey_with_flags(src_path, KEY_READ | KEY_WRITE)
        .map_err(|e| format!("No se pudo abrir HKCU\\{}: {}", src_path, e))?;
    let cmd: String = src
        .get_value(&entry.name)
        .map_err(|e| format!("No se encontró entrada {}: {}", entry.name, e))?;

    let (dst, _) = hkcu
        .create_subkey(dst_path)
        .map_err(|e| format!("No se pudo crear HKCU\\{}: {}", dst_path, e))?;
    dst.set_value(&entry.name, &cmd)
        .map_err(|e| format!("Error moviendo {} al destino: {}", entry.name, e))?;
    src.delete_value(&entry.name)
        .map_err(|e| format!("Error eliminando {} del origen: {}", entry.name, e))?;

    Ok(())
}
