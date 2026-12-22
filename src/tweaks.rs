use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use serde::{Deserialize, Serialize};
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
use winreg::RegKey;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn is_running_as_admin() -> bool {
    let mut cmd = Command::new("net");
    cmd.arg("session");
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.output().map(|o| o.status.success()).unwrap_or(false)
}

pub fn relaunch_as_admin() -> Result<(), String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("No se pudo obtener la ruta del ejecutable: {}", e))?;
    let exe_str = exe.to_string_lossy().replace('\'', "''");
    let script = format!("Start-Process '{}' -Verb RunAs", exe_str);

    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script]);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let status = cmd
        .status()
        .map_err(|e| format!("No se pudo solicitar elevación UAC: {}", e))?;

    if status.success() {
        Ok(())
    } else {
        Err("La elevación como Administrador fue cancelada o rechazada.".to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RiskLevel {
    Safe,
    AffectsXbox,
    Advanced,
}

impl RiskLevel {
    pub fn label(self) -> &'static str {
        match self {
            RiskLevel::Safe => "SEGURO",
            RiskLevel::AffectsXbox => "AFECTA XBOX",
            RiskLevel::Advanced => "AVANZADO",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RarityTag {
    Common,
    Uncommon,
    PowerUser,
}

impl RarityTag {
    pub fn label(self) -> &'static str {
        match self {
            RarityTag::Common => "Común",
            RarityTag::Uncommon => "Poco común",
            RarityTag::PowerUser => "Raro / Pro",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Profile {
    PrivacyAntiAi,
    LowEnd,
    GamingSafe,
    PowerUserPro,
    UltraCleanAll,
}

impl Profile {
    pub fn all() -> &'static [Profile] {
        &[
            Profile::PrivacyAntiAi,
            Profile::LowEnd,
            Profile::GamingSafe,
            Profile::PowerUserPro,
            Profile::UltraCleanAll,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Profile::PrivacyAntiAi => "Anti-IA y Privacidad",
            Profile::LowEnd => "PC Modesta (4–8 GB)",
            Profile::GamingSafe => "Gaming Seguro",
            Profile::PowerUserPro => "Power User Pro",
            Profile::UltraCleanAll => "Ultra Clean (Todo)",
        }
    }

    pub fn short_tag(self) -> &'static str {
        match self {
            Profile::PrivacyAntiAi => "ANTI-IA",
            Profile::LowEnd => "BAJO RAM",
            Profile::GamingSafe => "GAMING",
            Profile::PowerUserPro => "PRO / UX",
            Profile::UltraCleanAll => "COMPLETO",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Profile::PrivacyAntiAi => {
                "Bloquea Recall AI, Copilot, telemetría de entrada, experiencias personalizadas, anuncios y búsqueda Bing."
            }
            Profile::LowEnd => {
                "Elimina apps UWP en segundo plano, transparencias, animaciones de ventanas y widgets para liberar RAM y GPU."
            }
            Profile::GamingSafe => {
                "Activa Game Mode, apaga Game DVR/FSE/Xbox Bar, quita aceleración del ratón y reduce latencia sin tocar anti-cheats."
            }
            Profile::PowerUserPro => {
                "Menú contextual clásico, Finalizar tarea en barra, extensiones visibles, abrir en Este Equipo y retardos cero."
            }
            Profile::UltraCleanAll => {
                "Activa los 38 tweaks HKCU curados para máxima limpieza, velocidad y control. Todo respaldado en un único snapshot."
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegistryValue {
    Dword(u32),
    RegSz(String),
    EmptyString,
    Absent,
}

impl RegistryValue {
    pub fn display(&self) -> String {
        match self {
            RegistryValue::Dword(v) => format!("DWORD({})", v),
            RegistryValue::RegSz(s) => format!("REG_SZ(\"{}\")", s),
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
    SetString {
        subkey: String,
        value_name: String,
        target: String,
    },
    SetEmptyDefaultString {
        subkey: String,
    },
}

impl TweakAction {
    pub fn subkey(&self) -> &str {
        match self {
            TweakAction::SetDword { subkey, .. } => subkey,
            TweakAction::SetString { subkey, .. } => subkey,
            TweakAction::SetEmptyDefaultString { subkey } => subkey,
        }
    }

    pub fn value_name(&self) -> &str {
        match self {
            TweakAction::SetDword { value_name, .. } => value_name,
            TweakAction::SetString { value_name, .. } => value_name,
            TweakAction::SetEmptyDefaultString { .. } => "",
        }
    }

    pub fn target_value(&self) -> RegistryValue {
        match self {
            TweakAction::SetDword { target, .. } => RegistryValue::Dword(*target),
            TweakAction::SetString { target, .. } => RegistryValue::RegSz(target.clone()),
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
    pub impact: &'static str,
    pub hive: &'static str,
    pub risk: RiskLevel,
    pub rarity: RarityTag,
    pub requires_admin: bool,
    pub profiles: &'static [Profile],
    pub action: TweakAction,
}

pub const CATEGORIES: &[&str] = &[
    "Latencia",
    "Anti-IA y Privacidad",
    "Gaming y Bajo Consumo",
    "Productividad Pro",
    "Interfaz",
];

pub fn catalog() -> Vec<Tweak> {
    vec![
        // ── 1. Latencia (7 tweaks) ─────────────────────────────────────────────
        Tweak {
            id: "menu_show_delay_zero",
            name: "Retardo de menús a 0 ms",
            description: "Reduce MenuShowDelay de 400 ms a 0 ms para que submenús y menús desplegables respondan al instante.",
            category: "Latencia",
            impact: "Latencia",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::PowerUser,
            requires_admin: false,
            profiles: &[Profile::GamingSafe, Profile::PowerUserPro, Profile::LowEnd, Profile::UltraCleanAll],
            action: TweakAction::SetString {
                subkey: r"Control Panel\Desktop".to_string(),
                value_name: "MenuShowDelay".to_string(),
                target: "0".to_string(),
            },
        },
        Tweak {
            id: "startup_delay_zero",
            name: "Eliminar retraso de inicio del Explorador",
            description: "Fija StartupDelayInMSec = 0 para evitar la espera artificial de Windows al cargar apps de inicio.",
            category: "Latencia",
            impact: "Latencia",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::PowerUser,
            requires_admin: false,
            profiles: &[Profile::LowEnd, Profile::GamingSafe, Profile::PowerUserPro, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Serialize".to_string(),
                value_name: "StartupDelayInMSec".to_string(),
                target: 0,
            },
        },
        Tweak {
            id: "fast_hung_app_timeout",
            name: "Timeout rápido para apps colgadas (2 s)",
            description: "Reduce HungAppTimeout a 2000 ms para que Windows detecte antes aplicaciones que no responden.",
            category: "Latencia",
            impact: "Latencia",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::Uncommon,
            requires_admin: false,
            profiles: &[Profile::LowEnd, Profile::PowerUserPro, Profile::UltraCleanAll],
            action: TweakAction::SetString {
                subkey: r"Control Panel\Desktop".to_string(),
                value_name: "HungAppTimeout".to_string(),
                target: "2000".to_string(),
            },
        },
        Tweak {
            id: "fast_wait_to_kill",
            name: "Cierre rápido al apagar sesión (2 s)",
            description: "Reduce WaitToKillAppTimeout a 2000 ms para agilizar el cierre de sesión y reinicio del PC.",
            category: "Latencia",
            impact: "Latencia",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::Uncommon,
            requires_admin: false,
            profiles: &[Profile::LowEnd, Profile::PowerUserPro, Profile::UltraCleanAll],
            action: TweakAction::SetString {
                subkey: r"Control Panel\Desktop".to_string(),
                value_name: "WaitToKillAppTimeout".to_string(),
                target: "2000".to_string(),
            },
        },
        Tweak {
            id: "auto_end_tasks",
            name: "Cerrar tareas colgadas automáticamente",
            description: "Activa AutoEndTasks = \"1\" para evitar que apps bloqueadas detengan el apagado de Windows.",
            category: "Latencia",
            impact: "Latencia",
            hive: "HKCU",
            risk: RiskLevel::Advanced,
            rarity: RarityTag::Uncommon,
            requires_admin: false,
            profiles: &[Profile::PowerUserPro, Profile::UltraCleanAll],
            action: TweakAction::SetString {
                subkey: r"Control Panel\Desktop".to_string(),
                value_name: "AutoEndTasks".to_string(),
                target: "1".to_string(),
            },
        },
        Tweak {
            id: "disable_mouse_accel_speed",
            name: "Desactivar aceleración del ratón (raw)",
            description: "Fija MouseSpeed = \"0\" para una respuesta lineal y consistente ideal en gaming competitivo y diseño.",
            category: "Latencia",
            impact: "Latencia",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::PowerUser,
            requires_admin: false,
            profiles: &[Profile::GamingSafe, Profile::PowerUserPro, Profile::UltraCleanAll],
            action: TweakAction::SetString {
                subkey: r"Control Panel\Mouse".to_string(),
                value_name: "MouseSpeed".to_string(),
                target: "0".to_string(),
            },
        },
        Tweak {
            id: "fast_taskbar_hover",
            name: "Vista previa instantánea en barra (100 ms)",
            description: "Reduce ExtendedUIHoverTime a 100 ms para mostrar miniaturas de ventanas mucho más rápido.",
            category: "Latencia",
            impact: "UX Pro",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::Uncommon,
            requires_admin: false,
            profiles: &[Profile::PowerUserPro, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced".to_string(),
                value_name: "ExtendedUIHoverTime".to_string(),
                target: 100,
            },
        },

        // ── 2. Anti-IA y Privacidad (13 tweaks) ───────────────────────────────
        Tweak {
            id: "disable_windows_recall_ai",
            name: "Desactivar Windows Recall AI",
            description: "Establece DisableAIDataAnalysis = 1 para bloquear el análisis y captura de pantalla de Recall (requiere Admin).",
            category: "Anti-IA y Privacidad",
            impact: "Anti-IA",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::PowerUser,
            requires_admin: true,
            profiles: &[Profile::PrivacyAntiAi, Profile::LowEnd, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Policies\Microsoft\Windows\WindowsAI".to_string(),
                value_name: "DisableAIDataAnalysis".to_string(),
                target: 1,
            },
        },
        Tweak {
            id: "disable_copilot_sidebar",
            name: "Desactivar barra lateral de Copilot",
            description: "Activa TurnOffWindowsCopilot = 1 para ocultar y deshabilitar Copilot en el escritorio (requiere Admin).",
            category: "Anti-IA y Privacidad",
            impact: "Anti-IA",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::Uncommon,
            requires_admin: true,
            profiles: &[Profile::PrivacyAntiAi, Profile::LowEnd, Profile::GamingSafe, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Policies\Microsoft\Windows\WindowsCopilot".to_string(),
                value_name: "TurnOffWindowsCopilot".to_string(),
                target: 1,
            },
        },
        Tweak {
            id: "disable_scoobe_nag",
            name: "Ocultar pantalla 'Finalizar configuración' (SCOOBE)",
            description: "Desactiva ScoobeSystemSettingEnabled para eliminar avisos periódicos de Microsoft tras actualizaciones.",
            category: "Anti-IA y Privacidad",
            impact: "Anti-IA",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::PowerUser,
            requires_admin: false,
            profiles: &[Profile::PrivacyAntiAi, Profile::PowerUserPro, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\UserProfileEngagement".to_string(),
                value_name: "ScoobeSystemSettingEnabled".to_string(),
                target: 0,
            },
        },
        Tweak {
            id: "disable_silent_app_install",
            name: "Bloquear instalación silenciosa de apps",
            description: "Impide que Windows instale apps patrocinadas automáticamente sin permiso (SilentInstalledAppsEnabled = 0).",
            category: "Anti-IA y Privacidad",
            impact: "Anti-IA",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::Uncommon,
            requires_admin: false,
            profiles: &[Profile::PrivacyAntiAi, Profile::LowEnd, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager".to_string(),
                value_name: "SilentInstalledAppsEnabled".to_string(),
                target: 0,
            },
        },
        Tweak {
            id: "disable_start_track_progs",
            name: "No rastrear apps abiertas en Inicio",
            description: "Desactiva Start_TrackProgs para que Windows no registre la frecuencia con la que abres programas.",
            category: "Anti-IA y Privacidad",
            impact: "Anti-IA",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::Uncommon,
            requires_admin: false,
            profiles: &[Profile::PrivacyAntiAi, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced".to_string(),
                value_name: "Start_TrackProgs".to_string(),
                target: 0,
            },
        },
        Tweak {
            id: "disable_advertising_id",
            name: "Desactivar Advertising ID",
            description: "Impide que las apps usen tu identificador de publicidad de Windows para anuncios personalizados.",
            category: "Anti-IA y Privacidad",
            impact: "Anti-IA",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::Common,
            requires_admin: false,
            profiles: &[Profile::PrivacyAntiAi, Profile::LowEnd, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo".to_string(),
                value_name: "Enabled".to_string(),
                target: 0,
            },
        },
        Tweak {
            id: "disable_bing_start_search",
            name: "Desactivar búsqueda web (Bing) en Inicio",
            description: "Establece BingSearchEnabled = 0 en CurrentVersion\\Search (funciona sin Admin) para acelerar búsquedas locales.",
            category: "Anti-IA y Privacidad",
            impact: "Latencia",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::Common,
            requires_admin: false,
            profiles: &[Profile::PrivacyAntiAi, Profile::LowEnd, Profile::GamingSafe, Profile::PowerUserPro, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\Search".to_string(),
                value_name: "BingSearchEnabled".to_string(),
                target: 0,
            },
        },
        Tweak {
            id: "disable_subscribed_content_338389",
            name: "Desactivar consejos y sugerencias en Windows",
            description: "Apaga el contenido sugerido (SubscribedContent-338389Enabled) en el sistema y la pantalla de inicio.",
            category: "Anti-IA y Privacidad",
            impact: "Anti-IA",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::Common,
            requires_admin: false,
            profiles: &[Profile::PrivacyAntiAi, Profile::LowEnd, Profile::UltraCleanAll],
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
            category: "Anti-IA y Privacidad",
            impact: "Anti-IA",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::Common,
            requires_admin: false,
            profiles: &[Profile::PrivacyAntiAi, Profile::LowEnd, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager".to_string(),
                value_name: "SystemPaneSuggestionsEnabled".to_string(),
                target: 0,
            },
        },
        Tweak {
            id: "disable_tailored_experiences",
            name: "Desactivar experiencias personalizadas",
            description: "Apaga TailoredExperiencesWithDiagnosticDataEnabled para evitar sugerencias basadas en telemetría.",
            category: "Anti-IA y Privacidad",
            impact: "Anti-IA",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::Uncommon,
            requires_admin: false,
            profiles: &[Profile::PrivacyAntiAi, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\Privacy".to_string(),
                value_name: "TailoredExperiencesWithDiagnosticDataEnabled".to_string(),
                target: 0,
            },
        },
        Tweak {
            id: "disable_activity_feed",
            name: "Desactivar historial de actividad",
            description: "Establece EnableActivityFeed = 0 para detener el registro local de ventanas y apps abiertas.",
            category: "Anti-IA y Privacidad",
            impact: "Anti-IA",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::Uncommon,
            requires_admin: false,
            profiles: &[Profile::PrivacyAntiAi, Profile::LowEnd, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\ActivityStore".to_string(),
                value_name: "EnableActivityFeed".to_string(),
                target: 0,
            },
        },
        Tweak {
            id: "restrict_text_collection",
            name: "Restringir recolección de texto escrito",
            description: "Activa RestrictImplicitTextCollection = 1 para bloquear el muestreo automático de escritura en el sistema.",
            category: "Anti-IA y Privacidad",
            impact: "Anti-IA",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::PowerUser,
            requires_admin: false,
            profiles: &[Profile::PrivacyAntiAi, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\InputPersonalization".to_string(),
                value_name: "RestrictImplicitTextCollection".to_string(),
                target: 1,
            },
        },
        Tweak {
            id: "restrict_inking_collection",
            name: "Restringir recolección de tinta y voz",
            description: "Activa RestrictImplicitInkingCollection = 1 para evitar el envío implícito de trazos y entrada manuscrita.",
            category: "Anti-IA y Privacidad",
            impact: "Anti-IA",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::Uncommon,
            requires_admin: false,
            profiles: &[Profile::PrivacyAntiAi, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\InputPersonalization".to_string(),
                value_name: "RestrictImplicitInkingCollection".to_string(),
                target: 1,
            },
        },

        // ── 3. Gaming y Bajo Consumo (10 tweaks) ──────────────────────────────
        Tweak {
            id: "disable_uwp_background_apps",
            name: "Bloquear apps UWP en segundo plano",
            description: "Fija GlobalUserDisabled = 1 para impedir que apps de la Tienda consuman RAM y CPU en reposo.",
            category: "Gaming y Bajo Consumo",
            impact: "RAM / GPU",
            hive: "HKCU",
            risk: RiskLevel::Advanced,
            rarity: RarityTag::PowerUser,
            requires_admin: false,
            profiles: &[Profile::LowEnd, Profile::GamingSafe, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications".to_string(),
                value_name: "GlobalUserDisabled".to_string(),
                target: 1,
            },
        },
        Tweak {
            id: "disable_transparency",
            name: "Desactivar efectos de transparencia",
            description: "Reduce la carga del compositor DWM (muy útil en GPUs integradas y PCs con 4–8 GB de RAM).",
            category: "Gaming y Bajo Consumo",
            impact: "RAM / GPU",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::Common,
            requires_admin: false,
            profiles: &[Profile::LowEnd, Profile::GamingSafe, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize".to_string(),
                value_name: "EnableTransparency".to_string(),
                target: 0,
            },
        },
        Tweak {
            id: "disable_min_animate",
            name: "Desactivar animación al minimizar ventanas",
            description: "Establece MinAnimate = \"0\" para que minimizar y maximizar ventanas sea inmediato.",
            category: "Gaming y Bajo Consumo",
            impact: "RAM / GPU",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::Uncommon,
            requires_admin: false,
            profiles: &[Profile::LowEnd, Profile::PowerUserPro, Profile::UltraCleanAll],
            action: TweakAction::SetString {
                subkey: r"Control Panel\Desktop\WindowMetrics".to_string(),
                value_name: "MinAnimate".to_string(),
                target: "0".to_string(),
            },
        },
        Tweak {
            id: "disable_drag_full_windows",
            name: "Mostrar solo marco al arrastrar ventanas",
            description: "Fija DragFullWindows = \"0\" para ahorrar GPU/CPU al mover ventanas grandes en equipos modestos.",
            category: "Gaming y Bajo Consumo",
            impact: "RAM / GPU",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::Uncommon,
            requires_admin: false,
            profiles: &[Profile::LowEnd, Profile::UltraCleanAll],
            action: TweakAction::SetString {
                subkey: r"Control Panel\Desktop".to_string(),
                value_name: "DragFullWindows".to_string(),
                target: "0".to_string(),
            },
        },
        Tweak {
            id: "disable_game_dvr",
            name: "Desactivar Game DVR en segundo plano",
            description: "Detiene la grabación continua de Xbox Game Bar para liberar RAM, VRAM y ciclos de codificación.",
            category: "Gaming y Bajo Consumo",
            impact: "RAM / GPU",
            hive: "HKCU",
            risk: RiskLevel::AffectsXbox,
            rarity: RarityTag::Common,
            requires_admin: false,
            profiles: &[Profile::LowEnd, Profile::GamingSafe, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"System\GameConfigStore".to_string(),
                value_name: "GameDVR_Enabled".to_string(),
                target: 0,
            },
        },
        Tweak {
            id: "disable_app_capture",
            name: "Desactivar captura de apps (GameDVR)",
            description: "Establece AppCaptureEnabled = 0 en GameDVR para desactivar completamente el buffer de clips.",
            category: "Gaming y Bajo Consumo",
            impact: "RAM / GPU",
            hive: "HKCU",
            risk: RiskLevel::AffectsXbox,
            rarity: RarityTag::Uncommon,
            requires_admin: false,
            profiles: &[Profile::LowEnd, Profile::GamingSafe, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\GameDVR".to_string(),
                value_name: "AppCaptureEnabled".to_string(),
                target: 0,
            },
        },
        Tweak {
            id: "enable_game_mode",
            name: "Activar Windows Game Mode",
            description: "Prioriza el juego en primer plano y pausa tareas de mantenimiento mientras juegas.",
            category: "Gaming y Bajo Consumo",
            impact: "Latencia",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::Common,
            requires_admin: false,
            profiles: &[Profile::GamingSafe, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\GameBar".to_string(),
                value_name: "AutoGameModeEnabled".to_string(),
                target: 1,
            },
        },
        Tweak {
            id: "disable_fse_dxgi_honor",
            name: "Desactivar DXGI Honor FSE",
            description: "Establece GameDVR_DXGIHonorFSEWindowsCompatible = 0 para reducir conflictos de pantalla completa exclusiva.",
            category: "Gaming y Bajo Consumo",
            impact: "Latencia",
            hive: "HKCU",
            risk: RiskLevel::AffectsXbox,
            rarity: RarityTag::PowerUser,
            requires_admin: false,
            profiles: &[Profile::GamingSafe, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"System\GameConfigStore".to_string(),
                value_name: "GameDVR_DXGIHonorFSEWindowsCompatible".to_string(),
                target: 0,
            },
        },
        Tweak {
            id: "disable_fse_feature_flags",
            name: "Desactivar flags EFSE de GameDVR",
            description: "Fija GameDVR_EFSEFeatureFlags = 0 para deshabilitar optimizaciones forzadas heredadas de pantalla completa.",
            category: "Gaming y Bajo Consumo",
            impact: "Latencia",
            hive: "HKCU",
            risk: RiskLevel::AffectsXbox,
            rarity: RarityTag::Uncommon,
            requires_admin: false,
            profiles: &[Profile::GamingSafe, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"System\GameConfigStore".to_string(),
                value_name: "GameDVR_EFSEFeatureFlags".to_string(),
                target: 0,
            },
        },
        Tweak {
            id: "disable_xbox_nexus_bar",
            name: "Desactivar botón Xbox Nexus para Game Bar",
            description: "Establece UseNexusForGameBarEnabled = 0 para evitar que Game Bar intercepte el botón guía del mando.",
            category: "Gaming y Bajo Consumo",
            impact: "RAM / GPU",
            hive: "HKCU",
            risk: RiskLevel::AffectsXbox,
            rarity: RarityTag::Uncommon,
            requires_admin: false,
            profiles: &[Profile::GamingSafe, Profile::LowEnd, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\GameBar".to_string(),
                value_name: "UseNexusForGameBarEnabled".to_string(),
                target: 0,
            },
        },

        // ── 4. Productividad Pro (4 tweaks) ───────────────────────────────────
        Tweak {
            id: "enable_taskbar_end_task",
            name: "Activar 'Finalizar tarea' en barra de tareas",
            description: "Añade la opción nativa de matar procesos con clic derecho sobre cualquier icono de la barra (Win11).",
            category: "Productividad Pro",
            impact: "UX Pro",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::PowerUser,
            requires_admin: false,
            profiles: &[Profile::PowerUserPro, Profile::GamingSafe, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarDeveloperSettings".to_string(),
                value_name: "TaskbarEndTask".to_string(),
                target: 1,
            },
        },
        Tweak {
            id: "show_file_extensions",
            name: "Mostrar siempre extensiones de archivo",
            description: "Fija HideFileExt = 0 para evitar archivos engañosos (ej. factura.pdf.exe) y trabajar como pro.",
            category: "Productividad Pro",
            impact: "UX Pro",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::Uncommon,
            requires_admin: false,
            profiles: &[Profile::PrivacyAntiAi, Profile::PowerUserPro, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced".to_string(),
                value_name: "HideFileExt".to_string(),
                target: 0,
            },
        },
        Tweak {
            id: "explorer_open_this_pc",
            name: "Abrir Explorador en 'Este equipo'",
            description: "Cambia LaunchTo = 1 para que el Explorador muestre tus discos en lugar de Acceso rápido.",
            category: "Productividad Pro",
            impact: "UX Pro",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::Uncommon,
            requires_admin: false,
            profiles: &[Profile::PowerUserPro, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced".to_string(),
                value_name: "LaunchTo".to_string(),
                target: 1,
            },
        },
        Tweak {
            id: "disable_aero_shake",
            name: "Desactivar Aero Shake (minimizar al agitar)",
            description: "Fija DisallowShaking = 1 para evitar minimizar accidentalmente otras ventanas al mover una.",
            category: "Productividad Pro",
            impact: "UX Pro",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::Uncommon,
            requires_admin: false,
            profiles: &[Profile::PowerUserPro, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced".to_string(),
                value_name: "DisallowShaking".to_string(),
                target: 1,
            },
        },

        // ── 5. Interfaz (4 tweaks) ────────────────────────────────────────────
        Tweak {
            id: "disable_explorer_onedrive_ads",
            name: "Ocultar anuncios de OneDrive en Explorador",
            description: "Establece ShowSyncProviderNotifications = 0 para eliminar banners promocionales dentro de carpetas.",
            category: "Interfaz",
            impact: "Anti-IA",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::PowerUser,
            requires_admin: false,
            profiles: &[Profile::PrivacyAntiAi, Profile::PowerUserPro, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced".to_string(),
                value_name: "ShowSyncProviderNotifications".to_string(),
                target: 0,
            },
        },
        Tweak {
            id: "disable_taskbar_widgets",
            name: "Ocultar Widgets en la barra de tareas",
            description: "Oculta el botón y feed de Widgets de noticias/clima de Windows 11 para ahorrar RAM y ruido visual.",
            category: "Interfaz",
            impact: "RAM / GPU",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::Common,
            requires_admin: false,
            profiles: &[Profile::LowEnd, Profile::PrivacyAntiAi, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced".to_string(),
                value_name: "TaskbarDa".to_string(),
                target: 0,
            },
        },
        Tweak {
            id: "classic_context_menu",
            name: "Menú contextual clásico de Windows 10",
            description: "Muestra todas las opciones al hacer clic derecho sin pulsar 'Mostrar más opciones'. Reinicia Explorer tras aplicar.",
            category: "Interfaz",
            impact: "UX Pro",
            hive: "HKCU",
            risk: RiskLevel::Advanced,
            rarity: RarityTag::Uncommon,
            requires_admin: false,
            profiles: &[Profile::PowerUserPro, Profile::UltraCleanAll],
            action: TweakAction::SetEmptyDefaultString {
                subkey: r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32".to_string(),
            },
        },
        Tweak {
            id: "disable_tips_tricks_353698",
            name: "Ocultar consejos y trucos (353698)",
            description: "Desactiva SubscribedContent-353698Enabled para quitar recomendaciones emergentes y trucos de Windows.",
            category: "Interfaz",
            impact: "Anti-IA",
            hive: "HKCU",
            risk: RiskLevel::Safe,
            rarity: RarityTag::Uncommon,
            requires_admin: false,
            profiles: &[Profile::PrivacyAntiAi, Profile::LowEnd, Profile::UltraCleanAll],
            action: TweakAction::SetDword {
                subkey: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager".to_string(),
                value_name: "SubscribedContent-353698Enabled".to_string(),
                target: 0,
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
            Ok(s) => RegistryValue::RegSz(s),
            Err(_) => RegistryValue::Absent,
        }
    } else if let Ok(v) = key.get_value::<u32, _>(value_name) {
        RegistryValue::Dword(v)
    } else if let Ok(s) = key.get_value::<String, _>(value_name) {
        RegistryValue::RegSz(s)
    } else {
        RegistryValue::Absent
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
        RegistryValue::RegSz(s) => {
            let (key, _) = hkcu
                .create_subkey(subkey)
                .map_err(|e| format!("No se pudo abrir/crear HKCU\\{}: {}", subkey, e))?;
            key.set_value(value_name, &s)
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

pub fn is_tweak_applied(tweak: &Tweak, current: &RegistryValue) -> bool {
    *current == tweak.action.target_value()
}

pub fn optimization_score(
    tweaks: &[Tweak],
    states: &std::collections::HashMap<String, RegistryValue>,
) -> u32 {
    if tweaks.is_empty() {
        return 0;
    }
    let applied = tweaks
        .iter()
        .filter(|t| {
            states
                .get(t.id)
                .map(|v| is_tweak_applied(t, v))
                .unwrap_or(false)
        })
        .count();
    ((applied as f32 / tweaks.len() as f32) * 100.0).round() as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalog_has_38_unique_tweaks_in_5_categories() {
        let tweaks = catalog();
        assert_eq!(tweaks.len(), 38, "Se esperaban exactamente 38 tweaks");

        let mut ids = HashSet::new();
        let mut cats = HashSet::new();
        for t in &tweaks {
            assert!(ids.insert(t.id), "ID duplicado: {}", t.id);
            assert!(
                CATEGORIES.contains(&t.category),
                "Categoría inesperada '{}' en {}",
                t.category,
                t.id
            );
            cats.insert(t.category);
            assert_eq!(t.hive, "HKCU");
        }
        assert_eq!(cats.len(), 5, "Deben existir exactamente 5 categorías");
    }

    #[test]
    fn bing_search_tweak_avoids_policies_key() {
        let tweaks = catalog();
        let bing = tweaks
            .iter()
            .find(|t| t.id == "disable_bing_start_search")
            .expect("Falta disable_bing_start_search");
        assert!(
            !bing.action.subkey().to_lowercase().contains("policies"),
            "disable_bing_start_search no debe usar Policies"
        );
        assert_eq!(
            bing.action.subkey(),
            r"Software\Microsoft\Windows\CurrentVersion\Search"
        );
        assert_eq!(bing.action.value_name(), "BingSearchEnabled");
        assert_eq!(bing.action.target_value(), RegistryValue::Dword(0));
        assert!(!bing.requires_admin);
    }

    #[test]
    fn only_recall_and_copilot_require_admin() {
        let tweaks = catalog();
        let admin_ids: Vec<&str> = tweaks
            .iter()
            .filter(|t| t.requires_admin)
            .map(|t| t.id)
            .collect();
        assert_eq!(
            admin_ids,
            vec!["disable_windows_recall_ai", "disable_copilot_sidebar"],
            "Solo Recall y Copilot deben requerir Admin"
        );
        let non_admin_count = tweaks.iter().filter(|t| !t.requires_admin).count();
        assert_eq!(non_admin_count, 36);
    }

    #[test]
    fn all_5_profiles_are_non_empty() {
        let tweaks = catalog();
        assert_eq!(Profile::all().len(), 5);
        for profile in Profile::all() {
            let count = tweaks.iter().filter(|t| t.profiles.contains(profile)).count();
            assert!(count > 0, "El perfil {:?} no tiene tweaks", profile);
        }
        let ultra = tweaks
            .iter()
            .filter(|t| t.profiles.contains(&Profile::UltraCleanAll))
            .count();
        assert_eq!(ultra, 38, "UltraCleanAll debe incluir los 38 tweaks");
    }

    #[test]
    fn reg_sz_target_and_display() {
        let tweaks = catalog();
        let menu = tweaks.iter().find(|t| t.id == "menu_show_delay_zero").unwrap();
        assert_eq!(
            menu.action.target_value(),
            RegistryValue::RegSz("0".to_string())
        );
        assert_eq!(menu.action.target_value().display(), "REG_SZ(\"0\")");
        assert!(is_tweak_applied(menu, &RegistryValue::RegSz("0".to_string())));
        assert!(!is_tweak_applied(menu, &RegistryValue::RegSz("400".to_string())));
    }
}
