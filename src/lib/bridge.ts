import { invoke } from "@tauri-apps/api/core";
import type {
  ActionResult,
  GameAction,
  GameSnapshot,
  LocalSettings,
  PlayerConfig,
  SaveMetadata,
} from "./types";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function newMatch(seed: number, players: PlayerConfig[]): Promise<GameSnapshot> {
  return invoke<GameSnapshot>("new_match", { seed, players });
}

export async function getSnapshot(): Promise<GameSnapshot | null> {
  return invoke<GameSnapshot | null>("get_snapshot");
}

export async function dispatchAction(action: GameAction): Promise<ActionResult> {
  return invoke<ActionResult>("dispatch_action", { action });
}

export async function stepAi(): Promise<ActionResult | null> {
  return invoke<ActionResult | null>("step_ai");
}

export async function saveMatch(slotId: string, label: string): Promise<SaveMetadata> {
  return invoke<SaveMetadata>("save_match", { slotId, label });
}

export async function loadMatch(slotId: string): Promise<GameSnapshot> {
  return invoke<GameSnapshot>("load_match", { slotId });
}

export async function listSaves(): Promise<SaveMetadata[]> {
  return invoke<SaveMetadata[]>("list_saves");
}

export async function deleteSave(slotId: string): Promise<void> {
  return invoke<void>("delete_save", { slotId });
}

export async function loadSettings(): Promise<LocalSettings> {
  return invoke<LocalSettings>("load_settings");
}

export async function saveSettings(settings: LocalSettings): Promise<LocalSettings> {
  return invoke<LocalSettings>("save_settings", { settings });
}
