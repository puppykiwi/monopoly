use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use capital_street_engine::{GameState, LocalSettings};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::dto::SaveMetadataDto;

#[derive(Serialize, Deserialize)]
struct StoredSaveEnvelope {
    metadata: SaveMetadataDto,
    game_json: String,
}

fn sanitize_slot_id(slot_id: &str) -> Result<String, String> {
    let trimmed = slot_id.trim();
    if trimmed.is_empty() || trimmed.len() > 48 {
        return Err("Save slot name must be 1–48 characters.".into());
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("Save slot ID may only contain letters, numbers, '-' or '_'.".into());
    }
    Ok(trimmed.to_string())
}

fn data_root(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("failed to resolve local app data dir: {e}"))?;
    fs::create_dir_all(&dir).map_err(|e| format!("failed to create app data dir: {e}"))?;
    Ok(dir)
}

fn saves_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = data_root(app)?.join("saves");
    fs::create_dir_all(&dir).map_err(|e| format!("failed to create saves dir: {e}"))?;
    Ok(dir)
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn write_save(
    app: &AppHandle,
    slot_id: &str,
    label: &str,
    game: &GameState,
) -> Result<SaveMetadataDto, String> {
    let clean_id = sanitize_slot_id(slot_id)?;
    let path = saves_dir(app)?.join(format!("{clean_id}.json"));
    let metadata = SaveMetadataDto {
        slot_id: clean_id,
        label: if label.trim().is_empty() {
            "Saved Match".to_string()
        } else {
            label.trim().to_string()
        },
        turn_number: game.turn_number,
        human_cash: game.players.first().map(|p| p.cash).unwrap_or(0),
        active_players: game.active_player_count(),
        saved_at_unix: now_unix(),
    };
    let envelope = StoredSaveEnvelope {
        metadata: metadata.clone(),
        game_json: game.to_json(),
    };
    let payload =
        serde_json::to_string_pretty(&envelope).map_err(|e| format!("encode error: {e}"))?;
    fs::write(path, payload).map_err(|e| format!("failed to write save file: {e}"))?;
    Ok(metadata)
}

pub fn read_save(app: &AppHandle, slot_id: &str) -> Result<GameState, String> {
    let clean_id = sanitize_slot_id(slot_id)?;
    let path = saves_dir(app)?.join(format!("{clean_id}.json"));
    let raw = fs::read_to_string(path).map_err(|e| format!("failed to read save file: {e}"))?;
    let envelope: StoredSaveEnvelope =
        serde_json::from_str(&raw).map_err(|e| format!("corrupt save envelope: {e}"))?;
    GameState::from_json(&envelope.game_json).map_err(|e| format!("corrupt game state: {e}"))
}

pub fn list_saves(app: &AppHandle) -> Result<Vec<SaveMetadataDto>, String> {
    let dir = saves_dir(app)?;
    let mut list = Vec::new();
    let entries = fs::read_dir(dir).map_err(|e| format!("failed to list saves: {e}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(envelope) = serde_json::from_str::<StoredSaveEnvelope>(&raw) {
                list.push(envelope.metadata);
            }
        }
    }
    list.sort_by(|a, b| b.saved_at_unix.cmp(&a.saved_at_unix));
    Ok(list)
}

pub fn remove_save(app: &AppHandle, slot_id: &str) -> Result<(), String> {
    let clean_id = sanitize_slot_id(slot_id)?;
    let path = saves_dir(app)?.join(format!("{clean_id}.json"));
    if path.exists() {
        fs::remove_file(path).map_err(|e| format!("failed to delete save: {e}"))?;
    }
    Ok(())
}

pub fn read_settings(app: &AppHandle) -> Result<LocalSettings, String> {
    let path = data_root(app)?.join("settings.json");
    if !path.exists() {
        return Ok(LocalSettings::default());
    }
    let raw = fs::read_to_string(path).map_err(|e| format!("failed to read settings: {e}"))?;
    LocalSettings::from_json(&raw).map_err(|e| format!("corrupt settings file: {e}"))
}

pub fn write_settings(app: &AppHandle, settings: &LocalSettings) -> Result<(), String> {
    let path = data_root(app)?.join("settings.json");
    fs::write(path, settings.to_json()).map_err(|e| format!("failed to write settings: {e}"))
}
