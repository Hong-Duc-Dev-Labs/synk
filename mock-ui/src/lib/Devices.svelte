<script lang="ts">
  // 09/12 v5 — tab Thiết bị ít bấm (người dùng chốt "cột thiết bị + cuộn 1 trang"):
  // - cột trái LUÔN hiện các thiết bị đang cắm (ảnh thật + pin) → 1 bấm đổi thiết bị, không còn màn danh sách / nút quay ra;
  // - bên phải mọi mục xếp 1 trang cuộn; hàng chip mục dính trên cùng tự sáng theo chỗ đang cuộn, bấm chip = cuộn tới.
  // Chỉ hiện thiết bị quét thấy. Bản web: "Giả lập" (cắm / lỗi / pin) gấp gọn dưới cột trái.
  import { onMount, tick } from 'svelte';
  import { D, SIM, DEVICES, refresh, ensureRead, simPlug, simStream, SIM_STREAMS, TPX, devStatus as status, type DevId } from './thietbi.svelte';
  import DevMouse from './DevMouse.svelte';
  import DevMic from './DevMic.svelte';
  import DevDac from './DevDac.svelte';
  import DevMx from './DevMx.svelte';
  import DevSsd from './DevSsd.svelte';
  import Lin from './Lin.svelte';
  import Pin from './Pin.svelte';
  import SsdStat from './SsdStat.svelte';
  import { IMG, CARD } from './devimg';
  onMount(ensureRead);

  const err = $derived(D.msg.startsWith('✗'));
  const found = $derived(DEVICES.filter(x => D.found.includes(x.id)));
  /** thiết bị đang xem: lần trước / do trang chủ, khay chỉ định (synk.devOpen) — rút ra thì lấy cái đầu tiên */
  let want = $state<DevId | null>((localStorage.getItem('synk.devOpen') as DevId) || null);
  const cur = $derived(found.find(x => x.id === want) ?? found[0] ?? null);
  function pickDev(id: DevId) { want = id; localStorage.setItem('synk.devOpen', id); sec = ''; pane?.scrollTo({ top: 0 }); }
  onMount(() => {
    const on = () => { want = (localStorage.getItem('synk.devOpen') as DevId) || want; sec = ''; };
    addEventListener('synk-dev-open', on); return () => removeEventListener('synk-dev-open', on);
  });
  let mxApp = $state('all');

  /* ---- cuộn 1 trang: chip mục tự sáng theo chỗ đang cuộn ---- */
  let pane = $state<HTMLElement>();
  let sec = $state('');
  function onScroll() {
    if (!pane || !cur) return;
    const top = pane.getBoundingClientRect().top + 70;
    let k = cur.secs[0].k;
    for (const s of cur.secs) { const el = pane.querySelector<HTMLElement>(`[data-sec="${s.k}"]`); if (el && el.getBoundingClientRect().top <= top) k = s.k; }
    sec = k;
  }
  async function go(k: string) {
    await tick();
    const el = pane?.querySelector<HTMLElement>(`[data-sec="${k}"]`); if (!el || !pane) return;
    pane.scrollTo({ top: pane.scrollTop + el.getBoundingClientRect().top - pane.getBoundingClientRect().top - 58, behavior: 'smooth' });
    sec = k;
  }
  $effect(() => { if (cur && !sec) sec = cur.secs[0].k; });

  const simBat = (e: Event) => {
    const v = (e.target as HTMLSelectElement).value;
    for (const m of [D.mouse, D.mx]) if (m) { m.charging = v === 'sac'; m.battery = v === 'sac' ? 64 : +v; }
    if (v === 'sac') D.batHist = [];
  };
  const DEMO: Partial<Record<DevId, string>> = {
    mx: 'Chưa nối thật: cần giao thức HID++ của Logitech (giai đoạn sau).',
    seiren: 'Chưa nối thật: cần giao thức riêng của micro. Âm lượng mic / tai nghe Windows đã chỉnh thật được.',
    tp35: 'S.ynk mới đọc được firmware và bộ lọc; ghi EQ / Mic / bộ lọc chờ ghi gói từ web Walkplay.',
  };
  /** mục nào chưa có tiêu đề riêng trong card → thêm nhãn nhỏ phía trên */
  const LABEL = (id: DevId) => id === 'mx' || id === 'tp35';
</script>

<div class="pane cp2 dev2" bind:this={pane}>
  <div class="lay">
    <!-- ===== cột thiết bị ===== -->
    <aside>
      <div class="ah"><b>Thiết bị</b><span class="sp"></span>
        <button class="ib" onclick={refresh} disabled={D.busy} title="Quét lại thiết bị đang cắm"><span class:spin={D.busy}><Lin k="backup" size={13} /></span></button></div>
      {#each found as x (x.id)}
        {@const st = status(x.id)}
        <button class="dv" class:on={cur?.id === x.id} onclick={() => pickDev(x.id)}>
          <span class="ph"><img src={CARD[x.id]} alt="" draggable="false" /></span>
          <span class="t"><b>{x.name}</b>
            <span class="st" class:low={st.low}>
              {#if st.pct != null}<Pin pct={st.pct} charging={st.charging} size={12} />{/if}
              {#if st.led}<i class="ld" style="--c:{st.led}"></i>{/if}{#if st.ssd}<SsdStat {...st.ssd} size={11} />{:else}{st.t}{/if}</span></span>
        </button>
      {:else}
        <div class="none"><b>{D.busy ? 'Đang quét…' : 'Chưa thấy thiết bị'}</b>{#if !D.busy}<span>Cắm dây / đầu thu, bật thiết bị rồi bấm ↻</span>{/if}</div>
      {/each}
      <span class="grow"></span>
      {#if D.msg}<div class="msg" class:bad={err} title={D.msg}><i class:busy={D.busy}></i>{D.msg}</div>{/if}
      <details class="sim">
        <summary>Giả lập (chỉ bản web)</summary>
        {#if cur?.id === 'tp35' && D.dac}<div class="sr2"><span>Luồng phát TP35</span><select onchange={e => simStream(SIM_STREAMS[+(e.target as HTMLSelectElement).value][1])}>
          {#each SIM_STREAMS as [n, st], i}<option value={i} selected={st.uac === D.dac.stream.uac && st.rate === D.dac.stream.rate && st.dsd === D.dac.stream.dsd}>{n}</option>{/each}</select></div>
          <div class="sr2"><span>Jack đang cắm</span><select bind:value={TPX.jack}><option value="44">4,4 mm</option><option value="35">3,5 mm</option><option value="">không cắm</option></select></div>
          <div class="sr2"><label><input type="checkbox" bind:checked={TPX.playing} /> đang phát nhạc</label></div>{/if}
        <div class="sims">{#each DEVICES as x}<button class:on={SIM.plugged.includes(x.id)} onclick={() => simPlug(x.id)}>{x.name}</button>{/each}</div>
        <div class="sr2"><label><input type="checkbox" bind:checked={D.failNext} /> lệnh kế lỗi</label>
          <select onchange={simBat}><option value="74">pin 74%</option><option value="30">pin 30%</option><option value="9">pin 9%</option><option value="sac">đang sạc</option></select></div>
      </details>
    </aside>

    <!-- ===== nội dung: 1 trang cuộn ===== -->
    <div class="main">
      {#if cur}
        <!-- khung chung mọi thiết bị = THẺ TRÊN (tên + ảnh máy trái, điều khiển chính phải)
             + các phần chỉnh sâu thành thẻ bên dưới. Không còn dòng tên riêng / nhãn mục phía trên thẻ. -->
        {#snippet head()}<b title={DEMO[cur.id] ? 'Bản mẫu — ' + DEMO[cur.id] : ''}>{cur.name}</b><span>{cur.brand} · {cur.kind}</span>{/snippet}
        {#if cur.id === 'tp35' && D.dac}
          <!-- gọn 1 màn: thẻ trên + [EQ | Đang phát + Bộ lọc DAC] -->
          <DevDac sec="main" {head} compact />
          <div class="g2">
            <div class="sec" data-sec="eq"><DevDac sec="eq" compact /></div>
            <div class="gcol"><div data-sec="mic"><DevDac sec="mic" compact /></div><div data-sec="flt"><DevDac sec="flt" compact /></div></div>
          </div>
        {:else if cur.id === 'seiren' && D.mic}
          <!-- gọn 1 màn: thẻ trên + [Đèn | Báo đỉnh & nút], Micro nằm trong thẻ trên -->
          <DevMic {head} compact />
        {:else if cur.id === 'mx' && D.mx}
          <!-- gọn 1 màn: thẻ trên + [Nút bấm (ảnh) | Con trỏ & cuộn + Flow] -->
          <section class="card dtop cp">
            <div class="dev"><div class="dtt">{@render head()}</div><img class="dimg" src={CARD.mx} alt="MX Master 3" draggable="false" /></div>
            <div class="hi"><DevMx sec="top" bind:app={mxApp} compact /></div>
          </section>
          <div class="g2">
            <div class="sec" data-sec="btn"><DevMx sec="btn" bind:app={mxApp} compact /></div>
            <div class="gcol"><div data-sec="point"><DevMx sec="point" bind:app={mxApp} compact /></div><div data-sec="flow"><DevMx sec="flow" bind:app={mxApp} compact /></div></div>
          </div>
        {:else if cur.id === 'viper' && D.mouse}
          <section class="card dtop cp">
            <div class="dev"><div class="dtt">{@render head()}</div><img class="dimg" src={CARD.viper} alt="Viper V3 Pro" draggable="false" /></div>
            <div class="hi"><DevMouse part="top" /></div>
          </section>
          <DevMouse part="low" />
        {:else if cur.id === 't7s' || cur.id === 't7'}
          <DevSsd id={cur.id} {head} />
        {/if}
        <div class="tail"></div>
      {:else}
        <div class="empty"><Lin k="mouse" size={26} /><b>{D.busy ? 'Đang quét thiết bị…' : 'Chưa thấy thiết bị nào S.ynk hỗ trợ'}</b>
          <span>Đang hỗ trợ: {DEVICES.map(x => `${x.brand} ${x.name}`).join(' · ')}</span></div>
      {/if}
    </div>
  </div>
</div>

<style>
  .dev2{max-width:1180px;width:100%;margin:0 auto;display:flex;flex-direction:column}
  .lay{display:grid;grid-template-columns:196px minmax(0,1fr);gap:var(--gap-card,10px);align-items:start;flex:1 0 auto}
  @container win (max-width:700px){ .lay{grid-template-columns:1fr} aside{position:static !important;min-height:0 !important} }
  aside{position:sticky;top:0;display:flex;flex-direction:column;gap:6px;padding:12px;border-radius:var(--r-card,18px);background:var(--s2);min-height:0;align-self:stretch;max-height:668px;overflow-y:auto;scrollbar-width:thin;box-sizing:border-box}   /* khung cố định — cao đúng bằng khung trang; 668 = trang 688 − đệm 2×10, mở Giả lập thì cuộn trong khung */
  .ah{display:flex;align-items:center;gap:6px;padding:0 2px 4px} .ah b{font-size:13px;font-weight:600;color:var(--t1)} .sp{flex:1}
  .ib{all:unset;cursor:pointer;width:26px;height:26px;border-radius:8px;display:grid;place-items:center;color:var(--t2)} .ib:hover{background:var(--s3);color:var(--t1)} .ib:disabled{opacity:.5}
  .spin{display:grid;animation:sp 1s linear infinite} @keyframes sp{to{transform:rotate(360deg)}}
  .dv{all:unset;box-sizing:border-box;cursor:pointer;display:flex;align-items:center;gap:10px;padding:8px;border-radius:12px;border:1px solid transparent;transition:background .12s,border-color .12s}
  .dv:hover{background:var(--s1)}
  .dv.on{background:var(--s1);border-color:color-mix(in srgb,var(--ok) 55%,transparent)}
  .ph{width:46px;height:46px;flex:none;display:grid;place-items:center;border-radius:10px;background:var(--s3)}
  .ph img{width:40px;height:38px;object-fit:contain;pointer-events:none}
  .t{display:flex;flex-direction:column;gap:2px;min-width:0}
  .t b{font-size:11px;font-weight:600;color:var(--t1);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .st{display:inline-flex;align-items:center;gap:5px;font:400 10px var(--mono);color:var(--t3)} .st.low{color:var(--warn)}
  .ld{width:7px;height:7px;border-radius:50%;background:var(--c);box-shadow:0 0 6px var(--c);flex:none}
  .none{display:flex;flex-direction:column;gap:3px;padding:10px 4px;font-size:10px;color:var(--t3)} .none b{font-size:11px;font-weight:600;color:var(--t2)}
  .grow{flex:1;min-height:10px}
  .msg{font-size:10px;color:var(--t3);line-height:1.35;overflow:hidden;display:-webkit-box;-webkit-line-clamp:2;-webkit-box-orient:vertical}
  .msg i{display:inline-block;width:6px;height:6px;border-radius:3px;background:var(--ok);margin-right:5px;vertical-align:1px} .msg i.busy{background:var(--warn)}
  .msg.bad{color:var(--bad)} .msg.bad i{background:var(--bad)}
  .sim{font-size:10px;color:var(--t3)} .sim summary{cursor:pointer;padding:4px 2px;user-select:none} .sim summary:hover{color:var(--t2)}
  .sims{display:flex;flex-wrap:wrap;gap:4px;margin:4px 0}
  .sims button{all:unset;cursor:pointer;padding:2px 8px;border-radius:999px;border:1px dashed var(--line2);font-size:10px}
  .sims button.on{border-style:solid;border-color:color-mix(in srgb,var(--ok) 50%,transparent);color:var(--ok)}
  .sr2{display:flex;align-items:center;justify-content:space-between;gap:6px} .sr2 label{display:flex;align-items:center;gap:4px;cursor:pointer}
  .sr2 select{background:var(--s1);border:1px solid var(--line2);border-radius:6px;color:var(--t2);font-size:10px;padding:1px 3px}

  .main{display:flex;flex-direction:column;gap:var(--gap-card,10px);min-width:0}
  .devh{display:flex;align-items:baseline;gap:8px;padding:2px 6px 0}
  .devh b{font-size:15px;font-weight:600;color:var(--t1)} .devh > span:not(.sp):not(.badge){font-size:11px;color:var(--t3)}
  .badge{display:inline-flex;align-items:center;gap:4px;padding:2px 9px;margin-right:4px;border-radius:999px;font-size:10px;color:var(--warn);border:1px solid color-mix(in srgb,var(--warn) 40%,transparent);cursor:help}
  .sec{display:flex;flex-direction:column;gap:var(--gap-card,10px)}
  .sl{display:flex;align-items:center;gap:7px;padding:4px 6px 0;font-size:11px;font-weight:600;color:var(--t2)}
  .sl span{font-weight:400;color:var(--t3);font-size:10px}
  .tail{height:0}
  .g2{display:grid;grid-template-columns:minmax(0,1.5fr) minmax(0,1fr);gap:var(--gap-card,10px);align-items:start}
  .gcol{display:flex;flex-direction:column;gap:var(--gap-card,10px);min-width:0}
  .empty{display:flex;flex-direction:column;align-items:center;gap:8px;padding:70px 20px;text-align:center;color:var(--t3);font-size:11px}
  .empty b{font-size:13px;font-weight:600;color:var(--t1)}
  :global(.dev2 .dc){padding:14px 16px}
</style>
