<script lang="ts">
  // 09/12 — đường EQ tham số kéo thả (TP35 Pro): trục tần số log 20 Hz–20 kHz, ±12 dB.
  // Kéo điểm: ngang = tần số, dọc = mức; cuộn chuột trên điểm = độ rộng (Q); nhấp đúp = về 0 dB. Thả ra mới ghi (oncommit).
  import { peakDb, type Band } from './thietbi.svelte';
  let { bands, preamp = 0, on = true, oncommit, sel = $bindable(-1), h = 230 }: { bands: Band[]; preamp?: number; on?: boolean; oncommit: (b: Band[]) => void; sel?: number; h?: number } = $props();   // h = cao (gọn 1 màn)
  // 09/12: khung vẽ theo đúng bề ngang thật (bind:clientWidth) → chữ trục luôn 10 px, không phóng to / dày lên khi cửa sổ rộng.
  let cw = $state(640);
  const W = $derived(Math.max(320, cw)), H = $derived(h), PAD = 34, TOP = 12, BOT = $derived(H - 26), G = 12;
  let loc = $state<Band[] | null>(null);
  const cur = $derived(loc ?? bands);
  const x = (f: number) => PAD + ((Math.log10(f) - Math.log10(20)) / 3) * (W - PAD - 14);
  const fx = (px: number) => Math.pow(10, Math.log10(20) + ((px - PAD) / (W - PAD - 14)) * 3);
  const y = (db: number) => TOP + ((G - db) / (2 * G)) * (BOT - TOP);
  const dy = (py: number) => G - ((py - TOP) / (BOT - TOP)) * 2 * G;
  const path = $derived.by(() => {
    let d = '';
    for (let i = 0; i <= 160; i++) {
      const f = 20 * Math.pow(1000, i / 160);
      const g = Math.max(-G, Math.min(G, preamp + cur.reduce((a, b) => a + peakDb(b, f), 0)));
      d += (i ? 'L' : 'M') + x(f).toFixed(1) + ' ' + y(g).toFixed(1);
    }
    return d;
  });
  /** đường riêng của điểm đang chọn (nét đứt) — thấy rõ điểm đó ảnh hưởng dải nào */
  const one = $derived.by(() => {
    const b = cur[sel]; if (!b) return '';
    let d = '';
    for (let i = 0; i <= 160; i++) { const f = 20 * Math.pow(1000, i / 160); d += (i ? 'L' : 'M') + x(f).toFixed(1) + ' ' + y(Math.max(-G, Math.min(G, peakDb(b, f)))).toFixed(1); }
    return d;
  });
  let svg = $state<SVGSVGElement>();
  const pt = (e: PointerEvent) => { const r = svg!.getBoundingClientRect(); return [((e.clientX - r.left) / r.width) * W, ((e.clientY - r.top) / r.height) * H]; };
  let drag = -1;
  function down(e: PointerEvent, i: number) { drag = i; sel = i; loc = cur.map(b => ({ ...b })); (e.target as Element).setPointerCapture(e.pointerId); }
  function move(e: PointerEvent) {
    if (drag < 0 || !loc) return;
    const [px, py] = pt(e);
    const lo = drag ? loc[drag - 1].f * 1.12 : 20, hi = drag < loc.length - 1 ? loc[drag + 1].f / 1.12 : 20000;
    loc[drag].f = Math.round(Math.max(lo, Math.min(hi, fx(px))));
    loc[drag].g = Math.round(Math.max(-G, Math.min(G, dy(py))) * 2) / 2;
  }
  function up() { if (drag >= 0 && loc) oncommit(loc); drag = -1; loc = null; }
  function wheel(e: WheelEvent, i: number) {
    e.preventDefault(); const b = cur.map(x => ({ ...x }));
    b[i].q = Math.round(Math.max(0.3, Math.min(8, b[i].q * (e.deltaY < 0 ? 1.15 : 1 / 1.15))) * 100) / 100; oncommit(b);
  }
  const fmtF = (f: number) => (f >= 1000 ? (f / 1000).toFixed(f % 1000 ? 1 : 0) + 'k' : String(f));
</script>

<div class="wrap" bind:clientWidth={cw}>
<svg bind:this={svg} viewBox="0 0 {W} {H}" width={W} height={H} class="eq" class:off={!on} onpointermove={move} onpointerup={up} role="application" aria-label="Đường EQ">
  {#each [-12, -6, 0, 6, 12] as g}<line x1={PAD} x2={W - 14} y1={y(g)} y2={y(g)} class:z={g === 0} /><text x={PAD - 8} y={y(g) + 3.5} text-anchor="end">{g > 0 ? '+' : ''}{g}</text>{/each}
  {#each [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000] as f}<line class="v" x1={x(f)} x2={x(f)} y1={TOP} y2={BOT} /><text x={x(f)} y={H - 8} text-anchor="middle">{fmtF(f)}</text>{/each}
  <path d="{path} L{x(20000)} {y(0)} L{PAD} {y(0)} Z" class="fill" />
  {#if one}<path d={one} class="one" />{/if}
  <path d={path} class="ln" />
  {#each cur as b, i}
    <g class="nd" class:sel={sel === i} onpointerdown={e => down(e, i)} onwheel={e => wheel(e, i)} ondblclick={() => { const n = cur.map(x => ({ ...x })); n[i].g = 0; oncommit(n); }} role="slider" tabindex="-1" aria-valuenow={b.g}>
      <circle cx={x(b.f)} cy={y(b.g)} r="11" class="hit" /><circle cx={x(b.f)} cy={y(b.g)} r="5.5" />
      {#if sel === i}<text x={x(b.f)} y={y(b.g) - 12} text-anchor="middle" class="tag">{b.t ?? 'PK'} · {fmtF(b.f)} Hz · {b.g > 0 ? '+' : ''}{b.g} dB · Q {b.q}</text>{/if}
    </g>
  {/each}
</svg>
</div>

<style>
  .wrap{width:100%;min-width:0;background:#090a0e;border:1px solid var(--line);border-radius:10px;overflow:hidden}
  .eq{display:block;touch-action:none;user-select:none}
  .eq.off{opacity:.45}
  line{stroke:rgba(255,255,255,.06)} line.z{stroke:rgba(255,255,255,.18)} line.v{stroke:rgba(255,255,255,.04)}
  text{fill:var(--t3);font:400 10px var(--mono)}
  .fill{fill:color-mix(in srgb,var(--ok) 12%,transparent)}
  .ln{fill:none;stroke:var(--ok);stroke-width:2} .one{fill:none;stroke:#8ff0ff;stroke-width:1.3;stroke-dasharray:4 3;opacity:.8}
  .nd{cursor:grab} .nd:active{cursor:grabbing}
  .nd circle{fill:var(--s2);stroke:var(--ok);stroke-width:2} .nd .hit{fill:transparent;stroke:none}
  .nd.sel circle:not(.hit){fill:var(--ok)}
  .tag{fill:var(--t1);font-size:11px}
</style>
