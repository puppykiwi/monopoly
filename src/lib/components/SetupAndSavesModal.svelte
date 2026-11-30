<script lang="ts">
  import type { AnimationSpeed, Difficulty, LocalSettings, SaveMetadata } from "../types";

  interface Props {
    open: boolean;
    settings: LocalSettings;
    saves: SaveMetadata[];
    hasActiveGame: boolean;
    onClose: () => void;
    onStartNewMatch: (settings: LocalSettings) => void;
    onSaveSettings: (settings: LocalSettings) => void;
    onSaveSlot: (slotId: string, label: string) => void;
    onLoadSlot: (slotId: string) => void;
    onDeleteSlot: (slotId: string) => void;
  }

  let {
    open,
    settings,
    saves,
    hasActiveGame,
    onClose,
    onStartNewMatch,
    onSaveSettings,
    onSaveSlot,
    onLoadSlot,
    onDeleteSlot,
  }: Props = $props();

  let activeTab = $state<"new" | "saves" | "settings">("new");
  let draft = $state<LocalSettings>({
    playerName: "Player",
    audioVolume: 70,
    animationSpeed: "normal",
    autoSave: true,
    opponents: [
      { name: "Ava (Easy)", difficulty: "easy" },
      { name: "Marcus (Standard)", difficulty: "medium" },
      { name: "Elena (Cutthroat)", difficulty: "hard" },
    ],
  });
  let saveLabel = $state("Evening Match");

  $effect(() => {
    if (open) {
      draft = structuredClone($state.snapshot(settings));
    }
  });

  function updateDifficulty(idx: number, value: string) {
    draft.opponents[idx].difficulty = value as Difficulty;
  }

  function updateSpeed(value: string) {
    draft.animationSpeed = value as AnimationSpeed;
  }

  function handleSaveSlot() {
    const slug = saveLabel
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-|-$/g, "") || `save-${Date.now()}`;
    onSaveSlot(slug, saveLabel);
  }
</script>

{#if open}
  <div class="backdrop" role="dialog" aria-modal="true" aria-label="Match setup, saves, and settings">
    <div class="modal">
      <header class="modal-header">
        <h2>Match Setup & Local Storage</h2>
        {#if hasActiveGame}
          <button class="ghost" onclick={onClose}>Close</button>
        {/if}
      </header>

      <div class="tabs">
        <button class:active={activeTab === "new"} onclick={() => (activeTab = "new")}>
          New Single-Player Match
        </button>
        <button class:active={activeTab === "saves"} onclick={() => (activeTab = "saves")}>
          Save / Load ({saves.length})
        </button>
        <button class:active={activeTab === "settings"} onclick={() => (activeTab = "settings")}>
          Local Settings
        </button>
      </div>

      {#if activeTab === "new"}
        <div class="panel">
          <p class="fairplay">
            <strong>Fair-Play Guarantee:</strong> AI difficulty adjusts decision-making only—no
            rigged dice, hidden cash, or card peeking.
          </p>

          <label class="field">
            <span>Human Player Name</span>
            <input type="text" bind:value={draft.playerName} maxlength="24" />
          </label>

          <h3>3 Configurable AI Opponents</h3>
          {#each draft.opponents as opp, idx}
            <div class="opp-row">
              <input type="text" bind:value={opp.name} maxlength="24" />
              <select
                value={opp.difficulty}
                onchange={(e) => updateDifficulty(idx, (e.target as HTMLSelectElement).value)}
              >
                <option value="easy">Easy (Casual)</option>
                <option value="medium">Medium (Standard)</option>
                <option value="hard">Hard (Cutthroat)</option>
              </select>
            </div>
          {/each}

          <div class="actions">
            <button class="primary" onclick={() => onStartNewMatch(structuredClone(draft))}>
              Start Local Match (1 vs 3 AI)
            </button>
          </div>
        </div>
      {:else if activeTab === "saves"}
        <div class="panel">
          {#if hasActiveGame}
            <div class="save-bar">
              <input
                type="text"
                bind:value={saveLabel}
                placeholder="Save label..."
                maxlength="40"
              />
              <button class="primary" onclick={handleSaveSlot}>Save Current Match</button>
            </div>
          {/if}

          {#if saves.length === 0}
            <p class="empty">No local save files found in your application data directory yet.</p>
          {:else}
            <ul class="save-list">
              {#each saves as slot (slot.slotId)}
                <li>
                  <div>
                    <strong>{slot.label}</strong>
                    <div class="meta">
                      Turn {slot.turnNumber} · ${slot.humanCash} · {slot.activePlayers} active
                    </div>
                  </div>
                  <div class="slot-actions">
                    <button class="primary" onclick={() => onLoadSlot(slot.slotId)}>Load</button>
                    <button class="danger" onclick={() => onDeleteSlot(slot.slotId)}>Delete</button>
                  </div>
                </li>
              {/each}
            </ul>
          {/if}
        </div>
      {:else}
        <div class="panel">
          <label class="field">
            <span>Audio Volume ({draft.audioVolume}%)</span>
            <input type="range" min="0" max="100" bind:value={draft.audioVolume} />
          </label>

          <label class="field">
            <span>AI Turn & Token Speed</span>
            <select
              value={draft.animationSpeed}
              onchange={(e) => updateSpeed((e.target as HTMLSelectElement).value)}
            >
              <option value="instant">Instant</option>
              <option value="normal">Normal</option>
              <option value="relaxed">Relaxed</option>
            </select>
          </label>

          <label class="checkbox">
            <input type="checkbox" bind:checked={draft.autoSave} />
            <span>Auto-save locally after every turn</span>
          </label>

          <div class="actions">
            <button class="primary" onclick={() => onSaveSettings(structuredClone(draft))}>
              Save Local Settings
            </button>
          </div>
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(2, 6, 23, 0.78);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 40;
    padding: 1rem;
  }

  .modal {
    width: 100%;
    max-width: 560px;
    background: #0f172a;
    border: 1px solid #334155;
    border-radius: 14px;
    padding: 1.25rem;
    color: #e2e8f0;
  }

  .modal-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 1rem;
  }

  h2,
  h3 {
    margin: 0;
  }

  h3 {
    font-size: 0.95rem;
    margin: 0.75rem 0 0.5rem;
    color: #94a3b8;
  }

  .tabs {
    display: flex;
    gap: 0.5rem;
    margin-bottom: 1rem;
  }

  .tabs button {
    flex: 1;
    background: #1e293b;
    color: #cbd5e1;
    border: 1px solid #334155;
    border-radius: 8px;
    padding: 0.5rem;
    cursor: pointer;
    font-weight: 600;
  }

  .tabs button.active {
    background: #0284c7;
    color: #fff;
    border-color: #38bdf8;
  }

  .panel {
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
  }

  .fairplay {
    margin: 0;
    font-size: 0.85rem;
    background: #172554;
    border: 1px solid #1d4ed8;
    padding: 0.65rem 0.75rem;
    border-radius: 8px;
    color: #dbeafe;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
    font-size: 0.85rem;
  }

  .opp-row,
  .save-bar {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 0.5rem;
  }

  input[type="text"],
  select {
    background: #1e293b;
    color: #f8fafc;
    border: 1px solid #334155;
    border-radius: 8px;
    padding: 0.5rem 0.65rem;
  }

  .checkbox {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.9rem;
  }

  .save-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    max-height: 280px;
    overflow-y: auto;
  }

  .save-list li {
    display: flex;
    justify-content: space-between;
    align-items: center;
    background: #1e293b;
    padding: 0.6rem 0.75rem;
    border-radius: 8px;
    border: 1px solid #334155;
  }

  .meta,
  .empty {
    font-size: 0.8rem;
    color: #94a3b8;
  }

  .slot-actions,
  .actions {
    display: flex;
    gap: 0.5rem;
    justify-content: flex-end;
  }

  button.primary {
    background: #0ea5e9;
    color: #0f172a;
    border: none;
    border-radius: 8px;
    padding: 0.55rem 0.9rem;
    font-weight: 700;
    cursor: pointer;
  }

  button.ghost {
    background: transparent;
    color: #94a3b8;
    border: 1px solid #334155;
    border-radius: 8px;
    padding: 0.4rem 0.75rem;
    cursor: pointer;
  }

  button.danger {
    background: #7f1d1d;
    color: #fecaca;
    border: none;
    border-radius: 8px;
    padding: 0.45rem 0.7rem;
    cursor: pointer;
  }
</style>
