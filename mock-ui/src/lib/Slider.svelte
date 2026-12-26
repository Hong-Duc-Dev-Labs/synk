<script lang="ts">
  import { untrack } from 'svelte';
  import SliderSkin from './SliderSkin.svelte';
  import CanvasSkin from './CanvasSkin.svelte';
  import GameSkin from './GameSkin.svelte';
  import { SL, wording, type SliderKind } from './kieutruot.svelte';
  // Nút trượt để tháo. Trượt quá 80 % → onfull(). Đang tháo / đã ngắt → không kéo được, bấm gọi onlocked().
  // flash: tăng số để lắc nút (bị chặn).
  let { onfull, onlocked, label = 'Trượt để tháo', off = false, blocked = false, done = false, busy = false, flash = 0, kind }:
    { onfull: () => void; onlocked?: () => void; label?: string; off?: boolean; blocked?: boolean; done?: boolean; busy?: boolean; flash?: number; /** ép 1 kiểu (ô xem trước trong Cài đặt); bỏ trống = kiểu đang chọn */ kind?: SliderKind } = $props();
  const k = $derived(kind ?? SL.kind);
  const text = $derived(wording(k, label));
  let el = $state() as HTMLDivElement, knob = $state() as HTMLDivElement, fill = $state() as HTMLDivElement;
  let drag = false, sx = 0, max = 0, pad = 5, kw = 42, shake = $state(false);
  const clamp = (v: number, a: number, b: number) => Math.max(a, Math.min(b, v));
  function doShake() { shake = false; requestAnimationFrame(() => (shake = true)); }
  let lastFlash = untrack(() => flash);   // chỉ lắc khi flash tăng sau lúc mở
  $effect(() => { if (flash !== lastFlash) { lastFlash = flash; doShake(); } });
  function down(e: PointerEvent) {
    if (done || busy) { onlocked?.(); return; }
    kw = knob.offsetWidth; pad = knob.offsetLeft;
    drag = true; sx = e.clientX; max = el.clientWidth - kw - pad * 2; el.classList.add('dragging'); el.setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) { if (!drag) return; const x = clamp(e.clientX - sx, 0, max); knob.style.left = pad + x + 'px'; fill.style.width = x + pad + kw + 'px'; }
  function up(e: PointerEvent) {
    if (!drag) return; drag = false; el.classList.remove('dragging');
    const x = clamp(e.clientX - sx, 0, max); knob.style.left = ''; fill.style.width = '';
    if (x > max * 0.8) { onfull(); if (off) doShake(); }
    else if (x < 6) el.animate([{ transform: 'translateX(0)' }, { transform: 'translateX(8px)' }, { transform: 'translateX(0)' }], { duration: 350 });
  }
</script>
{#if k === 'coin' || k === 'eraser' || k === 'zip'}
  {#key k}<CanvasSkin kind={k} {onfull} {onlocked} onshake={doShake} label={text} {off} {blocked} {done} {busy} {shake} />{/key}
{:else if k === 'chomp' || k === 'snake' || k === 'jump'}
  {#key k}<GameSkin kind={k} {onfull} {onlocked} onshake={doShake} label={text} {off} {blocked} {done} {busy} {shake} />{/key}
{:else if k !== 'dot'}
  {#key k}<SliderSkin kind={k} {onfull} {onlocked} onshake={doShake} label={text} {off} {blocked} {done} {busy} {shake} />{/key}
{:else}
<div class="eject" class:off class:shake class:blocked class:done class:busy bind:this={el} onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} role="slider" aria-valuenow={done ? 100 : 0} tabindex="-1">
  <div class="fill" bind:this={fill}></div>
  <div class="track-text">{text}</div>
  <div class="knob" bind:this={knob}><i></i></div>
</div>
{/if}
