<script lang="ts">
  import { slide } from 'svelte/transition';
  import { cubicOut } from 'svelte/easing';
  import { Tween } from 'svelte/motion';
  import HakiLogo, { type LogoMode } from './HakiLogo.svelte';
  import type { ChunkState } from '../api';

  let {
    stage,
    stat = '',
    progress = 0,
    chunks,
    logoMode = 'listening',
    uid = 'rib',
  }: {
    stage: string;
    stat?: string;
    progress?: number;
    chunks: ChunkState[];
    logoMode?: LogoMode;
    uid?: string;
  } = $props();

  const pct = new Tween(0, { duration: 480, easing: cubicOut });

  $effect(() => {
    pct.target = progress;
  });
</script>

<div class="ribbon" transition:slide={{ duration: 280, easing: cubicOut }}>
  <div class="ribbon-head">
    <span class="ribbon-stage">
      <HakiLogo size={24} mode={logoMode} uid="ribbon-{uid}" />
      <span>{stage}</span>
    </span>
    <span class="ribbon-stat">
      {stat} · {Math.round(pct.current)}%
    </span>
  </div>

  <div class="chunk-grid" role="list" aria-label="Episode chunk progress" style="grid-template-columns: repeat({Math.min(chunks.length, 12)}, 1fr)">
    {#each chunks as state, i (i)}
      <div
        class="tile {state}"
        role="listitem"
        style="transition-delay: {i * 22}ms"
      >
        {String(i + 1).padStart(2, '0')}
      </div>
    {/each}
  </div>

  <div class="progress-rail">
    <div class="progress-fill" style="width: {pct.current.toFixed(1)}%"></div>
  </div>

  <div class="legend">
    <span class="leg"><span class="sw sw-ar"></span>Step 1 Arabic</span>
    <span class="leg"><span class="sw sw-en"></span>Step 2 English</span>
    <span class="leg"><span class="sw sw-ok"></span>Ready / Injected</span>
  </div>
</div>

<style>
  .ribbon {
    margin-top: 14px;
    padding-top: 12px;
    border-top: 1px solid var(--hairline);
    display: flex;
    flex-direction: column;
    gap: 9px;
  }
  .ribbon-head {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    font-size: 12.5px;
  }
  .ribbon-stage {
    color: var(--ink-1);
    font-weight: 500;
    display: inline-flex;
    align-items: center;
    gap: 9px;
  }
  .ribbon-stat {
    color: var(--ink-3);
    font-family: var(--font-mono);
    font-variant-numeric: tabular-nums;
    font-size: 11.5px;
  }
  .chunk-grid {
    display: grid;
    grid-template-columns: repeat(10, 1fr);
    gap: 5px;
  }
  .tile {
    height: 26px;
    border-radius: 5px;
    background: var(--basalt-inset);
    border: 1px solid var(--hairline);
    display: flex;
    align-items: center;
    justify-content: center;
    font-family: var(--font-mono);
    font-size: 10.5px;
    color: var(--ink-4);
    transition: background 0.28s ease, border-color 0.28s ease, color 0.28s ease, transform 0.22s ease;
  }
  .tile.prep {
    background: #1a262a;
    border-color: rgba(237, 230, 214, 0.16);
    color: var(--ink-2);
  }
  .tile.ar-working {
    background: linear-gradient(
      110deg,
      rgba(11, 99, 91, 0.28) 25%,
      rgba(18, 132, 122, 0.65) 50%,
      rgba(11, 99, 91, 0.28) 75%
    );
    background-size: 240% 100%;
    animation: tileShimmer 1.5s linear infinite;
    border-color: var(--qashani-bright);
    color: var(--ink-1);
    transform: translateY(-1px);
  }
  .tile.ar-done {
    background: var(--qashani);
    border-color: var(--qashani-bright);
    color: var(--ink-1);
  }
  .tile.en-working {
    background: linear-gradient(
      110deg,
      rgba(11, 99, 91, 0.85) 20%,
      rgba(200, 150, 62, 0.85) 50%,
      rgba(11, 99, 91, 0.85) 80%
    );
    background-size: 240% 100%;
    animation: tileShimmer 1.3s linear infinite;
    border-color: var(--brass-bright);
    color: #fff9ec;
    transform: translateY(-1px);
  }
  .tile.en-done {
    background: linear-gradient(135deg, var(--qashani) 0%, #8f6926 100%);
    border-color: var(--brass);
    color: #fff9ec;
  }
  .tile.plex-ok {
    background: var(--sage-soft);
    border-color: rgba(60, 163, 124, 0.55);
    color: var(--sage-ok);
  }
  .progress-rail {
    height: 3px;
    border-radius: 99px;
    background: var(--basalt-inset);
    overflow: hidden;
  }
  .progress-fill {
    height: 100%;
    background: linear-gradient(90deg, var(--qashani-bright), var(--brass-bright));
    border-radius: 99px;
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 14px;
    font-size: 11px;
    color: var(--ink-3);
  }
  .leg {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .sw {
    width: 8px;
    height: 8px;
    border-radius: 2px;
  }
  .sw-ar { background: var(--qashani); }
  .sw-en { background: var(--brass); }
  .sw-ok { background: var(--sage-ok); }
</style>
