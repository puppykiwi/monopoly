mod dto;
mod local_fs;

use std::sync::Mutex;

use capital_street_engine::{step_ai_once, GameState, LocalSettings, PlayerConfig};
use dto::{
    format_event, ActionResultDto, GameActionDto, GameSnapshot, LocalSettingsDto, PlayerConfigDto,
    SaveMetadataDto,
};
use tauri::{AppHandle, State};

struct AppEngineState(Mutex<Option<GameState>>);

fn maybe_autosave(app: &AppHandle, game: &GameState) {
    if let Ok(settings) = local_fs::read_settings(app) {
        if settings.auto_save {
            let _ = local_fs::write_save(app, "autosave", "Auto-Save", game);
        }
    }
}

#[tauri::command]
fn new_match(
    app: AppHandle,
    state: State<'_, AppEngineState>,
    seed: u64,
    players: Vec<PlayerConfigDto>,
) -> Result<GameSnapshot, String> {
    let configs: Vec<PlayerConfig> = players.into_iter().map(Into::into).collect();
    let game = GameState::new(seed, configs).map_err(|e| format!("{e:?}"))?;
    let snapshot = GameSnapshot::from(&game);
    maybe_autosave(&app, &game);
    let mut guard = state.0.lock().map_err(|_| "Engine state poisoned")?;
    *guard = Some(game);
    Ok(snapshot)
}

#[tauri::command]
fn get_snapshot(state: State<'_, AppEngineState>) -> Result<Option<GameSnapshot>, String> {
    let guard = state.0.lock().map_err(|_| "Engine state poisoned")?;
    Ok(guard.as_ref().map(GameSnapshot::from))
}

#[tauri::command]
fn dispatch_action(
    app: AppHandle,
    state: State<'_, AppEngineState>,
    action: GameActionDto,
) -> Result<ActionResultDto, String> {
    let mut guard = state.0.lock().map_err(|_| "Engine state poisoned")?;
    let game = guard.as_mut().ok_or("No active match")?;
    let actor = game
        .active_decision_maker()
        .map(|p| p.0)
        .unwrap_or(game.current_player.0);
    let is_end_turn = matches!(action, GameActionDto::EndTurn);
    let events = game
        .apply_action(action.into())
        .map_err(|e| format!("{e:?}"))?;
    let formatted: Vec<String> = events.iter().map(|ev| format_event(game, ev)).collect();
    if is_end_turn {
        maybe_autosave(&app, game);
    }
    Ok(ActionResultDto {
        actor,
        snapshot: GameSnapshot::from(&*game),
        events: formatted,
    })
}

#[tauri::command]
fn step_ai(
    app: AppHandle,
    state: State<'_, AppEngineState>,
) -> Result<Option<ActionResultDto>, String> {
    let mut guard = state.0.lock().map_err(|_| "Engine state poisoned")?;
    let game = guard.as_mut().ok_or("No active match")?;
    let Some((actor, action, events)) = step_ai_once(game).map_err(|e| format!("{e:?}"))? else {
        return Ok(None);
    };
    let formatted: Vec<String> = events.iter().map(|ev| format_event(game, ev)).collect();
    if matches!(action, capital_street_engine::GameAction::EndTurn) {
        maybe_autosave(&app, game);
    }
    Ok(Some(ActionResultDto {
        actor: actor.0,
        snapshot: GameSnapshot::from(&*game),
        events: formatted,
    }))
}

#[tauri::command]
fn save_match(
    app: AppHandle,
    state: State<'_, AppEngineState>,
    slot_id: String,
    label: String,
) -> Result<SaveMetadataDto, String> {
    let guard = state.0.lock().map_err(|_| "Engine state poisoned")?;
    let game = guard.as_ref().ok_or("No active match")?;
    local_fs::write_save(&app, &slot_id, &label, game)
}

#[tauri::command]
fn load_match(
    state: State<'_, AppEngineState>,
    app: AppHandle,
    slot_id: String,
) -> Result<GameSnapshot, String> {
    let game = local_fs::read_save(&app, &slot_id)?;
    let snapshot = GameSnapshot::from(&game);
    let mut guard = state.0.lock().map_err(|_| "Engine state poisoned")?;
    *guard = Some(game);
    Ok(snapshot)
}

#[tauri::command]
fn list_saves(app: AppHandle) -> Result<Vec<SaveMetadataDto>, String> {
    local_fs::list_saves(&app)
}

#[tauri::command]
fn delete_save(app: AppHandle, slot_id: String) -> Result<(), String> {
    local_fs::remove_save(&app, &slot_id)
}

#[tauri::command]
fn load_settings(app: AppHandle) -> Result<LocalSettingsDto, String> {
    let settings = local_fs::read_settings(&app)?;
    Ok(LocalSettingsDto::from(&settings))
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: LocalSettingsDto) -> Result<LocalSettingsDto, String> {
    let engine_settings: LocalSettings = settings.into();
    local_fs::write_settings(&app, &engine_settings)?;
    Ok(LocalSettingsDto::from(&engine_settings))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppEngineState(Mutex::new(None)))
        .invoke_handler(tauri::generate_handler![
            new_match,
            get_snapshot,
            dispatch_action,
            step_ai,
            save_match,
            load_match,
            list_saves,
            delete_save,
            load_settings,
            save_settings
        ])
        .run(tauri::generate_context!())
        .expect("error while running Capital Street desktop application");
}
