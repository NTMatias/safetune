use serde::{Deserialize, Serialize};
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
use winreg::RegKey;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RiskLevel {
    Safe,
    AffectsXbox,
    Advanced,
}

impl RiskLevel {
    pub fn label(self) -> &'static str {
        match self {
            RiskLevel::Safe => "Seguro",
            RiskLevel::AffectsXbox => "Afecta Xbox",
            RiskLevel::Advanced => "Avanzado",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Profile {
    Privacy,
    LowEnd,
    GamingSafe,
}

impl Profile {
    pub fn all() -> &'static [Profile] {
        &[Profile::Privacy, Profile::LowEnd, Profile::GamingSafe]
    }

    pub fn label(self) -> &'static str {
        match self {
            Profile::Privacy => "Privacidad",
            Profile::LowEnd => "PC Modesta (4-8 GB)",
            Profile::GamingSafe => "Gaming Seguro",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Profile::Privacy => {
                "Reduce seguimiento publicitario, sugerencias del sistema y búsqueda web en el menú Inicio."
            }
            Profile::LowEnd => {
                "Desactiva transparencias, widgets y sugerencias para liberar memoria y respuesta visual."
            }
            Profile::GamingSafe => {
                "Activa Game Mode y desactiva Game DVR en segundo plano sin tocar anti-cheats ni servicios críticos."
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegistryValue {
    Dword(u32),
    EmptyString,
    Absent,
}

impl RegistryValue {
    pub fn display(&self) -> String {
        match self {
            RegistryValue::Dword(v) => format!("DWORD({})", v),
            RegistryValue::EmptyString => "\"\" (cadena vacía)".to_string(),
            RegistryValue::Absent => "Ausente".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TweakAction {
    SetDword {
        subkey: String,
        value_name: String,
        target: u32,
    },
    SetEmptyDefaultString {
        subkey: String,
    },
}

impl TweakAction {
    pub fn subkey(&self) -> &str {
        match self {
            TweakAction::SetDword { subkey, .. } => subkey,
            TweakAction::SetEmptyDefaultString { subkey } => subkey,
        }
    }

    pub fn value_name(&self) -> &str {
        match self {
            TweakAction::SetDword { value_name, .. } => value_name,
            TweakAction::SetEmptyDefaultString { .. } => "",
        }
    }

    pub fn target_value(&self) -> RegistryValue {
        match self {
            TweakAction::SetDword { target, .. } => RegistryValue::Dword(*target),
            TweakAction::SetEmptyDefaultString { .. } => RegistryValue::EmptyString,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Tweak {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub category: &'static str,
    pub hive: &'static str,
    pub risk: RiskLevel,
    pub profiles: &'static [Profile],
    pub action: TweakAction,
}

pub fn catalog() -> Vec<Tweak> {
    vec![
        Tweak {
            id: "disable_advertising_id",
            name: "Desactivar Advertising ID",
            description: "Impide que las apps usen tu identificador de publicidad de Windows para anuncios personalizados.",
            category: "Privacidad",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            profiles: &[Profile::Privacy, Profile::LowEnd],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo".to_string(),
                value_name: "Enabled".to_string(),
                target: 0,
            },
        },
        Tweak {
            id: "disable_bing_start_search",
            name: "Desactivar búsqueda web (Bing) en Inicio",
            description: "Evita enviar tus búsquedas locales del menú Inicio a Bing y acelera la respuesta al buscar archivos.",
            category: "Privacidad",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            profiles: &[Profile::Privacy, Profile::LowEnd, Profile::GamingSafe],
            action: TweakAction::SetDword {
                subkey: r"Software\Policies\Microsoft\Windows\Explorer".to_string(),
                value_name: "DisableSearchBoxSuggestions".to_string(),
                target: 1,
            },
        },
        Tweak {
            id: "disable_subscribed_content_338389",
            name: "Desactivar consejos y sugerencias en Windows",
            description: "Apaga el contenido sugerido (SubscribedContent-338389Enabled) en el sistema y la pantalla de inicio.",
            category: "Privacidad",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            profiles: &[Profile::Privacy, Profile::LowEnd],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager".to_string(),
                value_name: "SubscribedContent-338389Enabled".to_string(),
                target: 0,
            },
        },
        Tweak {
            id: "disable_system_pane_suggestions",
            name: "Desactivar anuncios en el panel de Inicio",
            description: "Desactiva SystemPaneSuggestionsEnabled para quitar recomendaciones promocionadas en el menú Inicio.",
            category: "Privacidad",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            profiles: &[Profile::Privacy, Profile::LowEnd],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager".to_string(),
                value_name: "SystemPaneSuggestionsEnabled".to_string(),
                target: 0,
            },
        },
        Tweak {
            id: "disable_transparency",
            name: "Desactivar efectos de transparencia",
            description: "Reduce carga del compositor DWM (útil en GPUs integradas y PCs con 4-8 GB de RAM).",
            category: "Rendimiento",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            profiles: &[Profile::LowEnd, Profile::GamingSafe],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize".to_string(),
                value_name: "EnableTransparency".to_string(),
                target: 0,
            },
        },
        Tweak {
            id: "disable_game_dvr",
            name: "Desactivar Game DVR en segundo plano",
            description: "Detiene la grabación continua en segundo plano de Xbox Game Bar para liberar RAM y VRAM.",
            category: "Gaming",
            hive: "HKCU",
            risk: RiskLevel::AffectsXbox,
            profiles: &[Profile::LowEnd, Profile::GamingSafe],
            action: TweakAction::SetDword {
                subkey: r"System\GameConfigStore".to_string(),
                value_name: "GameDVR_Enabled".to_string(),
                target: 0,
            },
        },
        Tweak {
            id: "enable_game_mode",
            name: "Activar Windows Game Mode",
            description: "Indica a Windows que priorice el juego en primer plano y pause tareas de mantenimiento al jugar.",
            category: "Gaming",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            profiles: &[Profile::GamingSafe],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\GameBar".to_string(),
                value_name: "AutoGameModeEnabled".to_string(),
                target: 1,
            },
        },
        Tweak {
            id: "disable_taskbar_widgets",
            name: "Ocultar Widgets en la barra de tareas",
            description: "Oculta el botón y feed de Widgets de noticias/clima en la barra de tareas de Windows 11.",
            category: "Interfaz",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            profiles: &[Profile::LowEnd, Profile::Privacy],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced".to_string(),
                value_name: "TaskbarDa".to_string(),
                target: 0,
            },
        },
        Tweak {
            id: "classic_context_menu",
            name: "Menú contextual clásico de Windows 10",
            description: "Muestra el menú completo al hacer clic derecho sin tener que pulsar 'Mostrar más opciones'. Requiere reiniciar Explorer.",
            category: "Interfaz",
            hive: "HKCU",
            risk: RiskLevel::Advanced,
            profiles: &[],
            action: TweakAction::SetEmptyDefaultString {
                subkey: r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32".to_string(),
            },
        },
    ]
}

pub fn read_current_state(tweak: &Tweak) -> RegistryValue {
    read_value_raw(tweak.action.subkey(), tweak.action.value_name())
}

pub fn read_value_raw(subkey: &str, value_name: &str) -> RegistryValue {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(key) = hkcu.open_subkey_with_flags(subkey, KEY_READ) else {
        return RegistryValue::Absent;
    };

    if value_name.is_empty() {
        match key.get_value::<String, _>("") {
            Ok(s) if s.is_empty() => RegistryValue::EmptyString,
            Ok(_) => RegistryValue::Absent,
            Err(_) => RegistryValue::Absent,
        }
    } else {
        match key.get_value::<u32, _>(value_name) {
            Ok(v) => RegistryValue::Dword(v),
            Err(_) => RegistryValue::Absent,
        }
    }
}

pub fn apply_tweak(tweak: &Tweak) -> Result<(), String> {
    write_value_raw(
        tweak.action.subkey(),
        tweak.action.value_name(),
        tweak.action.target_value(),
    )
}

pub fn write_value_raw(subkey: &str, value_name: &str, value: RegistryValue) -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    match value {
        RegistryValue::Dword(v) => {
            let (key, _) = hkcu
                .create_subkey(subkey)
                .map_err(|e| format!("No se pudo abrir/crear HKCU\\{}: {}", subkey, e))?;
            key.set_value(value_name, &v)
                .map_err(|e| format!("Error escribiendo {}: {}", value_name, e))?;
        }
        RegistryValue::EmptyString => {
            let (key, _) = hkcu
                .create_subkey(subkey)
                .map_err(|e| format!("No se pudo abrir/crear HKCU\\{}: {}", subkey, e))?;
            key.set_value("", &"")
                .map_err(|e| format!("Error escribiendo valor por defecto: {}", e))?;
        }
        RegistryValue::Absent => {
            if value_name.is_empty() {
                if let Err(e) = hkcu.delete_subkey_all(subkey) {
                    if e.kind() != std::io::ErrorKind::NotFound {
                        return Err(format!("Error eliminando HKCU\\{}: {}", subkey, e));
                    }
                }
            } else if let Ok(key) = hkcu.open_subkey_with_flags(subkey, KEY_WRITE) {
                if let Err(e) = key.delete_value(value_name) {
                    if e.kind() != std::io::ErrorKind::NotFound {
                        return Err(format!(
                            "Error eliminando {}\\{}: {}",
                            subkey, value_name, e
                        ));
                    }
                }
            }
        }
    }

    Ok(())
}

pub fn is_tweak_applied(tweak: &Tweak, current: RegistryValue) -> bool {
    current == tweak.action.target_value()
}

pub fn tweak_ids_for_profile(profile: Profile, tweaks: &[Tweak]) -> Vec<&'static str> {
    tweaks
        .iter()
        .filter(|t| t.profiles.contains(&profile))
        .map(|t| t.id)
        .collect()
}
