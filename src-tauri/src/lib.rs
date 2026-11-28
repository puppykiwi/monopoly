mod dto;

use std::sync::Mutex;

use capital_street_engine::{GameState, PlayerConfig};
use dto::GameSnapshot;
use tauri::State;

struct AppEngineState(Mutex<Option<GameState>>);

#[tauri::command]
fn new_match(
    state: State<'_, AppEngineState>,
    seed: u64,
    players: Vec<dto::PlayerConfigDto>,
) -> Result<GameSnapshot, String> {
    let configs: Vec<PlayerConfig> = players.into_iter().map(Into::into).collect();
    let game = GameState::new(seed, configs).map_err(|e| format!("{e:?}"))?;
    let snapshot = GameSnapshot::from(&game);
    let mut guard = state.0.lock().map_err(|_| "Engine state poisoned")?;
    *guard = Some(game);
    Ok(snapshot)
}

#[tauri::command]
fn get_snapshot(state: State<'_, AppEngineState>) -> Result<Option<GameSnapshot>, String> {
    let guard = state.0.lock().map_err(|_| "Engine state poisoned")?;
    Ok(guard.as_ref().map(GameSnapshot::from))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppEngineState(Mutex::new(None)))
        .invoke_handler(tauri::generate_handler![new_match, get_snapshot])
        .run(tauri::generate_context!())
        .expect("error while running Capital Street desktop application");
}
