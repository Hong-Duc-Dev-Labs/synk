<script lang="ts">
  // 09/12 — lớp phủ Hiện phím / chuột bản web (hienphim.rs Overlay): dải tổ hợp phím theo vị trí neo + lề, chuột cạnh con trỏ,
  // vòng sáng khi click. Bấm xuyên (pointer-events: none).
  // stage = vẽ trong khung xem trước của tab Hiện phím (toạ độ theo khung, thu nhỏ theo `scale`, có tổ hợp mẫu khi chưa bấm gì).
  import { KV, alpha } from './hienphim.svelte';
  let { stage = false, scale = 1, sample = [] as typeof KV.groups }: { stage?: boolean; scale?: number; sample?: typeof KV.groups } = $props();
  let el = $state<HTMLDivElement>();
  const c = $derived(KV.cfg);
  const pos = $derived.by(() => {
    const [v, h] = c.anchor.split('_');
    const mx = c.margin_x * scale, my = c.margin_y * scale;
    return `${v}:${my}px;` + (h === 'left' ? `left:${mx}px;align-items:flex-start` : h === 'right' ? `right:${mx}px;align-items:flex-end` : 'left:50%;transform:translateX(-50%);align-items:center');
  });
  const groups = $derived(stage && !KV.groups.length ? sample : KV.groups);
  const wheelOn = $derived(KV.now - KV.mouse.wheelAt < 400);
  /** toạ độ chuột trong khung (stage) hoặc trong cửa sổ */
  const mp = $derived.by(() => {
    KV.mouse.x; KV.mouse.y;
    if (!stage || !el) return { x: KV.mouse.x, y: KV.mouse.y, inside: true };
    const r = el.getBoundingClientRect(), x = KV.mouse.x - r.left, y = KV.mouse.y - r.top;
    return { x, y, inside: x >= 0 && y >= 0 && x <= r.width && y <= r.height };
  });
  const ox = $derived(c.mouse_offset_x * scale), oy = $derived((c.mouse_offset_linked ? c.mouse_offset_x : c.mouse_offset_y) * scale);
  const ON = 'var(--ok)', OFF = 'rgba(20,20,22,.86)', ST = '#fff';
</script>

{#if c.enabled || stage}
  <div class="kv {c.key_style} an-{c.anim}" class:stage bind:this={el}
    style="--am:{c.anim_ms}ms;--ks:{c.key_size * scale}px;--kc:{c.key_color};--km:{c.modifier_color};--kt:{c.text_color};--kb:{c.border_color}">
    <div class="strip" style={pos}>
      {#each groups as g (g.id)}
        <div class="grp" style="opacity:{alpha(g)}">
          {#each g.keys as [k, mod], i}{#if i}<span class="plus">+</span>{/if}<span class="key" class:mod>{k}</span>{/each}
          {#if c.show_press_count && g.count > 1}<span class="cnt">×{g.count}</span>{/if}
        </div>
      {/each}
    </div>
    {#if c.show_mouse && KV.mouse.x > -999 && mp.inside}
      {@const m = KV.mouse}
      <svg class="ms" width={c.mouse_size * 0.75 * scale} height={c.mouse_size * 0.78 * scale} viewBox="0 0 64 66" style="left:{mp.x + ox}px;top:{mp.y + oy}px">
        {#if c.mouse_variant === 'split'}
          <path d="M30 6H22a14 14 0 0 0-14 14v6h22z" fill={m.left ? ON : OFF} stroke={ST} stroke-width="2.5" />
          <path d="M34 6h8a14 14 0 0 1 14 14v6H34z" fill={m.right ? ON : OFF} stroke={ST} stroke-width="2.5" />
          <path d="M8 30h48v10a24 24 0 0 1-48 0z" fill={OFF} stroke={ST} stroke-width="2.5" />
        {:else}
          <path d={c.mouse_variant === 'shield' ? 'M32 4C18 4 8 12 8 26c0 18 12 30 24 36 12-6 24-18 24-36C56 12 46 4 32 4z' : 'M32 4C19 4 10 13 10 26v14c0 13 9 22 22 22s22-9 22-22V26C54 13 45 4 32 4z'}
            fill={OFF} stroke={ST} stroke-width="2.5" />
          {#if m.left}<path d="M32 5C19.5 5 11 13.5 11 26h21z" fill={ON} opacity=".9" />{/if}
          {#if m.right}<path d="M32 5c12.5 0 21 8.5 21 21H32z" fill={ON} opacity=".9" />{/if}
        {/if}
        {#if c.mouse_variant !== 'outline'}
          <rect x="28" y="14" width="8" height="14" rx="4" fill={wheelOn || m.middle ? ON : 'none'} stroke={ST} stroke-width="2.5" />
          {#if wheelOn}<path d={m.wheel > 0 ? 'M27 10l5-5 5 5' : 'M27 33l5 5 5-5'} stroke={ON} stroke-width="3" fill="none" />{/if}
        {/if}
      </svg>
    {/if}
    {#if c.show_clicks}
      {#each KV.clicks as k (k.id)}
        {@const r = stage && el ? el.getBoundingClientRect() : { left: 0, top: 0 }}
        <i class="ring" style="left:{k.x - r.left}px;top:{k.y - r.top}px;--rs:{44 * scale}px"></i>
      {/each}
    {/if}
  </div>
{/if}

<style>
  .kv{position:fixed;inset:0;pointer-events:none;z-index:9999}
  .kv.stage{position:absolute;z-index:1;overflow:hidden;border-radius:inherit}
  .strip{position:absolute;display:flex;flex-direction:column;gap:calc(var(--ks) * .3)}
  .grp{display:flex;gap:calc(var(--ks) * .22);align-items:center}
  .key{font:600 var(--ks)/1.2 "Segoe UI",system-ui,sans-serif;color:var(--kt);padding:.28em .6em;border-radius:.32em;background:var(--kc);white-space:nowrap}
  .key.mod{background:var(--km)}
  .keycap .key{border:1px solid var(--kb);box-shadow:0 .14em 0 rgba(0,0,0,.6)}
  .flat .key{border:1px solid var(--kb)}
  .minimal .key{background:rgba(0,0,0,.72)}
  .plus{color:var(--kt);opacity:.6;font-size:calc(var(--ks) * .7)}
  .cnt{color:var(--kt);opacity:.8;font:600 calc(var(--ks) * .7) var(--mono)}
  /* kiểu Trắng (giấy): phím trắng chữ đen, đáy dày như keycap thật */
  .paper .key{background:#fafafa;color:#111;border:1px solid #d9d9d9;box-shadow:0 .16em 0 #1a1a1a,0 .2em .5em rgba(0,0,0,.35)}
  .paper .key.mod{background:#ececec}
  .paper .plus,.paper .cnt{color:#fff}
  /* hiệu ứng xuất hiện (Keyviz: None · Fade · Wham · Grow · Slide) */
  .an-fade .grp{animation:a-fade var(--am) ease-out both}
  .an-wham .grp{animation:a-wham var(--am) cubic-bezier(.3,1.6,.5,1) both}
  .an-grow .grp{animation:a-grow var(--am) cubic-bezier(.2,.8,.2,1) both}
  .an-slide .grp{animation:a-slide var(--am) cubic-bezier(.2,.8,.2,1) both}
  @keyframes a-fade{from{opacity:0}}
  @keyframes a-wham{from{transform:scale(1.5);opacity:0}}
  @keyframes a-grow{from{transform:scale(.3);opacity:0}}
  @keyframes a-slide{from{transform:translateY(60%);opacity:0}}
  .ms{position:absolute;filter:drop-shadow(0 4px 10px rgba(0,0,0,.5))}
  .ring{--rs:44px;position:absolute;width:var(--rs);height:var(--rs);margin:calc(var(--rs) / -2) 0 0 calc(var(--rs) / -2);border-radius:50%;border:2px solid var(--ok);animation:ring .5s ease-out forwards}
  @keyframes ring{from{transform:scale(.3);opacity:1}to{transform:scale(1.4);opacity:0}}
</style>
