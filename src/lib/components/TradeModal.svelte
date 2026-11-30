<script lang="ts">
  import type { GameSnapshot, TradeOffer } from "../types";

  interface Props {
    open: boolean;
    snapshot: GameSnapshot;
    onClose: () => void;
    onPropose: (offer: TradeOffer) => void;
  }

  let { open, snapshot, onClose, onPropose }: Props = $props();

  let targetId = $state(1);
  let offerCash = $state(0);
  let requestCash = $state(0);
  let offerProps = $state<number[]>([]);
  let requestProps = $state<number[]>([]);

  let opponents = $derived(snapshot.players.filter((p) => p.id !== 0 && !p.bankrupt));
  let humanProps = $derived(snapshot.spaces.filter((s) => s.ownerId === 0 && s.buildings === 0));
  let targetProps = $derived(
    snapshot.spaces.filter((s) => s.ownerId === targetId && s.buildings === 0)
  );

  $effect(() => {
    if (open && opponents.length > 0 && !opponents.some((o) => o.id === targetId)) {
      targetId = opponents[0].id;
    }
  });

  function toggle(list: number[], id: number): number[] {
    return list.includes(id) ? list.filter((x) => x !== id) : [...list, id];
  }

  function submit() {
    onPropose({
      from: 0,
      to: targetId,
      offerProperties: offerProps,
      requestProperties: requestProps,
      offerCash: Math.max(0, Number(offerCash) || 0),
      requestCash: Math.max(0, Number(requestCash) || 0),
      offerJailCards: 0,
      requestJailCards: 0,
    });
    offerProps = [];
    requestProps = [];
    offerCash = 0;
    requestCash = 0;
    onClose();
  }
</script>

{#if open}
  <div class="backdrop" role="dialog" aria-modal="true" aria-label="Propose Property Trade">
    <div class="modal">
      <header class="modal-header">
        <h2>Propose Trade</h2>
        <button class="ghost" onclick={onClose}>Cancel</button>
      </header>

      <label class="field">
        <span>Trade Partner</span>
        <select bind:value={targetId}>
          {#each opponents as opp}
            <option value={opp.id}>{opp.name} (${opp.cash})</option>
          {/each}
        </select>
      </label>

      <div class="cols">
        <div>
          <h4>You Offer</h4>
          <label class="field">
            <span>Cash ($0–${snapshot.players[0].cash})</span>
            <input type="number" min="0" max={snapshot.players[0].cash} bind:value={offerCash} />
          </label>
          <div class="prop-list">
            {#each humanProps as prop}
              <label class="prop-item">
                <input
                  type="checkbox"
                  checked={offerProps.includes(prop.index)}
                  onchange={() => (offerProps = toggle(offerProps, prop.index))}
                />
                <span>{prop.name} (${prop.price})</span>
              </label>
            {/each}
          </div>
        </div>

        <div>
          <h4>You Request</h4>
          <label class="field">
            <span>Cash ($0–${snapshot.players[targetId]?.cash ?? 0})</span>
            <input
              type="number"
              min="0"
              max={snapshot.players[targetId]?.cash ?? 0}
              bind:value={requestCash}
            />
          </label>
          <div class="prop-list">
            {#each targetProps as prop}
              <label class="prop-item">
                <input
                  type="checkbox"
                  checked={requestProps.includes(prop.index)}
                  onchange={() => (requestProps = toggle(requestProps, prop.index))}
                />
                <span>{prop.name} (${prop.price})</span>
              </label>
            {/each}
          </div>
        </div>
      </div>

      <div class="actions">
        <button class="primary" onclick={submit}>Send Offer</button>
      </div>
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
    max-width: 620px;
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
    margin-bottom: 0.75rem;
  }

  h2,
  h4 {
    margin: 0;
  }

  .cols {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 1rem;
    margin: 0.75rem 0;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    font-size: 0.85rem;
    margin-bottom: 0.5rem;
  }

  input[type="number"],
  select {
    background: #1e293b;
    color: #f8fafc;
    border: 1px solid #334155;
    border-radius: 8px;
    padding: 0.45rem 0.6rem;
  }

  .prop-list {
    max-height: 180px;
    overflow-y: auto;
    border: 1px solid #334155;
    border-radius: 8px;
    padding: 0.4rem;
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
  }

  .prop-item {
    display: flex;
    gap: 0.45rem;
    font-size: 0.82rem;
    align-items: center;
  }

  .actions {
    display: flex;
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
</style>
