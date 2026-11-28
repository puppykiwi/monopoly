<script lang="ts">
  const phaseLabel = "Phase 1 — Core Engine & Workspace Scaffold";
</script>

<main class="shell">
  <header>
    <h1>Capital Street</h1>
    <p class="subtitle">Offline Single-Player Property Board Game (1 Human vs. 3 AI)</p>
  </header>

  <section class="status-card">
    <h2>{phaseLabel}</h2>
    <p>
      The Rust core rules engine lives in <code>src-tauri/crates/engine</code>.
      Board rendering, HUD, and local persistence UI are scheduled for Phase 2.
    </p>
  </section>
</main>

<style>
  .shell {
    max-width: 720px;
    margin: 4rem auto;
    padding: 2rem;
  }

  h1 {
    margin: 0 0 0.25rem;
    font-size: 2rem;
  }

  .subtitle {
    margin: 0 0 2rem;
    color: #94a3b8;
  }

  .status-card {
    padding: 1.5rem;
    border-radius: 12px;
    background: #1e293b;
    border: 1px solid #334155;
  }

  code {
    background: #0f172a;
    padding: 0.15rem 0.4rem;
    border-radius: 4px;
  }
</style>
