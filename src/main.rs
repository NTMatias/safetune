mod apps;
mod snapshot;
mod startup;
mod tweaks;

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use iced::widget::{button, checkbox, column, container, row, scrollable, text, Space};
use iced::{color, Alignment, Background, Border, Color, Element, Length, Subscription, Task, Theme};
use sysinfo::{get_current_pid, System};

use apps::{remove_appx_package, scan_installed_bloatware, BloatAppSpec};
use snapshot::{
    build_dry_run_plan, create_snapshot_from_plan, list_snapshots, rollback_snapshot,
    save_snapshot, DryRunItem, Snapshot,
};
use startup::{list_startup_entries, toggle_startup_entry, StartupEntry};
use tweaks::{apply_tweak, catalog, is_tweak_applied, read_current_state, Profile, RegistryValue, Tweak};

fn main() -> iced::Result {
    iced::application("SafeTune — Optimizador Reversible de Windows", update, view)
        .theme(|_| Theme::Dark)
        .subscription(subscription)
        .window_size((1080.0, 700.0))
        .run_with(SafeTune::new)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Profiles,
    Tweaks,
    Startup,
    Apps,
    Snapshots,
}

#[derive(Debug, Clone)]
enum Message {
    SelectTab(Tab),
    ToggleTweak(String, bool),
    SelectProfile(Profile),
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
    RefreshMetrics,
}

struct SafeTune {
    tab: Tab,
    tweaks: Vec<Tweak>,
    current_states: HashMap<String, RegistryValue>,
    selected_ids: HashSet<String>,
    dry_run: Option<Vec<DryRunItem>>,
    snapshots: Vec<Snapshot>,
    startup_entries: Vec<StartupEntry>,
    bloat_apps: Vec<BloatAppSpec>,
    pending_remove_app: Option<String>,
    scanning_apps: bool,
    status_banner: String,
    sys: System,
    self_ram_mb: f64,
    total_ram_pct: f32,
    cpu_pct: f32,
}

impl SafeTune {
    fn new() -> (Self, Task<Message>) {
        let tweaks = catalog();
        let mut current_states = HashMap::new();
        for t in &tweaks {
            current_states.insert(t.id.to_string(), read_current_state(t));
        }

        let mut sys = System::new_all();
        sys.refresh_all();
        let (self_ram_mb, total_ram_pct, cpu_pct) = read_metrics(&sys);

        let app = Self {
            tab: Tab::Profiles,
            tweaks,
            current_states,
            selected_ids: HashSet::new(),
            dry_run: None,
            snapshots: list_snapshots(),
            startup_entries: list_startup_entries(),
            bloat_apps: apps::curated_bloatware(),
            pending_remove_app: None,
            scanning_apps: false,
            status_banner: "Listo. Selecciona un perfil o tweaks y simula cambios antes de aplicar."
                .to_string(),
            sys,
            self_ram_mb,
            total_ram_pct,
            cpu_pct,
        };

        (app, Task::none())
    }

    fn reload_states(&mut self) {
        for t in &self.tweaks {
            self.current_states
                .insert(t.id.to_string(), read_current_state(t));
        }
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
    let cpu_pct = sys.global_cpu_usage();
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
            state.status_banner = format!(
                "Perfil '{}' cargado: {} tweaks seleccionados ({} producirían cambios).",
                profile.label(),
                state.selected_ids.len(),
                changes
            );
            state.tab = Tab::Tweaks;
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
                &format!("{} tweaks aplicados", plan.iter().filter(|i| i.will_change).count()),
                &plan,
            );
            if snap.entries.is_empty() {
                state.status_banner = "Todos los tweaks seleccionados ya estaban aplicados.".to_string();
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
                async { tokio::task::spawn_blocking(scan_installed_bloatware).await.unwrap_or_default() },
                Message::AppsScanned,
            );
        }
        Message::AppsScanned(list) => {
            state.scanning_apps = false;
            let count = list.iter().filter(|a| a.installed).count();
            state.bloat_apps = list;
            state.status_banner = format!("Escaneo completado: {} apps bloatware detectadas.", count);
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
        Message::RefreshMetrics => {
            state.sys.refresh_memory();
            state.sys.refresh_cpu_usage();
            if let Ok(pid) = get_current_pid() {
                state.sys.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]));
            }
            let (self_ram, total_pct, cpu) = read_metrics(&state.sys);
            state.self_ram_mb = self_ram;
            state.total_ram_pct = total_pct;
            state.cpu_pct = cpu;
        }
    }
    Task::none()
}

fn card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(color!(0x181c24))),
        border: Border {
            color: color!(0x2a3140),
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

fn sidebar_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(color!(0x11151c))),
        border: Border {
            color: color!(0x222836),
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

fn view(state: &SafeTune) -> Element<'_, Message> {
    let nav_btn = |label: &'static str, tab: Tab| {
        let active = state.tab == tab;
        button(text(label).size(14))
            .width(Length::Fill)
            .padding([10, 14])
            .style(if active {
                button::primary
            } else {
                button::secondary
            })
            .on_press(Message::SelectTab(tab))
    };

    let sidebar = container(
        column![
            text("SafeTune").size(22).color(color!(0x7dd3fc)),
            text("Windows Optimizer").size(12).color(color!(0x94a3b8)),
            Space::with_height(16),
            nav_btn("Perfiles", Tab::Profiles),
            nav_btn("Tweaks (HKCU)", Tab::Tweaks),
            nav_btn("Inicio de Windows", Tab::Startup),
            nav_btn("Apps Bloatware", Tab::Apps),
            nav_btn("Snapshots / Revertir", Tab::Snapshots),
            Space::with_height(Length::Fill),
            text(format!("Snapshots: {}", state.snapshots.len()))
                .size(12)
                .color(color!(0x64748b)),
            text("100% Reversible · MIT")
                .size(11)
                .color(color!(0x64748b)),
        ]
        .spacing(8)
        .padding(16),
    )
    .width(220)
    .height(Length::Fill)
    .style(sidebar_style);

    let header = container(
        row![
            text(&state.status_banner).size(13).color(color!(0xe2e8f0)),
            Space::with_width(Length::Fill),
            text(format!(
                "SafeTune: {:.1} MB  |  RAM SO: {:.0}%  |  CPU: {:.0}%",
                state.self_ram_mb, state.total_ram_pct, state.cpu_pct
            ))
            .size(12)
            .color(color!(0x7dd3fc)),
        ]
        .align_y(Alignment::Center)
        .spacing(12)
        .padding([10, 16]),
    )
    .width(Length::Fill)
    .style(card_style);

    let body: Element<'_, Message> = match state.tab {
        Tab::Profiles => view_profiles(state),
        Tab::Tweaks => view_tweaks(state),
        Tab::Startup => view_startup(state),
        Tab::Apps => view_apps(state),
        Tab::Snapshots => view_snapshots(state),
    };

    row![
        sidebar,
        column![header, container(body).padding(16).height(Length::Fill)]
            .spacing(12)
            .padding(16)
            .width(Length::Fill)
            .height(Length::Fill),
    ]
    .into()
}

fn view_profiles(state: &SafeTune) -> Element<'_, Message> {
    let mut cards = column![
        text("Perfiles Curados y Seguros").size(20),
        text("Cada perfil selecciona únicamente tweaks HKCU auditables y crea un snapshot reversible antes de aplicar.")
            .size(13)
            .color(color!(0x94a3b8)),
        Space::with_height(8),
    ]
    .spacing(10);

    for profile in Profile::all() {
        let count = state
            .tweaks
            .iter()
            .filter(|t| t.profiles.contains(profile))
            .count();
        let card = container(
            row![
                column![
                    text(profile.label()).size(17).color(color!(0xf8fafc)),
                    text(profile.description())
                        .size(13)
                        .color(color!(0x94a3b8)),
                    text(format!("Incluye {} tweaks auditables", count))
                        .size(12)
                        .color(color!(0x38bdf8)),
                ]
                .spacing(4)
                .width(Length::Fill),
                button(text("Cargar y simular").size(13))
                    .style(button::primary)
                    .padding([10, 16])
                    .on_press(Message::SelectProfile(*profile)),
            ]
            .align_y(Alignment::Center)
            .spacing(16)
            .padding(16),
        )
        .width(Length::Fill)
        .style(card_style);

        cards = cards.push(card);
    }

    scrollable(cards).into()
}

fn view_tweaks(state: &SafeTune) -> Element<'_, Message> {
    let actions = row![
        text("Tweaks Auditables (HKCU)").size(20),
        Space::with_width(Length::Fill),
        button(text("Simular cambios (Dry-Run)").size(13))
            .style(button::secondary)
            .padding([8, 14])
            .on_press(Message::SimulateDryRun),
        button(text("Aplicar con Snapshot").size(13))
            .style(button::primary)
            .padding([8, 14])
            .on_press(Message::ApplySelected),
    ]
    .align_y(Alignment::Center)
    .spacing(10);

    let mut list = column![actions, Space::with_height(6)].spacing(8);

    for t in &state.tweaks {
        let checked = state.selected_ids.contains(t.id);
        let current = state
            .current_states
            .get(t.id)
            .copied()
            .unwrap_or(RegistryValue::Absent);
        let applied = is_tweak_applied(t, current);
        let risk_color: Color = match t.risk {
            tweaks::RiskLevel::Safe => color!(0x4ade80),
            tweaks::RiskLevel::AffectsXbox => color!(0xfbbf24),
            tweaks::RiskLevel::Advanced => color!(0xf87171),
        };
        let status_label = if applied { "Aplicado" } else { "Sin aplicar" };
        let id_owned = t.id.to_string();

        let item = container(
            row![
                checkbox(t.name, checked)
                    .on_toggle(move |v| Message::ToggleTweak(id_owned.clone(), v))
                    .size(16),
                Space::with_width(Length::Fill),
                text(t.risk.label()).size(12).color(risk_color),
                text("·").size(12).color(color!(0x475569)),
                text(status_label)
                    .size(12)
                    .color(if applied { color!(0x38bdf8) } else { color!(0x94a3b8) }),
            ]
            .align_y(Alignment::Center)
            .spacing(10),
        )
        .width(Length::Fill);

        let card = container(
            column![
                item,
                text(t.description).size(12).color(color!(0x94a3b8)),
                text(format!(
                    "{}\\{} [{}] — Actual: {} → Objetivo: {}",
                    t.hive,
                    t.action.subkey(),
                    if t.action.value_name().is_empty() {
                        "(Default)"
                    } else {
                        t.action.value_name()
                    },
                    current.display(),
                    t.action.target_value().display()
                ))
                .size(11)
                .color(color!(0x64748b)),
            ]
            .spacing(4)
            .padding(12),
        )
        .width(Length::Fill)
        .style(card_style);

        list = list.push(card);
    }

    if let Some(plan) = &state.dry_run {
        let mut dry_col = column![
            text("Resultado de simulación (Dry-Run)").size(16).color(color!(0x7dd3fc)),
        ]
        .spacing(4);
        for item in plan {
            let tag = if item.will_change { "[CAMBIA]" } else { "[IGUAL]" };
            dry_col = dry_col.push(
                text(format!(
                    "{} {} : {} → {}",
                    tag,
                    item.tweak_name,
                    item.current.display(),
                    item.target.display()
                ))
                .size(12)
                .color(if item.will_change {
                    color!(0xfbbf24)
                } else {
                    color!(0x64748b)
                }),
            );
        }
        list = list.push(container(dry_col.padding(12)).width(Length::Fill).style(card_style));
    }

    scrollable(list).into()
}

fn view_startup(state: &SafeTune) -> Element<'_, Message> {
    let mut col = column![
        text("Programas de Inicio (HKCU\\...\\Run)").size(20),
        text("Desactivar mueve la entrada de forma reversible a HKCU\\Software\\SafeTune\\DisabledRun.")
            .size(13)
            .color(color!(0x94a3b8)),
        Space::with_height(8),
    ]
    .spacing(8);

    if state.startup_entries.is_empty() {
        col = col.push(
            container(text("No se encontraron entradas de inicio en HKCU.").size(13))
                .padding(16)
                .width(Length::Fill)
                .style(card_style),
        );
    } else {
        for entry in &state.startup_entries {
            let name = entry.name.clone();
            let card = container(
                row![
                    column![
                        text(&entry.name).size(15).color(color!(0xf8fafc)),
                        text(&entry.command).size(11).color(color!(0x94a3b8)),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    text(if entry.enabled { "Activo" } else { "Desactivado" })
                        .size(12)
                        .color(if entry.enabled {
                            color!(0x4ade80)
                        } else {
                            color!(0xfbbf24)
                        }),
                    button(text(if entry.enabled { "Desactivar" } else { "Reactivar" }).size(12))
                        .style(if entry.enabled {
                            button::danger
                        } else {
                            button::primary
                        })
                        .padding([6, 12])
                        .on_press(Message::ToggleStartup(name)),
                ]
                .align_y(Alignment::Center)
                .spacing(12)
                .padding(12),
            )
            .width(Length::Fill)
            .style(card_style);
            col = col.push(card);
        }
    }

    scrollable(col).into()
}

fn view_apps(state: &SafeTune) -> Element<'_, Message> {
    let header = row![
        text("Apps Bloatware (Lista Blanca Segura)").size(20),
        Space::with_width(Length::Fill),
        button(text(if state.scanning_apps { "Escaneando..." } else { "Escanear apps" }).size(13))
            .style(button::primary)
            .padding([8, 14])
            .on_press(Message::ScanApps),
    ]
    .align_y(Alignment::Center);

    let mut col = column![
        header,
        text("Solo se listan paquetes Appx no esenciales. La eliminación requiere confirmación explícita.")
            .size(13)
            .color(color!(0x94a3b8)),
        Space::with_height(8),
    ]
    .spacing(8);

    for app in &state.bloat_apps {
        let trailing: Element<'_, Message> = if let Some(full) = &app.package_full_name {
            if state.pending_remove_app.as_deref() == Some(full.as_str()) {
                row![
                    button(text("Confirmar").size(12))
                        .style(button::danger)
                        .padding([6, 10])
                        .on_press(Message::ConfirmRemoveApp(full.clone())),
                    button(text("Cancelar").size(12))
                        .style(button::secondary)
                        .padding([6, 10])
                        .on_press(Message::CancelRemoveApp),
                ]
                .spacing(6)
                .into()
            } else {
                button(text("Eliminar").size(12))
                    .style(button::danger)
                    .padding([6, 12])
                    .on_press(Message::RequestRemoveApp(full.clone()))
                    .into()
            }
        } else {
            text("No instalada").size(12).color(color!(0x64748b)).into()
        };

        let card = container(
            row![
                column![
                    text(app.display_name).size(15).color(color!(0xf8fafc)),
                    text(app.description).size(12).color(color!(0x94a3b8)),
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
        .style(card_style);

        col = col.push(card);
    }

    scrollable(col).into()
}

fn view_snapshots(state: &SafeTune) -> Element<'_, Message> {
    let mut col = column![
        text("Snapshots Transaccionales").size(20),
        text(format!(
            "Guardados localmente en: {}",
            snapshot::snapshots_dir().display()
        ))
        .size(12)
        .color(color!(0x94a3b8)),
        Space::with_height(8),
    ]
    .spacing(8);

    if state.snapshots.is_empty() {
        col = col.push(
            container(text("Todavía no hay snapshots guardados. Aplica un perfil o tweaks para crear uno.").size(13))
                .padding(16)
                .width(Length::Fill)
                .style(card_style),
        );
    } else {
        for snap in &state.snapshots {
            let id = snap.id.clone();
            let card = container(
                row![
                    column![
                        text(&snap.id).size(14).color(color!(0x7dd3fc)),
                        text(format!("{} — {} ({} cambios)", snap.created_at, snap.label, snap.entries.len()))
                            .size(12)
                            .color(color!(0x94a3b8)),
                    ]
                    .spacing(3)
                    .width(Length::Fill),
                    button(text("Revertir Snapshot").size(12))
                        .style(button::primary)
                        .padding([8, 14])
                        .on_press(Message::RollbackSnapshot(id)),
                ]
                .align_y(Alignment::Center)
                .spacing(12)
                .padding(12),
            )
            .width(Length::Fill)
            .style(card_style);

            col = col.push(card);
        }
    }

    scrollable(col).into()
}
