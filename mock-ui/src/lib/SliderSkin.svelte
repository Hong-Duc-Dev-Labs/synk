<script lang="ts">
  // Nút trượt có hình: vẽ bằng SVG theo cỡ thật của rãnh nên nét ở mọi khổ (Trang chủ 52 px, khay 40 px, ô xem trước).
  // p = 0…1 là quãng đã kéo; thả sớm thì trôi về 0, đang tháo / đã ngắt thì nằm ở 1.
  import { Tween } from 'svelte/motion';
  import { cubicOut } from 'svelte/easing';
  import type { SliderKind } from './kieutruot.svelte';
  let { kind, onfull, onlocked, onshake, label, off = false, blocked = false, done = false, busy = false, shake = false }:
    { kind: Exclude<SliderKind, 'dot' | 'coin' | 'eraser' | 'zip' | 'chomp' | 'snake' | 'jump'>; onfull: () => void; onlocked?: () => void; onshake: () => void; label: string;
      off?: boolean; blocked?: boolean; done?: boolean; busy?: boolean; shake?: boolean } = $props();
  const uid = $props.id();
  let el: HTMLDivElement;
  let W = $state(250), H = $state(52);
  const pos = new Tween(0, { duration: 380, easing: cubicOut });
  let drag = $state(false), sx = 0;
  $effect(() => { if (!drag) pos.set(done || busy ? 1 : 0); });
  const p = $derived(pos.current);
  const c = $derived(H / 2);
  const fs = $derived(H >= 46 ? 13 : 11);
  /** quãng nút đi được */
  const span = $derived(W - H * 1.05);

  function down(e: PointerEvent) {
    if (done || busy) { onlocked?.(); return; }
    drag = true; sx = e.clientX; el.setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) { if (drag) pos.set(Math.max(0, Math.min(1, (e.clientX - sx) / span)), { duration: 0 }); }
  function up(e: PointerEvent) {
    if (!drag) return;
    const moved = e.type === 'pointercancel' ? 0 : (e.clientX - sx) / span;
    drag = false;
    if (moved > 0.8) { onfull(); if (off) onshake(); }
    else if (moved < 0.03) pos.set(0.1, { duration: 160 }).then(() => { if (!drag) pos.set(done || busy ? 1 : 0); });   // bấm nhẹ = nhích cho biết là kéo được
  }

  /* cáp */
  const ux = $derived(H * 0.72 + p * (W - H * 1.75));
  /* tên lửa */
  const rx = $derived(H * 0.5 + p * (W - H * 1.32));
  const STARS = Array.from({ length: 22 }, (_, i) => ({ x: ((i * 61) % 97) / 97, y: ((i * 29) % 19) / 19, s: 0.5 + ((i * 7) % 4) / 4, d: (i % 5) * 0.4 }));
</script>

<div class="sk {kind}" class:off class:shake class:done class:busy class:drag bind:this={el} bind:clientWidth={W} bind:clientHeight={H}
  onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}
  role="slider" aria-label={label} aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(p * 100)} tabindex="-1">
  <svg width={W} height={H} viewBox="0 0 {W} {H}" aria-hidden="true">
    {#snippet words(fill: string, t: string, x = W / 2)}
      <text {x} y={c} dy=".35em" text-anchor="middle" font-size={fs} font-weight="600" {fill}>{#if blocked && t === label}<tspan fill="#ff5a5a" font-size={fs - 3}>● </tspan>{/if}{t}</text>
    {/snippet}

    {#if kind === 'usb'}
      <defs>
        <linearGradient id="{uid}p" x2="0" y2="1"><stop stop-color="#f1f3f4" /><stop offset=".5" stop-color="#b4babf" /><stop offset="1" stop-color="#7d848a" /></linearGradient>
        <linearGradient id="{uid}h" x2="0" y2="1"><stop stop-color="#55585f" /><stop offset="1" stop-color="#1f2126" /></linearGradient>
      </defs>
      <rect width={W} height={H} fill="#17302d" /><path d="M0 1H{W}" stroke="#000" stroke-opacity=".5" stroke-width="3" />
      <path d="M{ux + H * 0.6} {c} C{ux + H * 1.1} {c + H * 0.34 * (1 - p)} {W - H * 0.9} {c - H * 0.34 * (1 - p)} {W + 4} {c}" stroke="#0b1716" stroke-width="7" fill="none" /><path d="M{ux + H * 0.6} {c} C{ux + H * 1.1} {c + H * 0.34 * (1 - p)} {W - H * 0.9} {c - H * 0.34 * (1 - p)} {W + 4} {c}" stroke="#3a4a48" stroke-width="4" fill="none" />
      <g paint-order="stroke" stroke="#17302d" stroke-width="7" stroke-linejoin="round">{@render words('#eafff4', label, done || busy ? W * 0.47 : W / 2 + H * 0.4)}</g>
      <rect x={-H * 0.3} y={H * 0.12} width={H * 0.86} height={H * 0.76} rx={H * 0.16} fill="#2c3035" stroke="#4d535a" /><rect x={H * 0.36} y={c - H * 0.17} width={H * 0.22} height={H * 0.34} rx={H * 0.08} fill="#050607" />
      <circle cx={H * 0.2} cy={c} r="3" fill={p > 0.12 ? '#ff6b57' : '#32c879'} />
      {#if p > 0.03 && p < 0.3}{#each [-1, 0, 1] as k}<path d="M{H * 0.62} {c + k * 5}l{5 + p * 20} {k * 5}" stroke="#ffd76a" stroke-width="1.6" stroke-linecap="round" opacity={1 - p * 3} />{/each}{/if}
      <g transform="translate({ux} {c})">
        <rect x={-H * 0.3} y={-H * 0.13} width={H * 0.34} height={H * 0.26} rx={H * 0.08} fill="url(#{uid}p)" />
        <rect y={-H * 0.24} width={H * 0.56} height={H * 0.48} rx={H * 0.12} fill="url(#{uid}h)" stroke="#0b0c0e" />
        <path d="M{H * 0.2} {-H * 0.1}v{H * 0.2}M{H * 0.28} {-H * 0.1}v{H * 0.2}M{H * 0.36} {-H * 0.1}v{H * 0.2}" stroke="#8b9098" stroke-width="1.4" stroke-linecap="round" />
      </g>

    {:else}
      <defs>
        <linearGradient id="{uid}n" x2="1"><stop stop-color="#171335" /><stop offset=".6" stop-color="#2b2061" /><stop offset="1" stop-color="#4a2f80" /></linearGradient>
        <linearGradient id="{uid}j" x1="1" x2="0"><stop stop-color="#fff3b0" /><stop offset=".25" stop-color="#ff9a3d" /><stop offset="1" stop-color="#ff4d6d" stop-opacity="0" /></linearGradient>
        <radialGradient id="{uid}o" cx=".35" cy=".35"><stop stop-color="#fffbe8" /><stop offset="1" stop-color="#d3c9a6" /></radialGradient>
      </defs>
      <rect width={W} height={H} fill="url(#{uid}n)" />
      {#each STARS as s}<circle class="star" style="animation-delay:{s.d}s" cx={s.x * W} cy={3 + s.y * (H - 6)} r={s.s} fill="#fff" />{/each}
      <g transform="translate({W - H * 0.5} {c})"><circle r={H * 0.33} fill="url(#{uid}o)" /><circle cx={-H * 0.1} cy={-H * 0.1} r={H * 0.07} fill="#b9ad86" /><circle cx={H * 0.11} cy={H * 0.06} r={H * 0.1} fill="#b9ad86" /><circle cx={-H * 0.07} cy={H * 0.15} r={H * 0.04} fill="#b9ad86" /></g>
      <path d="M{Math.max(-20, rx - 16 - p * W * 0.55)} {c}L{rx - H * 0.22} {c - H * 0.13}V{c + H * 0.13}Z" fill="url(#{uid}j)" opacity={done ? 0 : Math.min(1, p * 5)} />
      {@render words('#fff', label, done || busy ? W * 0.42 : W / 2)}
      <g transform="translate({rx} {c}) scale({H / 52})">
        <path d="M-9 -7L-17 -13V-3zM-9 7L-17 13V3z" fill="#ff5d73" /><path d="M-13 -7H4Q15 -6 20 0Q15 6 4 7H-13Z" fill="#f5f6fb" /><path d="M8 -6.500Q15.500 -5 20 0Q15.500 5 8 6.500Z" fill="#ff5d73" />
        <circle cx="1" r="3.600" fill="#64d5f0" stroke="#5b5f86" stroke-width="1.300" /><rect x="-16" y="-4" width="3.500" height="8" rx="1" fill="#5b5f86" />
      </g>
    {/if}
  </svg>
</div>

<style>
  .sk{position:relative;width:100%;height:52px;border-radius:999px;overflow:hidden;cursor:grab;user-select:none;touch-action:none;flex:none;box-shadow:inset 0 0 0 1px rgba(255,255,255,.08),0 2px 6px rgba(0,0,0,.35)}
  :global(.flyout) .sk{height:40px}
  .sk svg{display:block;position:absolute;inset:0;font-family:var(--ui);pointer-events:none}
  .sk.drag{cursor:grabbing} .sk.busy{cursor:progress} .sk.done{cursor:default} .sk.off{opacity:.5;cursor:not-allowed}
  .star{animation:tw 2.4s ease-in-out infinite alternate}
  @keyframes tw{from{opacity:.25}to{opacity:.95}}
  @media (prefers-reduced-motion:reduce){.star{animation:none}}
</style>
