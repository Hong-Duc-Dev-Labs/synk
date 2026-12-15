<script lang="ts">
  // 1.0.15 — Razer Viper V3 Pro gọn lại (người dùng: "nhìn nó cứ dài dài"): 1 khung chính = ảnh chuột + DPI
  // (mức DPI thành hàng chip ngang, 1 thanh kéo cho mức đang chọn) · 1 hàng 3 ô: Pin · Tần số gửi · Nguồn.
  import { D, POLL, stepDpi, useStage, setStage, addStage, removeStage, setStagesOn, setPolling, setSleep, setLowPower, drain } from './thietbi.svelte';
  import DpiTrack from './DpiTrack.svelte';
  import Lin from './Lin.svelte';
  import Pin from './Pin.svelte';
  import { IMG } from './devimg';
  let { sec = '', part = '' }: { sec?: string; part?: '' | 'top' | 'low' } = $props();   // top = phần phải thẻ trên (kiểu TP35) · low = hàng dưới
  const first = $derived(!sec || sec === 'dpi');
  const m = $derived(D.mouse!);
  const SC = ['#ff453a', '#30d158', '#0a84ff', '#64d2ff', '#ffd60a'];   // màu chấm từng mức (như đèn mức DPI)
  let live = $state(0);
  let edit = $state(false);
  /** mức đang sửa trên thanh kéo — mặc định mức đang dùng */
  let pickI = $state(-1);
  const ei = $derived(pickI >= 0 && pickI < m.stages.length ? pickI : Math.max(0, m.stage - 1));
  const dr = $derived(drain());
  const bat = $derived.by(() => {
    if (m.charging) return { t: m.battery >= 100 ? 'Đã sạc đầy' : 'Đang sạc', lv: 'ok' };
    if (m.battery <= 15) return { t: 'Pin yếu — cắm sạc sớm', lv: 'bad' };
    if (m.battery <= m.lowPower) return { t: 'Đang tiết kiệm pin', lv: 'warn' };
    if (m.battery <= 35) return { t: 'Pin còn ít', lv: 'warn' };
    return { t: 'Pin tốt', lv: 'ok' };
  });
  const hrs = (h: number) => (h >= 48 ? `${Math.round(h / 24)} ngày` : h >= 1 ? `${Math.round(h)} giờ` : `${Math.round(h * 60)} phút`);
  const pollHint = (hz: number) => hz >= 2000 ? 'Cần đầu thu HyperPolling / cắm dây · hao pin nhanh' : hz <= 500 ? 'Tiết kiệm pin, kém mượt hơn' : 'Cân bằng — mặc định';
  function typed(e: Event) {
    const v = Math.round(+(e.target as HTMLInputElement).value / 50) * 50; edit = false;
    if (v >= 100 && v <= 35000 && v !== m.stages[ei]) setStage(ei, v);
  }
</script>

{#if part === 'top'}
<!-- THẺ TRÊN kiểu TP35 — trạng thái DPI lớn · ô mức DPI · DPI ± và nút DPI · thanh sửa mức · tần số gửi -->
<div class="tq">
  <div class="tq-now"><span class="tq-dot" style="--c:{SC[Math.max(0, m.stage - 1)]}"></span>
    <div><b>{m.dpi} DPI</b><span>{m.stagesOn ? `mức ${m.stage} · ` : ''}{m.polling >= 1000 ? m.polling / 1000 + ' kHz' : m.polling + ' Hz'} · {m.wired ? 'cắm dây' : 'không dây'} · fw {m.firmware}</span></div></div>
  <div class="tq-tiles" style="--n:5" class:dimt={!m.stagesOn}>
    {#each m.stages as s, i (i)}
      <button class="tq-t" class:on={m.stage === i + 1} class:edt={ei === i && m.stage !== i + 1} style="--c:{SC[i]}" onclick={() => { pickI = i; useStage(i); }} title="Dùng mức {i + 1} · sửa ở thanh bên dưới">
        <i></i><b>{ei === i && live ? live : s}</b><span>mức {i + 1}</span></button>
    {/each}
    {#if m.stages.length < 5}<button class="tq-t off addt" onclick={addStage} title="Thêm mức DPI"><b>+</b><span>thêm mức</span></button>{/if}
  </div>
  <div class="tq-ctl">
    <div class="tq-c" style="--c:{SC[ei]}"><span class="tq-k"><Lin k="gauge" size={13} />Sửa mức {ei + 1}</span>
      <div class="edr">
        {#if edit}
          <input class="num" type="number" min="100" max="35000" step="50" value={m.stages[ei]} onblur={typed} onkeydown={e => e.key === 'Enter' && (e.target as HTMLInputElement).blur()} />
        {:else}
          <button class="val" onclick={() => (edit = true)} title="Bấm để gõ số">{live || m.stages[ei]}</button>
        {/if}
        <div class="trk">{#key ei}<DpiTrack value={m.stages[ei]} color={SC[ei]} bind:preview={live} onset={v => setStage(ei, v)} />{/key}</div>
        <button class="x" onclick={() => { removeStage(ei); pickI = -1; }} disabled={m.stages.length <= 1} title="Bỏ mức {ei + 1}" aria-label="Bỏ mức">×</button>
      </div></div>
    <div class="tq-c"><span class="tq-k"><Lin k="pointer" size={13} />DPI tạm</span>
      <div class="tq-vr"><button class="btn sm" onclick={() => stepDpi(-100)} title="−100 DPI">−</button><button class="btn sm" onclick={() => stepDpi(100)} title="+100 DPI">+</button></div></div>
    <div class="tq-c"><span class="tq-k"><Lin k="layers" size={13} />Nút DPI</span>
      <button class="tg" class:on={m.stagesOn} onclick={() => setStagesOn(!m.stagesOn)} aria-label="Bật các mức DPI" title="Tắt = nút DPI dưới chuột không đổi mức"></button></div>
  </div>
  <div class="tq-wide" class:on={m.polling >= 1000}>
    <div class="lt"><span class="tq-k"><Lin k="pulse" size={13} />Tần số gửi</span><em class:warnx={m.polling >= 2000}>{pollHint(m.polling)}</em></div>
    <div class="tq-seg">{#each POLL as hz}<button class:on={hz === m.polling} onclick={() => setPolling(hz)}>{hz >= 1000 ? hz / 1000 + 'k' : hz}</button>{/each}</div>
  </div>
</div>
{:else if part === 'low'}
<div class="row2">
  <section class="card bt {bat.lv}">
    <div class="dh"><Lin k="power" size={14} /><h4>Pin</h4><span class="sp"></span><span class="bs">{bat.t}</span></div>
    <div class="bv"><Pin pct={m.battery} charging={m.charging} size={20} /><b>{m.battery}%</b><span class="sub">{dr ? `${dr.rate.toFixed(1)} %/giờ · còn ~${hrs(dr.left)}` : m.charging ? 'Đang sạc' : 'Đang tính hao pin…'}</span></div>
  </section>
  <section class="card">
    <div class="dh"><Lin k="clock" size={14} /><h4>Nguồn</h4></div>
    <div class="kr"><span>Ngủ sau</span><input type="range" min="1" max="15" step="1" value={m.sleepMin} onchange={e => setSleep(+(e.target as HTMLInputElement).value)} /><em>{m.sleepMin} ph</em></div>
    <div class="kr"><span>Tiết kiệm &lt;</span><input type="range" min="5" max="100" step="5" value={m.lowPower} onchange={e => setLowPower(+(e.target as HTMLInputElement).value)} /><em>{m.lowPower}%</em></div>
  </section>
</div>
{:else if first}
<section class="card vh">
  <div class="img"><img src={IMG.viper} alt="Viper V3 Pro" draggable="false" />
    <span class="cap"><Pin pct={m.battery} charging={m.charging} size={12} />{m.battery}% · {m.wired ? 'cắm dây' : 'không dây'}</span></div>
  <div class="dpi">
    <div class="dh"><Lin k="gauge" size={15} /><h3>Độ nhạy</h3><span class="sp"></span>
      <span class="lab">Nút DPI dưới chuột</span><button class="tg" class:on={m.stagesOn} onclick={() => setStagesOn(!m.stagesOn)} aria-label="Bật các mức DPI" title="Tắt = nút DPI dưới chuột không đổi mức"></button></div>
    <div class="now">
      <button class="btn sm" onclick={() => stepDpi(-100)} title="−100 DPI">−</button>
      <b>{m.dpi}</b><span>DPI{m.stagesOn ? ` · mức ${m.stage}` : ''}</span>
      <button class="btn sm" onclick={() => stepDpi(100)} title="+100 DPI">+</button>
    </div>
    <div class="chips" class:dim={!m.stagesOn}>
      {#each m.stages as s, i (i)}
        <button class="chip" class:on={m.stage === i + 1} class:ed={ei === i} style="--sc:{SC[i]}"
          onclick={() => { pickI = i; useStage(i); }} title="Dùng mức {i + 1} · sửa trên thanh kéo bên dưới">
          <i></i><em>{i + 1}</em><b>{ei === i && live ? live : s}</b></button>
      {/each}
      {#if m.stages.length < 5}<button class="chip add" onclick={addStage} title="Thêm mức">+</button>{/if}
    </div>
    <div class="ed" style="--sc:{SC[ei]}">
      <span class="lbl">Mức {ei + 1}</span>
      {#if edit}
        <input class="num" type="number" min="100" max="35000" step="50" value={m.stages[ei]} onblur={typed} onkeydown={e => e.key === 'Enter' && (e.target as HTMLInputElement).blur()} />
      {:else}
        <button class="val" onclick={() => (edit = true)} title="Bấm để gõ số">{live || m.stages[ei]}</button>
      {/if}
      {#key ei}<DpiTrack value={m.stages[ei]} color={SC[ei]} bind:preview={live} onset={v => setStage(ei, v)} />{/key}
      <button class="x" onclick={() => { removeStage(ei); pickI = -1; }} disabled={m.stages.length <= 1} title="Bỏ mức {ei + 1}" aria-label="Bỏ mức"><svg width="10" height="10" viewBox="0 0 16 16" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M4 4l8 8M12 4l-8 8"/></svg></button>
    </div>
  </div>
</section>

<div class="row3">
  <section class="card bt {bat.lv}">
    <div class="dh"><Lin k="power" size={14} /><h4>Pin</h4></div>
    <div class="bv"><Pin pct={m.battery} charging={m.charging} size={20} /><b>{m.battery}%</b></div>
    <span class="bs">{bat.t}</span>
    <span class="sub">{dr ? `${dr.rate.toFixed(1)} %/giờ · còn ~${hrs(dr.left)}` : m.charging ? 'Đang sạc' : 'Đang tính hao pin…'}</span>
  </section>
  <section class="card">
    <div class="dh"><Lin k="pulse" size={14} /><h4>Tần số gửi</h4><span class="sp"></span><span class="lab">Hz</span></div>
    <div class="seg wide">{#each POLL as hz}<button class:on={hz === m.polling} onclick={() => setPolling(hz)}>{hz >= 1000 ? hz / 1000 + 'k' : hz}</button>{/each}</div>
    <span class="sub" class:warnx={m.polling >= 2000}>{pollHint(m.polling)}</span>
  </section>
  <section class="card">
    <div class="dh"><Lin k="clock" size={14} /><h4>Nguồn</h4><span class="sp"></span><span class="lab mono">fw {m.firmware}</span></div>
    <div class="kr"><span>Ngủ sau</span><input type="range" min="1" max="15" step="1" value={m.sleepMin} onchange={e => setSleep(+(e.target as HTMLInputElement).value)} /><em>{m.sleepMin} ph</em></div>
    <div class="kr"><span>Tiết kiệm &lt;</span><input type="range" min="5" max="100" step="5" value={m.lowPower} onchange={e => setLowPower(+(e.target as HTMLInputElement).value)} /><em>{m.lowPower}%</em></div>
  </section>
</div>
{/if}

<style>
  .sp{flex:1} .lab{font-size:11px;color:var(--t3)} .mono{font-family:var(--mono)}
  .dh{display:flex;align-items:center;gap:8px;color:var(--t2);margin-bottom:10px} .dh h3,.dh h4{margin:0} .dh h4{font-size:12.5px;font-weight:600;color:var(--t1)}
  .vh{display:grid;grid-template-columns:170px 1fr;gap:20px;align-items:center}
  .img{display:flex;flex-direction:column;align-items:center;gap:8px}
  .img img{width:150px;height:150px;object-fit:contain;filter:drop-shadow(0 14px 20px rgba(0,0,0,.5));pointer-events:none}
  .cap{display:inline-flex;align-items:center;gap:6px;font:400 11px var(--mono);color:var(--t3)}
  .dpi{min-width:0}
  .now{display:flex;align-items:baseline;gap:8px;margin-bottom:10px}
  .now b{font:500 30px var(--mono);letter-spacing:-1px;color:var(--t1)} .now span{font-size:11px;color:var(--t3);flex:1}
  .now .btn{align-self:center}
  .chips{display:flex;gap:6px;flex-wrap:wrap;margin-bottom:10px} .chips.dim{opacity:.5}
  .chip{all:unset;cursor:pointer;display:inline-flex;align-items:center;gap:6px;height:30px;padding:0 11px 0 9px;border-radius:999px;background:var(--s1);border:1px solid var(--line);font-size:12px;color:var(--t2)}
  .chip i{width:7px;height:7px;border-radius:50%;background:var(--sc)} .chip em{font:500 10px var(--mono);font-style:normal;color:var(--t3)}
  .chip b{font:500 12.5px var(--mono);color:var(--t1)}
  .chip.ed{border-color:var(--t3)} .chip.on{background:var(--ok);border-color:transparent} .chip.on b,.chip.on em{color:#000}
  .chip.add{justify-content:center;padding:0;width:30px;color:var(--ok);font-size:15px}
  .ed{display:flex;align-items:center;gap:10px;padding:8px 10px 4px;border-radius:10px;background:var(--s1)}
  .lbl{font-size:11px;color:var(--t3);flex:none}
  .val{all:unset;cursor:text;width:52px;font:500 13px var(--mono);color:var(--t1);flex:none}
  .num{width:60px;flex:none;background:var(--s2);border:1px solid var(--ok);border-radius:6px;color:var(--t1);font:500 12px var(--mono);padding:2px 4px}
  .x{all:unset;cursor:pointer;color:var(--t3);padding:4px;border-radius:6px;flex:none} .x:hover{color:var(--bad);background:var(--s3)} .x:disabled{opacity:.3;cursor:default}
  .row3{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:var(--gap-card,10px)}
  @container win (max-width:820px){ .vh{grid-template-columns:1fr} .row3{grid-template-columns:1fr} }
  .row3 .card{padding:12px 14px;display:flex;flex-direction:column;gap:6px}
  .row3 .dh{margin-bottom:2px}
  .bv{display:flex;align-items:center;gap:8px} .bv b{font:500 20px var(--mono);color:var(--t1)}
  .bs{font-size:11.5px;color:var(--t2)} .bt.warn .bs{color:var(--warn)} .bt.bad .bs{color:var(--bad)}
  .sub{font-size:10.5px;color:var(--t3)} .sub.warnx{color:var(--warn)}
  .kr{display:flex;align-items:center;gap:8px;font-size:11.5px;color:var(--t2)}
  .kr span{width:72px;flex:none} .kr input{flex:1;min-width:0;accent-color:var(--ok)}
  .kr em{font:500 11px var(--mono);color:var(--t2);font-style:normal;width:40px;text-align:right}
  /* thẻ trên kiểu TP35 */
  .dimt{opacity:.55}
  .tq-t.edt{opacity:.9;border-color:var(--t3)}
  .tq-t.addt{align-items:center;justify-content:center;color:var(--ok)} .tq-t.addt b{color:var(--ok);font-size:15px}
  .edr{display:flex;align-items:center;gap:8px}
  .edr .trk{flex:1;min-width:0}
  .edr .x{font-size:14px;line-height:1;padding:2px 6px}
  .warnx{color:var(--warn) !important}
  .row2{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:var(--gap-card,10px)}
  .row2 .card{padding:12px 14px;display:flex;flex-direction:column;gap:8px}
  .row2 .dh{margin-bottom:0}
  .bv .sub{margin-left:6px}
  .seg.wide{display:flex;width:100%;box-sizing:border-box} .seg.wide button{flex:1;padding-left:0;padding-right:0}
</style>
