<script lang="ts">
  import {
    BOARD_VIEWBOX,
    GROUP_COLORS,
    PLAYER_COLORS,
    PLAYER_TOKENS,
    spaceRect,
    tokenOffset,
  } from "../boardGeometry";
  import type { BoardSpace, GameSnapshot } from "../types";

  interface Props {
    snapshot: GameSnapshot;
    selectedSpaceIdx: number | null;
    onSelectSpace: (idx: number) => void;
  }

  let { snapshot, selectedSpaceIdx, onSelectSpace }: Props = $props();

  function shortLabel(name: string): string {
    return name
      .replace("Community Chest", "Civic Fund")
      .replace("Station", "Stn")
      .replace("Terminal", "Term")
      .replace("Boulevard", "Blvd")
      .replace("Promenade", "Prom")
      .replace("Crescent", "Cres");
  }

  function colorBarRect(space: BoardSpace) {
    const r = spaceRect(space.index);
    const bar = 18;
    if (r.side === "bottom") return { x: r.x, y: r.y, w: r.w, h: bar };
    if (r.side === "top") return { x: r.x, y: r.y + r.h - bar, w: r.w, h: bar };
    if (r.side === "left") return { x: r.x + r.w - bar, y: r.y, w: bar, h: r.h };
    return { x: r.x, y: r.y, w: bar, h: r.h };
  }

  function activeTurnPlayerName(): string {
    return snapshot.players[snapshot.currentPlayer]?.name ?? "Player";
  }
</script>

<svg
  class="board-svg"
  viewBox={`0 0 ${BOARD_VIEWBOX} ${BOARD_VIEWBOX}`}
  role="img"
  aria-label="Capital Street 40-space game board"
>
  <rect x="0" y="0" width={BOARD_VIEWBOX} height={BOARD_VIEWBOX} rx="12" fill="#0b1322" />

  <!-- Center Hub -->
  <rect
    x="119"
    y="119"
    width="662"
    height="662"
    rx="8"
    fill="#111c33"
    stroke="#253654"
    stroke-width="2"
  />
  <text x="450" y="255" text-anchor="middle" fill="#f8fafc" font-size="38" font-weight="800" letter-spacing="4">
    CAPITAL STREET
  </text>
  <text x="450" y="290" text-anchor="middle" fill="#94a3b8" font-size="14" letter-spacing="1.5">
    OFFLINE SINGLE-PLAYER EDITION
  </text>

  <!-- Turn & Bank Summary in Center -->
  <rect x="275" y="330" width="350" height="125" rx="10" fill="#0f172a" stroke="#334155" />
  <text x="450" y="362" text-anchor="middle" fill="#94a3b8" font-size="13" font-weight="600">
    TURN {snapshot.turnNumber}
  </text>
  <text
    x="450"
    y="392"
    text-anchor="middle"
    fill={PLAYER_COLORS[snapshot.currentPlayer]}
    font-size="22"
    font-weight="700"
  >
    {activeTurnPlayerName()}
  </text>
  <text x="450" y="420" text-anchor="middle" fill="#cbd5e1" font-size="13">
    Bank Supply: {snapshot.bankHouses} Houses · {snapshot.bankHotels} Hotels
  </text>
  <text x="450" y="442" text-anchor="middle" fill="#64748b" font-size="12">
    Click any board tile to inspect or manage its deed
  </text>

  <!-- Dice Display -->
  {#if snapshot.lastRoll}
    <g transform="translate(382, 485)">
      <rect x="0" y="0" width="56" height="56" rx="10" fill="#f8fafc" stroke="#334155" stroke-width="2" />
      <text x="28" y="38" text-anchor="middle" fill="#0f172a" font-size="28" font-weight="800">
        {snapshot.lastRoll[0]}
      </text>
      <rect x="80" y="0" width="56" height="56" rx="10" fill="#f8fafc" stroke="#334155" stroke-width="2" />
      <text x="108" y="38" text-anchor="middle" fill="#0f172a" font-size="28" font-weight="800">
        {snapshot.lastRoll[1]}
      </text>
    </g>
  {/if}

  <!-- 40 Board Spaces -->
  {#each snapshot.spaces as space (space.index)}
    {@const r = spaceRect(space.index)}
    {@const selected = selectedSpaceIdx === space.index}
    <g
      class="space-tile"
      onclick={() => onSelectSpace(space.index)}
      role="button"
      tabindex="0"
      onkeydown={(e) => {
        if (e.key === "Enter" || e.key === " ") onSelectSpace(space.index);
      }}
    >
      <rect
        x={r.x}
        y={r.y}
        width={r.w}
        height={r.h}
        fill={space.mortgaged ? "#172033" : "#162238"}
        stroke={selected ? "#38bdf8" : "#2b3c5a"}
        stroke-width={selected ? "3" : "1.2"}
      />

      {#if space.colorGroup}
        {@const bar = colorBarRect(space)}
        <rect
          x={bar.x}
          y={bar.y}
          width={bar.w}
          height={bar.h}
          fill={GROUP_COLORS[space.colorGroup]}
        />
      {/if}

      <!-- Ownership Indicator -->
      {#if space.ownerId !== null}
        <circle
          cx={r.x + r.w - 11}
          cy={r.y + r.h - 11}
          r="6"
          fill={PLAYER_COLORS[space.ownerId]}
          stroke="#0f172a"
          stroke-width="1.5"
        />
      {/if}

      <!-- Buildings (1-4 houses or hotel) -->
      {#if space.buildings > 0 && space.buildings < 5}
        {#each Array(space.buildings) as _, bIdx}
          <rect
            x={r.x + 6 + bIdx * 11}
            y={r.y + 4}
            width="8"
            height="8"
            rx="1.5"
            fill="#22c55e"
            stroke="#052e16"
          />
        {/each}
      {:else if space.buildings === 5}
        <rect
          x={r.x + r.w / 2 - 12}
          y={r.y + 4}
          width="24"
          height="10"
          rx="2"
          fill="#ef4444"
          stroke="#450a0a"
        />
      {/if}

      <!-- Space Title -->
      <text
        x={r.cx}
        y={r.cy - (space.price ? 4 : 0)}
        text-anchor="middle"
        fill={space.mortgaged ? "#64748b" : "#e2e8f0"}
        font-size={r.side === "corner" ? "11.5" : "9.2"}
        font-weight="600"
      >
        {shortLabel(space.name).slice(0, 14)}
      </text>

      {#if space.price}
        <text
          x={r.cx}
          y={r.cy + 14}
          text-anchor="middle"
          fill="#94a3b8"
          font-size="9"
          font-weight="600"
        >
          {space.mortgaged ? "MORT" : `$${space.price}`}
        </text>
      {:else if space.taxAmount}
        <text x={r.cx} y={r.cy + 14} text-anchor="middle" fill="#fca5a5" font-size="9">
          -${space.taxAmount}
        </text>
      {/if}
    </g>
  {/each}

  <!-- Animated Player Tokens -->
  {#each snapshot.players as player (player.id)}
    {#if !player.bankrupt}
      {@const r = spaceRect(player.position)}
      {@const off = tokenOffset(player.id)}
      <g
        class="token"
        style={`transform: translate(${r.cx + off.dx}px, ${r.cy + off.dy}px);`}
      >
        <circle
          r="11.5"
          fill={PLAYER_COLORS[player.id]}
          stroke="#0f172a"
          stroke-width="2.5"
        />
        <text
          x="0"
          y="4"
          text-anchor="middle"
          fill="#0f172a"
          font-size="11"
          font-weight="800"
        >
          {PLAYER_TOKENS[player.id]}
        </text>
      </g>
    {/if}
  {/each}
</svg>

<style>
  .board-svg {
    width: 100%;
    max-width: 820px;
    height: auto;
    display: block;
    user-select: none;
  }

  .space-tile {
    cursor: pointer;
  }

  .space-tile:hover rect:first-child {
    fill: #1e2d4a;
  }

  .token {
    transition: transform 280ms cubic-bezier(0.22, 1, 0.36, 1);
    pointer-events: none;
  }
</style>
