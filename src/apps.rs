use std::process::Command;

#[derive(Debug, Clone)]
pub struct BloatAppSpec {
    pub package_pattern: &'static str,
    pub display_name: &'static str,
    pub description: &'static str,
    pub installed: bool,
    pub package_full_name: Option<String>,
}

pub fn curated_bloatware() -> Vec<BloatAppSpec> {
    vec![
        BloatAppSpec {
            package_pattern: "Clipchamp.Clipchamp",
            display_name: "Microsoft Clipchamp",
            description: "Editor de video en la nube preinstalado (no esencial).",
            installed: false,
            package_full_name: None,
        },
        BloatAppSpec {
            package_pattern: "Microsoft.BingNews",
            display_name: "Microsoft News (Bing)",
            description: "Feed de noticias y anuncios en segundo plano.",
            installed: false,
            package_full_name: None,
        },
        BloatAppSpec {
            package_pattern: "Microsoft.BingWeather",
            display_name: "Tiempo (Bing Weather)",
            description: "Aplicación de clima preinstalada.",
            installed: false,
            package_full_name: None,
        },
        BloatAppSpec {
            package_pattern: "Microsoft.MicrosoftSolitaireCollection",
            display_name: "Solitaire Collection",
            description: "Colección de juegos con anuncios preinstalada.",
            installed: false,
            package_full_name: None,
        },
        BloatAppSpec {
            package_pattern: "Microsoft.Copilot",
            display_name: "Microsoft Copilot (App)",
            description: "Aplicación independiente de Copilot para Windows.",
            installed: false,
            package_full_name: None,
        },
        BloatAppSpec {
            package_pattern: "Microsoft.Getstarted",
            display_name: "Consejos / Primeros pasos",
            description: "Guía promocional de Windows.",
            installed: false,
            package_full_name: None,
        },
    ]
}

pub fn scan_installed_bloatware() -> Vec<BloatAppSpec> {
    let mut apps = curated_bloatware();
    let script = apps
        .iter()
        .map(|a| {
            format!(
                "Get-AppxPackage -Name '{}' | Select-Object -ExpandProperty PackageFullName",
                a.package_pattern
            )
        })
        .collect::<Vec<_>>()
        .join("; ");

    let output = Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .output();

    if let Ok(out) = output {
        let stdout = String::from_utf8_lossy(&out.stdout);
        for line in stdout.lines().map(str::trim).filter(|l| !l.is_empty()) {
            for app in &mut apps {
                if line
                    .to_lowercase()
                    .starts_with(&app.package_pattern.to_lowercase())
                {
                    app.installed = true;
                    app.package_full_name = Some(line.to_string());
                }
            }
        }
    }

    apps
}

pub fn remove_appx_package(full_name: &str) -> Result<(), String> {
    let cmd = format!(
        "Remove-AppxPackage -Package '{}' -ErrorAction Stop",
        full_name.replace('\'', "''")
    );
    let output = Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &cmd])
        .output()
        .map_err(|e| format!("No se pudo ejecutar PowerShell: {}", e))?;

    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(format!("Error eliminando paquete: {}", stderr.trim()))
    }
}
