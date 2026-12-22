use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppCategory {
    Performance,
    System,
    Productivity,
}

impl AppCategory {
    pub fn all() -> &'static [AppCategory] {
        &[
            AppCategory::Performance,
            AppCategory::System,
            AppCategory::Productivity,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            AppCategory::Performance => "Rendimiento",
            AppCategory::System => "Sistema",
            AppCategory::Productivity => "Productividad",
        }
    }
}

#[derive(Debug, Clone)]
pub struct RecommendedApp {
    pub name: &'static str,
    pub winget_id: &'static str,
    pub url: &'static str,
    pub category: AppCategory,
    pub description: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallState {
    Idle,
    Installing,
    Installed,
    Failed(String),
}

pub fn catalog() -> Vec<RecommendedApp> {
    vec![
        RecommendedApp {
            name: "WizTree",
            winget_id: "AntibodySoftware.WizTree",
            url: "https://diskanalyzer.com",
            category: AppCategory::Performance,
            description: "Analizador ultrarrápido de espacio en disco leyendo la MFT de NTFS.",
        },
        RecommendedApp {
            name: "Everything",
            winget_id: "voidtools.Everything",
            url: "https://www.voidtools.com",
            category: AppCategory::Productivity,
            description: "Búsqueda instantánea de archivos y carpetas en Windows con consumo mínimo.",
        },
        RecommendedApp {
            name: "Mem Reduct",
            winget_id: "Henry++.MemReduct",
            url: "https://www.henrypp.org/product/memreduct",
            category: AppCategory::Performance,
            description: "Monitor y liberador ligero de memoria RAM en tiempo real.",
        },
        RecommendedApp {
            name: "FanControl",
            winget_id: "Rem0o.FanControl",
            url: "https://getfancontrol.com",
            category: AppCategory::Performance,
            description: "Control preciso y personalizable de curvas de ventiladores y sensores.",
        },
        RecommendedApp {
            name: "System Informer",
            winget_id: "WinsiderSS.SystemInformer",
            url: "https://systeminformer.sourceforge.io",
            category: AppCategory::System,
            description: "Monitor avanzado de procesos, red, disco y servicios (evolución de Process Hacker).",
        },
        RecommendedApp {
            name: "BleachBit",
            winget_id: "BleachBit.BleachBit",
            url: "https://www.bleachbit.org",
            category: AppCategory::System,
            description: "Limpiador open-source de cachés, temporales y rastros sin telemetría.",
        },
        RecommendedApp {
            name: "EarTrumpet",
            winget_id: "File-New-Project.EarTrumpet",
            url: "https://eartrumpet.app",
            category: AppCategory::System,
            description: "Mezclador de volumen moderno por aplicación en la bandeja del sistema.",
        },
        RecommendedApp {
            name: "LocalSend",
            winget_id: "LocalSend.LocalSend",
            url: "https://localsend.org",
            category: AppCategory::Productivity,
            description: "Envía archivos en tu red local entre PC y móvil sin nube ni cuentas.",
        },
        RecommendedApp {
            name: "QuickLook",
            winget_id: "QL-Win.QuickLook",
            url: "https://github.com/QL-Win/QuickLook",
            category: AppCategory::Productivity,
            description: "Vista previa instantánea de archivos con la barra espaciadora.",
        },
        RecommendedApp {
            name: "Nilesoft Shell",
            winget_id: "Nilesoft.Shell",
            url: "https://nilesoft.org",
            category: AppCategory::System,
            description: "Menú contextual ligero, rápido y totalmente personalizable para Windows.",
        },
        RecommendedApp {
            name: "ShareX",
            winget_id: "ShareX.ShareX",
            url: "https://getsharex.com",
            category: AppCategory::Productivity,
            description: "Capturas de pantalla, grabación y flujo de productividad open-source.",
        },
        RecommendedApp {
            name: "PowerToys",
            winget_id: "Microsoft.PowerToys",
            url: "https://github.com/microsoft/PowerToys",
            category: AppCategory::Productivity,
            description: "Suite oficial de utilidades pro: FancyZones, PowerToys Run y más.",
        },
    ]
}

pub fn install_via_winget(winget_id: &str) -> Result<(), String> {
    let mut cmd = Command::new("winget");
    cmd.args([
        "install",
        "--id",
        winget_id,
        "-e",
        "--accept-source-agreements",
        "--accept-package-agreements",
    ]);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let output = cmd
        .output()
        .map_err(|e| format!("No se pudo ejecutar winget: {}", e))?;

    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = if !stderr.trim().is_empty() {
            stderr.trim()
        } else {
            stdout.trim()
        };
        let lower = detail.to_lowercase();
        if lower.contains("already installed")
            || lower.contains("ya está instalado")
            || lower.contains("no available upgrade")
            || lower.contains("no hay ninguna actualización")
        {
            Ok(())
        } else {
            let short: String = detail.chars().take(120).collect();
            if short.is_empty() {
                Err(format!("winget salió con código {:?}", output.status.code()))
            } else {
                Err(short)
            }
        }
    }
}

pub fn open_url(url: &str) -> Result<(), String> {
    let mut cmd = Command::new("cmd");
    cmd.args(["/c", "start", "", url]);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("No se pudo abrir el navegador: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn recommended_catalog_has_12_unique_winget_ids() {
        let apps = catalog();
        assert_eq!(apps.len(), 12, "Se esperaban exactamente 12 apps recomendadas");

        let mut ids = HashSet::new();
        let mut cats = HashSet::new();
        for app in &apps {
            assert!(ids.insert(app.winget_id), "winget_id duplicado: {}", app.winget_id);
            assert!(
                app.url.starts_with("https://"),
                "URL inválida en {}: {}",
                app.name,
                app.url
            );
            cats.insert(app.category);
        }
        assert_eq!(cats.len(), 3, "Deben existir las 3 categorías");
    }
}
