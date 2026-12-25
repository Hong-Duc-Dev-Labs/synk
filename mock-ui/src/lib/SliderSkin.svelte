<script lang="ts">
  // Nút trượt có hình: vẽ bằng SVG theo cỡ thật của rãnh nên nét ở mọi khổ (Trang chủ 52 px, khay 40 px, ô xem trước).
  // p = 0…1 là quãng đã kéo; thả sớm thì trôi về 0, đang tháo / đã ngắt thì nằm ở 1.
  import { Tween } from 'svelte/motion';
  import { cubicOut } from 'svelte/easing';
  import type { SliderKind } from './kieutruot.svelte';
  let { kind, onfull, onlocked, onshake, label, doneText = 'ĐÃ NGẮT', off = false, blocked = false, done = false, busy = false, shake = false }:
    { kind: Exclude<SliderKind, 'dot'>; onfull: () => void; onlocked?: () => void; onshake: () => void; label: string; doneText?: string;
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
  const span = $derived(kind === 'zip' ? W - 34 : kind === 'coin' ? W - 44 : W - H * 1.05);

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

  /* khoá kéo */
  const zx = $derived(14 + p * span);
  const gape = $derived(`M${zx} ${c} C${zx + W * 0.08} ${H * 0.16} ${zx + W * 0.2} 4 ${Math.max(zx + W * 0.36, W + 8)} 4 L${Math.max(zx + W * 0.36, W + 8)} ${H - 4} C${zx + W * 0.2} ${H - 4} ${zx + W * 0.08} ${H * 0.84} ${zx} ${c}Z`);
  /* đồng xu */
  const r = $derived(H * 0.36);
  const slot = $derived(W - H * 0.42);
  const cx = $derived(H * 0.12 + r + p * (slot + r - H * 0.12 - r));
  /* cục tẩy */
  const ew = $derived(H * 0.78), eh = $derived(H * 0.5);
  const ex = $derived(H * 0.16 + p * (W - H * 0.32 - ew));
  const CRUMBS = Array.from({ length: 26 }, (_, i) => ({ a: (i + 0.5) / 26, y: ((i * 37) % 23) / 23, s: 0.7 + ((i * 13) % 5) / 5 }));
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

    {#if kind === 'zip'}
      <defs>
        <clipPath id="{uid}g"><path d={gape} /></clipPath>
        <clipPath id="{uid}l"><rect width={zx} height={H} /></clipPath>
        <linearGradient id="{uid}m" x2="0" y2="1"><stop stop-color="#f4f4f1" /><stop offset=".5" stop-color="#a9aaa6" /><stop offset="1" stop-color="#6d6e6b" /></linearGradient>
        <pattern id="{uid}f" width="4" height="4" patternUnits="userSpaceOnUse"><path d="M0 4L4 0" stroke="#000" stroke-opacity=".13" /></pattern>
      </defs>
      <rect width={W} height={H} fill="#5b7440" /><rect width={W} height={H} fill="url(#{uid}f)" />
      {#each [0.17, 0.42, 0.66, 0.88] as f, i}<path d="M{W * f} 0q{6 + i * 2} {H * 0.22} {-4 + i * 3} {H * 0.4}M{W * f + 14} {H}q{-8 + i} {-H * 0.2} {5 - i * 2} {-H * 0.38}" stroke="#2c3b1c" stroke-opacity=".35" stroke-width="2.5" fill="none" stroke-linecap="round" />{/each}
      <g clip-path="url(#{uid}l)"><text x={W / 2} y={c} dy=".36em" text-anchor="middle" font-size={H * 0.5} font-weight="700" letter-spacing="1" fill="#e6e2c6" opacity=".92">{doneText}</text></g>
      <path d={gape} fill="#e2501c" />
      <g clip-path="url(#{uid}g)"><rect width={W} height={H * 0.24} fill="#8f2a08" opacity=".35" />{@render words('#fff', label, W / 2 + 8)}</g>
      <path d={gape} fill="none" stroke="#33421f" stroke-width="4.5" /><path d={gape} fill="none" stroke="#e9e9e4" stroke-width="3.4" stroke-dasharray="1.7 1.7" />
      <path d="M0 {c}H{zx}" stroke="#33421f" stroke-width="5.5" /><path d="M0 {c}H{zx}" stroke="#dcdcd7" stroke-width="4" stroke-dasharray="1.8 1.5" />
      <g transform="translate({zx} {c})" class="grab">
        <path d="M-13 -4L3 -8.500Q8 -9 8 -4V4Q8 9 3 8.500L-13 4Z" fill="url(#{uid}m)" stroke="#4b4c49" stroke-width=".8" />
        <path d="M-8 -1.500H2" stroke="#fff" stroke-opacity=".7" />
        <rect x="1" y="-3.500" width="21" height="7" rx="3.500" fill="url(#{uid}m)" stroke="#4b4c49" stroke-width=".8" /><rect x="13" y="-1.500" width="6" height="3" rx="1.500" fill="#e2501c" />
      </g>

    {:else if kind === 'coin'}
      <defs>
        <clipPath id="{uid}s"><rect width={slot} height={H} /></clipPath>
        <clipPath id="{uid}a"><rect width={cx} height={H} /></clipPath><clipPath id="{uid}b"><rect x={cx} width={W} height={H} /></clipPath>
        <linearGradient id="{uid}t" x2="0" y2="1"><stop stop-color="#1c2670" /><stop offset=".35" stop-color="#2a3794" /><stop offset="1" stop-color="#3243a8" /></linearGradient>
        <radialGradient id="{uid}c" cx=".35" cy=".3"><stop stop-color="#ffeeb0" /><stop offset=".5" stop-color="#d9b04c" /><stop offset="1" stop-color="#8a6420" /></radialGradient>
      </defs>
      <rect width={W} height={H} fill="url(#{uid}t)" /><rect x="1.500" y="1.500" width={W - 3} height={H - 3} rx={H / 2} fill="none" stroke="#5a6bd6" stroke-opacity=".5" stroke-width="2" />
      <g clip-path="url(#{uid}b)">{@render words('#fff', done || busy ? '' : label)}</g>
      <g clip-path="url(#{uid}a)">{@render words('#ffdf8a', label)}</g>
      <rect x={slot - 3} y={H * 0.16} width="6" height={H * 0.68} rx="3" fill="#0a0d24" stroke="#c9a64a" stroke-width="1.2" />
      <g clip-path="url(#{uid}s)">
        <circle cx={cx + 1.5} cy={c + 2.5} {r} fill="#000" opacity=".35" />
        <g transform="translate({cx} {c}) rotate({((cx / r) * 180) / Math.PI})">
          <circle {r} fill="url(#{uid}c)" stroke="#7b5a1c" /><circle r={r * 0.95} fill="none" stroke="#7b5a1c" stroke-width="1.6" stroke-dasharray="1 1.4" opacity=".6" />
          <circle r={r * 0.72} fill="none" stroke="#fff0b8" stroke-opacity=".7" />
          <text dy=".36em" text-anchor="middle" font-size={r * 1.05} font-weight="700" fill="#765318">S</text>
        </g>
      </g>

    {:else if kind === 'eraser'}
      <defs>
        <linearGradient id="{uid}b" x2="0" y2="1"><stop stop-color="#e4e2d8" /><stop offset=".3" stop-color="#f6f5ee" /></linearGradient>
        <linearGradient id="{uid}w" gradientUnits="userSpaceOnUse" x1={ex + ew * 0.3} x2={ex + ew * 0.95}><stop stop-color="#000" /><stop offset="1" stop-color="#fff" /></linearGradient>
        <mask id="{uid}m"><rect width={W} height={H} fill="url(#{uid}w)" /></mask>
      </defs>
      <rect width={W} height={H} fill="url(#{uid}b)" />
      {#if done || busy}{@render words('#4a4a45', label)}{:else}<g mask="url(#{uid}m)">{@render words('#4a4a45', label)}</g>{/if}
      {#if !done && !busy}{#each CRUMBS as k}{#if k.a * (W - H) + 8 < ex}<circle cx={k.a * (W - H) + 8} cy={H * 0.2 + k.y * H * 0.64} r={k.s} fill="#c96a78" />{/if}{/each}{/if}
      <g transform="translate({ex} {c - eh / 2}) rotate({-4 + Math.sin(p * 34) * (p > 0 && p < 1 ? 8 : 0)} {ew / 2} {eh / 2})">
        <path d="M4 {eh + 3}H{ew + 2}q3 0 3 -3V6" stroke="#000" stroke-opacity=".18" stroke-width="5" fill="none" />
        <path d="M{ew - 1} 2l5 3v{eh - 3}l-5 3zM2 {eh - 1}l5 5H{ew + 2}l-3 -5z" fill="#a94a5b" />
        <rect width={ew} height={eh} rx="3.500" fill="#e5808f" /><path d="M3 1.500H{ew - 3}" stroke="#ffc3cb" stroke-width="1.6" stroke-linecap="round" />
        <text x={ew / 2} y={eh / 2} dy=".34em" text-anchor="middle" font-size={H * 0.24} font-weight="700" fill="#a94a5b">tẩy</text>
      </g>

    {:else if kind === 'usb'}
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
