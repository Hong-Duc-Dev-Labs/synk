<script lang="ts">
  // 09/12 — thẻ Hút màu & thước kiểu Figma / Raycast (người dùng chốt):
  // ô màu lớn của màu đang chọn + các dạng HEX / RGB / HSL / OKLCH bấm là chép, tên màu gần đúng, tương phản với nền trắng / đen (WCAG),
  // dải lịch sử bo tròn xếp chồng (rê chuột thì xoè ra). Màu đang chọn = màu vừa hút; bấm 1 ô lịch sử để xem lại.
  import { COL, fromHex, hsl, ink, clearHist, copyText, pushHist, type RGB } from './colors.svelte';
  import { isTauri } from './state.svelte';

  let { onPick, say }: { onPick: () => void; say: (m: string) => void } = $props();
  let sel = $state<string | null>(null);
  const cur = $derived(sel && COL.hist.includes(sel) ? sel : COL.hist[0] ?? null);
  const rgb = $derived(cur ? fromHex(cur) : ([0, 0, 0] as RGB));

  /* ---- OKLCH (Björn Ottosson) ---- */
  function oklch([r, g, b]: RGB): [number, number, number] {
    const lin = (v: number) => { v /= 255; return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; };
    const [R, G, B] = [lin(r), lin(g), lin(b)];
    const l = Math.cbrt(0.4122214708 * R + 0.5363325363 * G + 0.0514459929 * B);
    const m = Math.cbrt(0.2119034982 * R + 0.6806995451 * G + 0.1073969566 * B);
    const s = Math.cbrt(0.0883024619 * R + 0.2817188376 * G + 0.6299787005 * B);
    const L = 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s;
    const A = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
    const Bb = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
    const C = Math.hypot(A, Bb); const H = (Math.atan2(Bb, A) * 180 / Math.PI + 360) % 360;
    return [L, C, H];
  }
  /* ---- tương phản WCAG ---- */
  const lum = ([r, g, b]: RGB) => { const f = (v: number) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }; return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b); };
  const ratio = (a: RGB, b: RGB) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
  const grade = (r: number) => (r >= 7 ? 'AAA' : r >= 4.5 ? 'AA' : r >= 3 ? 'AA lớn' : 'Kém');
  /* ---- tên màu gần đúng (tiếng Việt) ---- */
  function nameOf(c: RGB): string {
    const [h, s, l] = hsl(c);
    if (l >= 96) return 'Trắng'; if (l <= 6) return 'Đen';
    if (s <= 8) return l > 70 ? 'Xám nhạt' : l < 30 ? 'Xám than' : 'Xám';
    const H: [number, string][] = [[12, 'Đỏ'], [30, 'Cam đỏ'], [45, 'Cam'], [62, 'Vàng'], [80, 'Vàng chanh'], [100, 'Xanh chanh'], [150, 'Xanh lá'], [175, 'Xanh ngọc'], [200, 'Xanh băng'], [225, 'Xanh trời'], [255, 'Xanh dương'], [280, 'Tím than'], [305, 'Tím'], [335, 'Hồng'], [350, 'Hồng đỏ'], [361, 'Đỏ']];
    let n = H.find(([x]) => h < x)![1];
    if (n === 'Cam' && l < 35) n = 'Nâu';
    const tone = l > 78 ? ' nhạt' : l < 28 ? ' đậm' : s < 30 ? ' xỉn' : '';
    return n + tone;
  }
  const [hh, ss, ll] = $derived(hsl(rgb));
  const [oL, oC, oH] = $derived(oklch(rgb));
  const rows = $derived(cur ? [
    { k: 'HEX', v: cur },
    { k: 'RGB', v: `rgb(${rgb[0]} ${rgb[1]} ${rgb[2]})` },
    { k: 'HSL', v: `hsl(${hh} ${ss}% ${ll}%)` },
    { k: 'OKLCH', v: `oklch(${(oL * 100).toFixed(1)}% ${oC.toFixed(3)} ${oH.toFixed(0)})` },
  ] : []);
  const onW = $derived(ratio(rgb, [255, 255, 255])), onB = $derived(ratio(rgb, [0, 0, 0]));
  let copied = $state('');
  async function cp(k: string, v: string) { await copyText(v); copied = k; say('Đã chép ' + v); setTimeout(() => copied === k && (copied = ''), 1200); }

  function pick() {
    if (isTauri) return onPick();
    // bản web: giả lập 1 lần hút (màu ngẫu nhiên dễ nhìn) để xem giao diện
    const h = Math.random() * 360, c = `hsl(${h} 70% 60%)`;
    const cv = document.createElement('canvas').getContext('2d')!; cv.fillStyle = c; cv.fillRect(0, 0, 1, 1);
    const d = cv.getImageData(0, 0, 1, 1).data;
    pushHist('#' + [d[0], d[1], d[2]].map(v => v.toString(16).padStart(2, '0')).join('').toUpperCase()); sel = null;
  }
</script>

<section class="card hm">
  <div class="hm-main">
    <!-- ô màu lớn + nút hút -->
    <button class="big" style="--c:{cur ?? 'transparent'};color:{cur ? ink(rgb) : 'var(--t2)'}" class:empty={!cur} onclick={pick}
      title="Hút màu — đứng hình màn đang có chuột, kính lúp 11×, bấm = chép · Shift + kéo = đo pixel · D = dò cạnh">
      <span class="eye"><svg viewBox="0 0 24 24"><path d="M14.5 4.5l5 5M17 2.5a2.1 2.1 0 0 1 3 3l-2 2-3-3zM15 7.5L6 16.5 5 20l3.5-1 9-9" /></svg></span>
      <span class="bt">{cur ? 'Hút màu khác' : 'Hút màu'}</span>
    </button>

    <div class="info">
      <div class="hd">
        <div class="nm"><b>{cur ? nameOf(rgb) : 'Hút màu & thước'}</b>
          <span>{cur ? 'bấm 1 dạng để chép' : 'kính lúp 11× · Shift + kéo đo pixel · D dò cạnh'}</span></div>
        {#if cur}
          <div class="hm-ct" title="Độ tương phản chữ (WCAG 2.1): ≥ 4,5 = AA, ≥ 7 = AAA">
            <span><i style="background:{cur};color:#fff">Aa</i>{onW.toFixed(1)} <em class:bad={onW < 3}>{grade(onW)}</em></span>
            <span><i style="background:{cur};color:#000">Aa</i>{onB.toFixed(1)} <em class:bad={onB < 3}>{grade(onB)}</em></span>
          </div>
        {/if}
      </div>
      {#if cur}
        <div class="fm">
          {#each rows as r (r.k)}
            <button class:ok={copied === r.k} onclick={() => cp(r.k, r.v)} title="Chép {r.v}">
              <span class="k">{r.k}</span><span class="v">{r.v}</span>
              <span class="cp">{#if copied === r.k}<svg viewBox="0 0 24 24"><path d="M5 12.5l4.5 4.5L19 7.5" /></svg>{:else}<svg viewBox="0 0 24 24"><rect x="8.5" y="8.5" width="11" height="11" rx="2.5" /><path d="M15.5 8.5V6.5a2 2 0 0 0-2-2h-7a2 2 0 0 0-2 2v7a2 2 0 0 0 2 2h2" /></svg>{/if}</span>
            </button>
          {/each}
        </div>
      {:else}
        <div class="tip">Bấm ô bên trái, nút Màu trên thanh Chụp, hoặc Win + Shift + C. 20 màu gần nhất nằm ở đây, đủ HEX · RGB · HSL · OKLCH.</div>
      {/if}
    </div>
  </div>

  {#if COL.hist.length}
    <div class="hist">
      <div class="stack">
        {#each COL.hist as c, i (c)}
          <button class="sw" class:on={c === cur} style="--c:{c};--i:{i}" onclick={() => (sel = c)} oncontextmenu={e => { e.preventDefault(); cp('h' + c, c); }}
            title="{c} — bấm: xem · chuột phải: chép HEX"></button>
        {/each}
      </div>
      <span class="n">{COL.hist.length}/20</span>
      <button class="lnk" onclick={() => { clearHist(); sel = null; }} title="Xoá lịch sử màu">Xoá</button>
    </div>
  {/if}
</section>

<style>
  .hm{display:flex;flex-direction:column;gap:12px}
  .hm-main{display:grid;grid-template-columns:132px minmax(0,1fr);gap:16px;align-items:stretch}
  .big{all:unset;box-sizing:border-box;cursor:pointer;position:relative;min-height:132px;border-radius:14px;background:var(--c);display:flex;flex-direction:column;justify-content:space-between;padding:10px;
    box-shadow:inset 0 0 0 1px rgba(255,255,255,.1),0 8px 24px -10px var(--c);transition:transform .15s,box-shadow .15s}
  .big:hover{transform:translateY(-1px)}
  .big.empty{background:conic-gradient(from 200deg,#B8EE8A,#64D5F0,#D984F7,#EB947F,#B8EE8A);color:#111 !important}
  .big.empty::after{content:'';position:absolute;inset:3px;border-radius:11px;background:var(--s2);z-index:0}
  .big > *{position:relative;z-index:1}
  .big.empty .eye,.big.empty .bt{color:var(--t1)}
  .eye{width:28px;height:28px;border-radius:50%;display:grid;place-items:center;background:color-mix(in srgb,currentColor 14%,transparent);backdrop-filter:blur(6px)}
  .eye svg{width:15px;height:15px;fill:none;stroke:currentColor;stroke-width:1.7;stroke-linecap:round;stroke-linejoin:round}
  .bt{font-size:11px;font-weight:600;opacity:.9}
  .info{display:flex;flex-direction:column;gap:10px;min-width:0}
  .hd{display:flex;align-items:flex-start;gap:10px;justify-content:space-between;flex-wrap:wrap}
  .nm{display:flex;flex-direction:column;gap:2px;min-width:0}
  .nm b{font-size:15px;font-weight:600;color:var(--t1)}
  .nm span{font-size:10px;color:var(--t3)}
  .hm-ct{display:flex;gap:6px;flex-wrap:wrap}
  .hm-ct span{display:inline-flex;align-items:center;gap:6px;padding:2px 8px 2px 2px;border-radius:999px;border:1px solid var(--line2);font:400 10px var(--mono);color:var(--t2)}
  .hm-ct i{font:italic 600 10px Georgia,serif;width:20px;height:20px;border-radius:50%;display:grid;place-items:center}
  .hm-ct em{font-style:normal;color:var(--ok)} .hm-ct em.bad{color:var(--bad)}
  .fm{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:6px}
  .fm button{all:unset;box-sizing:border-box;cursor:pointer;display:flex;align-items:center;gap:8px;height:30px;padding:0 6px 0 10px;border-radius:999px;background:var(--s3);transition:background .12s}
  .fm button:hover{background:var(--s1)}
  .fm .k{font-size:10px;font-weight:600;color:var(--t3);width:38px;flex:none}
  .fm .v{flex:1;min-width:0;font:400 11px var(--mono);color:var(--t1);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .fm .cp{width:20px;height:20px;border-radius:50%;display:grid;place-items:center;color:var(--t3);opacity:0;transition:opacity .12s}
  .fm button:hover .cp,.fm button.ok .cp{opacity:1}
  .fm button.ok .cp{color:var(--ok)}
  .fm svg{width:13px;height:13px;fill:none;stroke:currentColor;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}
  .tip{font-size:11px;color:var(--t3);line-height:1.5}
  .hist{display:flex;align-items:center;gap:10px;padding-top:10px;border-top:1px solid var(--line)}
  .stack{display:flex;flex:1;min-width:0;padding-left:6px}
  .sw{all:unset;cursor:pointer;width:26px;height:26px;flex:none;border-radius:50%;background:var(--c);margin-left:-6px;box-shadow:0 0 0 2px var(--s2);transition:margin .18s ease,transform .15s}
  .stack:hover .sw{margin-left:3px}
  .sw:hover{transform:translateY(-3px) scale(1.08);z-index:2}
  .sw.on{box-shadow:0 0 0 2px var(--s2),0 0 0 4px var(--t1)}
  .n{font:400 10px var(--mono);color:var(--t3)}
  .lnk{all:unset;cursor:pointer;font-size:10px;color:var(--t3)} .lnk:hover{color:var(--bad)}
  @container win (max-width:640px){ .hm-main{grid-template-columns:1fr} .big{min-height:80px} .fm{grid-template-columns:1fr} }
</style>
