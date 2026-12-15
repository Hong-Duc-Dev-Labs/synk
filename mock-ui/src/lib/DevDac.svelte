<script lang="ts">
  // 08/12 v3 — trang TP35 Pro, bám máy thật:
  // - phần đầu: hình máy (đèn RGB đổi màu theo luồng phát như thẻ hướng dẫn trong hộp, phím Vol± bấm được, 2 cổng ra),
  //   bảng màu đèn, âm lượng, gain cao/thấp, bật/tắt đèn;
  // - 3 trang như web Walkplay: EQ (đường cong kéo thả + bảng 10 điểm + thư viện mẫu), Mic, Bộ lọc DAC (5 bộ lọc + đáp ứng xung).
  // Rust mới ĐỌC firmware + bộ lọc; các lệnh ghi đang chờ ghi gói từ web Walkplay → đây là MẪU GIAO DIỆN (docs\ke-hoach-tp35-seiren.md).
  import { D, PRESETS, PRESET_INFO, PRESET_GROUPS, type PresetGroup, FTYPES, LEDS, LOUD, DAC_FILTERS, ledOf, impulse, eqWrite, usePreset, simStream, SIM_STREAMS, TPX, LED_STREAM, setGain, setLed, setVol, type Band, type Stream } from './thietbi.svelte';
  import EqCurve from './EqCurve.svelte';
  import Tp35Device from './Tp35Device.svelte';
  import Lin from './Lin.svelte';

  const d = $derived(D.dac!);
  const led = $derived(ledOf(d.stream));
  const ep = $derived(D.audio.flatMap(([, e]) => e).find(e => e.name.includes('TP35')));
  const vol = (k: number) => ep && setVol(ep.id, Math.max(0, Math.min(100, ep.volume + k)));

  import type { Snippet } from 'svelte';
  // head = tên thiết bị do khung trang Thiết bị đưa vào (thẻ trên: tên + ảnh trái, điều khiển phải)
  let { sec = 'main', head, compact = false }: { sec?: string; head?: Snippet; compact?: boolean } = $props();   // compact = gọn 1 màn
  const tab = $derived(sec);

  /* ---- luồng giả (chỉ web) ---- */
  const SIMS = SIM_STREAMS;
  const fmtRate = (s: Stream) => (s.dsd ? 'DSD' : String(s.rate).replace('.', ',') + ' kHz');

  /* ---- EQ ---- */
  let sel = $state(-1);
  const commit = (b: Band[]) => eqWrite('Ghi EQ', { bands: b, preset: 'Tuỳ chỉnh' });
  const fmtF = (f: number) => (f >= 1000 ? (f / 1000).toFixed(f % 1000 ? 1 : 0) + 'k' : String(f));
  const safePre = $derived(-Math.max(0, Math.ceil(Math.max(...d.bands.map(b => (b.t === 'LP' || b.t === 'HP' ? 0 : b.g))))));
  function editBand(i: number, k: keyof Band, v: string) {
    const b = d.bands.map(x => ({ ...x }));
    if (k === 't') b[i].t = v as Band['t'];
    else {
      const n = parseFloat(v.replace(',', '.')); if (!isFinite(n)) return;
      if (k === 'f') b[i].f = Math.round(Math.max(20, Math.min(20000, n)));
      if (k === 'q') b[i].q = Math.round(Math.max(0.2, Math.min(10, n)) * 100) / 100;
      if (k === 'g') b[i].g = Math.round(Math.max(-12, Math.min(12, n)) * 2) / 2;
    }
    commit(b);
  }
  // mẫu của tôi: lưu trong máy (bản thật: file cài đặt), nhập / xuất file JSON để chia sẻ
  let mine = $state<Record<string, Band[]>>(JSON.parse(localStorage.getItem('synk.tpMine') || '{}'));
  $effect(() => localStorage.setItem('synk.tpMine', JSON.stringify(mine)));
  function saveMine() {
    const n = prompt('Tên mẫu EQ:', d.preset === 'Tuỳ chỉnh' ? 'Của tôi ' + (Object.keys(mine).length + 1) : d.preset + ' (sửa)');
    if (n?.trim()) { mine[n.trim()] = d.bands.map(b => ({ ...b })); eqWrite(`Lưu mẫu "${n.trim()}"`, { preset: n.trim() }); }
  }
  function exportEq() {
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([JSON.stringify({ name: d.preset, preamp: d.preamp, bands: d.bands }, null, 1)], { type: 'application/json' }));
    a.download = `EQ-${d.preset}.json`; a.click();
  }
  let fileIn = $state<HTMLInputElement>();
  async function importEq(e: Event) {
    const f = (e.target as HTMLInputElement).files?.[0]; if (!f) return;
    try { const j = JSON.parse(await f.text()); if (!Array.isArray(j.bands) || j.bands.length !== 10) throw 0; mine[j.name || f.name] = j.bands; usePreset(j.name || f.name, j.bands); }
    catch { alert('File EQ không đúng dạng (cần 10 điểm).'); }
  }
  // so sánh A/B: giữ để nghe khi tắt EQ, thả ra bật lại
  let ab = $state(false);

  /* ---- đồng hồ mức PHÁT (TP35 không có mic) — nhảy theo nhạc; bản web giả lập nhịp nhạc, bản thật đọc peak trái / phải ---- */
  let lv = $state([0, 0]);
  let pk = $state(0);
  $effect(() => {
    if (sec !== 'mic') return;
    let t0 = performance.now();
    const t = setInterval(() => {
      const on = TPX.playing && !(ep?.muted) && TPX.jack !== '';
      const g = (ep?.volume ?? 50) / 100, tt = (performance.now() - t0) / 1000;
      const beat = Math.pow(Math.max(0, Math.sin(tt * Math.PI * 2 * 1.9)), 6);   // ~114 BPM
      lv = lv.map((v, c) => {
        const target = on ? Math.min(1, g * (0.45 + 0.4 * beat + (Math.random() - 0.5) * 0.25 + (c ? 0.03 : 0))) : 0;
        return target > v ? target : v * 0.82;   // lên nhanh, xuống chậm như VU
      });
      pk = Math.max(pk * 0.985, ...lv);
    }, 60);
    return () => clearInterval(t);
  });
  const dbOf = (v: number) => (v > 0.001 ? Math.max(-60, 20 * Math.log10(v)) : -60);
  const SEG = 24;

  /* ---- bộ lọc DAC ---- */
  const IR = DAC_FILTERS.map((_, i) => impulse(i));
  const irPath = (h: number[], w: number, ht: number) =>
    h.map((v, k) => (k ? 'L' : 'M') + ((k / (h.length - 1)) * w).toFixed(1) + ' ' + (ht * 0.6 - v * ht * 0.5).toFixed(1)).join('');
  /** nhóm mẫu EQ đang xem — mặc định nhóm chứa mẫu đang dùng */
  let pg = $state<PresetGroup>(PRESET_INFO.find(p => p.name === D.dac?.preset)?.g ?? 'game');
  const why = $derived(PRESET_INFO.find(p => p.name === D.dac?.preset)?.why ?? '');
</script>

<!-- ===== máy ===== -->
{#if tab === 'main'}
<section class:cp={compact} class="card hero" class:dtop={!!head} style="--c:{d.led ? led.color : 'transparent'}">
  <div class="dev">{#if head}<div class="dtt">{@render head()}</div>{/if}<Tp35Device size={compact ? 118 : 150} color={led.color} blink={led.blink} on={d.led} gain={d.gain} onvol={vol} /></div>
  <div class="hi">
    <div class="now">
      <span class="dot" style="--c:{led.color}" class:off={!d.led} class:blink={led.blink && d.led}></span>
      <div><b>{d.stream.uac === 1 ? 'UAC 1.0' : fmtRate(d.stream)}</b>
        <span>{d.stream.uac === 1 ? 'chế độ tương thích · tối đa 96 kHz / 24-bit' : `${d.stream.dsd ? 'DSD gốc' : `PCM · ${d.stream.bits}-bit`} · UAC 2.0`}</span></div>
      <span class="sp"></span>
      <span class="pill" class:hide={!!head} style="--c:{led.color}">{d.led ? `Đèn ${led.name.toLowerCase()}` : 'Đèn đang tắt'}</span>
    </div>

    <div class="leds">
      {#each LEDS as L}
        <button class="lc" class:on={led.k === L.k || (led.k === 'u1' && L.k === 'r')} style="--c:{L.color}" onclick={() => simStream(LED_STREAM[L.k])}
          title={L.k === 'i' ? 'DSD: cần trình phát hỗ trợ DSD (ASIO / DoP)' : `Đổi tần số phát sang ${String(LED_STREAM[L.k].rate).replace('.', ',')} kHz`}><i></i><b>{L.name}</b><span>{L.label}</span></button>
      {/each}
    </div>

    <div class="ctl">
      <div class="c vol">
        <span class="k"><Lin k="speaker" size={13} />Âm lượng</span>
        {#if ep}
          <div class="vr"><button class="btn sm" onclick={() => vol(-2)} aria-label="Giảm">−</button>
            <input type="range" min="0" max="100" value={ep.volume} style="--p:{ep.volume}%" onchange={e => setVol(ep.id, +(e.target as HTMLInputElement).value)} />
            <button class="btn sm" onclick={() => vol(2)} aria-label="Tăng">+</button><em>{ep.volume}%</em></div>
        {:else}<em class="mute">không thấy loa TP35 trong Windows</em>{/if}
      </div>
      <div class="c">
        <span class="k"><Lin k="bolt" size={13} />Gain ra</span>
        <div class="seg2"><button class:on={d.gain === 'low'} onclick={() => setGain('low')}>Thấp</button><button class:on={d.gain === 'high'} onclick={() => setGain('high')}>Cao</button></div>
      </div>
      <div class="c">
        <span class="k"><Lin k="sparkle" size={13} />Đèn trên máy</span>
        <button class="tg" class:on={d.led} onclick={() => setLed(!d.led)} aria-label="Đèn trên máy"></button>
      </div>
    </div>

    <!-- 1.0.18: Loudness — mục bật/tắt riêng (người dùng yêu cầu) -->
    <div class="loud" class:on={d.loud}>
      <div class="lt"><span class="k"><Lin k="speaker" size={13} />Loudness</span>
        <em>{d.loud ? `+${LOUD[d.loudLv][1]} dB trầm · +${LOUD[d.loudLv][2]} dB bổng — nghe nhỏ vẫn đầy tiếng` : 'Bù trầm và bổng khi nghe ở âm lượng nhỏ'}</em></div>
      <div class="seg2" class:dim={!d.loud}>{#each LOUD as L, i}<button class:on={d.loudLv === i} onclick={() => eqWrite(`Loudness ${L[0].toLowerCase()}`, { loudLv: i as 0 | 1 | 2, loud: true })}>{L[0]}</button>{/each}</div>
      <button class="tg" class:on={d.loud} onclick={() => eqWrite(d.loud ? 'Tắt Loudness' : 'Bật Loudness', { loud: !d.loud })} aria-label="Loudness"></button>
    </div>

    <div class="outs">
      <!-- jack đang cắm sáng lên + chữ "đang cắm"; jack trống mờ -->
      <div class="o" class:on={TPX.jack === '35'} class:idle={TPX.jack !== '35'}><span class="jk"></span><div><b>3,5 mm{#if TPX.jack === '35'}<em class="plug">đang cắm</em>{/if}</b><span>đơn · 112 mW @ 32 Ω</span></div></div>
      <div class="o bal" class:on={TPX.jack === '44'} class:idle={TPX.jack !== '44'}><span class="jk"></span><div><b>4,4 mm cân bằng{#if TPX.jack === '44'}<em class="plug">đang cắm</em>{/if}</b><span>262 mW @ 32 Ω · mạnh gấp ~2,3</span></div></div>
    </div>
    {#if !head}
    <p class="hint"><Lin k="command" size={12} />Phím trên máy: Vol+ và Vol− bấm cùng lúc = đổi gain · giữ cả hai 1 giây = bật/tắt đèn · bấm phím trên hình = bấm trên máy.</p>
    <label class="sim"><Lin k="pulse" size={12} />Giả lập luồng phát (chỉ bản web):
      <select onchange={e => simStream(SIMS[+(e.target as HTMLSelectElement).value][1])}>
        {#each SIMS as [n, s], i}<option value={i} selected={s.uac === d.stream.uac && s.rate === d.stream.rate && s.dsd === d.stream.dsd}>{n}</option>{/each}
      </select></label>
    <span class="fw"><Lin k="chip" size={12} />EPZ · firmware {d.firmware}{d.firmware === '1.7' ? ' (mới nhất)' : ''}</span>
    {/if}
  </div>
</section>

{:else if tab === 'eq'}
  <section class:cp={compact} class="card">
    <div class="dh"><span class="pre">{d.preset}</span>{#if why && !compact}<span class="why">{why}</span>{/if}<span class="sp"></span>
      <button class="btn sm" onpointerdown={() => (ab = true)} onpointerup={() => (ab = false)} onpointerleave={() => (ab = false)} title="Giữ để nghe khi không có EQ, thả ra bật lại"><span class="bt">Giữ để so </span>A/B</button>
      <button class="btn sm" onclick={() => usePreset('Phẳng')} title="Đặt lại EQ phẳng"><Lin k="repeat" size={12} /><span class="bt">Đặt lại</span></button>
      <button class="btn sm" onclick={saveMine} title="Lưu thành mẫu của tôi"><Lin k="backup" size={12} /><span class="bt">Lưu mẫu</span></button>
      <span class="lab">EQ</span><button class="tg" class:on={d.eqOn} onclick={() => eqWrite(d.eqOn ? 'Tắt EQ' : 'Bật EQ', { eqOn: !d.eqOn })} aria-label="Bật EQ"></button></div>

    <div class="lib">
      <span class="pg">{#each PRESET_GROUPS as g}<button class:on={pg === g.k} onclick={() => (pg = g.k)}>{g.name}</button>{/each}</span>
      {#each PRESET_INFO.filter(p => p.g === pg) as p (p.name)}<button class:on={d.preset === p.name} onclick={() => usePreset(p.name)} title={p.why}>{p.name}</button>{/each}
      {#if Object.keys(mine).length}<span class="gl">Của tôi</span>{/if}
      {#each Object.entries(mine) as [n, b]}<span class="mine" class:on={d.preset === n}><button onclick={() => usePreset(n, b)}>{n}</button><button class="x" title="Xoá mẫu" onclick={() => delete mine[n]}>×</button></span>{/each}
      <span class="sp"></span>
      <button class="ic" onclick={() => fileIn?.click()} title="Nhập file EQ"><Lin k="folder" size={13} /></button>
      <button class="ic" onclick={exportEq} title="Xuất file EQ để chia sẻ"><Lin k="backup" size={13} /></button>
      <input type="file" accept=".json" hidden bind:this={fileIn} onchange={importEq} />
    </div>

    <EqCurve h={compact ? 122 : 230} bands={d.bands} preamp={d.preamp} on={d.eqOn && !ab} oncommit={commit} bind:sel />
    <p class="hint" class:gone={compact}><Lin k="drag" size={12} />Kéo điểm: ngang = tần số, dọc = mức · cuộn chuột = độ rộng Q · nhấp đúp = về 0 dB · nét đứt = riêng điểm đang chọn.</p>

    <details class="adv"><summary>Chỉnh bằng số (nâng cao)</summary>
    <div class="tbl">
      <span class="rh">Hz</span>{#each d.bands as b, i}<input class:sel={sel === i} value={b.f} onfocus={() => (sel = i)} onchange={e => editBand(i, 'f', (e.target as HTMLInputElement).value)} />{/each}
      <span class="rh">Q</span>{#each d.bands as b, i}<input class:sel={sel === i} value={b.q} onfocus={() => (sel = i)} onchange={e => editBand(i, 'q', (e.target as HTMLInputElement).value)} />{/each}
      <span class="rh">Loại</span>{#each d.bands as b, i}<select class:sel={sel === i} onfocus={() => (sel = i)} onchange={e => editBand(i, 't', (e.target as HTMLSelectElement).value)}>
        {#each FTYPES as [k, n]}<option value={k} selected={(b.t ?? 'PK') === k} title={n}>{k}</option>{/each}</select>{/each}
      <span class="rh">dB</span>{#each d.bands as b, i}<input class:sel={sel === i} class:up={b.g > 0} class:dn={b.g < 0} value={(b.g > 0 ? '+' : '') + b.g} onfocus={() => (sel = i)} onchange={e => editBand(i, 'g', (e.target as HTMLInputElement).value)} />{/each}
    </div>
    <p class="hint"><Lin k="info" size={12} />PK đỉnh · LS kệ trầm · HS kệ bổng · LP cắt cao · HP cắt thấp.</p>
    </details>

    <div class="kr"><span><Lin k="gauge" size={13} />Tiền khuếch đại</span>
      <div class="sl"><input type="range" min="-12" max="0" step="0.5" value={d.preamp} onchange={e => eqWrite('Tiền khuếch đại', { preamp: +(e.target as HTMLInputElement).value })} /><em>{d.preamp} dB</em>
        {#if d.preamp > safePre}<button class="btn sm" onclick={() => eqWrite('Tiền khuếch đại an toàn', { preamp: safePre })}>Đặt {safePre} dB</button>{/if}</div></div>
    {#if d.preamp > safePre}<p class="hint warnx"><Lin k="warn" size={12} />EQ đang tăng tới +{-safePre} dB — hạ tiền khuếch đại để không vỡ tiếng khi nhạc to.</p>{/if}
  </section>

{:else if tab === 'mic' && compact}
  <!-- gọn: vạch L/R nằm ngang + dB + âm lượng — vừa cột phải -->
  <section class="card cp micc">
    <div class="mh"><Lin k="speaker" size={14} /><b>Đang phát</b>
      <span class="now" class:idle={!(TPX.playing && TPX.jack)}>{!TPX.jack ? 'chưa cắm' : TPX.playing ? (ep?.muted ? 'tắt tiếng' : 'có nhạc') : 'im lặng'}</span>
      <span class="sp"></span><b class="db">{dbOf(Math.max(...lv)).toFixed(0)}<small> dB</small></b></div>
    {#each ['L', 'R'] as n, c}
      <div class="hb"><span>{n}</span><div class="hbar">{#each Array(SEG) as _, s}<i class:lit={s < Math.round(lv[c] * SEG)} class:hot={s >= SEG - 4} class:mid={s >= SEG - 9 && s < SEG - 4}></i>{/each}</div></div>
    {/each}
    {#if ep}
      <div class="vr"><button class="btn sm" onclick={() => vol(-2)} aria-label="Giảm">−</button>
        <input type="range" min="0" max="100" value={ep.volume} style="--p:{ep.volume}%" onchange={e => setVol(ep.id, +(e.target as HTMLInputElement).value)} />
        <button class="btn sm" onclick={() => vol(2)} aria-label="Tăng">+</button><em>{ep.volume}%</em></div>
    {/if}
    <span class="pkl">đỉnh {dbOf(pk).toFixed(1).replace('.', ',')} dB · {TPX.jack === '44' ? '4,4 mm cân bằng' : TPX.jack === '35' ? '3,5 mm' : 'chưa cắm tai nghe'}</span>
  </section>

{:else if tab === 'mic'}
  <!-- thay khối Gain mic (TP35 Pro không có mic) → âm lượng nhảy theo nhạc đang phát -->
  <section class:cp={compact} class="card mic">
    <div class="meters">
      {#each ['Trái', 'Phải'] as n, c}
        <div class="m"><div class="bars">{#each Array(SEG) as _, s}<i class:lit={s < Math.round(lv[c] * SEG)} class:hot={s >= SEG - 4} class:mid={s >= SEG - 9 && s < SEG - 4}></i>{/each}</div><span>{n}</span></div>
      {/each}
    </div>
    <div class="mr">
      <h3><Lin k="speaker" size={15} />Đang phát
        <span class="now" class:idle={!(TPX.playing && TPX.jack)}>{!TPX.jack ? 'chưa cắm tai nghe' : TPX.playing ? (ep?.muted ? 'đang tắt tiếng' : 'có nhạc') : 'im lặng'}</span></h3>
      <p class="hint">Mức tiếng ra tai nghe, nhảy theo nhạc đang phát — chạm vạch đỏ là sắp méo, hạ âm lượng hoặc preamp EQ.</p>
      <div class="pl"><b>{dbOf(Math.max(...lv)).toFixed(0)}<small> dB</small></b><span>đỉnh {dbOf(pk).toFixed(1).replace('.', ',')} dB · {TPX.jack === '44' ? '4,4 mm cân bằng' : TPX.jack === '35' ? '3,5 mm' : '—'}</span></div>
      {#if ep}
        <div class="vr big"><button class="btn sm" onclick={() => vol(-2)} aria-label="Giảm">−</button>
          <input type="range" min="0" max="100" value={ep.volume} style="--p:{ep.volume}%" onchange={e => setVol(ep.id, +(e.target as HTMLInputElement).value)} />
          <button class="btn sm" onclick={() => vol(2)} aria-label="Tăng">+</button><em>{ep.volume}%</em></div>
      {:else}<p class="hint">Không thấy loa TP35 trong Windows.</p>{/if}
    </div>
  </section>

{:else}
  <section class:cp={compact} class="card">
    <div class="three">
      <div class="c"><span class="k"><Lin k="chip" size={13} />Chế độ khuếch đại</span>
        <div class="seg2"><button class:on={d.mode === 'H'} onclick={() => eqWrite('Class-H', { mode: 'H' })}>Class-H</button><button class:on={d.mode === 'AB'} onclick={() => eqWrite('Class-AB', { mode: 'AB' })}>Class-AB</button></div>
        <span class="sub">{d.mode === 'H' ? 'Mát, tiết kiệm pin điện thoại.' : 'Tuyến tính hơn, ấm máy và tốn điện hơn.'}</span></div>
      <div class="c" class:gone={compact}><span class="k"><Lin k="bolt" size={13} />Gain ra</span>
        <div class="seg2"><button class:on={d.gain === 'low'} onclick={() => setGain('low')}>Thấp</button><button class:on={d.gain === 'high'} onclick={() => setGain('high')}>Cao</button></div>
        <span class="sub">{d.gain === 'low' ? 'Tai nghe nhạy (IEM) — ít rè nền.' : 'Tai nghe khó kéo, trở kháng cao.'}</span></div>
      <div class="c"><span class="k"><Lin k="anchor" size={13} />{compact ? 'Cân bằng L / R' : 'Cân bằng trái – phải'}</span>
        <div class="balr"><b>L</b><input type="range" min="-10" max="10" value={d.balance} style="--p:{(d.balance + 10) * 5}%" onchange={e => eqWrite('Cân bằng kênh', { balance: +(e.target as HTMLInputElement).value })} /><b>R</b></div>
        <span class="sub">{d.balance === 0 ? 'Giữa' : d.balance < 0 ? `Lệch trái ${-d.balance}` : `Lệch phải ${d.balance}`}
          {#if d.balance}<button class="lnk" onclick={() => eqWrite('Cân bằng về giữa', { balance: 0 })}>về giữa</button>{/if}</span></div>
    </div>

    <div class="irbig" class:gone={compact}>
      <div class="irh"><b>{DAC_FILTERS[d.filter].id}</b><span>{DAC_FILTERS[d.filter].name}</span><span class="sp"></span><em>đáp ứng xung · hình minh hoạ dạng chuẩn, không đo từ máy</em></div>
      <svg viewBox="0 0 640 170" preserveAspectRatio="none">
        {#each [0.25, 0.5, 0.75] as gx}<line x1={640 * gx} x2={640 * gx} y1="0" y2="170" class="gv" />{/each}
        <line x1="0" x2="640" y1={170 * 0.6} y2={170 * 0.6} class="g0" />
        <path d={irPath(IR[d.filter], 640, 170)} class="ir" />
      </svg>
    </div>

    <div class="flts">
      {#each DAC_FILTERS as F, i}
        <button class="fc" class:on={d.filter === i} title={F.name + ' — ' + F.d} onclick={() => eqWrite(`Bộ lọc ${F.id}`, { filter: i })}>
          <span class="fn"><i></i>{F.id}</span><span class="fd">{F.d}</span>
          <svg viewBox="0 0 200 60" preserveAspectRatio="none"><line x1="0" x2="200" y1="36" y2="36" class="g0" /><path d={irPath(IR[i], 200, 60)} class="ir" /></svg>
        </button>
      {/each}
    </div>
    <p class="hint" class:gone={compact}><Lin k="command" size={12} />Trên máy TP35 (bản thường): giữ Vol+ và Vol− 3 giây để chuyển bộ lọc.</p>
  </section>
{/if}

<style>
  section,.tabs,.demo-note{flex:none}
  .demo-note{display:flex;align-items:center;gap:6px;margin:0 4px 10px;font-size:11px;color:var(--warn)}
  .sp{flex:1}
  .hint{display:flex;align-items:center;gap:6px;margin:8px 0 0;font-size:11px;color:var(--t3)} .hint.warnx{color:var(--warn)}
  .seg2{display:inline-flex;padding:2px;border-radius:9px;background:var(--s1);border:1px solid var(--line)}
  .seg2 button{all:unset;cursor:pointer;padding:4px 12px;border-radius:7px;font-size:11px;color:var(--t2)}
  .seg2 button.on{background:var(--ok);color:#000;font-weight:600}
  .btn.sm{display:inline-flex;align-items:center;gap:5px}

  /* máy */
  .pill.hide{display:none}
  /* gọn 1 màn (compact) */
  .gone{display:none !important}
  .cp{padding:12px 14px}
  .hero.cp .hi{gap:8px}
  .cp .now b{font-size:24px}
  .cp .lc{padding:6px 8px}
  .cp .ctl{gap:8px}
  .cp .c{padding:7px 10px;gap:5px}
  .cp .loud{margin-top:0;padding:7px 10px}
  .cp .o{padding:6px 10px}
  .cp .dh{margin-bottom:6px} .cp .lib{margin-bottom:6px}
  .cp .kr{padding-top:6px;margin-top:6px}
  .cp .bt{display:none}
  .cp .three{grid-template-columns:1fr;gap:6px}
  .cp .three .c{flex-direction:row;align-items:center;justify-content:space-between;gap:10px}
  .cp .three .c .sub{display:none}
  .cp .three .balr{flex:1;max-width:190px}
  .cp .sub{font-size:10px}
  .cp .flts{grid-template-columns:repeat(5,minmax(0,1fr));gap:5px;margin-top:8px}
  .cp .fc{padding:6px 5px 4px;gap:3px;min-width:0;overflow:hidden}
  .cp .fn{font-size:9px;gap:3px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;letter-spacing:-.2px}
  .cp .fn i{flex:none}
  .cp .tbl{overflow-x:auto}
  .cp .fd{display:none}
  .cp .fc svg{height:22px}
  .micc{display:flex;flex-direction:column;gap:6px}
  .micc .mh{display:flex;align-items:center;gap:6px;font-size:12px}
  .micc .mh b{font-weight:600;color:var(--t1)}
  .micc .now{font:600 10px var(--ui);color:#111;background:var(--ok);padding:1px 7px;border-radius:999px}
  .micc .now.idle{background:var(--s1);color:var(--t3)}
  .micc .db{font:500 18px/1 var(--mono)} .micc .db small{font-size:10px;color:var(--t3)}
  .hb{display:flex;align-items:center;gap:6px} .hb span{font:600 10px var(--mono);color:var(--t3);width:9px}
  .hbar{flex:1;display:flex;gap:2px}
  .hbar i{flex:1;height:8px;border-radius:2px;background:var(--s1)}
  .hbar i.lit{background:var(--ok)} .hbar i.lit.mid{background:#d4f03c} .hbar i.lit.hot{background:var(--bad)}
  .pkl{font:400 10px var(--mono);color:var(--t3)}
  .hero{display:grid;grid-template-columns:200px 1fr;gap:20px;align-items:center;
    background:radial-gradient(120% 90% at 10% 40%,color-mix(in srgb,var(--c,#35e07a) 9%,transparent),transparent 60%),var(--s2)}
  .dev{display:flex;justify-content:center;padding:6px 0}
  .hi{min-width:0;display:flex;flex-direction:column;gap:12px}
  .now{display:flex;align-items:center;gap:12px}
  .now b{display:block;font:500 28px/1 var(--mono);color:var(--t1)} .now div span{font:400 11px var(--mono);color:var(--t3)}
  .dot{width:14px;height:14px;border-radius:50%;background:var(--c);box-shadow:0 0 0 4px color-mix(in srgb,var(--c) 22%,transparent),0 0 18px var(--c);flex:none}
  .dot.off{background:#3a3f46;box-shadow:none} .dot.blink{animation:bl 1.6s ease-in-out infinite}
  @keyframes bl{50%{opacity:.15}}
  .pill{font:500 11px var(--mono);padding:3px 10px;border-radius:999px;color:var(--c);border:1px solid color-mix(in srgb,var(--c) 45%,transparent);background:color-mix(in srgb,var(--c) 10%,transparent)}
  .leds{display:grid;grid-template-columns:repeat(5,1fr);gap:6px}
  .lc{all:unset;box-sizing:border-box;cursor:pointer;display:flex;flex-direction:column;gap:2px;padding:8px 9px;border-radius:10px;border:1px solid var(--line);background:var(--s1);opacity:.55;transition:.15s}
  .lc i{width:9px;height:9px;border-radius:50%;background:var(--c);margin-bottom:3px}
  .lc b{font-size:11.5px;color:var(--t1);font-weight:600} .lc span{font:400 10px var(--mono);color:var(--t3)}
  .lc:hover{opacity:.85}
  .lc.on{opacity:1;border-color:color-mix(in srgb,var(--c) 60%,transparent);background:color-mix(in srgb,var(--c) 10%,var(--s1))}
  .lc.on i{box-shadow:0 0 10px var(--c)}
  .ctl{display:grid;grid-template-columns:1.6fr auto auto;gap:10px}
  .loud{display:flex;align-items:center;gap:12px;margin-top:10px;padding:9px 11px;border-radius:10px;background:var(--s1);border:1px solid var(--line)}
  .loud.on{border-color:color-mix(in srgb,var(--ok) 40%,transparent)}
  .loud .lt{flex:1;min-width:0;display:flex;flex-direction:column;gap:3px}
  .loud .lt em{font-style:normal;font-size:10.5px;color:var(--t3);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .loud.on .lt em{color:var(--t2)}
  .seg2.dim{opacity:.5}
  .c{display:flex;flex-direction:column;gap:6px;padding:9px 11px;border-radius:10px;background:var(--s1);border:1px solid var(--line)}
  .k{display:inline-flex;align-items:center;gap:6px;font-size:11px;color:var(--t3)}
  .vr{display:flex;align-items:center;gap:7px} .vr input{flex:1;min-width:60px;accent-color:var(--ok)}
  .vr em{font:500 12px var(--mono);color:var(--t1);font-style:normal;min-width:38px;text-align:right}
  .mute{font-size:11px;color:var(--t3);font-style:normal}
  .outs{display:grid;grid-template-columns:1fr 1fr;gap:8px}
  .o{display:flex;align-items:center;gap:10px;padding:8px 11px;border-radius:10px;border:1px dashed var(--line2)}
  .o b{display:block;font-size:12px;color:var(--t1)} .o span{font:400 10.5px var(--mono);color:var(--t3)}
  .jk{width:16px;height:16px;border-radius:50%;background:#050607;box-shadow:0 0 0 4px #1b1e22;flex:none}
  .o.bal .jk{box-shadow:0 0 0 4px #c9a24a}
  .o.idle{opacity:.45}
  .o.on{border-style:solid;border-color:color-mix(in srgb,var(--ok) 55%,transparent);background:color-mix(in srgb,var(--ok) 7%,transparent)}
  .o.on .jk{background:var(--ok);box-shadow:0 0 0 4px color-mix(in srgb,var(--ok) 35%,#1b1e22),0 0 12px var(--ok)}
  .plug{font:600 10px var(--ui);font-style:normal;color:#111;background:var(--ok);padding:1px 7px;border-radius:999px;margin-left:8px;vertical-align:1px}
  .sim{display:flex;align-items:center;gap:6px;font-size:11px;color:var(--warn)}
  .sim select{background:var(--s1);color:var(--t1);border:1px solid var(--line2);border-radius:6px;font-size:11px;padding:2px 4px}

  /* tab */
  .tabs{display:flex;align-items:center;gap:4px;margin:14px 2px 10px}
  .tabs button{all:unset;cursor:pointer;display:inline-flex;align-items:center;gap:6px;padding:6px 14px;border-radius:999px;font-size:12.5px;color:var(--t2);border:1px solid transparent}
  .tabs button:hover{background:var(--s1)} .tabs button.on{background:var(--s2);border-color:var(--line2);color:var(--t1)}
  .adv{margin-top:10px} .adv summary{cursor:pointer;font-size:11px;color:var(--t2);padding:4px 0;user-select:none} .adv summary:hover{color:var(--t1)}
  .fw{display:inline-flex;align-items:center;gap:6px;font:400 11px var(--mono);color:var(--t3)}

  /* EQ */
  .dh{display:flex;align-items:center;gap:8px;margin-bottom:10px} .lab{font-size:11px;color:var(--t3)}
  .pre{font:500 12px var(--mono);color:var(--ok);padding:2px 10px;border-radius:999px;border:1px solid color-mix(in srgb,var(--ok) 40%,transparent)}
  .lib{display:flex;flex-wrap:wrap;align-items:center;gap:5px;margin-bottom:10px}
  .gl{font-size:10px;color:var(--t3);margin:0 2px 0 4px}
  .why{font-size:10px;color:var(--t3);margin-left:8px;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .pg{display:inline-flex;gap:2px;padding:3px;border-radius:999px;background:var(--s3);margin-right:6px}
  .pg button{all:unset;cursor:pointer;padding:3px 10px;border-radius:999px;font-size:11px;color:var(--t2)} .pg button:hover{color:var(--t1)}
  .pg button.on{background:var(--s1);color:var(--t1);font-weight:600}
  .lib > button:not(.ic),.mine{all:unset;cursor:pointer;padding:4px 11px;border-radius:999px;border:1px solid var(--line2);font-size:11.5px;color:var(--t2)}
  .lib > button.on,.mine.on{background:var(--ok);color:#000;border-color:transparent}
  .mine{display:inline-flex;gap:6px;padding-right:6px} .mine button{all:unset;cursor:pointer} .mine .x{opacity:.5} .mine .x:hover{opacity:1}
  .ic{all:unset;cursor:pointer;display:grid;place-items:center;width:28px;height:26px;border-radius:7px;color:var(--t2)} .ic:hover{background:var(--s1)}
  .tbl{display:grid;grid-template-columns:38px repeat(10,1fr);gap:4px;margin-top:10px;align-items:center}
  .rh{font-size:10.5px;color:var(--t3)}
  .tbl input,.tbl select{min-width:0;width:100%;box-sizing:border-box;text-align:center;font:400 11.5px var(--mono);color:var(--t1);background:var(--s1);border:1px solid var(--line);border-radius:6px;padding:4px 0}
  .tbl select{appearance:none;cursor:pointer}
  .tbl .sel{border-color:#8ff0ff} .tbl input.up{color:var(--ok)} .tbl input.dn{color:var(--warn)}
  .kr{display:flex;align-items:center;justify-content:space-between;gap:10px;padding:10px 0 0;margin-top:10px;border-top:1px solid var(--line);font-size:12px;color:var(--t2)}
  .kr > span:first-child{display:inline-flex;align-items:center;gap:7px} .kr :global(.lin){color:var(--t3)}
  .kr.dis{opacity:.6} .badge{font:400 10.5px var(--mono);color:var(--warn);border:1px solid color-mix(in srgb,var(--warn) 40%,transparent);padding:1px 8px;border-radius:999px}
  .sl{display:flex;align-items:center;gap:8px} .sl input{width:150px;accent-color:var(--ok)}
  .sl em{font:500 11px var(--mono);color:var(--t2);font-style:normal;min-width:48px;text-align:right}

  /* Mic */
  .mic{display:grid;grid-template-columns:auto 1fr;gap:28px;align-items:center}
  .meters{display:flex;gap:18px;padding:4px 10px}
  .m{display:flex;flex-direction:column;align-items:center;gap:6px} .m span{font-size:10.5px;color:var(--t3)}
  .bars{display:flex;flex-direction:column-reverse;gap:3px}
  .bars i{width:46px;height:5px;border-radius:2px;background:var(--s1)}
  .bars i.lit{background:var(--ok)} .bars i.lit.mid{background:#d4f03c} .bars i.lit.hot{background:var(--bad)}
  .mr h3{display:flex;align-items:center;gap:8px;margin:0} .mr .hint{margin:4px 0 12px}
  .vr.big input{min-width:200px}
  .mr h3 .now{margin-left:6px;font:600 10px var(--ui);color:#111;background:var(--ok);padding:1px 8px;border-radius:999px}
  .mr h3 .now.idle{background:var(--s1);color:var(--t3)}
  .pl{display:flex;align-items:baseline;gap:10px;margin-bottom:10px}
  .pl b{font:500 26px/1 var(--mono);color:var(--t1);min-width:90px} .pl b small{font-size:12px;color:var(--t3)}
  .pl span{font:400 11px var(--mono);color:var(--t3)}

  /* Bộ lọc DAC */
  .three{display:grid;grid-template-columns:repeat(3,1fr);gap:10px}
  .sub{font-size:11px;color:var(--t3)}
  .balr{display:flex;align-items:center;gap:8px} .balr b{font:500 11px var(--mono);color:var(--t3)} .balr input{flex:1;accent-color:var(--ok)}
  .lnk{all:unset;cursor:pointer;color:var(--ok);margin-left:6px;text-decoration:underline}
  .irbig{margin-top:12px;padding:10px 12px;border-radius:10px;background:#090a0e;border:1px solid var(--line)}
  .irh{display:flex;align-items:baseline;gap:10px;margin-bottom:6px} .irh b{font:500 13px var(--mono);color:var(--t1)} .irh span{font-size:11.5px;color:var(--t2)}
  .irh em{font-size:10.5px;color:var(--t3);font-style:normal}
  .irbig svg{width:100%;height:150px;display:block}
  .ir{fill:none;stroke:#a68bff;stroke-width:1.8;vector-effect:non-scaling-stroke}
  .g0{stroke:rgba(255,160,60,.45);vector-effect:non-scaling-stroke} .gv{stroke:rgba(255,255,255,.06);stroke-dasharray:3 4;vector-effect:non-scaling-stroke}
  .flts{display:grid;grid-template-columns:repeat(5,1fr);gap:8px;margin-top:10px}
  .fc{all:unset;cursor:pointer;display:flex;flex-direction:column;gap:5px;padding:9px 10px;border-radius:10px;background:var(--s1);border:1px solid var(--line);transition:.15s}
  .fc:hover{border-color:var(--line2)} .fc.on{border-color:#a68bff;background:color-mix(in srgb,#a68bff 10%,var(--s1))}
  .fn{display:flex;align-items:center;gap:6px;font:500 11.5px var(--mono);color:var(--t1)} .fn i{width:6px;height:6px;border-radius:50%;background:var(--t3)} .fc.on .fn i{background:#a68bff}
  .fd{font-size:10.5px;color:var(--t3);line-height:1.35;min-height:28px}
  .fc svg{width:100%;height:46px}

  @media (max-width: 820px){
    .hero{grid-template-columns:1fr} .leds{grid-template-columns:repeat(3,1fr)} .ctl,.three{grid-template-columns:1fr}
    .flts{grid-template-columns:repeat(2,1fr)} .mic{grid-template-columns:1fr}
  }
</style>
