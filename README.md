# Capital Street — Native Single-Player Property Board Game

A native, offline-first, single-player Monopoly-style desktop board game featuring **1 human player** against **3 configurable AI opponents**. Built for fast, deterministic, local-only gameplay with zero network dependencies.

---

## Project Goal & Scope

The goal of this project is to deliver a faithful, responsive, classic property-trading board game as a standalone native desktop application:

- **Single-Player Only:** Every match pits **1 human player** against **3 AI opponents** (4 total seats).
- **100% Local Execution:** All game state, AI decision-making, dice RNG, settings, and save files run and persist strictly on the user's machine.
- **No Network Dependency:** Plays cleanly offline with no external API calls, telemetry, or remote asset fetching.
- **Local Persistence:** Ongoing matches, user preferences, and per-slot AI configurations are stored locally in the OS application data directory (e.g., JSON/SQLite via native app-data paths).

---

## Native Desktop Stack

This project targets **Tauri v2** with **Rust** for the core engine and **TypeScript + Svelte** for the desktop UI:

| Layer | Technology | Responsibility |
| :--- | :--- | :--- |
| **Native Shell & Packaging** | **Tauri v2** | Lightweight native windowing, OS menus, local filesystem access, and native installers (`.deb`/`.AppImage`, `.dmg`, `.msi`/`.exe`) without bundling Chromium. |
| **Core Engine & AI** | **Rust** | Deterministic 40-space state machine, rule validation, auction/bankruptcy resolution, seeded RNG, AI heuristics, and local save/load serialization. |
| **User Interface** | **TypeScript + Svelte** | Reactive 2D/SVG board rendering, player HUD, property deeds, build/mortgage modals, animated token movement, and local audio cues. |

### Why Tauri + Rust + TypeScript/Svelte?

- **Small native footprint:** Uses the OS WebView rather than shipping a full browser binary or container.
- **Strict rule integrity:** Keeping all game rules, turn transitions, and AI evaluation in Rust prevents UI desyncs and makes headless simulation testing fast.
- **Clean IPC boundary:** Svelte renders snapshots emitted by Rust and dispatches typed player actions (`RollDice`, `BuyProperty`, `PlaceBid`, `BuildHouse`, etc.).

### Current Repository Layout

The workspace uses a clean split between the Svelte + TypeScript UI, the Tauri v2 desktop shell, and the zero-dependency Rust core engine crate:

```text
.
├── package.json            # Vite + Svelte 5 + TypeScript + Tauri CLI config
├── index.html
├── src/                    # Svelte 5 + TypeScript UI (BoardSvg, HUD, Trade/Setup/Saves modals)
├── src-tauri/
│   ├── crates/
│   │   └── engine/         # Pure-Rust core engine, AI policies, and JSON save/settings storage
│   │       ├── Cargo.toml
│   │       └── src/        # ai, board, cards, engine, rng, storage, types, tests
│   ├── capabilities/
│   ├── src/                # Tauri v2 commands, DTOs, local_fs persistence, and entrypoint
│   ├── Cargo.toml
│   └── tauri.conf.json
└── README.md
```

---

## MVP Feature Map

All core mechanics required for a complete, playable match from initial roll to victory:

1. **Board Movement & Turn Flow**
   - Classic 40-space loop: 22 color-grouped streets, 4 transit stations (railroads), 2 utilities, GO, Jail / Just Visiting, Free Parking, Go to Jail, 2 tax spaces, and Chance / Community Chest spaces.
   - Two 6-sided dice (`2d6`); doubles grant an extra roll (up to two consecutive doubles; a third consecutive double sends the player directly to Jail).
   - Passing or landing on GO awards the standard salary payout.

2. **Property Purchasing**
   - Landing on an unowned street, transit station, or utility lets the active player buy it at listed price.
   - Unmortgaged ownership establishes eligibility for rent collection and color-set monopolies.

3. **Auctions**
   - Declining to buy (or lacking funds to buy) an unowned property immediately triggers an open auction among all solvent players.
   - Supports sequential/round-robin bidding with configurable minimum increments until all other bidders pass.

4. **Rent Calculation**
   - **Streets:** Base rent, doubled unimproved rent when holding the full color group, and escalated rent for 1–4 houses or a hotel.
   - **Transit Stations (Railroads):** Scales by total unmortgaged stations owned by the landlord (`1 / 2 / 3 / 4`).
   - **Utilities:** Calculated from the triggering dice total multiplied by `4×` (one utility) or `10×` (both utilities).
   - **Mortgaged Properties:** Collect `$0` rent while mortgaged.

5. **Cards (Chance & Community Chest)**
   - Separate shuffled decks with discard cycling back to the bottom.
   - Supports cash gains/losses, movement (forward/backward/nearest transit or utility, GO, Jail), per-building repair assessments, player-to-player transfers, and holding/using *Get Out of Jail Free* cards.

6. **Building, Mortgaging & Asset Management**
   - **Even-Building Rule:** Houses must be distributed evenly across all properties in a completed, unmortgaged color set (no property may be more than 1 house ahead of another in the group).
   - **Limited Bank Supply:** Enforces finite bank inventory (e.g., 32 houses and 12 hotels); upgrades to a hotel return 4 houses to the bank.
   - **Mortgaging & Selling Back:** Buildings sell back evenly at 50% cost; unimproved properties mortgage for 50% of face value and unmortgage for 110% (mortgage value + 10% interest).

7. **Jail Mechanics**
   - Entered by landing on *Go to Jail*, drawing a Jail card, or rolling 3 consecutive doubles.
   - Exited by rolling doubles (up to 3 attempts), paying the bail fee before rolling, or redeeming a *Get Out of Jail Free* card. Failing to roll doubles on the 3rd attempt forces bail payment and immediate movement by that roll.

8. **Bankruptcy & Liquidation**
   - When a player owes more than their cash on hand, they enter a mandatory debt-resolution state to sell buildings, mortgage properties, or trade/liquidate assets.
   - If total recoverable value cannot cover the debt, the player is eliminated: assets transfer to the creditor (or return unmortgaged/auctioned via the bank if owed to the bank).

9. **Victory & Match Summary**
   - The match ends immediately when 3 of the 4 players are bankrupt, declaring the last solvent player the winner.
   - Displays final net worth, turns elapsed, properties held, and key match statistics.

10. **Local Persistence & Settings**
    - Auto-save at turn boundaries plus manual named save slots.
    - Persistent local settings for audio volume, animation speed, rule toggles (if any), and default AI opponent lineups.

---

## AI Opponents & Difficulty Design

Each of the 3 AI opponents can be configured independently before a match (name, token, and difficulty level).

> **Fair-Play Guarantee:** Difficulty affects **opponent decision-making only**. AI players never receive rigged dice rolls, hidden starting cash, discounted prices, free buildings, or knowledge of upcoming shuffled cards. Every seat operates under identical rules and probabilities.

| Difficulty | Decision Profile |
| :--- | :--- |
| **Easy** *(Casual)* | Conservative and reactive. Buys affordable properties inconsistently, drops out of auctions early near face value, hoards cash instead of upgrading sets aggressively, rarely initiates strategic trades, and pays Jail bail immediately regardless of board risk. |
| **Medium** *(Standard)* | Balanced and rule-aware. Buys most landed properties while keeping a modest emergency cash buffer, bids up to fair value (and higher to block monopolies), builds houses evenly to 3-house sweet spots when cash permits, and adjusts Jail exit timing based on early vs. late game board danger. |
| **Hard** *(Cutthroat)* | Expected-value driven. Prioritizes high-ROI color groups (e.g., orange/red), aggressively contests monopoly-completing auctions, calculates safe minimum liquidity from opponent rent threats before building to 3–4 houses, leverages *housing shortages* intentionally, mortgages low-yield assets to fund high-rent upgrades, and stays in Jail late-game to avoid opponent-owned corridors. |

---

## Original Artwork & IP Guidance

To keep the project legally clean and suitable for open distribution, **all visual, textual, and audio assets must be original**:

- **No Trademarked Names or Mascots:** Do not use *Monopoly*, *Hasbro*, *Mr. Monopoly / Rich Uncle Pennybags*, or official board street names/logos. Create an original city theme (e.g., *Capital Street*, *Harbor District*, *Foundry Row*) and original token designs.
- **Original Card Copy & Mechanics Text:** Write fresh, clear flavor text and instructions for all event cards rather than copying copyrighted card prose.
- **Consistent Vector Artwork:** Author board tiles, title deeds, player tokens, houses/hotels, and dice as crisp SVGs so the UI scales cleanly across HiDPI displays.
- **Local Audio Assets:** Bundle royalty-free (CC0 / MIT / self-authored) or Web Audio API synthesized sound effects directly in `assets/`—never hotlink external audio or fonts.
- **Asset Provenance:** Track every third-party font, icon, or sound file's license in an `ASSETS.md` manifest before shipping binaries.

---

## Installation & Native Build Commands

### 1. Prerequisites

- **Rust** (stable toolchain via [`rustup`](https://rustup.rs/)): `rustc`, `cargo`
- **Node.js** (LTS `>= 20`) and `npm` (or `pnpm`)
- **Tauri v2 System Dependencies** (required to compile/run the full desktop shell):
  - **Linux (Debian/Ubuntu):** `build-essential`, `curl`, `wget`, `file`, `libxdo-dev`, `libssl-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libwebkit2gtk-4.1-dev`
  - **macOS:** Xcode Command Line Tools (`xcode-select --install`)
  - **Windows:** Microsoft C++ Build Tools and WebView2 Runtime

### 2. Run Core Engine Unit Tests (Zero External Dependencies)

The pure-Rust game engine crate builds and runs offline without system WebKit/GTK headers:

```bash
cargo test --manifest-path src-tauri/crates/engine/Cargo.toml
```

### 3. Install Frontend & Tauri Dependencies

```bash
# Install frontend packages
npm install

# Fetch Tauri & serde crates
cargo fetch --manifest-path src-tauri/Cargo.toml
```

### 4. Run in Native Development Mode

```bash
npm run tauri dev
```

This compiles the Rust backend, launches the Vite/Svelte dev server locally, and opens the native desktop window with hot reload.

### 5. Build Native Release Installers

```bash
npm run tauri build
```

Outputs platform-native executables and installers under `src-tauri/target/release/bundle/`.

---

## Testing Strategy

Because multiplayer and cloud state are out of scope, quality relies heavily on deterministic engine tests and AI soak simulations:

1. **Rust Engine Unit & Rule Tests (`cargo test --manifest-path src-tauri/crates/engine/Cargo.toml`)**
   - Dice rolling, consecutive-doubles-to-Jail, and GO salary triggers.
   - Rent tables across unimproved, monopoly, house/hotel, transit, utility, and mortgaged states.
   - Even-building enforcement, bank housing supply exhaustion, and 50%/110% mortgage math.
   - Multi-player auction bidding, tie/pass handling, and bankruptcy asset liquidation.
   - Save/load JSON round-trip serialization integrity.

2. **Headless AI Simulation & Fairness Tests (`cargo test --manifest-path src-tauri/crates/engine/Cargo.toml`)**
   - Run seeded rotated-seat 4-AI matches headlessly to confirm games terminate cleanly without deadlocks or infinite loops.
   - Verify per-seat win-rate ordering (`Hard > Medium > Easy`) under identical RNG distributions and starting conditions.

3. **Frontend & IPC Integration Tests (`npm run check` / `npm test`)**
   - Type-checking (`svelte-check`), component tests for board rendering, deed cards, build/mortgage controls, and auction prompts.
   - End-to-end state-action snapshot checks ensuring UI commands map cleanly to Rust state transitions.

---

## Roadmap

- **Phase 1 — Scaffold & Core Engine (Implemented):** Tauri + Svelte + Rust workspace scaffold; pure-Rust `capital-street-engine` implementing the 40-space board model, movement, buying, auctions, rent, Chance/Community Chest cards, Jail, even-building & bank housing limits, mortgaging, trading, bankruptcy, victory detection, and unit tests.
- **Phase 2 — Playable Desktop UI & Local Saves (Implemented):** Interactive 40-space SVG board with animated tokens and dice, player roster HUD, deed inspector & asset controls, Trade/Auction/Debt/Victory modals, and local app-data filesystem save/load slots + persistent settings.
- **Phase 3 — Three AI Difficulty Tiers (Implemented):** Easy, Medium, and Hard decision policies (`ai.rs`) respecting strict fair-play rules, plus 60-match rotated-seat headless simulation tests verifying termination and `Hard > Medium > Easy` win ordering.
- **Phase 4 — Original Art, Audio & Native Packaging:** Replace placeholder UI with original SVG tokens/tiles/cards, add local SFX, accessibility/keyboard controls, and native Linux/macOS/Windows release builds.
- **Post-MVP (Local-Only):** Optional local house-rule toggles, custom board theme packs, match history statistics, and deterministic replay viewer.

---

## Explicit Scope Exclusions

The following features are **intentionally out of scope** and will not be implemented:

- **Online or LAN Multiplayer:** No WebSockets, peer-to-peer networking, lobbies, or remote turns.
- **Docker & Server Infrastructure:** No containers, backend web servers, or headless API deployments.
- **Accounts & Authentication:** No sign-up, login, OAuth, or remote user profiles.
- **Matchmaking & Leaderboards:** No global rankings, ELO servers, or telemetry/analytics collection.
- **Cloud Services:** No cloud saves, remote config, CDN asset loading, or external API dependencies.
