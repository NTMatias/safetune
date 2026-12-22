use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

use crate::tweaks::{read_current_state, write_value_raw, RegistryValue, Tweak};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotEntry {
    pub tweak_id: String,
    pub tweak_name: String,
    pub hive: String,
    pub subkey: String,
    pub value_name: String,
    pub previous_value: RegistryValue,
    pub new_value: RegistryValue,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub id: String,
    pub created_at: String,
    pub label: String,
    pub entries: Vec<SnapshotEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DryRunItem {
    pub tweak_id: String,
    pub tweak_name: String,
    pub subkey: String,
    pub value_name: String,
    pub current: RegistryValue,
    pub target: RegistryValue,
    pub will_change: bool,
}

pub fn snapshots_dir() -> PathBuf {
    let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("SafeTune").join("snapshots")
}

pub fn build_dry_run_plan_with<F>(
    selected_ids: &[String],
    catalog: &[Tweak],
    mut reader: F,
) -> Vec<DryRunItem>
where
    F: FnMut(&Tweak) -> RegistryValue,
{
    catalog
        .iter()
        .filter(|t| selected_ids.iter().any(|id| id == t.id))
        .map(|t| {
            let current = reader(t);
            let target = t.action.target_value();
            DryRunItem {
                tweak_id: t.id.to_string(),
                tweak_name: t.name.to_string(),
                subkey: t.action.subkey().to_string(),
                value_name: t.action.value_name().to_string(),
                will_change: current != target,
                current,
                target,
            }
        })
        .collect()
}

pub fn build_dry_run_plan(selected_ids: &[String], catalog: &[Tweak]) -> Vec<DryRunItem> {
    build_dry_run_plan_with(selected_ids, catalog, read_current_state)
}

pub fn create_snapshot_from_plan(label: &str, plan: &[DryRunItem]) -> Snapshot {
    let now = Utc::now();
    let id = format!("snapshot_{}", now.format("%Y%m%d_%H%M%S_%3f"));
    let entries = plan
        .iter()
        .filter(|item| item.will_change)
        .map(|item| SnapshotEntry {
            tweak_id: item.tweak_id.clone(),
            tweak_name: item.tweak_name.clone(),
            hive: "HKCU".to_string(),
            subkey: item.subkey.clone(),
            value_name: item.value_name.clone(),
            previous_value: item.current.clone(),
            new_value: item.target.clone(),
        })
        .collect();

    Snapshot {
        id,
        created_at: now.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
        label: label.to_string(),
        entries,
    }
}

pub fn save_snapshot(snapshot: &Snapshot) -> Result<PathBuf, String> {
    save_snapshot_to_dir(snapshot, &snapshots_dir())
}

pub fn save_snapshot_to_dir(snapshot: &Snapshot, dir: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(dir)
        .map_err(|e| format!("No se pudo crear directorio de snapshots: {}", e))?;
    let path = dir.join(format!("{}.json", snapshot.id));
    let json = serde_json::to_string_pretty(snapshot)
        .map_err(|e| format!("Error serializando snapshot: {}", e))?;
    fs::write(&path, json).map_err(|e| format!("Error guardando snapshot: {}", e))?;
    Ok(path)
}

pub fn list_snapshots() -> Vec<Snapshot> {
    list_snapshots_from_dir(&snapshots_dir())
}

pub fn list_snapshots_from_dir(dir: &Path) -> Vec<Snapshot> {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for entry in read_dir.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(snap) = serde_json::from_str::<Snapshot>(&content) {
                out.push(snap);
            }
        }
    }

    out.sort_by(|a, b| b.id.cmp(&a.id));
    out
}

pub fn rollback_snapshot_with<F>(snapshot: &Snapshot, mut writer: F) -> Result<usize, String>
where
    F: FnMut(&str, &str, RegistryValue) -> Result<(), String>,
{
    let mut restored = 0;
    for entry in snapshot.entries.iter().rev() {
        writer(&entry.subkey, &entry.value_name, entry.previous_value.clone())?;
        restored += 1;
    }
    Ok(restored)
}

pub fn rollback_snapshot(snapshot: &Snapshot) -> Result<usize, String> {
    rollback_snapshot_with(snapshot, write_value_raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tweaks::catalog;

    #[test]
    fn dry_run_marks_only_changed_items() {
        let tweaks = catalog();
        let selected = vec![
            "disable_advertising_id".to_string(),
            "enable_game_mode".to_string(),
        ];

        let plan = build_dry_run_plan_with(&selected, &tweaks, |t| match t.id {
            "disable_advertising_id" => RegistryValue::Dword(1),
            "enable_game_mode" => RegistryValue::Dword(1),
            _ => RegistryValue::Absent,
        });

        assert_eq!(plan.len(), 2);
        let adv = plan
            .iter()
            .find(|i| i.tweak_id == "disable_advertising_id")
            .unwrap();
        let game = plan.iter().find(|i| i.tweak_id == "enable_game_mode").unwrap();
        assert!(adv.will_change);
        assert!(!game.will_change);
    }

    #[test]
    fn snapshot_serialization_and_directory_listing() {
        let tweaks = catalog();
        let selected = vec!["disable_transparency".to_string()];
        let plan = build_dry_run_plan_with(&selected, &tweaks, |_| RegistryValue::Dword(1));
        let snap = create_snapshot_from_plan("Perfil PC Modesta", &plan);
        assert_eq!(snap.entries.len(), 1);
        assert_eq!(snap.entries[0].previous_value, RegistryValue::Dword(1));
        assert_eq!(snap.entries[0].new_value, RegistryValue::Dword(0));

        let temp_dir = std::env::temp_dir().join(format!(
            "safetune_test_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        save_snapshot_to_dir(&snap, &temp_dir).unwrap();
        let loaded = list_snapshots_from_dir(&temp_dir);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0], snap);
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn rollback_restores_previous_values_in_reverse_order() {
        let tweaks = catalog();
        let selected = vec![
            "disable_advertising_id".to_string(),
            "classic_context_menu".to_string(),
        ];
        let plan = build_dry_run_plan_with(&selected, &tweaks, |t| match t.id {
            "disable_advertising_id" => RegistryValue::Dword(1),
            _ => RegistryValue::Absent,
        });
        let snap = create_snapshot_from_plan("Rollback test", &plan);

        let mut restored = Vec::new();
        let count = rollback_snapshot_with(&snap, |subkey, val_name, val| {
            restored.push((subkey.to_string(), val_name.to_string(), val));
            Ok(())
        })
        .unwrap();

        assert_eq!(count, 2);
        assert_eq!(restored[0].2, RegistryValue::Absent);
        assert_eq!(restored[1].2, RegistryValue::Dword(1));
    }

    #[test]
    fn reg_sz_serialization_dry_run_and_rollback() {
        let tweaks = catalog();
        let selected = vec![
            "menu_show_delay_zero".to_string(),
            "fast_hung_app_timeout".to_string(),
        ];
        let plan = build_dry_run_plan_with(&selected, &tweaks, |t| match t.id {
            "menu_show_delay_zero" => RegistryValue::RegSz("400".to_string()),
            "fast_hung_app_timeout" => RegistryValue::RegSz("2000".to_string()),
            _ => RegistryValue::Absent,
        });

        assert_eq!(plan.len(), 2);
        let menu = plan.iter().find(|i| i.tweak_id == "menu_show_delay_zero").unwrap();
        let hung = plan.iter().find(|i| i.tweak_id == "fast_hung_app_timeout").unwrap();
        assert!(menu.will_change);
        assert!(!hung.will_change);
        assert_eq!(menu.current, RegistryValue::RegSz("400".to_string()));
        assert_eq!(menu.target, RegistryValue::RegSz("0".to_string()));

        let snap = create_snapshot_from_plan("RegSz test", &plan);
        assert_eq!(snap.entries.len(), 1);

        let json = serde_json::to_string(&snap).unwrap();
        assert!(json.contains("RegSz"));
        let decoded: Snapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, snap);

        let mut restored = Vec::new();
        let count = rollback_snapshot_with(&decoded, |subkey, val_name, val| {
            restored.push((subkey.to_string(), val_name.to_string(), val));
            Ok(())
        })
        .unwrap();
        assert_eq!(count, 1);
        assert_eq!(restored[0].0, r"Control Panel\Desktop");
        assert_eq!(restored[0].1, "MenuShowDelay");
        assert_eq!(restored[0].2, RegistryValue::RegSz("400".to_string()));
    }
}
