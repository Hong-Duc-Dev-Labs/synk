<script lang="ts">
  // 08/12 v3 — trang Razer Seiren V3 Chroma.
  // Phần đầu: hình micro có dải đèn chạy đúng hiệu ứng / màu / tốc độ đang chọn, cạnh đó chỉnh đèn đầy đủ
  // (màu chính + phụ, bảng màu nhanh, mã hex, màu gần đây, tốc độ, hướng, mật độ — chỉ hiện thông số hiệu ứng đó dùng).
  // Dưới: Micro (đồng hồ mức, gain / tai nghe / nghe lại giọng, lấy mẫu, lọc), Núm & nút, Báo đỉnh & chỉ báo âm lượng.
  // Bản Rust chưa có giao thức của Seiren → MẪU GIAO DIỆN (docs\ke-hoach-tp35-seiren.md, giai đoạn 3).
  import { onMount } from 'svelte';
  import { D, EFFECTS, FX_PARAMS, SWATCHES, micSet, lightSet, type Mic } from './thietbi.svelte';
  import SeirenDevice from './SeirenDevice.svelte';
  import Lin from './Lin.svelte';
  import type { Snippet } from 'svelte';
  let { sec = '', head, compact = false }: { sec?: string; head?: Snippet; compact?: boolean } = $props();   // head = tên thiết bị (khung thẻ trên) · compact = gọn 1 màn
  const show = (k: string) => !sec || sec === k;
  const m = $derived(D.mic!);
  const L = $derived(m.light);
  const micEp = $derived(D.audio.flatMap(([, e]) => e).find(e => e.capture && e.name.includes('Seiren')));
  const muted = $derived(!!micEp?.muted);
  const num = (e: Event) => +(e.target as HTMLInputElement).value;

  /* ---- màu gần đây ---- */
  let recent = $state<string[]>(JSON.parse(localStorage.getItem('synk.micRecent') || '[]'));
  function pick(k: 'color' | 'color2' | 'peakColor' | 'volColor', c: string, what: string) {
    lightSet(what, k, c);
    recent = [c, ...recent.filter(x => x !== c)].slice(0, 6);
    localStorage.setItem('synk.micRecent', JSON.stringify(recent));
  }
  let slot = $state<'color' | 'color2'>('color');
  const params = $derived(FX_PARAMS[L.effect] ?? []);

  /* ---- đèn chạy (xem trước) ---- */
  const N = 14;
  let segs = $state<string[]>(Array(N).fill('#000'));
  let lvl = $state(0);
  /** lịch sử mức thu cho dải sóng (40 cột, ~20 lần/giây theo đồng hồ đèn) */
  let hist = $state<number[]>(Array(40).fill(0));
  let showVol = 0; // tới thời điểm này thì hiện chỉ báo âm lượng
  const hex = (h: string) => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16));
  const rgb = (r: number, g: number, b: number, k: number) => `rgb(${Math.round(r * k)},${Math.round(g * k)},${Math.round(b * k)})`;
  const hsl = (h: number, k: number) => `hsl(${((h % 360) + 360) % 360} 100% ${Math.round(50 * k)}%)`;
  const mix = (a: string, b: string, t: number, k: number) => { const A = hex(a), B = hex(b); return rgb(A[0] + (B[0] - A[0]) * t, A[1] + (B[1] - A[1]) * t, A[2] + (B[2] - A[2]) * t, k); };
  const star = Array.from({ length: N }, () => Math.random());
  onMount(() => {
    let raf = 0, t0 = performance.now(), last = 0;
    const tick = (now: number) => {
      raf = requestAnimationFrame(tick);
      if (now - last < 50) return;   // ~20 khung/giây là đủ mượt, đỡ nặng máy (trước: 60 lần/giây làm trang ì, bấm chậm ăn)
      last = now;
      const t = (now - t0) / 1000, l = D.mic?.light;
      if (!l) return;
      lvl = Math.max(0, Math.min(1, (D.mic!.gain / 100) * (0.4 + 0.35 * Math.abs(Math.sin(t * 2.7)) + 0.3 * Math.random())));
      hist = [...hist.slice(1), muted ? 0 : lvl];   // dải sóng mic
      const k = l.brightness / 100, sp = 0.35 + l.speed * 0.35, dir = l.dir === 'r' ? -1 : 1;
      if (!l.on || (l.offMuted && muted)) { segs = Array(N).fill('#15171a'); return; }
      if (l.peak && lvl > 0 && 20 * Math.log10(lvl) > l.peakDb) { segs = Array(N).fill(l.peakColor); return; }
      if (l.volInd && now < showVol) { const n = Math.round((D.mic!.gain / 100) * N); segs = Array.from({ length: N }, (_, i) => (i < n ? l.volColor : '#15171a')); return; }
      segs = Array.from({ length: N }, (_, i) => {
        switch (l.effect) {
          case 'Static': return mix(l.color, l.color, 0, k);
          case 'Spectrum Cycling': return hsl(t * 60 * sp, k);
          case 'Wave': return hsl(t * 120 * sp + dir * i * (360 / N), k);
          case 'Wheel': { const p = (((t * sp * 0.6 * -dir) % 1) + 1) % 1 * N, d = Math.min(Math.abs(i - p), N - Math.abs(i - p)); return hsl(t * 40 + i * 8, k * Math.max(0.12, 1 - d / 4)); }
          case 'Tidal': { const w = (Math.sin(t * 2 * sp + dir * i * 0.6) + 1) / 2; return mix(l.color, l.color2, w, k); }
          case 'Starlight': { const ph = (t * sp * 0.6 + star[i] * 7) % (6.5 - l.density); const b = ph < 1 ? Math.sin(ph * Math.PI) : 0; return mix('#000000', i % 2 ? l.color2 : l.color, b, k); }
          default: { const f = 0.55 + 0.45 * Math.random() * Math.abs(Math.sin(t * 3 * sp + i)); return rgb(255, 60 + 120 * f * Math.random(), 10, k * f); } // Fire
        }
      });
    };
    raf = requestAnimationFrame(tick); return () => cancelAnimationFrame(raf);
  });
  function setGainMic(v: number) { micSet(`Gain micro ${v}`, 'gain', v); showVol = performance.now() + 1500; }

  const SL: [keyof Mic, string, string][] = [
    ['head', 'speaker', 'Tai nghe'],
    ['monitor', 'ring', 'Nghe lại giọng'],
  ];
  const TG: [keyof Mic, string, string, string][] = [
    ['hpf', 'filter', 'Lọc tần thấp', 'Cắt tiếng ù, rung bàn, quạt'],
    ['advGain', 'gauge', 'Gain nâng cao', 'Tự giới hạn khi nói to để không vỡ tiếng'],
    ['radio', 'speaker', 'EQ giọng radio', 'Giọng dày, ấm hơn'],
    ['gate', 'stack', 'Cổng chặn ồn', 'Tắt mic khi không nói'],
  ];
  /** màu chấm + chú thích cho 7 ô hiệu ứng ở thẻ trên */
  const FXC: Record<string, string> = { Fire: '#ff7a2f', 'Spectrum Cycling': '#d984f7', Starlight: '#f5d14f', Static: '#64d5f0', Tidal: '#4aa8ff', Wave: '#b8ee8a', Wheel: '#ff6b81' };
  const FXD: Record<string, string> = { Fire: 'lửa', 'Spectrum Cycling': 'đổi màu', Starlight: 'lấp lánh', Static: '1 màu', Tidal: 'sóng 2 màu', Wave: 'cầu vồng', Wheel: 'vòng quay' };
  const db = $derived(lvl > 0 ? Math.max(-60, 20 * Math.log10(lvl)) : -60);
</script>

<!-- ===== micro + đèn ===== -->
{#if head}
<!-- THẺ TRÊN theo kiểu TP35 — tên + ảnh micro (đèn chạy) trái; trạng thái lớn · 7 ô hiệu ứng · 3 ô điều khiển · Báo đỉnh · 2 ô thông tin -->
<section class="card hero dtop" class:cp={compact}>
  <div class="dev"><div class="dtt">{@render head()}</div><div class="sxw"><div class="sxi"><SeirenDevice {segs} {muted} size={374} /></div></div><span class="mcap">{muted ? 'đang tắt tiếng' : L.on ? L.effect : 'đèn tắt'}</span></div>
  <div class="tq">
    <div class="tq-now"><span class="tq-dot" style="--c:{muted ? 'var(--bad)' : 'var(--ok)'}"></span>
      <div><b>{db.toFixed(0)} dB</b><span>{muted ? 'đang tắt tiếng' : 'đang thu'} · {String(m.rate).replace('.', ',')} kHz · USB-C</span></div>
      <!-- sóng giọng nói đang thu — cột mới vào bên phải, cũ trôi sang trái; vạch đỏ = vượt ngưỡng báo đỉnh -->
      <div class="wv" class:mut={muted} title="Tiếng đang thu từ mic">{#each hist as h, i (i)}<i style="height:{Math.max(6, h * 100)}%" class:pk={h > 0 && 20 * Math.log10(h) > L.peakDb}></i>{/each}</div></div>
    <div class="tq-tiles" style="--n:7">
      {#each EFFECTS as f}
        <button class="tq-t" class:on={L.on && L.effect === f} style="--c:{FXC[f] ?? 'var(--ok)'}" onclick={() => { if (!L.on) lightSet('Bật đèn', 'on', true); lightSet(`Hiệu ứng ${f}`, 'effect', f); }}>
          <i></i><b>{f.replace(' Cycling', '')}</b><span>{FXD[f] ?? ''}</span></button>
      {/each}
    </div>
    <div class="tq-ctl">
      <div class="tq-c"><span class="tq-k"><Lin k="mic" size={13} />Gain micro</span>
        <div class="tq-vr"><button class="btn sm" onclick={() => setGainMic(Math.max(0, m.gain - 2))} aria-label="Giảm">−</button>
          <input type="range" min="0" max="100" value={m.gain} onchange={e => setGainMic(num(e))} />
          <button class="btn sm" onclick={() => setGainMic(Math.min(100, m.gain + 2))} aria-label="Tăng">+</button><em>{m.gain}%</em></div></div>
      <div class="tq-c"><span class="tq-k"><Lin k="pulse" size={13} />Lấy mẫu</span>
        <div class="tq-seg">{#each (compact ? [44.1, 48, 96] : [48, 96]) as r}<button class:on={m.rate === r} onclick={() => micSet(`Lấy mẫu ${r} kHz`, 'rate', r as Mic['rate'])}>{r}</button>{/each}</div></div>
      <div class="tq-c"><span class="tq-k"><Lin k="sparkle" size={13} />Đèn</span>
        <button class="tg" class:on={L.on} onclick={() => lightSet(L.on ? 'Tắt đèn' : 'Bật đèn', 'on', !L.on)} aria-label="Đèn"></button></div>
    </div>
    {#if compact}
      <!-- gọn: phần Micro gộp lên thẻ trên — 2 thanh tai nghe / nghe lại + 4 công tắc -->
      <div class="tq-ctl tq-2">
        {#each SL as [k, ico, name]}
          <div class="tq-c"><span class="tq-k"><Lin k={ico} size={13} />{name}</span>
            <div class="tq-vr"><input type="range" min="0" max="100" value={m[k] as number} onchange={e => micSet(`${name} ${num(e)}`, k, num(e) as never)} /><em>{m[k]}%</em></div></div>
        {/each}
      </div>
      <div class="tq-tiles" style="--n:4">
        {#each TG as [k, ico, name, tip]}
          <button class="tq-t tq-sw" class:on={m[k] as boolean} style="--c:var(--ok)" onclick={() => micSet(`${name}: ${m[k] ? 'tắt' : 'bật'}`, k, !m[k] as never)} title={tip}>
            <b><Lin k={ico} size={12} />{name}</b><span class="tg" class:on={m[k] as boolean}></span></button>
        {/each}
      </div>
    {/if}
    <div class="tq-wide" class:on={L.peak} class:gone={compact}>
      <div class="lt"><span class="tq-k"><Lin k="warn" size={13} />Báo đỉnh</span><em>{L.peak ? `Đèn đổi màu khi tiếng vượt ${L.peakDb} dB` : 'Cả dải đèn đổi màu khi nói quá to'}</em></div>
      <div class="tq-seg" class:dim={!L.peak}>{#each [-6, -3, 0] as v}<button class:on={L.peakDb === v} onclick={() => lightSet(`Ngưỡng báo đỉnh ${v} dB`, 'peakDb', v)}>{v} dB</button>{/each}</div>
      <button class="tg" class:on={L.peak} onclick={() => lightSet(`Báo đỉnh: ${L.peak ? 'tắt' : 'bật'}`, 'peak', !L.peak)} aria-label="Báo đỉnh"></button>
    </div>
    <div class="tq-outs" class:gone={compact}>
      <div class="tq-o"><Lin k="speaker" size={14} /><div><b>Tai nghe 3,5 mm</b><span>âm lượng {m.head}% · nghe trực tiếp</span></div></div>
      <div class="tq-o"><Lin k="ring" size={14} /><div><b>Nghe lại giọng</b><span>{m.monitor}%</span></div></div>
    </div>
  </div>
</section>
{/if}
<div class="mb" class:g3={compact}>
{#if show('light')}
<section class="card hero" class:nodev={!!head} class:cp={compact}>
  {#if !head}<div class="dev"><SeirenDevice {segs} {muted} /><span class="mcap">{muted ? 'đang tắt tiếng' : L.on ? L.effect : 'đèn tắt'}</span></div>{/if}
  <div class="li">
    <div class="dh"><Lin k="sparkle" size={15} /><h3>Đèn Chroma</h3><span class="sp"></span>
      <span class="lab">{L.on ? 'Bật' : 'Tắt'}</span><button class="tg" class:on={L.on} onclick={() => lightSet(L.on ? 'Tắt đèn' : 'Bật đèn', 'on', !L.on)} aria-label="Bật đèn"></button></div>
    <div class="lbody" class:dim={!L.on}>
      <div class="fx" class:gone={compact}>{#each EFFECTS as f}<button class:on={L.effect === f} onclick={() => lightSet(`Hiệu ứng ${f}`, 'effect', f)}>{f}</button>{/each}</div>

      {#if params.includes('color')}
        <div class="colors">
          <div class="slots">
            <button class="slot" class:on={slot === 'color'} onclick={() => (slot = 'color')}><i style="background:{L.color}"></i>Màu chính</button>
            {#if params.includes('color2')}<button class="slot" class:on={slot === 'color2'} onclick={() => (slot = 'color2')}><i style="background:{L.color2}"></i>Màu phụ</button>{/if}
          </div>
          <div class="sw">
            {#each SWATCHES as c}<button class="s" class:on={L[params.includes('color2') ? slot : 'color'] === c} style="--c:{c}" onclick={() => pick(params.includes('color2') ? slot : 'color', c, 'Màu đèn')} aria-label={c}></button>{/each}
            <label class="cust" title="Chọn màu bất kỳ"><input type="color" value={L[params.includes('color2') ? slot : 'color']} onchange={e => pick(params.includes('color2') ? slot : 'color', (e.target as HTMLInputElement).value, 'Màu đèn')} /><Lin k="palette" size={13} /></label>
            <input class="hex" value={L[params.includes('color2') ? slot : 'color']} onchange={e => { const v = (e.target as HTMLInputElement).value.trim(); if (/^#?[0-9a-f]{6}$/i.test(v)) pick(params.includes('color2') ? slot : 'color', v.startsWith('#') ? v : '#' + v, 'Màu đèn'); }} />
          </div>
          {#if recent.length}<div class="rc"><span>Gần đây</span>{#each recent as c}<button class="s sm" style="--c:{c}" onclick={() => pick(params.includes('color2') ? slot : 'color', c, 'Màu đèn')} aria-label={c}></button>{/each}</div>{/if}
        </div>
      {:else}
        <p class="hint"><Lin k="info" size={12} />{L.effect} tự chạy theo dải màu cầu vồng — chỉ chỉnh tốc độ{params.includes('dir') ? ' và hướng' : ''}.</p>
      {/if}

      <div class="kr first"><span><Lin k="sparkle" size={13} />Độ sáng</span>
        <div class="sl"><input type="range" min="0" max="100" value={L.brightness} onchange={e => lightSet(`Độ sáng ${num(e)}`, 'brightness', num(e))} /><em>{L.brightness}%</em></div></div>
      {#if params.includes('speed')}
        <div class="kr"><span><Lin k="gauge" size={13} />Tốc độ</span>
          <div class="sl"><input type="range" min="1" max="5" value={L.speed} onchange={e => lightSet(`Tốc độ ${num(e)}`, 'speed', num(e))} /><em>{['', 'rất chậm', 'chậm', 'vừa', 'nhanh', 'rất nhanh'][L.speed]}</em></div></div>
      {/if}
      {#if params.includes('density')}
        <div class="kr"><span><Lin k="dots" size={13} />Mật độ sao</span>
          <div class="sl"><input type="range" min="1" max="5" value={L.density} onchange={e => lightSet(`Mật độ ${num(e)}`, 'density', num(e))} /><em>{L.density}/5</em></div></div>
      {/if}
      {#if params.includes('dir')}
        <div class="kr"><span><Lin k="repeat" size={13} />Hướng chạy</span>
          <div class="seg"><button class:on={L.dir === 'l'} onclick={() => lightSet('Hướng: sang trái', 'dir', 'l')}>← Trái</button><button class:on={L.dir === 'r'} onclick={() => lightSet('Hướng: sang phải', 'dir', 'r')}>Phải →</button></div></div>
      {/if}
    </div>
  </div>
</section>
{/if}

<div class="dm" class:cp={compact}>
  {#if show('mic') && !compact}
  <section class="card">
    <div class="dh"><Lin k="mic" size={15} /><h3>Micro</h3><span class="sp"></span><span class="lab mono">{db.toFixed(0)} dB · {m.rate} kHz</span></div>
    <div class="meter" title="Mức tiếng đang thu"><i style="left:{(lvl * 100).toFixed(1)}%"></i><s style="left:{(Math.pow(10, L.peakDb / 20) * 100).toFixed(1)}%" class="pk" title="ngưỡng báo đỉnh"></s></div>
    <div class="kr"><span><Lin k="mic" size={13} />Gain micro</span>
      <div class="sl"><input type="range" min="0" max="100" value={m.gain} onchange={e => setGainMic(num(e))} /><em>{m.gain}</em></div></div>
    {#each SL as [k, ico, name]}
      <div class="kr"><span><Lin k={ico} size={13} />{name}</span>
        <div class="sl"><input type="range" min="0" max="100" value={m[k] as number} onchange={e => micSet(`${name} ${num(e)}`, k, num(e) as never)} /><em>{m[k]}</em></div></div>
    {/each}
    <div class="kr"><span><Lin k="pulse" size={13} />Tần số lấy mẫu</span>
      <div class="seg">{#each [44.1, 48, 96] as r}<button class:on={m.rate === r} onclick={() => micSet(`Lấy mẫu ${r} kHz`, 'rate', r as Mic['rate'])}>{r} kHz</button>{/each}</div></div>
    <!-- 1.0.15: 4 công tắc thành lưới 2×2 (trước: 4 dòng dài) — bấm cả ô để bật / tắt -->
    <div class="tgs">
      {#each TG as [k, ico, name, tip]}
        <button class="tgc" class:on={m[k] as boolean} onclick={() => micSet(`${name}: ${m[k] ? 'tắt' : 'bật'}`, k, !m[k] as never)} title={tip}>
          <Lin k={ico} size={13} /><span><b>{name}</b><em>{tip}</em></span><i class="tg" class:on={m[k] as boolean}></i></button>
      {/each}
    </div>
  </section>
  {/if}

  {#if show('alert') || show('knob')}
  <div class="col">
    <section class="card" class:cp={compact}>
      <div class="dh"><Lin k="warn" size={15} /><h3>Báo đỉnh · nút trên micro</h3></div>
      <div class="kr first"><span class="tx"><b><Lin k="warn" size={13} />Báo đỉnh</b><em>Cả dải đèn đổi màu khi tiếng vượt ngưỡng</em></span>
        <div class="acts"><label class="dotc" style="--c:{L.peakColor}"><input type="color" value={L.peakColor} onchange={e => pick('peakColor', (e.target as HTMLInputElement).value, 'Màu báo đỉnh')} /></label>
          <button class="tg" class:on={L.peak} onclick={() => lightSet(`Báo đỉnh: ${L.peak ? 'tắt' : 'bật'}`, 'peak', !L.peak)} aria-label="Báo đỉnh"></button></div></div>
      <div class="kr" class:dim={!L.peak}><span><Lin k="gauge" size={13} />Ngưỡng</span>
        <div class="sl"><input type="range" min="-12" max="0" value={L.peakDb} onchange={e => lightSet(`Ngưỡng báo đỉnh ${num(e)} dB`, 'peakDb', num(e))} /><em>{L.peakDb} dB</em></div></div>
      <div class="kr"><span class="tx"><b><Lin k="layers" size={13} />Chỉ báo âm lượng</b><em>Vặn núm / đổi gain: dải đèn hiện mức trong 1,5 giây</em></span>
        <div class="acts"><label class="dotc" style="--c:{L.volColor}"><input type="color" value={L.volColor} onchange={e => pick('volColor', (e.target as HTMLInputElement).value, 'Màu chỉ báo')} /></label>
          <button class="tg" class:on={L.volInd} onclick={() => lightSet(`Chỉ báo âm lượng: ${L.volInd ? 'tắt' : 'bật'}`, 'volInd', !L.volInd)} aria-label="Chỉ báo âm lượng"></button></div></div>
      <div class="kr"><span><Lin k="mic" size={13} />Tắt đèn khi mic tắt tiếng</span>
        <button class="tg" class:on={L.offMuted} onclick={() => lightSet('Tắt đèn khi tắt tiếng', 'offMuted', !L.offMuted)} aria-label="Tắt đèn khi tắt tiếng"></button></div>
      <div class="kr"><span><Lin k="power" size={13} />Tắt đèn khi tắt màn hình</span>
        <button class="tg" class:on={L.offWithDisplay} onclick={() => lightSet('Tắt đèn theo màn hình', 'offWithDisplay', !L.offWithDisplay)} aria-label="Tắt đèn theo màn hình"></button></div>
      <div class="kr"><span><Lin k="ring" size={13} />Núm vặn trước chỉnh</span>
        <div class="seg"><button class:on={m.dial === 'mic'} onclick={() => micSet('Núm: âm lượng mic', 'dial', 'mic')}>Mic</button><button class:on={m.dial === 'head'} onclick={() => micSet('Núm: âm lượng tai nghe', 'dial', 'head')}>Tai nghe</button></div></div>
      <div class="kr"><span class="tx"><b><Lin k="power" size={13} />Nút tắt tiếng đa năng</b><em>Chạm 2 lần: đổi hiệu ứng đèn · 3 lần: bật/tắt gain nâng cao</em></span>
        <button class="tg" class:on={m.multi} onclick={() => micSet(`Nút đa năng: ${m.multi ? 'tắt' : 'bật'}`, 'multi', !m.multi)} aria-label="Nút đa năng"></button></div>
    </section>
  </div>
  {/if}
</div>
</div>

<style>
  .demo-note{display:flex;align-items:center;gap:6px;margin:0 4px 10px;font-size:11px;color:var(--warn)}
  section,.dm,.demo-note{flex:none}
  .sp{flex:1} .lab{font-size:11px;color:var(--t3)} .mono{font-family:var(--mono)}
  .dh{display:flex;align-items:center;gap:8px;color:var(--t2);margin-bottom:10px} .dh h3{margin:0}
  .hint{display:flex;align-items:center;gap:6px;margin:8px 0 4px;font-size:11px;color:var(--t3)}
  .dim{opacity:.5}   /* 09/12: không khoá ngầm (người dùng tưởng nút hỏng) — vẫn chỉnh được khi tắt */

  .hero{display:grid;grid-template-columns:230px 1fr;gap:22px;align-items:center}
  .hero.nodev{grid-template-columns:1fr}
  .dev{display:flex;flex-direction:column;align-items:center;gap:8px} .mcap{font:400 11px var(--mono);color:var(--t3)}
  .li{min-width:0}
  .fx{display:flex;flex-wrap:wrap;gap:5px;margin-bottom:12px}
  .fx button{all:unset;cursor:pointer;padding:5px 11px;border-radius:999px;border:1px solid var(--line2);font-size:11.5px;color:var(--t2)}
  .fx button.on{background:var(--ok);color:#000;border-color:transparent;font-weight:600}
  .colors{display:flex;flex-direction:column;gap:8px;padding:10px 12px;border-radius:10px;background:var(--s1);border:1px solid var(--line);margin-bottom:10px}
  .slots{display:flex;gap:6px}
  .slot{all:unset;cursor:pointer;display:inline-flex;align-items:center;gap:7px;padding:4px 10px 4px 5px;border-radius:999px;font-size:11.5px;color:var(--t2);border:1px solid var(--line)}
  .slot i{width:16px;height:16px;border-radius:50%;box-shadow:inset 0 0 0 1px rgba(255,255,255,.2)} .slot.on{border-color:var(--t2);color:var(--t1)}
  .sw{display:flex;flex-wrap:wrap;align-items:center;gap:7px}
  .s{all:unset;cursor:pointer;width:22px;height:22px;border-radius:50%;background:var(--c);box-shadow:inset 0 0 0 1px rgba(255,255,255,.18);transition:transform .1s}
  .s:hover{transform:scale(1.12)} .s.on{box-shadow:0 0 0 2px var(--s1),0 0 0 4px var(--c)} .s.sm{width:16px;height:16px}
  .cust{position:relative;display:grid;place-items:center;width:22px;height:22px;border-radius:50%;cursor:pointer;color:var(--t2);background:conic-gradient(red,yellow,lime,cyan,blue,magenta,red)}
  .cust :global(.lin){color:#000;opacity:.0} .cust input{position:absolute;inset:0;opacity:0;cursor:pointer}
  .hex{width:78px;font:400 11.5px var(--mono);color:var(--t1);background:var(--s2);border:1px solid var(--line2);border-radius:6px;padding:3px 6px;text-transform:uppercase}
  .rc{display:flex;align-items:center;gap:6px} .rc span{font-size:10.5px;color:var(--t3);margin-right:2px}

  .dm{display:flex;gap:12px;align-items:flex-start} .dm > *{flex:1;min-width:0}
  .col{display:flex;flex-direction:column;gap:12px}
  /* gọn 1 màn: Micro lên thẻ trên; dưới = Đèn | Báo đỉnh & nút */
  .gone{display:none !important}
  .mb{display:contents}
  .wv{flex:1;min-width:120px;height:34px;margin-left:14px;display:flex;align-items:center;gap:2px;padding:0 8px;border-radius:9px;background:var(--s1);border:1px solid var(--line)}
  .wv i{flex:1;min-height:2px;border-radius:2px;background:linear-gradient(var(--ok),color-mix(in srgb,var(--ok) 45%,transparent));transition:height .08s}
  .wv i.pk{background:var(--bad)}
  .wv.mut i{background:var(--t3);opacity:.4}
  .mb.g3{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:var(--gap-card,10px);align-items:start}
  .mb.g3 .dm,.mb.g3 .col{display:contents}
  .cp{padding:12px 14px}
  .cp .dh{margin-bottom:6px}
  .cp .kr{padding-top:4px;margin-top:4px;font-size:11px}
  .cp .kr.first{padding-top:0;margin-top:0;border-top:0}
  .cp .tx em{display:none}
  .cp .colors{padding:8px 10px;gap:6px;margin-bottom:6px}
  .cp .sw{gap:5px}
  .cp .tgs{margin-top:6px;gap:5px}
  .cp .tgc{padding:6px 8px;gap:6px;font-size:11px}
  .cp .tgc em{display:none}
  .cp .seg button{padding-left:8px;padding-right:8px}
  .meter{position:relative;height:8px;border-radius:4px;background:linear-gradient(90deg,var(--ok) 0 65%,var(--warn) 65% 85%,var(--bad) 85%);overflow:hidden;margin-bottom:4px}
  .meter i{position:absolute;top:0;bottom:0;right:0;background:#1a1d22;transition:left .06s linear}
  .meter s{position:absolute;top:0;bottom:0;width:2px;background:var(--bad)}
  .kr{display:flex;align-items:center;justify-content:space-between;gap:12px;padding:9px 0 0;margin-top:9px;border-top:1px solid var(--line);font-size:12px;color:var(--t2)}
  .kr.first{border-top:0;margin-top:0;padding-top:0}
  .kr > span:first-child{display:inline-flex;align-items:center;gap:7px;min-width:0} .kr :global(.lin){color:var(--t3)}
  .tx{flex-direction:column;align-items:flex-start !important;gap:2px !important;flex:1}
  .tx b{display:inline-flex;align-items:center;gap:7px;font-weight:400}
  .tx em{font-style:normal;font-size:10.5px;color:var(--t3);margin-left:20px}
  .sl{display:flex;align-items:center;gap:8px;flex:none} .sl input{width:150px;accent-color:var(--ok)}
  .sl em{font:500 11px var(--mono);color:var(--t2);font-style:normal;min-width:56px;text-align:right}
  .acts{display:flex;align-items:center;gap:8px;flex:none}
  .tgs{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:6px;margin-top:10px}
  .tgc{all:unset;box-sizing:border-box;cursor:pointer;display:flex;align-items:center;gap:8px;padding:8px 10px;border-radius:10px;background:var(--s1);border:1px solid var(--line);font-size:12px;color:var(--t2)}
  .tgc:hover{border-color:var(--line2)} .tgc.on{border-color:color-mix(in srgb,var(--ok) 45%,transparent)}
  .tgc :global(.lin){color:var(--t3);flex:none}
  .tgc span{display:flex;flex-direction:column;min-width:0;flex:1} .tgc b{font-weight:500;color:var(--t1)}
  .tgc em{font-style:normal;font-size:10px;color:var(--t3);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .tgc .tg{pointer-events:none;flex:none}
  .dotc{position:relative;width:20px;height:20px;border-radius:50%;background:var(--c);box-shadow:inset 0 0 0 1px rgba(255,255,255,.2);cursor:pointer}
  .dotc input{position:absolute;inset:0;opacity:0;cursor:pointer}
  @media (max-width: 820px){ .hero{grid-template-columns:1fr} .dm{flex-direction:column;align-items:stretch} }
</style>
