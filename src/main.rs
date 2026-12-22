mod apps;
mod charts;
mod recommended;
mod snapshot;
mod startup;
mod theme;
mod tools;
mod tweaks;

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use iced::widget::{
    button, checkbox, column, container, row, scrollable, text, text_input, Space,
};
use iced::{Alignment, Color, Element, Font, Length, Subscription, Task};
use sysinfo::{
    get_current_pid, CpuRefreshKind, MemoryRefreshKind, ProcessesToUpdate, RefreshKind, System,
};

use apps::{remove_appx_package, scan_installed_bloatware, BloatAppSpec};
use recommended::{install_via_winget, open_url, AppCategory, InstallState, RecommendedApp};
use snapshot::{
    build_dry_run_plan, create_snapshot_from_plan, list_snapshots, rollback_snapshot,
    save_snapshot, DryRunItem, Snapshot,
};
use startup::{list_startup_entries, toggle_startup_entry, StartupEntry};
use tools::{
    clean_temp_cache, flush_dns_cache, list_power_plans, restart_explorer, scan_temp_cache_bytes,
    set_power_plan, PowerPlan,
};
use tweaks::{
    apply_tweak, catalog, is_running_as_admin, is_tweak_applied, optimization_score,
    read_current_state, relaunch_as_admin, Profile, RarityTag, RegistryValue, RiskLevel, Tweak,
    CATEGORIES,
};

const MAX_SPARKLINE_SAMPLES: usize = 36;
const CONTENT_MAX_WIDTH: f32 = 1260.0;

fn main() -> iced::Result {
    // Usa la GPU integrada para scroll suave de 60+ FPS y bajo consumo; tiny-skia queda de fallback.
    std::env::set_var("WGPU_POWER_PREFERENCE", "low");

    iced::application(
        "SafeTune v0.3 — Optimizador Minimalista de Windows",
        update,
        view,
    )
    .theme(|_| theme::app_theme())
    .default_font(Font::with_name("Fira Sans"))
    .subscription(subscription)
    .window_size((1280.0, 800.0))
    .run_with(SafeTune::new)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Profiles,
    Tweaks,
    Tools,
    Recommended,
    Startup,
    Apps,
    Snapshots,
}

#[derive(Debug, Clone)]
enum Message {
    SelectTab(Tab),
    ToggleTweak(String, bool),
    SelectProfile(Profile),
    SearchChanged(String),
    FilterCategory(Option<&'static str>),
    SelectPowerUsers,
    ClearSelection,
    SimulateDryRun,
    ApplySelected,
    RollbackSnapshot(String),
    ToggleStartup(String),
    ScanApps,
    AppsScanned(Vec<BloatAppSpec>),
    RequestRemoveApp(String),
    ConfirmRemoveApp(String),
    CancelRemoveApp,
    AppRemoved(Result<String, String>),
    // Apps Recomendadas (winget)
    RecSearchChanged(String),
    RecFilterCategory(Option<AppCategory>),
    InstallRecommended(String),
    RecommendedInstalled(String, Result<(), String>),
    OpenRecommendedUrl(String),
    // Admin / Elevación
    RelaunchAsAdmin,
    AdminRelaunchResult(Result<(), String>),
    // Herramientas Pro
    RestartExplorer,
    ExplorerRestarted(Result<String, String>),
    ScanTemp,
    TempScanned((u64, usize)),
    CleanTemp,
    TempCleaned((u64, usize, usize)),
    FlushDns,
    DnsFlushed(Result<String, String>),
    RefreshPowerPlans,
    PowerPlansLoaded(Vec<PowerPlan>),
    ActivatePowerPlan(String),
    PowerPlanActivated(Result<String, String>),
    // Telemetría y animación
    RefreshMetrics,
    AnimationTick,
}

struct SafeTune {
    tab: Tab,
    is_admin: bool,
    tweaks: Vec<Tweak>,
    current_states: HashMap<String, RegistryValue>,
    selected_ids: HashSet<String>,
    search_query: String,
    category_filter: Option<&'static str>,
    dry_run: Option<Vec<DryRunItem>>,
    snapshots: Vec<Snapshot>,
    startup_entries: Vec<StartupEntry>,
    bloat_apps: Vec<BloatAppSpec>,
    pending_remove_app: Option<String>,
    scanning_apps: bool,
    // Apps Recomendadas
    recommended_apps: Vec<RecommendedApp>,
    recommended_search: String,
    recommended_category: Option<AppCategory>,
    install_states: HashMap<String, InstallState>,
    // Herramientas Pro
    temp_bytes: Option<u64>,
    temp_files: usize,
    temp_busy: bool,
    last_temp_report: Option<String>,
    power_plans: Vec<PowerPlan>,
    tool_busy: bool,
    // Feedback táctil transitorio en botones
    action_feedback: HashMap<&'static str, (&'static str, Instant)>,
    // Animación del gauge
    display_score: f32,
    target_score: f32,
    // Estado general y telemetría
    status_banner: String,
    sys: System,
    self_ram_mb: f64,
    total_ram_pct: f32,
    cpu_pct: f32,
    cpu_history: VecDeque<f32>,
    ram_history: VecDeque<f32>,
}

impl SafeTune {
    fn new() -> (Self, Task<Message>) {
        let is_admin = is_running_as_admin();
        let tweaks = catalog();
        let mut current_states = HashMap::new();
        for t in &tweaks {
            current_states.insert(t.id.to_string(), read_current_state(t));
        }

        let initial_score = optimization_score(&tweaks, &current_states) as f32;

        // Inicialización ligera con CPU + memoria para métricas reales en vivo
        let mut sys = System::new_with_specifics(
            RefreshKind::new()
                .with_cpu(CpuRefreshKind::everything())
                .with_memory(MemoryRefreshKind::everything()),
        );
        refresh_sysinfo(&mut sys);
        let (self_ram_mb, total_ram_pct, cpu_pct) = read_metrics(&sys);

        let mut cpu_history = VecDeque::with_capacity(MAX_SPARKLINE_SAMPLES);
        let mut ram_history = VecDeque::with_capacity(MAX_SPARKLINE_SAMPLES);
        cpu_history.push_back(cpu_pct);
        ram_history.push_back(total_ram_pct);

        let banner = if is_admin {
            format!(
                "SafeTune v0.3 listo (Administrador). {} tweaks HKCU reversibles disponibles.",
                tweaks.len()
            )
        } else {
            format!(
                "Modo Estándar activo. 36/{} tweaks disponibles sin Admin; Recall y Copilot se omiten automáticamente.",
                tweaks.len()
            )
        };

        let app = Self {
            tab: Tab::Profiles,
            is_admin,
            tweaks,
            current_states,
            selected_ids: HashSet::new(),
            search_query: String::new(),
            category_filter: None,
            dry_run: None,
            snapshots: list_snapshots(),
            startup_entries: list_startup_entries(),
            bloat_apps: apps::curated_bloatware(),
            pending_remove_app: None,
            scanning_apps: false,
            recommended_apps: recommended::catalog(),
            recommended_search: String::new(),
            recommended_category: None,
            install_states: HashMap::new(),
            temp_bytes: None,
            temp_files: 0,
            temp_busy: false,
            last_temp_report: None,
            power_plans: Vec::new(),
            tool_busy: false,
            action_feedback: HashMap::new(),
            display_score: 0.0,
            target_score: initial_score,
            status_banner: banner,
            sys,
            self_ram_mb,
            total_ram_pct,
            cpu_pct,
            cpu_history,
            ram_history,
        };

        (app, Task::none())
    }

    fn reload_states(&mut self) {
        for t in &self.tweaks {
            self.current_states
                .insert(t.id.to_string(), read_current_state(t));
        }
        self.target_score = optimization_score(&self.tweaks, &self.current_states) as f32;
    }

    fn set_feedback(&mut self, key: &'static str, label: &'static str) {
        self.action_feedback.insert(key, (label, Instant::now()));
    }

    fn feedback_label<'a>(&'a self, key: &'static str, default: &'a str) -> &'a str {
        if let Some((label, at)) = self.action_feedback.get(key) {
            if at.elapsed() < Duration::from_secs(2) {
                return label;
            }
        }
        default
    }

    fn applied_count(&self) -> usize {
        self.tweaks
            .iter()
            .filter(|t| {
                self.current_states
                    .get(t.id)
                    .map(|v| is_tweak_applied(t, v))
                    .unwrap_or(false)
            })
            .count()
    }

    fn detected_bloat_count(&self) -> usize {
        self.bloat_apps.iter().filter(|a| a.installed).count()
    }

    fn needs_gauge_animation(&self) -> bool {
        (self.display_score - self.target_score).abs() > 0.25
    }
}

fn refresh_sysinfo(sys: &mut System) {
    sys.refresh_cpu_all();
    sys.refresh_memory();
    if let Ok(pid) = get_current_pid() {
        sys.refresh_processes(ProcessesToUpdate::Some(&[pid]));
    }
}

fn read_metrics(sys: &System) -> (f64, f32, f32) {
    let self_ram_mb = get_current_pid()
        .ok()
        .and_then(|pid| sys.process(pid))
        .map(|p| p.memory() as f64 / (1024.0 * 1024.0))
        .unwrap_or(0.0);

    let total = sys.total_memory().max(1) as f64;
    let used = sys.used_memory() as f64;
    let total_ram_pct = ((used / total) * 100.0) as f32;
    let cpu_pct = sys.global_cpu_usage().clamp(0.0, 100.0);
    (self_ram_mb, total_ram_pct, cpu_pct)
}

fn subscription(state: &SafeTune) -> Subscription<Message> {
    let metrics = iced::time::every(Duration::from_secs(1)).map(|_| Message::RefreshMetrics);
    if state.needs_gauge_animation() {
        let anim = iced::time::every(Duration::from_millis(33)).map(|_| Message::AnimationTick);
        Subscription::batch([metrics, anim])
    } else {
        metrics
    }
}

fn truncate_text(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{}…", collected.trim_end())
    } else {
        collected
    }
}

fn update(state: &mut SafeTune, message: Message) -> Task<Message> {
    match message {
        Message::SelectTab(tab) => {
            state.tab = tab;
            if tab == Tab::Startup {
                state.startup_entries = list_startup_entries();
            } else if tab == Tab::Snapshots {
                state.snapshots = list_snapshots();
            } else if tab == Tab::Tools {
                let scan_temp = Task::perform(
                    async {
                        tokio::task::spawn_blocking(scan_temp_cache_bytes)
                            .await
                            .unwrap_or((0, 0))
                    },
                    Message::TempScanned,
                );
                let load_plans = Task::perform(
                    async {
                        tokio::task::spawn_blocking(list_power_plans)
                            .await
                            .unwrap_or_default()
                    },
                    Message::PowerPlansLoaded,
                );
                return Task::batch([scan_temp, load_plans]);
            }
        }
        Message::ToggleTweak(id, enabled) => {
            if enabled {
                state.selected_ids.insert(id);
            } else {
                state.selected_ids.remove(&id);
            }
            state.dry_run = None;
        }
        Message::SelectProfile(profile) => {
            state.selected_ids.clear();
            let mut admin_in_profile = 0usize;
            for t in &state.tweaks {
                if t.profiles.contains(&profile) {
                    if t.requires_admin {
                        admin_in_profile += 1;
                    }
                    state.selected_ids.insert(t.id.to_string());
                }
            }
            let ids: Vec<String> = state.selected_ids.iter().cloned().collect();
            let plan = build_dry_run_plan(&ids, &state.tweaks);
            let changes = plan.iter().filter(|i| i.will_change).count();
            state.dry_run = Some(plan);
            state.category_filter = None;
            state.search_query.clear();

            if !state.is_admin && admin_in_profile > 0 {
                state.status_banner = format!(
                    "Perfil '{}' cargado: {} tweaks ({} cambios). {} requieren Admin y se omitirán en Modo Estándar.",
                    profile.label(),
                    state.selected_ids.len(),
                    changes,
                    admin_in_profile
                );
            } else {
                state.status_banner = format!(
                    "Perfil '{}' cargado: {} tweaks seleccionados ({} producirían cambios).",
                    profile.label(),
                    state.selected_ids.len(),
                    changes
                );
            }
            state.tab = Tab::Tweaks;
        }
        Message::SearchChanged(q) => {
            state.search_query = q;
        }
        Message::FilterCategory(cat) => {
            state.category_filter = cat;
        }
        Message::SelectPowerUsers => {
            state.selected_ids.clear();
            for t in &state.tweaks {
                if t.rarity == RarityTag::PowerUser {
                    state.selected_ids.insert(t.id.to_string());
                }
            }
            state.dry_run = None;
            state.status_banner = format!(
                "Seleccionados {} tweaks Raros / Pro.",
                state.selected_ids.len()
            );
        }
        Message::ClearSelection => {
            state.selected_ids.clear();
            state.dry_run = None;
            state.status_banner = "Selección limpiada.".to_string();
        }
        Message::SimulateDryRun => {
            if state.selected_ids.is_empty() {
                state.status_banner = "Selecciona al menos un tweak para simular.".to_string();
                state.dry_run = None;
            } else {
                let ids: Vec<String> = state.selected_ids.iter().cloned().collect();
                let plan = build_dry_run_plan(&ids, &state.tweaks);
                let changes = plan.iter().filter(|i| i.will_change).count();
                state.set_feedback("dry_run", "✓ Simulado");
                state.status_banner = format!(
                    "Dry-Run completado: {} de {} tweaks modificarán el registro.",
                    changes,
                    plan.len()
                );
                state.dry_run = Some(plan);
            }
        }
        Message::ApplySelected => {
            if state.selected_ids.is_empty() {
                state.status_banner = "No hay tweaks seleccionados.".to_string();
                return Task::none();
            }

            // En Modo Estándar omitimos automáticamente tweaks requires_admin para evitar os error 5.
            let mut eligible_ids = Vec::new();
            let mut skipped_admin = 0usize;
            for id in &state.selected_ids {
                if let Some(t) = state.tweaks.iter().find(|t| t.id == id) {
                    if t.requires_admin && !state.is_admin {
                        skipped_admin += 1;
                    } else {
                        eligible_ids.push(id.clone());
                    }
                }
            }

            if eligible_ids.is_empty() {
                state.status_banner = format!(
                    "{} tweaks seleccionados requieren Admin. Pulsa 'Reiniciar como Admin' arriba.",
                    skipped_admin
                );
                return Task::none();
            }

            let plan = build_dry_run_plan(&eligible_ids, &state.tweaks);
            let snap = create_snapshot_from_plan(
                &format!(
                    "{} tweaks aplicados",
                    plan.iter().filter(|i| i.will_change).count()
                ),
                &plan,
            );
            if snap.entries.is_empty() {
                state.status_banner = if skipped_admin > 0 {
                    format!(
                        "Los tweaks estándar ya estaban aplicados. ({} omitidos: requieren Admin).",
                        skipped_admin
                    )
                } else {
                    "Todos los tweaks seleccionados ya estaban aplicados.".to_string()
                };
                return Task::none();
            }
            if let Err(e) = save_snapshot(&snap) {
                state.status_banner = format!("Abortado: no se pudo guardar snapshot ({})", e);
                return Task::none();
            }

            let mut applied = 0;
            let mut errors = Vec::new();
            for entry in &snap.entries {
                if let Some(t) = state.tweaks.iter().find(|t| t.id == entry.tweak_id) {
                    match apply_tweak(t) {
                        Ok(()) => applied += 1,
                        Err(err) => errors.push(err),
                    }
                }
            }

            state.reload_states();
            state.snapshots = list_snapshots();
            state.dry_run = None;
            if errors.is_empty() {
                state.set_feedback("apply", "✓ Aplicado");
                let skipped_note = if skipped_admin > 0 {
                    format!(" ({} omitidos: requieren Admin)", skipped_admin)
                } else {
                    String::new()
                };
                state.status_banner = format!(
                    "Snapshot '{}' guardado. {} cambios aplicados.{skipped_note}",
                    snap.id, applied
                );
            } else {
                state.status_banner = format!(
                    "Aplicados {}/{} cambios. Revisa permisos: {}",
                    applied,
                    snap.entries.len(),
                    truncate_text(&errors.join(" | "), 95)
                );
            }
        }
        Message::RollbackSnapshot(snap_id) => {
            if let Some(snap) = state.snapshots.iter().find(|s| s.id == snap_id).cloned() {
                match rollback_snapshot(&snap) {
                    Ok(n) => {
                        state.reload_states();
                        state.dry_run = None;
                        state.set_feedback("rollback", "✓ Listo");
                        state.status_banner = format!(
                            "Snapshot '{}' revertido: {} valores restaurados al estado previo.",
                            snap.id, n
                        );
                    }
                    Err(e) => {
                        state.status_banner = format!("Error al revertir snapshot: {}", e);
                    }
                }
            }
        }
        Message::ToggleStartup(name) => {
            if let Some(entry) = state.startup_entries.iter().find(|e| e.name == name).cloned() {
                match toggle_startup_entry(&entry) {
                    Ok(()) => {
                        let action = if entry.enabled {
                            "desactivada"
                        } else {
                            "reactivada"
                        };
                        state.startup_entries = list_startup_entries();
                        state.status_banner = format!("Entrada de inicio '{}' {}.", name, action);
                    }
                    Err(e) => state.status_banner = format!("Error: {}", e),
                }
            }
        }
        Message::ScanApps => {
            state.scanning_apps = true;
            state.status_banner = "Escaneando paquetes Appx seguros de eliminar...".to_string();
            return Task::perform(
                async {
                    tokio::task::spawn_blocking(scan_installed_bloatware)
                        .await
                        .unwrap_or_default()
                },
                Message::AppsScanned,
            );
        }
        Message::AppsScanned(list) => {
            state.scanning_apps = false;
            let count = list.iter().filter(|a| a.installed).count();
            state.bloat_apps = list;
            state.set_feedback("scan_apps", "✓ Listo");
            state.status_banner = format!(
                "Escaneo completado: {} apps bloatware detectadas.",
                count
            );
        }
        Message::RequestRemoveApp(full_name) => {
            state.pending_remove_app = Some(full_name);
        }
        Message::CancelRemoveApp => {
            state.pending_remove_app = None;
        }
        Message::ConfirmRemoveApp(full_name) => {
            state.pending_remove_app = None;
            state.status_banner = format!("Eliminando {}...", full_name);
            let pkg = full_name.clone();
            return Task::perform(
                async move {
                    tokio::task::spawn_blocking(move || remove_appx_package(&pkg).map(|_| pkg))
                        .await
                        .unwrap_or_else(|e| Err(e.to_string()))
                },
                Message::AppRemoved,
            );
        }
        Message::AppRemoved(res) => match res {
            Ok(pkg) => {
                state.status_banner = format!("Paquete eliminado: {}", pkg);
                return Task::perform(
                    async {
                        tokio::task::spawn_blocking(scan_installed_bloatware)
                            .await
                            .unwrap_or_default()
                    },
                    Message::AppsScanned,
                );
            }
            Err(e) => state.status_banner = format!("No se pudo eliminar: {}", e),
        },
        Message::RecSearchChanged(q) => {
            state.recommended_search = q;
        }
        Message::RecFilterCategory(cat) => {
            state.recommended_category = cat;
        }
        Message::InstallRecommended(winget_id) => {
            state
                .install_states
                .insert(winget_id.clone(), InstallState::Installing);
            state.status_banner = format!("Instalando {} vía winget...", winget_id);
            let id_for_task = winget_id.clone();
            return Task::perform(
                async move {
                    let id_inner = id_for_task.clone();
                    let res = tokio::task::spawn_blocking(move || install_via_winget(&id_inner))
                        .await
                        .unwrap_or_else(|e| Err(e.to_string()));
                    (id_for_task, res)
                },
                |(id, res)| Message::RecommendedInstalled(id, res),
            );
        }
        Message::RecommendedInstalled(winget_id, res) => match res {
            Ok(()) => {
                state
                    .install_states
                    .insert(winget_id.clone(), InstallState::Installed);
                state.status_banner = format!("✓ {} instalada correctamente con winget.", winget_id);
            }
            Err(err) => {
                state
                    .install_states
                    .insert(winget_id.clone(), InstallState::Failed(err.clone()));
                state.status_banner = format!(
                    "Error instalando {}: {}",
                    winget_id,
                    truncate_text(&err, 80)
                );
            }
        },
        Message::OpenRecommendedUrl(url) => {
            if let Err(e) = open_url(&url) {
                state.status_banner = e;
            } else {
                state.status_banner = format!("Abriendo {} en el navegador...", url);
            }
        }
        Message::RelaunchAsAdmin => {
            state.status_banner = "Solicitando permisos de Administrador (UAC)...".to_string();
            return Task::perform(
                async {
                    tokio::task::spawn_blocking(relaunch_as_admin)
                        .await
                        .unwrap_or_else(|e| Err(e.to_string()))
                },
                Message::AdminRelaunchResult,
            );
        }
        Message::AdminRelaunchResult(res) => match res {
            Ok(()) => {
                std::process::exit(0);
            }
            Err(e) => {
                state.status_banner = e;
            }
        },
        Message::RestartExplorer => {
            state.tool_busy = true;
            state.status_banner = "Reiniciando explorer.exe...".to_string();
            return Task::perform(
                async {
                    tokio::task::spawn_blocking(restart_explorer)
                        .await
                        .unwrap_or_else(|e| Err(e.to_string()))
                },
                Message::ExplorerRestarted,
            );
        }
        Message::ExplorerRestarted(res) => {
            state.tool_busy = false;
            match res {
                Ok(msg) => {
                    state.set_feedback("explorer", "✓ Listo");
                    state.status_banner = msg;
                }
                Err(e) => state.status_banner = format!("Error reiniciando Explorer: {}", e),
            }
        }
        Message::ScanTemp => {
            state.temp_busy = true;
            state.status_banner = "Analizando carpeta temporal del usuario (%TEMP%)...".to_string();
            return Task::perform(
                async {
                    tokio::task::spawn_blocking(scan_temp_cache_bytes)
                        .await
                        .unwrap_or((0, 0))
                },
                Message::TempScanned,
            );
        }
        Message::TempScanned((bytes, files)) => {
            state.temp_busy = false;
            state.temp_bytes = Some(bytes);
            state.temp_files = files;
        }
        Message::CleanTemp => {
            state.temp_busy = true;
            state.status_banner = "Limpiando archivos desbloqueados en %TEMP%...".to_string();
            return Task::perform(
                async {
                    tokio::task::spawn_blocking(clean_temp_cache)
                        .await
                        .unwrap_or((0, 0, 0))
                },
                Message::TempCleaned,
            );
        }
        Message::TempCleaned((freed, deleted, skipped)) => {
            state.temp_busy = false;
            let freed_mb = freed as f64 / (1024.0 * 1024.0);
            let report = format!(
                "Liberados {:.1} MB · {} eliminados · {} en uso",
                freed_mb, deleted, skipped
            );
            state.set_feedback("clean_temp", "✓ Listo");
            state.status_banner = format!("Limpieza %TEMP% completada. {}", report);
            state.last_temp_report = Some(report);
            return Task::perform(
                async {
                    tokio::task::spawn_blocking(scan_temp_cache_bytes)
                        .await
                        .unwrap_or((0, 0))
                },
                Message::TempScanned,
            );
        }
        Message::FlushDns => {
            state.tool_busy = true;
            state.status_banner = "Vaciando caché DNS...".to_string();
            return Task::perform(
                async {
                    tokio::task::spawn_blocking(flush_dns_cache)
                        .await
                        .unwrap_or_else(|e| Err(e.to_string()))
                },
                Message::DnsFlushed,
            );
        }
        Message::DnsFlushed(res) => {
            state.tool_busy = false;
            match res {
                Ok(msg) => {
                    state.set_feedback("flush_dns", "✓ Listo");
                    state.status_banner = msg;
                }
                Err(e) => state.status_banner = format!("Error al vaciar DNS: {}", e),
            }
        }
        Message::RefreshPowerPlans => {
            return Task::perform(
                async {
                    tokio::task::spawn_blocking(list_power_plans)
                        .await
                        .unwrap_or_default()
                },
                Message::PowerPlansLoaded,
            );
        }
        Message::PowerPlansLoaded(plans) => {
            state.power_plans = plans;
        }
        Message::ActivatePowerPlan(guid) => {
            state.tool_busy = true;
            state.status_banner = "Cambiando plan de energía...".to_string();
            return Task::perform(
                async move {
                    tokio::task::spawn_blocking(move || set_power_plan(&guid))
                        .await
                        .unwrap_or_else(|e| Err(e.to_string()))
                },
                Message::PowerPlanActivated,
            );
        }
        Message::PowerPlanActivated(res) => {
            state.tool_busy = false;
            state.status_banner = match res {
                Ok(msg) => msg,
                Err(e) => e,
            };
            return Task::perform(
                async {
                    tokio::task::spawn_blocking(list_power_plans)
                        .await
                        .unwrap_or_default()
                },
                Message::PowerPlansLoaded,
            );
        }
        Message::RefreshMetrics => {
            refresh_sysinfo(&mut state.sys);
            let (self_ram, total_pct, cpu) = read_metrics(&state.sys);
            state.self_ram_mb = self_ram;
            state.total_ram_pct = total_pct;
            state.cpu_pct = cpu;
            if state.cpu_history.len() >= MAX_SPARKLINE_SAMPLES {
                state.cpu_history.pop_front();
            }
            state.cpu_history.push_back(cpu);
            if state.ram_history.len() >= MAX_SPARKLINE_SAMPLES {
                state.ram_history.pop_front();
            }
            state.ram_history.push_back(total_pct);
            state
                .action_feedback
                .retain(|_, (_, at)| at.elapsed() < Duration::from_secs(2));
        }
        Message::AnimationTick => {
            let diff = state.target_score - state.display_score;
            if diff.abs() <= 0.25 {
                state.display_score = state.target_score;
            } else {
                state.display_score += diff * 0.18;
            }
        }
    }
    Task::none()
}

fn badge<'a>(label: &'a str, accent: Color) -> Element<'a, Message> {
    container(text(label).size(10).color(accent))
        .padding([3, 7])
        .style(theme::badge_style(accent))
        .into()
}

fn two_col_grid<'a>(items: Vec<Element<'a, Message>>, gap: f32) -> Element<'a, Message> {
    let mut grid = column![].spacing(gap);
    let mut iter = items.into_iter();
    while let Some(left) = iter.next() {
        let right = iter
            .next()
            .unwrap_or_else(|| Space::with_width(Length::Fill).into());
        grid = grid.push(
            row![
                container(left).width(Length::Fill),
                container(right).width(Length::Fill),
            ]
            .spacing(gap),
        );
    }
    grid.into()
}

fn view(state: &SafeTune) -> Element<'_, Message> {
    let applied_count = state.applied_count();
    let total_tweaks = state.tweaks.len();
    let bloat_count = state.detected_bloat_count();

    let nav_item = |label: String, tab: Tab| {
        let active = state.tab == tab;
        let indicator = container(Space::with_width(3))
            .width(Length::Fixed(3.0))
            .height(Length::Fixed(20.0))
            .style(if active {
                theme::active_bar_style(theme::EMERALD_BRIGHT)
            } else {
                theme::active_bar_style(Color::TRANSPARENT)
            });

        let btn = button(text(label).size(13))
            .width(Length::Fill)
            .padding([9, 12])
            .style(theme::btn_nav(active))
            .on_press(Message::SelectTab(tab));

        row![indicator, btn]
            .align_y(Alignment::Center)
            .spacing(6)
    };

    let gauge_panel = container(
        column![
            text("Puntuación de Optimización")
                .size(11)
                .color(theme::TEXT_SECONDARY),
            charts::score_gauge(state.display_score, applied_count, total_tweaks),
        ]
        .align_x(Alignment::Center)
        .spacing(4)
        .padding([10, 8]),
    )
    .width(Length::Fill)
    .style(theme::gauge_card_style);

    let counter_row = |label: &'static str, value: String, accent: Color| {
        row![
            text(label).size(11).color(theme::TEXT_SECONDARY),
            Space::with_width(Length::Fill),
            text(value).size(11).color(accent),
        ]
        .align_y(Alignment::Center)
    };

    let sidebar = container(
        column![
            row![
                container(Space::with_width(3))
                    .width(Length::Fixed(3.0))
                    .height(Length::Fixed(30.0))
                    .style(theme::accent_strip_style(theme::EMERALD_BRIGHT)),
                column![
                    text("SafeTune").size(21).color(theme::TEXT_PRIMARY),
                    text("v0.3 · Minimal")
                        .size(11)
                        .color(theme::EMERALD_SOFT),
                ]
                .spacing(1),
            ]
            .align_y(Alignment::Center)
            .spacing(10),
            Space::with_height(8),
            gauge_panel,
            Space::with_height(8),
            nav_item("Perfiles".to_string(), Tab::Profiles),
            nav_item(format!("Tweaks Pro ({})", total_tweaks), Tab::Tweaks),
            nav_item("Herramientas Pro".to_string(), Tab::Tools),
            nav_item("Apps Recomendadas".to_string(), Tab::Recommended),
            nav_item("Inicio de Windows".to_string(), Tab::Startup),
            nav_item("Apps Bloatware".to_string(), Tab::Apps),
            nav_item("Snapshots / Revertir".to_string(), Tab::Snapshots),
            Space::with_height(Length::Fill),
            container(
                column![
                    counter_row(
                        "Tweaks activos",
                        format!("{}/{}", applied_count, total_tweaks),
                        theme::EMERALD_BRIGHT,
                    ),
                    counter_row(
                        "Snapshots",
                        state.snapshots.len().to_string(),
                        theme::TEXT_PRIMARY,
                    ),
                    counter_row(
                        "Bloat detectado",
                        bloat_count.to_string(),
                        if bloat_count > 0 {
                            theme::TEXT_PRIMARY
                        } else {
                            theme::TEXT_MUTED
                        },
                    ),
                ]
                .spacing(5)
                .padding(10),
            )
            .width(Length::Fill)
            .style(theme::card_style),
            text("100% HKCU Reversible · MIT")
                .size(10)
                .color(theme::TEXT_MUTED),
        ]
        .spacing(5)
        .padding(14),
    )
    .width(236)
    .height(Length::Fill)
    .style(theme::sidebar_style);

    let cpu_samples: Vec<f32> = state.cpu_history.iter().copied().collect();
    let ram_samples: Vec<f32> = state.ram_history.iter().copied().collect();

    let cpu_chip = container(
        row![
            column![
                text("CPU").size(10).color(theme::TEXT_MUTED),
                text(format!("{:.0}%", state.cpu_pct))
                    .size(14)
                    .color(theme::EMERALD_BRIGHT),
            ]
            .width(Length::Fixed(34.0))
            .spacing(1),
            charts::sparkline(&cpu_samples, theme::EMERALD_BRIGHT, 78.0, 28.0),
        ]
        .align_y(Alignment::Center)
        .spacing(8)
        .padding([6, 10]),
    )
    .width(Length::Shrink)
    .style(theme::metric_chip_style(theme::EMERALD_BRIGHT));

    let ram_chip = container(
        row![
            column![
                text("RAM").size(10).color(theme::TEXT_MUTED),
                text(format!("{:.0}%", state.total_ram_pct))
                    .size(14)
                    .color(theme::TEXT_PRIMARY),
            ]
            .width(Length::Fixed(34.0))
            .spacing(1),
            charts::sparkline(&ram_samples, theme::TEXT_PRIMARY, 78.0, 28.0),
        ]
        .align_y(Alignment::Center)
        .spacing(8)
        .padding([6, 10]),
    )
    .width(Length::Shrink)
    .style(theme::metric_chip_style(theme::TEXT_SECONDARY));

    let self_chip = container(
        column![
            text("App").size(10).color(theme::TEXT_MUTED),
            text(format!("{:.1} MB", state.self_ram_mb))
                .size(13)
                .color(theme::TEXT_SECONDARY),
        ]
        .align_x(Alignment::Center)
        .spacing(1)
        .padding([6, 10]),
    )
    .width(Length::Shrink)
    .style(theme::metric_chip_style(theme::BORDER_BRIGHT));

    let admin_controls: Element<'_, Message> = if state.is_admin {
        badge("ADMIN ACTIVO", theme::EMERALD_BRIGHT)
    } else {
        row![
            badge("MODO ESTÁNDAR", theme::TEXT_SECONDARY),
            button(text("Reiniciar como Admin").size(11))
                .style(theme::btn_accent(theme::EMERALD))
                .padding([5, 10])
                .width(Length::Shrink)
                .on_press(Message::RelaunchAsAdmin),
        ]
        .align_y(Alignment::Center)
        .spacing(6)
        .into()
    };

    let banner_display = truncate_text(&state.status_banner, 130);

    let header = container(
        row![
            column![
                row![
                    text("Estado").size(10).color(theme::TEXT_MUTED),
                    Space::with_width(8),
                    admin_controls,
                ]
                .align_y(Alignment::Center),
                text(banner_display)
                    .size(12)
                    .color(theme::TEXT_PRIMARY),
            ]
            .spacing(4)
            .width(Length::Fill),
            cpu_chip,
            ram_chip,
            self_chip,
        ]
        .align_y(Alignment::Center)
        .spacing(10)
        .padding([10, 14]),
    )
    .width(Length::Fill)
    .style(theme::header_style);

    let body: Element<'_, Message> = match state.tab {
        Tab::Profiles => view_profiles(state),
        Tab::Tweaks => view_tweaks(state),
        Tab::Tools => view_tools(state),
        Tab::Recommended => view_recommended(state),
        Tab::Startup => view_startup(state),
        Tab::Apps => view_apps(state),
        Tab::Snapshots => view_snapshots(state),
    };

    let main_inner = column![header, container(body).height(Length::Fill).width(Length::Fill)]
        .spacing(14)
        .padding(16)
        .width(Length::Fill)
        .max_width(CONTENT_MAX_WIDTH)
        .height(Length::Fill);

    let main_centered = container(main_inner)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center);

    let content = row![sidebar, main_centered]
        .width(Length::Fill)
        .height(Length::Fill);

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::app_background)
        .into()
}

fn view_profiles(state: &SafeTune) -> Element<'_, Message> {
    let mut cards: Vec<Element<'_, Message>> = Vec::new();

    for profile in Profile::all() {
        let matching: Vec<&Tweak> = state
            .tweaks
            .iter()
            .filter(|t| t.profiles.contains(profile))
            .collect();
        let count = matching.len();
        let admin_count = matching.iter().filter(|t| t.requires_admin).count();
        let already = matching
            .iter()
            .filter(|t| {
                state
                    .current_states
                    .get(t.id)
                    .map(|v| is_tweak_applied(t, v))
                    .unwrap_or(false)
            })
            .count();

        let is_primary = *profile == Profile::UltraCleanAll;
        let accent = if is_primary {
            theme::EMERALD_BRIGHT
        } else {
            theme::EMERALD
        };

        let meta_text = if admin_count > 0 && !state.is_admin {
            format!(
                "{} tweaks · {}/{} activos · {} requieren Admin",
                count, already, count, admin_count
            )
        } else {
            format!("{} tweaks incluidos · {}/{} activos", count, already, count)
        };

        let card = container(
            column![
                row![
                    container(Space::with_width(3))
                        .width(Length::Fixed(3.0))
                        .height(Length::Fixed(20.0))
                        .style(theme::accent_strip_style(accent)),
                    text(profile.label()).size(16).color(theme::TEXT_PRIMARY),
                    Space::with_width(Length::Fill),
                    badge(profile.short_tag(), accent),
                ]
                .align_y(Alignment::Center)
                .spacing(8),
                text(profile.description())
                    .size(12)
                    .color(theme::TEXT_SECONDARY),
                Space::with_height(2),
                row![
                    text(meta_text).size(11).color(theme::TEXT_MUTED),
                    Space::with_width(Length::Fill),
                    button(text("Cargar y simular").size(12))
                        .style(if is_primary {
                            theme::btn_primary
                        } else {
                            theme::btn_secondary
                        })
                        .padding([7, 14])
                        .width(Length::Shrink)
                        .on_press(Message::SelectProfile(*profile)),
                ]
                .align_y(Alignment::Center)
                .spacing(8),
            ]
            .spacing(8)
            .padding(14),
        )
        .width(Length::Fill)
        .style(theme::card_maybe_highlight_style(
            is_primary.then_some(theme::EMERALD),
        ));

        cards.push(card.into());
    }

    let layout = column![
        row![
            column![
                text("Perfiles Curados").size(20).color(theme::TEXT_PRIMARY),
                text("Cada perfil selecciona únicamente tweaks HKCU verificables y genera un snapshot JSON reversible.")
                    .size(12)
                    .color(theme::TEXT_SECONDARY),
            ]
            .spacing(2)
            .width(Length::Fill),
            badge("5 PERFILES", theme::EMERALD_SOFT),
        ]
        .align_y(Alignment::Center),
        Space::with_height(4),
        two_col_grid(cards, 12.0),
    ]
    .spacing(10);

    scrollable(layout)
        .height(Length::Fill)
        .style(theme::scrollable_style)
        .into()
}

fn view_tweaks(state: &SafeTune) -> Element<'_, Message> {
    let selected_count = state.selected_ids.len();
    let dry_run_label = state.feedback_label("dry_run", "Simular (Dry-Run)");
    let apply_label = state.feedback_label("apply", "Aplicar con Snapshot");

    let header_bar = row![
        column![
            text(format!("Tweaks Pro ({})", state.tweaks.len()))
                .size(20)
                .color(theme::TEXT_PRIMARY),
            text(format!(
                "{} seleccionados · 100% HKCU reversibles con snapshot",
                selected_count
            ))
            .size(12)
            .color(theme::TEXT_SECONDARY),
        ]
        .spacing(2)
        .width(Length::Fill),
        button(text("Raros / Pro").size(12))
            .style(theme::btn_secondary)
            .padding([7, 12])
            .width(Length::Shrink)
            .on_press(Message::SelectPowerUsers),
        button(text("Limpiar").size(12))
            .style(theme::btn_secondary)
            .padding([7, 12])
            .width(Length::Shrink)
            .on_press(Message::ClearSelection),
        button(text(dry_run_label).size(12))
            .style(theme::btn_accent(theme::EMERALD))
            .padding([7, 13])
            .width(Length::Shrink)
            .on_press(Message::SimulateDryRun),
        button(text(apply_label).size(12))
            .style(theme::btn_primary)
            .padding([7, 14])
            .width(Length::Shrink)
            .on_press(Message::ApplySelected),
    ]
    .align_y(Alignment::Center)
    .spacing(8);

    let search = text_input(
        "Buscar por nombre, descripción, clave de registro o impacto...",
        &state.search_query,
    )
    .on_input(Message::SearchChanged)
    .padding([8, 12])
    .size(13)
    .style(theme::text_input_style);

    let mut pills = row![button(text("Todos").size(11))
        .padding([5, 11])
        .width(Length::Shrink)
        .style(theme::btn_filter_pill(
            state.category_filter.is_none(),
            theme::EMERALD,
        ))
        .on_press(Message::FilterCategory(None))]
    .spacing(6);

    for cat in CATEGORIES {
        let active = state.category_filter == Some(*cat);
        pills = pills.push(
            button(text(*cat).size(11))
                .padding([5, 11])
                .width(Length::Shrink)
                .style(theme::btn_filter_pill(active, theme::EMERALD))
                .on_press(Message::FilterCategory(Some(*cat))),
        );
    }

    let query = state.search_query.trim().to_lowercase();
    let filtered: Vec<&Tweak> = state
        .tweaks
        .iter()
        .filter(|t| {
            if let Some(cat) = state.category_filter {
                if t.category != cat {
                    return false;
                }
            }
            if query.is_empty() {
                return true;
            }
            t.name.to_lowercase().contains(&query)
                || t.description.to_lowercase().contains(&query)
                || t.category.to_lowercase().contains(&query)
                || t.impact.to_lowercase().contains(&query)
                || t.rarity.label().to_lowercase().contains(&query)
                || t.action.subkey().to_lowercase().contains(&query)
                || t.action.value_name().to_lowercase().contains(&query)
        })
        .collect();

    let mut list = column![].spacing(10);

    if let Some(plan) = &state.dry_run {
        let changes_count = plan.iter().filter(|i| i.will_change).count();
        let mut dry_col = column![
            row![
                text("Vista previa de simulación (Dry-Run Diff)")
                    .size(14)
                    .color(theme::EMERALD_SOFT),
                Space::with_width(Length::Fill),
                badge("PENDIENTES", theme::EMERALD),
                text(format!("{}/{}", changes_count, plan.len()))
                    .size(12)
                    .color(theme::TEXT_PRIMARY),
            ]
            .align_y(Alignment::Center)
            .spacing(8),
            Space::with_height(4),
        ]
        .spacing(4);

        for item in plan {
            let (tag, tag_color) = if item.will_change {
                ("CAMBIA", theme::EMERALD_BRIGHT)
            } else {
                ("IGUAL", theme::TEXT_MUTED)
            };
            dry_col = dry_col.push(
                row![
                    badge(tag, tag_color),
                    text(&item.tweak_name)
                        .size(12)
                        .color(if item.will_change {
                            theme::TEXT_PRIMARY
                        } else {
                            theme::TEXT_MUTED
                        })
                        .width(Length::Fill),
                    text(format!(
                        "{} → {}",
                        item.current.display(),
                        item.target.display()
                    ))
                    .size(11)
                    .color(if item.will_change {
                        theme::EMERALD_SOFT
                    } else {
                        theme::TEXT_MUTED
                    }),
                ]
                .align_y(Alignment::Center)
                .spacing(8),
            );
        }

        list = list.push(
            container(dry_col.padding(12))
                .width(Length::Fill)
                .style(theme::dry_run_panel_style),
        );
    }

    if filtered.is_empty() {
        list = list.push(
            container(
                text("No se encontraron tweaks que coincidan con tu filtro.")
                    .size(13)
                    .color(theme::TEXT_SECONDARY),
            )
            .padding(20)
            .width(Length::Fill)
            .style(theme::card_style),
        );
    } else {
        let mut cards: Vec<Element<'_, Message>> = Vec::with_capacity(filtered.len());
        for t in filtered {
            let checked = state.selected_ids.contains(t.id);
            let current = state
                .current_states
                .get(t.id)
                .cloned()
                .unwrap_or(RegistryValue::Absent);
            let applied = is_tweak_applied(t, &current);

            let risk_color = match t.risk {
                RiskLevel::Safe => theme::TEXT_MUTED,
                RiskLevel::AffectsXbox => theme::TEXT_SECONDARY,
                RiskLevel::Advanced => theme::DANGER,
            };

            let id_owned = t.id.to_string();

            let mut badges_row = row![badge(
                if applied { "APLICADO" } else { "SIN APLICAR" },
                if applied {
                    theme::EMERALD_BRIGHT
                } else {
                    theme::TEXT_MUTED
                },
            )]
            .spacing(5);

            if t.requires_admin {
                badges_row = badges_row.push(badge("ADMIN", theme::DANGER));
            }
            if t.rarity == RarityTag::PowerUser {
                badges_row = badges_row.push(badge("PRO", theme::EMERALD_SOFT));
            }
            if t.risk != RiskLevel::Safe {
                badges_row = badges_row.push(badge(t.risk.label(), risk_color));
            }

            let val_name = if t.action.value_name().is_empty() {
                "(Default)"
            } else {
                t.action.value_name()
            };

            let reg_summary = truncate_text(
                &format!(
                    "{}\\{} [{}]",
                    t.hive,
                    t.action.subkey(),
                    val_name
                ),
                62,
            );

            let card = container(
                column![
                    row![
                        checkbox(t.name, checked)
                            .on_toggle(move |v| Message::ToggleTweak(id_owned.clone(), v))
                            .size(16)
                            .style(theme::checkbox_style),
                    ]
                    .align_y(Alignment::Center),
                    badges_row,
                    text(t.description).size(12).color(theme::TEXT_SECONDARY),
                    text(format!(
                        "{}  ·  {} → {}",
                        reg_summary,
                        current.display(),
                        t.action.target_value().display()
                    ))
                    .size(10)
                    .color(theme::TEXT_MUTED),
                ]
                .spacing(6)
                .padding(12),
            )
            .width(Length::Fill)
            .style(theme::card_maybe_highlight_style(
                applied.then_some(theme::EMERALD),
            ));

            cards.push(card.into());
        }

        list = list.push(two_col_grid(cards, 10.0));
    }

    column![
        header_bar,
        search,
        pills,
        scrollable(list)
            .height(Length::Fill)
            .style(theme::scrollable_style),
    ]
    .spacing(10)
    .height(Length::Fill)
    .into()
}

fn view_tools(state: &SafeTune) -> Element<'_, Message> {
    let temp_info = match state.temp_bytes {
        Some(bytes) => format!(
            "%TEMP% actual: {:.1} MB ({} archivos)",
            bytes as f64 / (1024.0 * 1024.0),
            state.temp_files
        ),
        None => "Pulsa 'Escanear' para calcular el tamaño de %TEMP%.".to_string(),
    };

    let explorer_label = if state.tool_busy {
        "Ejecutando..."
    } else {
        state.feedback_label("explorer", "Reiniciar Explorer")
    };

    let explorer_card = container(
        column![
            row![
                container(Space::with_width(3))
                    .width(Length::Fixed(3.0))
                    .height(Length::Fixed(18.0))
                    .style(theme::accent_strip_style(theme::EMERALD)),
                text("Reiniciar Explorador de Windows")
                    .size(15)
                    .color(theme::TEXT_PRIMARY),
            ]
            .align_y(Alignment::Center)
            .spacing(8),
            text("Relanza limpiamente explorer.exe para aplicar cambios de barra de tareas y menú contextual sin reiniciar el PC.")
                .size(12)
                .color(theme::TEXT_SECONDARY),
            Space::with_height(2),
            button(text(explorer_label).size(12))
                .style(theme::btn_secondary)
                .padding([7, 14])
                .width(Length::Shrink)
                .on_press_maybe((!state.tool_busy).then_some(Message::RestartExplorer)),
        ]
        .spacing(8)
        .padding(14),
    )
    .width(Length::Fill)
    .style(theme::card_style);

    let clean_label = if state.temp_busy {
        "Limpiando..."
    } else {
        state.feedback_label("clean_temp", "Limpiar %TEMP%")
    };

    let mut temp_col = column![
        row![
            container(Space::with_width(3))
                .width(Length::Fixed(3.0))
                .height(Length::Fixed(18.0))
                .style(theme::accent_strip_style(theme::EMERALD_BRIGHT)),
            text("Limpiador rápido de %TEMP%")
                .size(15)
                .color(theme::TEXT_PRIMARY),
        ]
        .align_y(Alignment::Center)
        .spacing(8),
        text("Borra únicamente archivos desbloqueados dentro de tu carpeta temporal de usuario.")
            .size(12)
            .color(theme::TEXT_SECONDARY),
        text(temp_info).size(12).color(theme::EMERALD_SOFT),
    ]
    .spacing(6);

    if let Some(report) = &state.last_temp_report {
        temp_col = temp_col.push(text(report).size(11).color(theme::TEXT_SECONDARY));
    }

    temp_col = temp_col.push(
        row![
            button(text("Escanear").size(12))
                .style(theme::btn_secondary)
                .padding([7, 13])
                .width(Length::Shrink)
                .on_press_maybe((!state.temp_busy).then_some(Message::ScanTemp)),
            button(text(clean_label).size(12))
                .style(theme::btn_primary)
                .padding([7, 14])
                .width(Length::Shrink)
                .on_press_maybe((!state.temp_busy).then_some(Message::CleanTemp)),
        ]
        .spacing(8),
    );

    let temp_card = container(temp_col.padding(14))
        .width(Length::Fill)
        .style(theme::card_style);

    let dns_label = state.feedback_label("flush_dns", "Flush DNS");
    let dns_card = container(
        column![
            row![
                container(Space::with_width(3))
                    .width(Length::Fixed(3.0))
                    .height(Length::Fixed(18.0))
                    .style(theme::accent_strip_style(theme::TEXT_SECONDARY)),
                text("Vaciar caché DNS").size(15).color(theme::TEXT_PRIMARY),
            ]
            .align_y(Alignment::Center)
            .spacing(8),
            text("Ejecuta ipconfig /flushdns para refrescar rutas DNS obsoletas o resolver errores de red.")
                .size(12)
                .color(theme::TEXT_SECONDARY),
            Space::with_height(2),
            button(text(dns_label).size(12))
                .style(theme::btn_secondary)
                .padding([7, 14])
                .width(Length::Shrink)
                .on_press_maybe((!state.tool_busy).then_some(Message::FlushDns)),
        ]
        .spacing(8)
        .padding(14),
    )
    .width(Length::Fill)
    .style(theme::card_style);

    let mut plans_col = column![
        row![
            text("Planes de Energía")
                .size(15)
                .color(theme::TEXT_PRIMARY),
            Space::with_width(Length::Fill),
            button(text("Actualizar").size(11))
                .style(theme::btn_secondary)
                .padding([5, 11])
                .width(Length::Shrink)
                .on_press(Message::RefreshPowerPlans),
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(8);

    if state.power_plans.is_empty() {
        plans_col = plans_col.push(
            text("Cargando planes de energía (powercfg)...")
                .size(12)
                .color(theme::TEXT_MUTED),
        );
    } else {
        for plan in &state.power_plans {
            let guid = plan.guid.clone();
            let trailing: Element<'_, Message> = if plan.active {
                badge("ACTIVO", theme::EMERALD_BRIGHT)
            } else {
                button(text("Activar").size(11))
                    .style(theme::btn_accent(theme::EMERALD))
                    .padding([5, 12])
                    .width(Length::Shrink)
                    .on_press_maybe(
                        (!state.tool_busy).then_some(Message::ActivatePowerPlan(guid)),
                    )
                    .into()
            };

            plans_col = plans_col.push(
                container(
                    row![
                        text(&plan.name)
                            .size(13)
                            .color(theme::TEXT_PRIMARY)
                            .width(Length::Fill),
                        trailing,
                    ]
                    .align_y(Alignment::Center)
                    .spacing(8)
                    .padding([8, 10]),
                )
                .width(Length::Fill)
                .style(theme::card_maybe_highlight_style(
                    plan.active.then_some(theme::EMERALD),
                )),
            );
        }
    }

    let power_card = container(plans_col.padding(14))
        .width(Length::Fill)
        .style(theme::card_style);

    let grid = two_col_grid(
        vec![
            explorer_card.into(),
            temp_card.into(),
            dns_card.into(),
            power_card.into(),
        ],
        12.0,
    );

    let col = column![
        text("Herramientas Pro").size(20).color(theme::TEXT_PRIMARY),
        text("Utilidades rápidas y seguras para aplicar cambios al instante y mantener Windows limpio.")
            .size(12)
            .color(theme::TEXT_SECONDARY),
        Space::with_height(4),
        grid,
    ]
    .spacing(10);

    scrollable(col)
        .height(Length::Fill)
        .style(theme::scrollable_style)
        .into()
}

fn view_recommended(state: &SafeTune) -> Element<'_, Message> {
    let header = row![
        column![
            text("Apps Recomendadas (winget)")
                .size(20)
                .color(theme::TEXT_PRIMARY),
            text("Catálogo curado de 12 utilidades ligeras y open-source instalables con un clic.")
                .size(12)
                .color(theme::TEXT_SECONDARY),
        ]
        .spacing(2)
        .width(Length::Fill),
        badge("12 APPS", theme::EMERALD_SOFT),
    ]
    .align_y(Alignment::Center);

    let search = text_input(
        "Buscar utilidad por nombre, ID de winget o descripción...",
        &state.recommended_search,
    )
    .on_input(Message::RecSearchChanged)
    .padding([8, 12])
    .size(13)
    .style(theme::text_input_style);

    let mut pills = row![button(text("Todas").size(11))
        .padding([5, 11])
        .width(Length::Shrink)
        .style(theme::btn_filter_pill(
            state.recommended_category.is_none(),
            theme::EMERALD,
        ))
        .on_press(Message::RecFilterCategory(None))]
    .spacing(6);

    for cat in AppCategory::all() {
        let active = state.recommended_category == Some(*cat);
        pills = pills.push(
            button(text(cat.label()).size(11))
                .padding([5, 11])
                .width(Length::Shrink)
                .style(theme::btn_filter_pill(active, theme::EMERALD))
                .on_press(Message::RecFilterCategory(Some(*cat))),
        );
    }

    let query = state.recommended_search.trim().to_lowercase();
    let filtered: Vec<&RecommendedApp> = state
        .recommended_apps
        .iter()
        .filter(|app| {
            if let Some(cat) = state.recommended_category {
                if app.category != cat {
                    return false;
                }
            }
            if query.is_empty() {
                return true;
            }
            app.name.to_lowercase().contains(&query)
                || app.winget_id.to_lowercase().contains(&query)
                || app.description.to_lowercase().contains(&query)
                || app.category.label().to_lowercase().contains(&query)
        })
        .collect();

    let content: Element<'_, Message> = if filtered.is_empty() {
        container(
            text("No se encontraron utilidades que coincidan con tu búsqueda.")
                .size(13)
                .color(theme::TEXT_SECONDARY),
        )
        .padding(20)
        .width(Length::Fill)
        .style(theme::card_style)
        .into()
    } else {
        let mut cards: Vec<Element<'_, Message>> = Vec::with_capacity(filtered.len());
        for app in filtered {
            let install_state = state
                .install_states
                .get(app.winget_id)
                .cloned()
                .unwrap_or(InstallState::Idle);
            let id_owned = app.winget_id.to_string();
            let url_owned = app.url.to_string();

            let (install_btn, status_note): (Element<'_, Message>, Option<Element<'_, Message>>) =
                match install_state {
                    InstallState::Idle => (
                        button(text("Instalar (winget)").size(12))
                            .style(theme::btn_primary)
                            .padding([6, 12])
                            .width(Length::Shrink)
                            .on_press(Message::InstallRecommended(id_owned))
                            .into(),
                        None,
                    ),
                    InstallState::Installing => (
                        button(text("Instalando...").size(12))
                            .style(theme::btn_secondary)
                            .padding([6, 12])
                            .width(Length::Shrink)
                            .into(),
                        None,
                    ),
                    InstallState::Installed => (
                        button(text("✓ Instalada").size(12))
                            .style(theme::btn_accent(theme::EMERALD_BRIGHT))
                            .padding([6, 12])
                            .width(Length::Shrink)
                            .into(),
                        None,
                    ),
                    InstallState::Failed(err) => (
                        button(text("Reintentar").size(12))
                            .style(theme::btn_danger)
                            .padding([6, 12])
                            .width(Length::Shrink)
                            .on_press(Message::InstallRecommended(id_owned))
                            .into(),
                        Some(
                            text(truncate_text(&err, 72))
                                .size(10)
                                .color(theme::DANGER)
                                .into(),
                        ),
                    ),
                };

            let mut card_col = column![
                row![
                    text(app.name).size(15).color(theme::TEXT_PRIMARY),
                    Space::with_width(Length::Fill),
                    badge(app.category.label(), theme::TEXT_SECONDARY),
                ]
                .align_y(Alignment::Center)
                .spacing(8),
                text(app.winget_id).size(10).color(theme::EMERALD_SOFT),
                text(app.description).size(12).color(theme::TEXT_SECONDARY),
            ]
            .spacing(5);

            if let Some(note) = status_note {
                card_col = card_col.push(note);
            }

            card_col = card_col.push(
                row![
                    install_btn,
                    button(text("Web").size(12))
                        .style(theme::btn_secondary)
                        .padding([6, 12])
                        .width(Length::Shrink)
                        .on_press(Message::OpenRecommendedUrl(url_owned)),
                ]
                .spacing(8),
            );

            cards.push(
                container(card_col.padding(14))
                    .width(Length::Fill)
                    .style(theme::card_style)
                    .into(),
            );
        }

        two_col_grid(cards, 12.0)
    };

    column![
        header,
        search,
        pills,
        scrollable(content)
            .height(Length::Fill)
            .style(theme::scrollable_style),
    ]
    .spacing(10)
    .height(Length::Fill)
    .into()
}

fn view_startup(state: &SafeTune) -> Element<'_, Message> {
    let mut col = column![
        text("Programas de Inicio (HKCU\\...\\Run)")
            .size(20)
            .color(theme::TEXT_PRIMARY),
        text("Desactivar mueve la entrada de forma reversible a HKCU\\Software\\SafeTune\\DisabledRun.")
            .size(12)
            .color(theme::TEXT_SECONDARY),
        Space::with_height(4),
    ]
    .spacing(8);

    if state.startup_entries.is_empty() {
        col = col.push(
            container(
                text("No se encontraron entradas de inicio en HKCU.")
                    .size(13)
                    .color(theme::TEXT_SECONDARY),
            )
            .padding(16)
            .width(Length::Fill)
            .style(theme::card_style),
        );
    } else {
        for entry in &state.startup_entries {
            let name = entry.name.clone();
            let card = container(
                row![
                    column![
                        text(&entry.name).size(14).color(theme::TEXT_PRIMARY),
                        text(truncate_text(&entry.command, 95))
                            .size(11)
                            .color(theme::TEXT_MUTED),
                    ]
                    .spacing(3)
                    .width(Length::Fill),
                    badge(
                        if entry.enabled { "ACTIVO" } else { "DESACTIVADO" },
                        if entry.enabled {
                            theme::EMERALD_BRIGHT
                        } else {
                            theme::TEXT_MUTED
                        },
                    ),
                    button(
                        text(if entry.enabled {
                            "Desactivar"
                        } else {
                            "Reactivar"
                        })
                        .size(12),
                    )
                    .style(if entry.enabled {
                        theme::btn_danger
                    } else {
                        theme::btn_primary
                    })
                    .padding([6, 14])
                    .width(Length::Shrink)
                    .on_press(Message::ToggleStartup(name)),
                ]
                .align_y(Alignment::Center)
                .spacing(12)
                .padding(12),
            )
            .width(Length::Fill)
            .style(theme::card_style);
            col = col.push(card);
        }
    }

    scrollable(col)
        .height(Length::Fill)
        .style(theme::scrollable_style)
        .into()
}

fn view_apps(state: &SafeTune) -> Element<'_, Message> {
    let scan_label = if state.scanning_apps {
        "Escaneando..."
    } else {
        state.feedback_label("scan_apps", "Escanear apps")
    };

    let header = row![
        column![
            text("Apps Bloatware (Lista Blanca Segura)")
                .size(20)
                .color(theme::TEXT_PRIMARY),
            text("Solo se listan paquetes Appx no esenciales. La eliminación requiere confirmación explícita.")
                .size(12)
                .color(theme::TEXT_SECONDARY),
        ]
        .spacing(2)
        .width(Length::Fill),
        button(text(scan_label).size(12))
            .style(theme::btn_primary)
            .padding([8, 14])
            .width(Length::Shrink)
            .on_press_maybe((!state.scanning_apps).then_some(Message::ScanApps)),
    ]
    .align_y(Alignment::Center);

    let mut cards: Vec<Element<'_, Message>> = Vec::new();
    for app in &state.bloat_apps {
        let trailing: Element<'_, Message> = if let Some(full) = &app.package_full_name {
            if state.pending_remove_app.as_deref() == Some(full.as_str()) {
                row![
                    button(text("Confirmar").size(12))
                        .style(theme::btn_danger)
                        .padding([6, 12])
                        .width(Length::Shrink)
                        .on_press(Message::ConfirmRemoveApp(full.clone())),
                    button(text("Cancelar").size(12))
                        .style(theme::btn_secondary)
                        .padding([6, 12])
                        .width(Length::Shrink)
                        .on_press(Message::CancelRemoveApp),
                ]
                .spacing(6)
                .into()
            } else {
                button(text("Eliminar").size(12))
                    .style(theme::btn_danger)
                    .padding([6, 14])
                    .width(Length::Shrink)
                    .on_press(Message::RequestRemoveApp(full.clone()))
                    .into()
            }
        } else {
            badge("NO INSTALADA", theme::TEXT_MUTED)
        };

        let card = container(
            row![
                column![
                    text(app.display_name).size(14).color(theme::TEXT_PRIMARY),
                    text(app.description).size(12).color(theme::TEXT_SECONDARY),
                ]
                .spacing(2)
                .width(Length::Fill),
                trailing,
            ]
            .align_y(Alignment::Center)
            .spacing(12)
            .padding(12),
        )
        .width(Length::Fill)
        .style(theme::card_style);

        cards.push(card.into());
    }

    let col = column![header, Space::with_height(4), two_col_grid(cards, 10.0)].spacing(8);

    scrollable(col)
        .height(Length::Fill)
        .style(theme::scrollable_style)
        .into()
}

fn view_snapshots(state: &SafeTune) -> Element<'_, Message> {
    let mut col = column![
        text("Snapshots Transaccionales")
            .size(20)
            .color(theme::TEXT_PRIMARY),
        text(format!(
            "Guardados localmente en: {}",
            snapshot::snapshots_dir().display()
        ))
        .size(12)
        .color(theme::TEXT_SECONDARY),
        Space::with_height(4),
    ]
    .spacing(8);

    if state.snapshots.is_empty() {
        col = col.push(
            container(
                text("Todavía no hay snapshots guardados. Aplica un perfil o tweaks para crear uno.")
                    .size(13)
                    .color(theme::TEXT_SECONDARY),
            )
            .padding(16)
            .width(Length::Fill)
            .style(theme::card_style),
        );
    } else {
        for snap in &state.snapshots {
            let id = snap.id.clone();
            let card = container(
                row![
                    container(Space::with_width(3))
                        .width(Length::Fixed(3.0))
                        .height(Length::Fixed(34.0))
                        .style(theme::accent_strip_style(theme::EMERALD)),
                    column![
                        text(&snap.id).size(14).color(theme::EMERALD_SOFT),
                        text(format!(
                            "{}  —  {} ({} cambios)",
                            snap.created_at,
                            snap.label,
                            snap.entries.len()
                        ))
                        .size(12)
                        .color(theme::TEXT_SECONDARY),
                    ]
                    .spacing(3)
                    .width(Length::Fill),
                    button(text("Revertir Snapshot").size(12))
                        .style(theme::btn_primary)
                        .padding([7, 14])
                        .width(Length::Shrink)
                        .on_press(Message::RollbackSnapshot(id)),
                ]
                .align_y(Alignment::Center)
                .spacing(12)
                .padding(12),
            )
            .width(Length::Fill)
            .style(theme::card_style);

            col = col.push(card);
        }
    }

    scrollable(col)
        .height(Length::Fill)
        .style(theme::scrollable_style)
        .into()
}
