mod apps;
mod charts;
mod snapshot;
mod startup;
mod theme;
mod tools;
mod tweaks;

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Duration;

use iced::widget::{
    button, checkbox, column, container, row, scrollable, text, text_input, Space,
};
use iced::{Alignment, Color, Element, Font, Length, Subscription, Task};
use sysinfo::{get_current_pid, ProcessesToUpdate, System};

use apps::{remove_appx_package, scan_installed_bloatware, BloatAppSpec};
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
    apply_tweak, catalog, is_tweak_applied, optimization_score, read_current_state, Profile,
    RarityTag, RegistryValue, RiskLevel, Tweak, CATEGORIES,
};

const MAX_SPARKLINE_SAMPLES: usize = 30;

fn main() -> iced::Result {
    iced::application(
        "SafeTune v0.2 — Optimizador Cyber Shield de Windows",
        update,
        view,
    )
    .theme(|_| theme::app_theme())
    .default_font(Font::with_name("Fira Sans"))
    .subscription(subscription)
    .window_size((1220.0, 760.0))
    .run_with(SafeTune::new)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Profiles,
    Tweaks,
    Tools,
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
    // Telemetría
    RefreshMetrics,
}

struct SafeTune {
    tab: Tab,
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
    // Herramientas Pro
    temp_bytes: Option<u64>,
    temp_files: usize,
    temp_busy: bool,
    last_temp_report: Option<String>,
    power_plans: Vec<PowerPlan>,
    tool_busy: bool,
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
        let tweaks = catalog();
        let mut current_states = HashMap::new();
        for t in &tweaks {
            current_states.insert(t.id.to_string(), read_current_state(t));
        }

        // Bajo consumo de RAM: System::new() en vez de System::new_all()
        let mut sys = System::new();
        refresh_sysinfo(&mut sys);
        let (self_ram_mb, total_ram_pct, cpu_pct) = read_metrics(&sys);

        let mut cpu_history = VecDeque::with_capacity(MAX_SPARKLINE_SAMPLES);
        let mut ram_history = VecDeque::with_capacity(MAX_SPARKLINE_SAMPLES);
        cpu_history.push_back(cpu_pct);
        ram_history.push_back(total_ram_pct);

        let app = Self {
            tab: Tab::Profiles,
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
            temp_bytes: None,
            temp_files: 0,
            temp_busy: false,
            last_temp_report: None,
            power_plans: Vec::new(),
            tool_busy: false,
            status_banner: "Cyber Shield listo. Selecciona un perfil o explora los 30 tweaks HKCU reversibles."
                .to_string(),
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
}

fn refresh_sysinfo(sys: &mut System) {
    sys.refresh_memory();
    sys.refresh_cpu_usage();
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

fn subscription(_state: &SafeTune) -> Subscription<Message> {
    iced::time::every(Duration::from_secs(2)).map(|_| Message::RefreshMetrics)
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
            for t in &state.tweaks {
                if t.profiles.contains(&profile) {
                    state.selected_ids.insert(t.id.to_string());
                }
            }
            let ids: Vec<String> = state.selected_ids.iter().cloned().collect();
            let plan = build_dry_run_plan(&ids, &state.tweaks);
            let changes = plan.iter().filter(|i| i.will_change).count();
            state.dry_run = Some(plan);
            state.category_filter = None;
            state.search_query.clear();
            state.status_banner = format!(
                "Perfil '{}' cargado: {} tweaks seleccionados ({} producirían cambios).",
                profile.label(),
                state.selected_ids.len(),
                changes
            );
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
            let ids: Vec<String> = state.selected_ids.iter().cloned().collect();
            let plan = build_dry_run_plan(&ids, &state.tweaks);
            let snap = create_snapshot_from_plan(
                &format!(
                    "{} tweaks aplicados",
                    plan.iter().filter(|i| i.will_change).count()
                ),
                &plan,
            );
            if snap.entries.is_empty() {
                state.status_banner =
                    "Todos los tweaks seleccionados ya estaban aplicados.".to_string();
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
                state.status_banner = format!(
                    "Snapshot '{}' guardado. {} cambios aplicados con éxito.",
                    snap.id, applied
                );
            } else {
                state.status_banner = format!(
                    "Aplicados {}/{} cambios. Errores: {}",
                    applied,
                    snap.entries.len(),
                    errors.join(" | ")
                );
            }
        }
        Message::RollbackSnapshot(snap_id) => {
            if let Some(snap) = state.snapshots.iter().find(|s| s.id == snap_id).cloned() {
                match rollback_snapshot(&snap) {
                    Ok(n) => {
                        state.reload_states();
                        state.dry_run = None;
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
            state.status_banner = match res {
                Ok(msg) => msg,
                Err(e) => format!("Error reiniciando Explorer: {}", e),
            };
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
                "Liberados {:.1} MB · {} archivos eliminados · {} en uso/omitidos",
                freed_mb, deleted, skipped
            );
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
            state.status_banner = match res {
                Ok(msg) => msg,
                Err(e) => format!("Error al vaciar DNS: {}", e),
            };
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
        }
    }
    Task::none()
}

fn badge<'a>(label: &'a str, accent: Color) -> Element<'a, Message> {
    container(text(label).size(10).color(accent))
        .padding([3, 8])
        .style(theme::badge_style(accent))
        .into()
}

fn view(state: &SafeTune) -> Element<'_, Message> {
    let applied_count = state.applied_count();
    let total_tweaks = state.tweaks.len();
    let score = optimization_score(&state.tweaks, &state.current_states);
    let bloat_count = state.detected_bloat_count();

    let nav_item = |label: String, tab: Tab| {
        let active = state.tab == tab;
        let indicator = container(Space::with_width(3))
            .width(Length::Fixed(3.0))
            .height(Length::Fixed(22.0))
            .style(if active {
                theme::active_bar_style(theme::EMERALD)
            } else {
                theme::active_bar_style(Color::TRANSPARENT)
            });

        let btn = button(text(label).size(13))
            .width(Length::Fill)
            .padding([10, 12])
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
            charts::score_gauge(score, applied_count, total_tweaks),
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
                container(Space::with_width(4))
                    .width(Length::Fixed(4.0))
                    .height(Length::Fixed(32.0))
                    .style(theme::accent_strip_style(theme::EMERALD)),
                column![
                    text("SafeTune").size(22).color(theme::TEXT_PRIMARY),
                    text("v0.2 · Cyber Shield")
                        .size(11)
                        .color(theme::EMERALD_SOFT),
                ]
                .spacing(1),
            ]
            .align_y(Alignment::Center)
            .spacing(10),
            Space::with_height(10),
            gauge_panel,
            Space::with_height(10),
            nav_item("Perfiles".to_string(), Tab::Profiles),
            nav_item(format!("Tweaks Pro ({})", total_tweaks), Tab::Tweaks),
            nav_item("Herramientas Pro".to_string(), Tab::Tools),
            nav_item("Inicio de Windows".to_string(), Tab::Startup),
            nav_item("Apps Bloatware".to_string(), Tab::Apps),
            nav_item("Snapshots / Revertir".to_string(), Tab::Snapshots),
            Space::with_height(Length::Fill),
            container(
                column![
                    counter_row(
                        "Tweaks activos",
                        format!("{}/{}", applied_count, total_tweaks),
                        theme::EMERALD_SOFT,
                    ),
                    counter_row(
                        "Snapshots",
                        state.snapshots.len().to_string(),
                        theme::CYAN_SOFT,
                    ),
                    counter_row(
                        "Bloat detectado",
                        bloat_count.to_string(),
                        if bloat_count > 0 {
                            theme::AMBER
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
        .spacing(6)
        .padding(14),
    )
    .width(240)
    .height(Length::Fill)
    .style(theme::sidebar_style);

    let cpu_samples: Vec<f32> = state.cpu_history.iter().copied().collect();
    let ram_samples: Vec<f32> = state.ram_history.iter().copied().collect();

    let cpu_chip = container(
        row![
            column![
                text("CPU").size(10).color(theme::TEXT_MUTED),
                text(format!("{:.0}%", state.cpu_pct))
                    .size(13)
                    .color(theme::CYAN_SOFT),
            ]
            .spacing(1),
            charts::sparkline(&cpu_samples, theme::CYAN, 74.0, 28.0),
        ]
        .align_y(Alignment::Center)
        .spacing(8)
        .padding([6, 10]),
    )
    .style(theme::metric_chip_style(theme::CYAN));

    let ram_chip = container(
        row![
            column![
                text("RAM SO").size(10).color(theme::TEXT_MUTED),
                text(format!("{:.0}%", state.total_ram_pct))
                    .size(13)
                    .color(theme::EMERALD_SOFT),
            ]
            .spacing(1),
            charts::sparkline(&ram_samples, theme::EMERALD, 74.0, 28.0),
        ]
        .align_y(Alignment::Center)
        .spacing(8)
        .padding([6, 10]),
    )
    .style(theme::metric_chip_style(theme::EMERALD));

    let self_chip = container(
        column![
            text("SafeTune").size(10).color(theme::TEXT_MUTED),
            text(format!("{:.1} MB", state.self_ram_mb))
                .size(13)
                .color(theme::INDIGO_SOFT),
        ]
        .align_x(Alignment::Center)
        .spacing(1)
        .padding([6, 12]),
    )
    .style(theme::metric_chip_style(theme::INDIGO));

    let header = container(
        row![
            column![
                text("Estado del sistema").size(10).color(theme::TEXT_MUTED),
                text(&state.status_banner)
                    .size(12)
                    .color(theme::TEXT_PRIMARY),
            ]
            .spacing(2)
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
        Tab::Startup => view_startup(state),
        Tab::Apps => view_apps(state),
        Tab::Snapshots => view_snapshots(state),
    };

    let content = row![
        sidebar,
        column![header, container(body).height(Length::Fill).width(Length::Fill)]
            .spacing(14)
            .padding(16)
            .width(Length::Fill)
            .height(Length::Fill),
    ]
    .width(Length::Fill)
    .height(Length::Fill);

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::app_background)
        .into()
}

fn hex_color(hex: u32) -> Color {
    Color::from_rgb8(
        ((hex >> 16) & 0xFF) as u8,
        ((hex >> 8) & 0xFF) as u8,
        (hex & 0xFF) as u8,
    )
}

fn view_profiles(state: &SafeTune) -> Element<'_, Message> {
    let mut cards = column![
        row![
            column![
                text("Perfiles Curados Cyber Shield")
                    .size(21)
                    .color(theme::TEXT_PRIMARY),
                text("Cada perfil selecciona únicamente tweaks HKCU verificables y genera un snapshot JSON reversible antes de escribir.")
                    .size(13)
                    .color(theme::TEXT_SECONDARY),
            ]
            .spacing(3)
            .width(Length::Fill),
            badge("5 PERFILES", theme::INDIGO_SOFT),
        ]
        .align_y(Alignment::Center),
        Space::with_height(6),
    ]
    .spacing(10);

    for profile in Profile::all() {
        let accent = hex_color(profile.accent_hex());
        let matching: Vec<&Tweak> = state
            .tweaks
            .iter()
            .filter(|t| t.profiles.contains(profile))
            .collect();
        let count = matching.len();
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

        let card = container(
            row![
                container(Space::with_width(5))
                    .width(Length::Fixed(5.0))
                    .height(Length::Fixed(64.0))
                    .style(theme::accent_strip_style(accent)),
                column![
                    row![
                        text(profile.label()).size(17).color(theme::TEXT_PRIMARY),
                        badge(profile.short_tag(), accent),
                    ]
                    .align_y(Alignment::Center)
                    .spacing(10),
                    text(profile.description())
                        .size(12)
                        .color(theme::TEXT_SECONDARY),
                    text(format!(
                        "{} tweaks incluidos  ·  {}/{} ya activos",
                        count, already, count
                    ))
                    .size(11)
                    .color(accent),
                ]
                .spacing(5)
                .width(Length::Fill),
                button(text("Cargar y simular").size(13))
                    .style(theme::btn_accent(accent))
                    .padding([10, 16])
                    .on_press(Message::SelectProfile(*profile)),
            ]
            .align_y(Alignment::Center)
            .spacing(14)
            .padding(14),
        )
        .width(Length::Fill)
        .style(theme::card_highlight_style(accent));

        cards = cards.push(card);
    }

    scrollable(cards).style(theme::scrollable_style).into()
}

fn view_tweaks(state: &SafeTune) -> Element<'_, Message> {
    let selected_count = state.selected_ids.len();

    let header_bar = row![
        column![
            text("Tweaks Pro (HKCU)").size(21).color(theme::TEXT_PRIMARY),
            text(format!(
                "{} seleccionados · 100% reversibles con snapshot",
                selected_count
            ))
            .size(12)
            .color(theme::TEXT_SECONDARY),
        ]
        .spacing(2)
        .width(Length::Fill),
        button(text("Seleccionar Raros/Pro").size(12))
            .style(theme::btn_accent(theme::INDIGO_SOFT))
            .padding([8, 12])
            .on_press(Message::SelectPowerUsers),
        button(text("Limpiar").size(12))
            .style(theme::btn_secondary)
            .padding([8, 12])
            .on_press(Message::ClearSelection),
        button(text("Simular (Dry-Run)").size(12))
            .style(theme::btn_accent(theme::AMBER))
            .padding([8, 14])
            .on_press(Message::SimulateDryRun),
        button(text("Aplicar con Snapshot").size(12))
            .style(theme::btn_primary)
            .padding([8, 14])
            .on_press(Message::ApplySelected),
    ]
    .align_y(Alignment::Center)
    .spacing(8);

    let search = text_input(
        "Buscar por nombre, descripción, clave de registro o impacto...",
        &state.search_query,
    )
    .on_input(Message::SearchChanged)
    .padding([9, 12])
    .size(13)
    .style(theme::text_input_style);

    let mut pills = row![button(text("Todos").size(11))
        .padding([5, 12])
        .style(theme::btn_filter_pill(
            state.category_filter.is_none(),
            theme::EMERALD,
        ))
        .on_press(Message::FilterCategory(None))]
    .spacing(6);

    for cat in CATEGORIES {
        let active = state.category_filter == Some(*cat);
        let accent = match *cat {
            "Latencia" => theme::CYAN,
            "Anti-IA y Privacidad" => theme::INDIGO_SOFT,
            "Gaming y Bajo Consumo" => theme::EMERALD,
            "Productividad Pro" => theme::AMBER,
            _ => theme::ROSE,
        };
        pills = pills.push(
            button(text(*cat).size(11))
                .padding([5, 11])
                .style(theme::btn_filter_pill(active, accent))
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

    let mut list = column![].spacing(8);

    if let Some(plan) = &state.dry_run {
        let changes_count = plan.iter().filter(|i| i.will_change).count();
        let mut dry_col = column![
            row![
                text("Vista previa de simulación (Dry-Run Diff)")
                    .size(15)
                    .color(theme::AMBER),
                Space::with_width(Length::Fill),
                badge("CAMBIOS PENDIENTES", theme::AMBER),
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
                ("CAMBIA", theme::AMBER)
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
                        "{}  →  {}",
                        item.current.display(),
                        item.target.display()
                    ))
                    .size(11)
                    .color(if item.will_change {
                        theme::CYAN_SOFT
                    } else {
                        theme::TEXT_MUTED
                    }),
                ]
                .align_y(Alignment::Center)
                .spacing(8),
            );
        }

        list = list.push(
            container(dry_col.padding(14))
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
        for t in filtered {
            let checked = state.selected_ids.contains(t.id);
            let current = state
                .current_states
                .get(t.id)
                .cloned()
                .unwrap_or(RegistryValue::Absent);
            let applied = is_tweak_applied(t, &current);

            let risk_color = match t.risk {
                RiskLevel::Safe => theme::EMERALD_SOFT,
                RiskLevel::AffectsXbox => theme::AMBER,
                RiskLevel::Advanced => theme::ROSE,
            };

            let rarity_color = match t.rarity {
                RarityTag::PowerUser => theme::INDIGO_SOFT,
                RarityTag::Uncommon => theme::CYAN_SOFT,
                RarityTag::Common => theme::TEXT_SECONDARY,
            };

            let id_owned = t.id.to_string();

            let mut badges_row = row![badge(t.impact, theme::CYAN)].spacing(6);
            if t.rarity != RarityTag::Common {
                badges_row = badges_row.push(badge(t.rarity.badge_label(), rarity_color));
            }
            badges_row = badges_row.push(badge(t.risk.label(), risk_color));
            badges_row = badges_row.push(badge(
                if applied { "APLICADO" } else { "SIN APLICAR" },
                if applied {
                    theme::EMERALD_SOFT
                } else {
                    theme::TEXT_MUTED
                },
            ));

            let top = row![
                checkbox(t.name, checked)
                    .on_toggle(move |v| Message::ToggleTweak(id_owned.clone(), v))
                    .size(17)
                    .style(theme::checkbox_style),
                Space::with_width(Length::Fill),
                badges_row,
            ]
            .align_y(Alignment::Center)
            .spacing(10);

            let val_name = if t.action.value_name().is_empty() {
                "(Default)"
            } else {
                t.action.value_name()
            };

            let card = container(
                column![
                    top,
                    text(t.description).size(12).color(theme::TEXT_SECONDARY),
                    text(format!(
                        "{}\\{} [{}]  ·  Actual: {}  →  Objetivo: {}",
                        t.hive,
                        t.action.subkey(),
                        val_name,
                        current.display(),
                        t.action.target_value().display()
                    ))
                    .size(11)
                    .color(theme::TEXT_MUTED),
                ]
                .spacing(5)
                .padding(12),
            )
            .width(Length::Fill)
            .style(theme::card_maybe_highlight_style(
                applied.then_some(theme::EMERALD),
            ));

            list = list.push(card);
        }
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
            "Espacio actual en %TEMP%: {:.1} MB ({} archivos)",
            bytes as f64 / (1024.0 * 1024.0),
            state.temp_files
        ),
        None => "Pulsa 'Escanear' para calcular el tamaño de %TEMP%.".to_string(),
    };

    let explorer_card = container(
        row![
            container(Space::with_width(4))
                .width(Length::Fixed(4.0))
                .height(Length::Fixed(48.0))
                .style(theme::accent_strip_style(theme::CYAN)),
            column![
                text("Reiniciar Explorador de Windows")
                    .size(16)
                    .color(theme::TEXT_PRIMARY),
                text("Relanza limpiamente explorer.exe para aplicar al instante cambios de barra de tareas y menú contextual sin reiniciar el PC.")
                    .size(12)
                    .color(theme::TEXT_SECONDARY),
            ]
            .spacing(3)
            .width(Length::Fill),
            button(text(if state.tool_busy { "Ejecutando..." } else { "Reiniciar Explorer" }).size(12))
                .style(theme::btn_accent(theme::CYAN))
                .padding([10, 16])
                .on_press_maybe((!state.tool_busy).then_some(Message::RestartExplorer)),
        ]
        .align_y(Alignment::Center)
        .spacing(14)
        .padding(14),
    )
    .width(Length::Fill)
    .style(theme::card_style);

    let mut temp_col = column![
        text("Limpiador rápido de %TEMP%")
            .size(16)
            .color(theme::TEXT_PRIMARY),
        text("Borra únicamente archivos desbloqueados dentro de tu carpeta temporal de usuario. Nunca toca archivos del sistema ni descargas.")
            .size(12)
            .color(theme::TEXT_SECONDARY),
        text(temp_info).size(12).color(theme::EMERALD_SOFT),
    ]
    .spacing(3)
    .width(Length::Fill);

    if let Some(report) = &state.last_temp_report {
        temp_col = temp_col.push(text(report).size(11).color(theme::CYAN_SOFT));
    }

    let temp_card = container(
        row![
            container(Space::with_width(4))
                .width(Length::Fixed(4.0))
                .height(Length::Fixed(62.0))
                .style(theme::accent_strip_style(theme::EMERALD)),
            temp_col,
            row![
                button(text("Escanear").size(12))
                    .style(theme::btn_secondary)
                    .padding([9, 14])
                    .on_press_maybe((!state.temp_busy).then_some(Message::ScanTemp)),
                button(text(if state.temp_busy { "Limpiando..." } else { "Limpiar %TEMP%" }).size(12))
                    .style(theme::btn_primary)
                    .padding([9, 14])
                    .on_press_maybe((!state.temp_busy).then_some(Message::CleanTemp)),
            ]
            .spacing(8),
        ]
        .align_y(Alignment::Center)
        .spacing(14)
        .padding(14),
    )
    .width(Length::Fill)
    .style(theme::card_style);

    let dns_card = container(
        row![
            container(Space::with_width(4))
                .width(Length::Fixed(4.0))
                .height(Length::Fixed(48.0))
                .style(theme::accent_strip_style(theme::INDIGO_SOFT)),
            column![
                text("Vaciar caché DNS").size(16).color(theme::TEXT_PRIMARY),
                text("Ejecuta ipconfig /flushdns para resolver problemas de conexión o refrescar rutas DNS obsoletas.")
                    .size(12)
                    .color(theme::TEXT_SECONDARY),
            ]
            .spacing(3)
            .width(Length::Fill),
            button(text("Flush DNS").size(12))
                .style(theme::btn_accent(theme::INDIGO_SOFT))
                .padding([10, 16])
                .on_press_maybe((!state.tool_busy).then_some(Message::FlushDns)),
        ]
        .align_y(Alignment::Center)
        .spacing(14)
        .padding(14),
    )
    .width(Length::Fill)
    .style(theme::card_style);

    let mut plans_col = column![
        row![
            column![
                text("Planes de Energía (powercfg)")
                    .size(16)
                    .color(theme::TEXT_PRIMARY),
                text("Cambia entre los planes de energía disponibles en Windows con un solo clic.")
                    .size(12)
                    .color(theme::TEXT_SECONDARY),
            ]
            .spacing(2)
            .width(Length::Fill),
            button(text("Actualizar").size(12))
                .style(theme::btn_secondary)
                .padding([7, 12])
                .on_press(Message::RefreshPowerPlans),
        ]
        .align_y(Alignment::Center),
        Space::with_height(6),
    ]
    .spacing(8);

    if state.power_plans.is_empty() {
        plans_col = plans_col.push(
            text("No se pudieron detectar planes de energía o aún se están cargando.")
                .size(12)
                .color(theme::TEXT_MUTED),
        );
    } else {
        for plan in &state.power_plans {
            let guid = plan.guid.clone();
            let trailing: Element<'_, Message> = if plan.active {
                badge("ACTIVO", theme::EMERALD_SOFT)
            } else {
                button(text("Activar").size(12))
                    .style(theme::btn_accent(theme::AMBER))
                    .padding([6, 14])
                    .on_press_maybe(
                        (!state.tool_busy).then_some(Message::ActivatePowerPlan(guid)),
                    )
                    .into()
            };

            plans_col = plans_col.push(
                container(
                    row![
                        column![
                            text(&plan.name).size(14).color(theme::TEXT_PRIMARY),
                            text(&plan.guid).size(10).color(theme::TEXT_MUTED),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        trailing,
                    ]
                    .align_y(Alignment::Center)
                    .spacing(10)
                    .padding([10, 12]),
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

    let col = column![
        text("Herramientas Pro").size(21).color(theme::TEXT_PRIMARY),
        text("Utilidades rápidas y seguras para aplicar cambios al instante y mantener Windows limpio.")
            .size(13)
            .color(theme::TEXT_SECONDARY),
        Space::with_height(4),
        explorer_card,
        temp_card,
        dns_card,
        power_card,
    ]
    .spacing(10);

    scrollable(col).style(theme::scrollable_style).into()
}

fn view_startup(state: &SafeTune) -> Element<'_, Message> {
    let mut col = column![
        text("Programas de Inicio (HKCU\\...\\Run)")
            .size(21)
            .color(theme::TEXT_PRIMARY),
        text("Desactivar mueve la entrada de forma reversible a HKCU\\Software\\SafeTune\\DisabledRun.")
            .size(13)
            .color(theme::TEXT_SECONDARY),
        Space::with_height(6),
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
                        text(&entry.name).size(15).color(theme::TEXT_PRIMARY),
                        text(&entry.command).size(11).color(theme::TEXT_MUTED),
                    ]
                    .spacing(3)
                    .width(Length::Fill),
                    badge(
                        if entry.enabled { "ACTIVO" } else { "DESACTIVADO" },
                        if entry.enabled {
                            theme::EMERALD_SOFT
                        } else {
                            theme::AMBER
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
                    .padding([7, 14])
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

    scrollable(col).style(theme::scrollable_style).into()
}

fn view_apps(state: &SafeTune) -> Element<'_, Message> {
    let header = row![
        column![
            text("Apps Bloatware (Lista Blanca Segura)")
                .size(21)
                .color(theme::TEXT_PRIMARY),
            text("Solo se listan paquetes Appx no esenciales. La eliminación requiere confirmación explícita.")
                .size(13)
                .color(theme::TEXT_SECONDARY),
        ]
        .spacing(2)
        .width(Length::Fill),
        button(
            text(if state.scanning_apps {
                "Escaneando..."
            } else {
                "Escanear apps"
            })
            .size(12),
        )
        .style(theme::btn_primary)
        .padding([9, 14])
        .on_press_maybe((!state.scanning_apps).then_some(Message::ScanApps)),
    ]
    .align_y(Alignment::Center);

    let mut col = column![header, Space::with_height(6)].spacing(8);

    for app in &state.bloat_apps {
        let trailing: Element<'_, Message> = if let Some(full) = &app.package_full_name {
            if state.pending_remove_app.as_deref() == Some(full.as_str()) {
                row![
                    button(text("Confirmar").size(12))
                        .style(theme::btn_danger)
                        .padding([6, 12])
                        .on_press(Message::ConfirmRemoveApp(full.clone())),
                    button(text("Cancelar").size(12))
                        .style(theme::btn_secondary)
                        .padding([6, 12])
                        .on_press(Message::CancelRemoveApp),
                ]
                .spacing(6)
                .into()
            } else {
                button(text("Eliminar").size(12))
                    .style(theme::btn_danger)
                    .padding([6, 14])
                    .on_press(Message::RequestRemoveApp(full.clone()))
                    .into()
            }
        } else {
            badge("NO INSTALADA", theme::TEXT_MUTED)
        };

        let card = container(
            row![
                column![
                    text(app.display_name).size(15).color(theme::TEXT_PRIMARY),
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

        col = col.push(card);
    }

    scrollable(col).style(theme::scrollable_style).into()
}

fn view_snapshots(state: &SafeTune) -> Element<'_, Message> {
    let mut col = column![
        text("Snapshots Transaccionales")
            .size(21)
            .color(theme::TEXT_PRIMARY),
        text(format!(
            "Guardados localmente en: {}",
            snapshot::snapshots_dir().display()
        ))
        .size(12)
        .color(theme::TEXT_SECONDARY),
        Space::with_height(6),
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
                    container(Space::with_width(4))
                        .width(Length::Fixed(4.0))
                        .height(Length::Fixed(40.0))
                        .style(theme::accent_strip_style(theme::CYAN)),
                    column![
                        text(&snap.id).size(14).color(theme::CYAN_SOFT),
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
                        .padding([8, 14])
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

    scrollable(col).style(theme::scrollable_style).into()
}
