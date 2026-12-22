use std::fs;
use std::path::Path;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn hidden_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerPlan {
    pub guid: String,
    pub name: String,
    pub active: bool,
}

pub fn restart_explorer() -> Result<String, String> {
    let kill_out = hidden_command("taskkill")
        .args(["/f", "/im", "explorer.exe"])
        .output()
        .map_err(|e| format!("No se pudo ejecutar taskkill: {}", e))?;

    if !kill_out.status.success() {
        let stderr = String::from_utf8_lossy(&kill_out.stderr);
        // Si no estaba corriendo, igualmente intentamos iniciarlo.
        if !stderr.to_lowercase().contains("not found")
            && !stderr.to_lowercase().contains("no se encontró")
        {
            // Continuar intentando relanzar Explorer.
        }
    }

    std::thread::sleep(std::time::Duration::from_millis(450));

    Command::new("explorer.exe")
        .spawn()
        .map_err(|e| format!("No se pudo reiniciar explorer.exe: {}", e))?;

    Ok("Explorador de Windows reiniciado correctamente. Los cambios de interfaz ya están activos."
        .to_string())
}

fn walk_dir_measure(dir: &Path, total_bytes: &mut u64, file_count: &mut usize) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            walk_dir_measure(&path, total_bytes, file_count);
        } else if meta.is_file() {
            *total_bytes = total_bytes.saturating_add(meta.len());
            *file_count += 1;
        }
    }
}

pub fn scan_temp_cache_bytes() -> (u64, usize) {
    let temp_dir = std::env::temp_dir();
    let mut bytes = 0u64;
    let mut files = 0usize;
    walk_dir_measure(&temp_dir, &mut bytes, &mut files);
    (bytes, files)
}

fn walk_dir_clean(dir: &Path, is_root: bool, freed: &mut u64, deleted: &mut usize, skipped: &mut usize) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            *skipped += 1;
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            walk_dir_clean(&path, false, freed, deleted, skipped);
            let _ = fs::remove_dir(&path);
        } else if meta.is_file() {
            let size = meta.len();
            match fs::remove_file(&path) {
                Ok(()) => {
                    *freed = freed.saturating_add(size);
                    *deleted += 1;
                }
                Err(_) => {
                    *skipped += 1;
                }
            }
        }
    }

    let _ = is_root;
}

pub fn clean_temp_cache() -> (u64, usize, usize) {
    let temp_dir = std::env::temp_dir();
    let mut freed = 0u64;
    let mut deleted = 0usize;
    let mut skipped = 0usize;
    walk_dir_clean(&temp_dir, true, &mut freed, &mut deleted, &mut skipped);
    (freed, deleted, skipped)
}

pub fn flush_dns_cache() -> Result<String, String> {
    let output = hidden_command("ipconfig")
        .arg("/flushdns")
        .output()
        .map_err(|e| format!("No se pudo ejecutar ipconfig /flushdns: {}", e))?;

    if output.status.success() {
        Ok("Caché DNS vaciada correctamente (ipconfig /flushdns).".to_string())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        Err(format!(
            "Error al vaciar caché DNS: {} {}",
            stderr.trim(),
            stdout.trim()
        ))
    }
}

pub fn parse_power_plans(text: &str) -> Vec<PowerPlan> {
    let mut plans = Vec::new();

    for line in text.lines() {
        let trimmed = line.trim();
        if !trimmed.contains(':') || !trimmed.contains('(') || !trimmed.contains(')') {
            continue;
        }

        let Some(after_colon) = trimmed.split_once(':').map(|(_, rhs)| rhs.trim()) else {
            continue;
        };

        let Some((guid_raw, rest)) = after_colon.split_once('(') else {
            continue;
        };
        let guid = guid_raw.trim().to_string();
        if !looks_like_guid(&guid) {
            continue;
        }

        let Some((name_raw, tail)) = rest.rsplit_once(')') else {
            continue;
        };
        let name = name_raw.trim().to_string();
        let active = tail.contains('*');

        plans.push(PowerPlan { guid, name, active });
    }

    plans
}

fn looks_like_guid(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    for (idx, b) in bytes.iter().enumerate() {
        match idx {
            8 | 13 | 18 | 23 => {
                if *b != b'-' {
                    return false;
                }
            }
            _ => {
                if !b.is_ascii_hexdigit() {
                    return false;
                }
            }
        }
    }
    true
}

pub fn list_power_plans() -> Vec<PowerPlan> {
    let Ok(output) = hidden_command("powercfg").arg("/list").output() else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&output.stdout);
    parse_power_plans(&text)
}

pub fn set_power_plan(guid: &str) -> Result<String, String> {
    if !looks_like_guid(guid) {
        return Err(format!("GUID de plan de energía inválido: {}", guid));
    }

    let output = hidden_command("powercfg")
        .args(["/setactive", guid])
        .output()
        .map_err(|e| format!("No se pudo ejecutar powercfg: {}", e))?;

    if output.status.success() {
        Ok(format!("Plan de energía activado ({}).", guid))
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        Err(format!(
            "No se pudo activar el plan de energía: {} {}",
            stderr.trim(),
            stdout.trim()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_power_plans_english_and_spanish() {
        let english = "\
Existing Power Schemes (* Active)
-----------------------------------
Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced) *
Power Scheme GUID: 8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c  (High performance)
Power Scheme GUID: a1841308-3541-4fab-bc81-f71556f20b4a  (Power saver)
";
        let plans_en = parse_power_plans(english);
        assert_eq!(plans_en.len(), 3);
        assert_eq!(plans_en[0].guid, "381b4222-f694-41f0-9685-ff5bb260df2e");
        assert_eq!(plans_en[0].name, "Balanced");
        assert!(plans_en[0].active);
        assert_eq!(plans_en[1].name, "High performance");
        assert!(!plans_en[1].active);
        assert_eq!(plans_en[2].name, "Power saver");
        assert!(!plans_en[2].active);

        let spanish = "\
Planes de energía existentes (* Activo)
---------------------------------------
GUID de plan de energía: 381b4222-f694-41f0-9685-ff5bb260df2e  (Equilibrado)
GUID de plan de energía: 8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c  (Alto rendimiento) *
";
        let plans_es = parse_power_plans(spanish);
        assert_eq!(plans_es.len(), 2);
        assert!(!plans_es[0].active);
        assert_eq!(plans_es[1].name, "Alto rendimiento");
        assert!(plans_es[1].active);
    }

    #[test]
    fn parse_power_plans_ignores_invalid_lines() {
        let noisy = "header line\nfoo: bar (baz)\nGUID: not-a-guid (Nope) *\n";
        assert!(parse_power_plans(noisy).is_empty());
    }
}
