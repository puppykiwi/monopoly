<script lang="ts">
  import { onMount } from "svelte";
  import { PLAYER_COLORS } from "./lib/boardGeometry";
  import * as bridge from "./lib/bridge";
  import BoardSvg from "./lib/components/BoardSvg.svelte";
  import SetupAndSavesModal from "./lib/components/SetupAndSavesModal.svelte";
  import TradeModal from "./lib/components/TradeModal.svelte";
  import type {
    BoardSpace,
    GameAction,
    GameSnapshot,
    LocalSettings,
    PlayerConfig,
    SaveMetadata,
    TradeOffer,
  } from "./lib/types";

  const DEFAULT_SETTINGS: LocalSettings = {
    playerName: "Player",
    audioVolume: 70,
    animationSpeed: "normal",
    autoSave: true,
    opponents: [
      { name: "Ava (Easy)", difficulty: "easy" },
      { name: "Marcus (Standard)", difficulty: "medium" },
      { name: "Elena (Cutthroat)", difficulty: "hard" },
    ],
  };

  let snapshot = $state<GameSnapshot | null>(null);
  let settings = $state<LocalSettings>(structuredClone(DEFAULT_SETTINGS));
  let saves = $state<SaveMetadata[]>([]);
  let eventLog = $state<string[]>([]);
  let selectedSpaceIdx = $state<number | null>(1);
  let setupOpen = $state(true);
  let tradeOpen = $state(false);
  let errorMessage = $state<string | null>(null);
  let bidInput = $state(10);
  let aiBusy = $state(false);
  let runtimeAvailable = $state(true);

  let selectedSpace = $derived<BoardSpace | null>(
    snapshot && selectedSpaceIdx !== null ? snapshot.spaces[selectedSpaceIdx] : null
  );
  let humanPlayer = $derived(snapshot?.players[0] ?? null);
  let isHumanDecision = $derived(snapshot?.activeDecisionMaker === 0);

  function aiDelayMs(): number {
    if (settings.animationSpeed === "instant") return 40;
    if (settings.animationSpeed === "relaxed") return 800;
    return 380;
  }

  function pushEvents(lines: string[]) {
    if (lines.length === 0) return;
    eventLog = [...lines.reverse(), ...eventLog].slice(0, 80);
  }

  onMount(async () => {
    runtimeAvailable = bridge.isTauriRuntime();
    if (!runtimeAvailable) return;
    try {
      settings = await bridge.loadSettings();
      saves = await bridge.listSaves();
      const existing = await bridge.getSnapshot();
      if (existing) {
        snapshot = existing;
        setupOpen = false;
      }
    } catch (err) {
      errorMessage = String(err);
    }
  });

  async function refreshSaves() {
    if (!runtimeAvailable) return;
    saves = await bridge.listSaves();
  }

  async function handleStartNewMatch(nextSettings: LocalSettings) {
    errorMessage = null;
    try {
      settings = await bridge.saveSettings(nextSettings);
      const players: PlayerConfig[] = [
        { name: settings.playerName || "Player", seat: { type: "human" } },
        ...settings.opponents.map((opp) => ({
          name: opp.name,
          seat: { type: "ai" as const, difficulty: opp.difficulty },
        })),
      ];
      const seed = Math.floor(Date.now() % 1_000_000_000);
      snapshot = await bridge.newMatch(seed, players);
      eventLog = ["Started a new offline 1-vs-3 match."];
      setupOpen = false;
      await refreshSaves();
      scheduleAiIfNeeded();
    } catch (err) {
      errorMessage = String(err);
    }
  }

  async function handleSaveSettings(nextSettings: LocalSettings) {
    errorMessage = null;
    try {
      settings = await bridge.saveSettings(nextSettings);
      setupOpen = false;
    } catch (err) {
      errorMessage = String(err);
    }
  }

  async function handleSaveSlot(slotId: string, label: string) {
    errorMessage = null;
    try {
      await bridge.saveMatch(slotId, label);
      await refreshSaves();
    } catch (err) {
      errorMessage = String(err);
    }
  }

  async function handleLoadSlot(slotId: string) {
    errorMessage = null;
    try {
      snapshot = await bridge.loadMatch(slotId);
      eventLog = [`Loaded local save '${slotId}'.`];
      setupOpen = false;
      scheduleAiIfNeeded();
    } catch (err) {
      errorMessage = String(err);
    }
  }

  async function handleDeleteSlot(slotId: string) {
    errorMessage = null;
    try {
      await bridge.deleteSave(slotId);
      await refreshSaves();
    } catch (err) {
      errorMessage = String(err);
    }
  }

  async function sendAction(action: GameAction) {
    errorMessage = null;
    try {
      const result = await bridge.dispatchAction(action);
      snapshot = result.snapshot;
      pushEvents(result.events);
      if (snapshot.phase.type === "auction") {
        bidInput = snapshot.phase.highestBidder !== null ? snapshot.phase.currentBid + 10 : 10;
      }
      scheduleAiIfNeeded();
    } catch (err) {
      errorMessage = String(err);
    }
  }

  function scheduleAiIfNeeded() {
    if (!snapshot || aiBusy) return;
    if (snapshot.activeDecisionMaker === null || snapshot.activeDecisionMaker === 0) return;

    aiBusy = true;
    setTimeout(async () => {
      try {
        const res = await bridge.stepAi();
        if (res) {
          snapshot = res.snapshot;
          pushEvents(res.events);
          if (snapshot.phase.type === "auction") {
            bidInput = snapshot.phase.highestBidder !== null ? snapshot.phase.currentBid + 10 : 10;
          }
        }
      } catch (err) {
        errorMessage = String(err);
      } finally {
        aiBusy = false;
        if (snapshot && snapshot.activeDecisionMaker !== null && snapshot.activeDecisionMaker !== 0) {
          scheduleAiIfNeeded();
        }
      }
    }, aiDelayMs());
  }

  function handleProposeTrade(offer: TradeOffer) {
    void sendAction({ type: "proposeTrade", offer });
  }
</script>

<main class="app">
  <header class="topbar">
    <div>
      <h1>Capital Street</h1>
      <span class="badge">Offline Local Play · 1 Human vs 3 AI</span>
    </div>
    <div class="topbar-actions">
      {#if snapshot}
        <button class="secondary" onclick={() => (tradeOpen = true)} disabled={!isHumanDecision || (snapshot.phase.type !== "awaitingRoll" && snapshot.phase.type !== "turnComplete")}>
          Propose Trade
        </button>
      {/if}
      <button class="secondary" onclick={() => (setupOpen = true)}>
        Menu / Saves / Settings
      </button>
    </div>
  </header>

  {#if !runtimeAvailable}
    <section class="notice">
      <h2>Tauri Desktop Runtime Required</h2>
      <p>
        Run <code>npm run tauri dev</code> to launch the native desktop shell with the Rust game
        engine and local filesystem save storage.
      </p>
    </section>
  {/if}

  {#if errorMessage}
    <div class="error-banner" role="alert">
      <span>{errorMessage}</span>
      <button onclick={() => (errorMessage = null)}>Dismiss</button>
    </div>
  {/if}

  {#if snapshot}
    <div class="workspace">
      <section class="board-pane">
        <BoardSvg
          {snapshot}
          {selectedSpaceIdx}
          onSelectSpace={(idx) => (selectedSpaceIdx = idx)}
        />
      </section>

      <aside class="hud-pane">
        <!-- Contextual Action Panel -->
        <section class="card">
          <h2>Turn Controls</h2>

          {#if snapshot.phase.type === "gameOver"}
            <div class="victory">
              <h3>Match Complete!</h3>
              <p>Winner: <strong>{snapshot.players[snapshot.phase.winner].name}</strong></p>
              <button class="primary" onclick={() => (setupOpen = true)}>New Match</button>
            </div>
          {:else if snapshot.phase.type === "awaitingRoll" && isHumanDecision}
            <div class="btn-group">
              <button class="primary" onclick={() => sendAction({ type: "rollDice" })}>
                Roll Dice
              </button>
              {#if humanPlayer?.inJail}
                <button
                  class="secondary"
                  disabled={(humanPlayer?.cash ?? 0) < 50}
                  onclick={() => sendAction({ type: "payJailBail" })}
                >
                  Pay $50 Bail
                </button>
                {#if (humanPlayer?.jailCards ?? 0) > 0}
                  <button class="secondary" onclick={() => sendAction({ type: "useJailCard" })}>
                    Use Release Card
                  </button>
                {/if}
              {/if}
            </div>
          {:else if snapshot.phase.type === "awaitingBuyOrAuction" && isHumanDecision}
            {@const space = snapshot.spaces[snapshot.phase.spaceIdx]}
            <p class="prompt">
              Landed on <strong>{space.name}</strong> (${space.price}). Buy or auction?
            </p>
            <div class="btn-group">
              <button
                class="primary"
                disabled={(humanPlayer?.cash ?? 0) < (space.price ?? 0)}
                onclick={() => sendAction({ type: "buyProperty" })}
              >
                Buy (${space.price})
              </button>
              <button class="secondary" onclick={() => sendAction({ type: "declineProperty" })}>
                Start Auction
              </button>
            </div>
          {:else if snapshot.phase.type === "auction"}
            {@const space = snapshot.spaces[snapshot.phase.spaceIdx]}
            <p class="prompt">
              Auction: <strong>{space.name}</strong> · High Bid:
              <strong>${snapshot.phase.currentBid}</strong>
              ({snapshot.phase.highestBidder !== null
                ? snapshot.players[snapshot.phase.highestBidder].name
                : "None"})
            </p>
            {#if snapshot.phase.currentBidder === 0}
              <div class="auction-controls">
                <input type="number" min={snapshot.phase.currentBid + 1} bind:value={bidInput} />
                <button
                  class="primary"
                  onclick={() => sendAction({ type: "placeBid", bidder: 0, amount: bidInput })}
                >
                  Bid
                </button>
                <button
                  class="secondary"
                  onclick={() => sendAction({ type: "passAuction", bidder: 0 })}
                >
                  Pass
                </button>
              </div>
            {:else}
              <p class="muted">
                Waiting for {snapshot.players[snapshot.phase.currentBidder].name}...
              </p>
            {/if}
          {:else if snapshot.phase.type === "awaitingDebtResolution" && snapshot.phase.debtor === 0}
            <p class="prompt danger-text">
              You owe <strong>${snapshot.phase.amountOwed}</strong>.
              Mortgage properties or sell buildings below to cover debt.
            </p>
            <div class="btn-group">
              <button
                class="primary"
                disabled={(humanPlayer?.cash ?? 0) < snapshot.phase.amountOwed}
                onclick={() => sendAction({ type: "payDebt" })}
              >
                Pay ${snapshot.phase.amountOwed}
              </button>
              <button
                class="danger"
                disabled={snapshot.phase.canCoverWithAssets}
                onclick={() => sendAction({ type: "declareBankruptcy" })}
              >
                Declare Bankruptcy
              </button>
            </div>
          {:else if snapshot.phase.type === "awaitingTradeResponse" && snapshot.phase.offer.to === 0}
            {@const offer = snapshot.phase.offer}
            <p class="prompt">
              <strong>{snapshot.players[offer.from].name}</strong> offered a trade:
              +${offer.offerCash} / {offer.offerProperties.length} prop(s) for
              ${offer.requestCash} / {offer.requestProperties.length} prop(s).
            </p>
            <div class="btn-group">
              <button class="primary" onclick={() => sendAction({ type: "acceptTrade" })}>
                Accept Trade
              </button>
              <button class="danger" onclick={() => sendAction({ type: "rejectTrade" })}>
                Decline
              </button>
            </div>
          {:else if snapshot.phase.type === "turnComplete" && isHumanDecision}
            <button class="primary" onclick={() => sendAction({ type: "endTurn" })}>
              End Turn
            </button>
          {:else}
            <p class="muted">
              {snapshot.activeDecisionMaker !== null
                ? `${snapshot.players[snapshot.activeDecisionMaker].name} is thinking...`
                : "Resolving..."}
            </p>
          {/if}
        </section>

        <!-- Player Roster -->
        <section class="card">
          <h2>Players</h2>
          <div class="players-grid">
            {#each snapshot.players as p (p.id)}
              <div
                class="player-row"
                class:active={snapshot.currentPlayer === p.id}
                class:bankrupt={p.bankrupt}
              >
                <div class="player-name">
                  <span class="dot" style={`background:${PLAYER_COLORS[p.id]}`}></span>
                  <strong>{p.name}</strong>
                  <span class="tag">
                    {p.seat.type === "human" ? "Human" : p.seat.difficulty}
                  </span>
                </div>
                <div class="player-stats">
                  <span>${p.cash}</span>
                  <span class="muted">Net ${p.netWorth}</span>
                  {#if p.inJail}<span class="jail-tag">JAIL</span>{/if}
                  {#if p.bankrupt}<span class="bankrupt-tag">OUT</span>{/if}
                </div>
              </div>
            {/each}
          </div>
        </section>

        <!-- Deed Inspector & Asset Manager -->
        {#if selectedSpace}
          <section class="card">
            <h2>{selectedSpace.name}</h2>
            {#if selectedSpace.price}
              <div class="deed-meta">
                <span>Price: ${selectedSpace.price}</span>
                <span>Mortgage: ${selectedSpace.mortgageValue}</span>
                <span>
                  Owner:
                  {selectedSpace.ownerId !== null
                    ? snapshot.players[selectedSpace.ownerId].name
                    : "Unowned"}
                </span>
              </div>
              {#if selectedSpace.rents}
                <div class="rent-table">
                  <span>Base ${selectedSpace.rents[0]}</span>
                  <span>1H ${selectedSpace.rents[1]}</span>
                  <span>2H ${selectedSpace.rents[2]}</span>
                  <span>3H ${selectedSpace.rents[3]}</span>
                  <span>4H ${selectedSpace.rents[4]}</span>
                  <span>Hotel ${selectedSpace.rents[5]}</span>
                </div>
              {/if}

              {#if selectedSpace.ownerId === 0}
                <div class="btn-group">
                  {#if selectedSpace.colorGroup}
                    <button
                      class="secondary"
                      onclick={() =>
                        sendAction({ type: "buildHouse", spaceIdx: selectedSpace.index })
                      }
                    >
                      Build (+${selectedSpace.houseCost})
                    </button>
                    <button
                      class="secondary"
                      onclick={() =>
                        sendAction({ type: "sellBuilding", spaceIdx: selectedSpace.index })
                      }
                    >
                      Sell Bldg
                    </button>
                  {/if}
                  {#if !selectedSpace.mortgaged}
                    <button
                      class="secondary"
                      onclick={() =>
                        sendAction({ type: "mortgageProperty", spaceIdx: selectedSpace.index })
                      }
                    >
                      Mortgage (+${selectedSpace.mortgageValue})
                    </button>
                  {:else}
                    <button
                      class="secondary"
                      onclick={() =>
                        sendAction({ type: "unmortgageProperty", spaceIdx: selectedSpace.index })
                      }
                    >
                      Unmortgage (-${selectedSpace.unmortgageCost})
                    </button>
                  {/if}
                </div>
              {/if}
            {:else}
              <p class="muted">Special board space ({selectedSpace.kind}).</p>
            {/if}
          </section>
        {/if}

        <!-- Event Log -->
        <section class="card log-card">
          <h2>Match Log</h2>
          <ul class="event-log">
            {#each eventLog as line}
              <li>{line}</li>
            {/each}
          </ul>
        </section>
      </aside>
    </div>
  {/if}

  <SetupAndSavesModal
    open={setupOpen}
    {settings}
    {saves}
    hasActiveGame={snapshot !== null}
    onClose={() => (setupOpen = false)}
    onStartNewMatch={handleStartNewMatch}
    onSaveSettings={handleSaveSettings}
    onSaveSlot={handleSaveSlot}
    onLoadSlot={handleLoadSlot}
    onDeleteSlot={handleDeleteSlot}
  />

  {#if snapshot}
    <TradeModal
      open={tradeOpen}
      {snapshot}
      onClose={() => (tradeOpen = false)}
      onPropose={handleProposeTrade}
    />
  {/if}
</main>

<style>
  .app {
    max-width: 1380px;
    margin: 0 auto;
    padding: 0.9rem 1.25rem;
  }

  .topbar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 0.85rem;
    gap: 1rem;
  }

  h1 {
    margin: 0;
    font-size: 1.35rem;
  }

  h2 {
    margin: 0 0 0.6rem;
    font-size: 0.95rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: #94a3b8;
  }

  .badge {
    font-size: 0.78rem;
    color: #38bdf8;
  }

  .topbar-actions {
    display: flex;
    gap: 0.5rem;
  }

  .workspace {
    display: grid;
    grid-template-columns: minmax(480px, 1fr) 390px;
    gap: 1rem;
    align-items: start;
  }

  .board-pane {
    display: flex;
    justify-content: center;
  }

  .hud-pane {
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
  }

  .card {
    background: #111c33;
    border: 1px solid #253654;
    border-radius: 12px;
    padding: 0.85rem;
  }

  .players-grid {
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
  }

  .player-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 0.45rem 0.6rem;
    border-radius: 8px;
    background: #0f172a;
    border: 1px solid transparent;
  }

  .player-row.active {
    border-color: #38bdf8;
  }

  .player-row.bankrupt {
    opacity: 0.45;
  }

  .player-name,
  .player-stats {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    font-size: 0.85rem;
  }

  .dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
  }

  .tag,
  .jail-tag,
  .bankrupt-tag {
    font-size: 0.7rem;
    padding: 0.1rem 0.35rem;
    border-radius: 4px;
    background: #1e293b;
    color: #94a3b8;
    text-transform: uppercase;
  }

  .jail-tag {
    background: #78350f;
    color: #fde68a;
  }

  .bankrupt-tag {
    background: #7f1d1d;
    color: #fecaca;
  }

  .deed-meta,
  .rent-table {
    display: flex;
    flex-wrap: wrap;
    gap: 0.45rem 0.75rem;
    font-size: 0.8rem;
    margin-bottom: 0.6rem;
    color: #cbd5e1;
  }

  .btn-group,
  .auction-controls {
    display: flex;
    flex-wrap: wrap;
    gap: 0.45rem;
  }

  .auction-controls input {
    width: 90px;
    background: #0f172a;
    color: #f8fafc;
    border: 1px solid #334155;
    border-radius: 8px;
    padding: 0.4rem 0.5rem;
  }

  button.primary {
    background: #0ea5e9;
    color: #0f172a;
    border: none;
    border-radius: 8px;
    padding: 0.5rem 0.85rem;
    font-weight: 700;
    cursor: pointer;
  }

  button.secondary {
    background: #1e293b;
    color: #e2e8f0;
    border: 1px solid #334155;
    border-radius: 8px;
    padding: 0.45rem 0.75rem;
    font-weight: 600;
    cursor: pointer;
  }

  button.danger {
    background: #991b1b;
    color: #fee2e2;
    border: none;
    border-radius: 8px;
    padding: 0.45rem 0.75rem;
    font-weight: 700;
    cursor: pointer;
  }

  button:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .prompt {
    margin: 0 0 0.6rem;
    font-size: 0.88rem;
  }

  .danger-text {
    color: #fca5a5;
  }

  .muted {
    margin: 0;
    color: #94a3b8;
    font-size: 0.82rem;
  }

  .error-banner,
  .notice {
    background: #450a0a;
    border: 1px solid #b91c1c;
    color: #fecaca;
    padding: 0.65rem 0.9rem;
    border-radius: 8px;
    margin-bottom: 0.75rem;
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .notice {
    background: #172554;
    border-color: #1d4ed8;
    color: #dbeafe;
    display: block;
  }

  .event-log {
    margin: 0;
    padding-left: 1rem;
    max-height: 210px;
    overflow-y: auto;
    font-size: 0.8rem;
    color: #cbd5e1;
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }

  @media (max-width: 980px) {
    .workspace {
      grid-template-columns: 1fr;
    }
  }
</style>
