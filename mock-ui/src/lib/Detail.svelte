<script lang="ts">
  import RamApps from './RamApps.svelte';
  import Gi from './Gi.svelte';
  // Bảng chi tiết (CPU / GPU / RAM / SSD / Mạng) — bố cục demo, số liệu thật. Chỉ hiện số đọc được thật, còn lại "—".
  import { S, H, D, UI, RATES, setRate, gb, vn, driveName, type View } from './state.svelte';
  import { clock } from './lcd';
  import { C, CAT, CAT2, stableMax, stackChart } from './lcd';
  import { tcls, tColor } from './frames';
  import { graph, redrawGraphs } from './graphs';
  import TChip from './TChip.svelte';
  import CatIco from './CatIco.svelte';
  const LOAD = $derived<Record<View, number>>({ cpu: S.cpu, gpu: S.gpu, ram: S.ram, ssd: Math.max(S.busy, Math.min(100, S.speed / 5)), net: Math.min(100, (S.netD + S.netU) * 2) });
  import StatRow from './StatRow.svelte';
  const ROW: Record<View, [string, string]> = { cpu: ['cpu', '%'], gpu: ['gpu', '%'], ram: ['ram', '%'], ssd: ['ssd', 'MB/s'], net: ['net', 'Mb/s'] };

  let { cur = $bindable() }: { cur: View } = $props();
  const ORDER: View[] = ['cpu', 'gpu', 'ram', 'ssd', 'net'];
  const LABEL: Record<View, string> = { cpu: 'CPU', gpu: 'GPU', ram: 'RAM', ssd: 'SSD', net: 'Mạng' };
  const TEMP = $derived<Record<View, number | null>>({ cpu: S.cpuT, gpu: S.gpuT, ram: S.ramT, ssd: S.ssdT, net: S.pchT });

  const info = $derived(S.info);
  const pCores = $derived((info?.cores ?? []).filter(c => !S.hybrid || c.eff === Math.max(...info!.cores.map(x => x.eff))));
  const eCores = $derived(S.hybrid ? (info?.cores ?? []).filter(c => c.eff !== Math.max(...info!.cores.map(x => x.eff))) : []);
  const pThreads = $derived(pCores.flatMap((c, ci) => c.threads.map((t, k) => ({ t, label: c.threads.length > 1 ? `${S.hybrid ? 'P' : 'N'}${ci + 1}·${'ab'[k] ?? k}` : `${S.hybrid ? 'P' : 'N'}${ci + 1}` }))));
  const eThreads = $derived(eCores.flatMap((c, ci) => c.threads.map(t => ({ t, label: `E${ci + 1}` }))));

  const mb = (v: number) => v.toFixed(0);
  type K = [string, string, string, string?, (number | null)?];   // nhãn, giá trị, đơn vị, loại nhiệt, nhiệt
  const kpis = $derived.by((): K[] => {
    const g = S.gpuX;
    switch (cur) {
      case 'cpu': return [['Dùng', S.cpu.toFixed(0), '%'], ['Nhiệt', '—', ''], ['Xung gốc', S.ghz ? vn(S.ghz, 1) : '—', 'GHz'], ['Luồng', String(info?.threads ?? '—'), '']];
      case 'gpu': return g ? [['Dùng', String(Math.round(g.util)), '%'], ['Nhiệt', g.temp == null ? '—' : String(g.temp), '°C', 'gpu', g.temp], ['VRAM', gb(g.vram_used), `/${gb(info?.vram_total ?? 0, 0)} GB`], ['Điện', g.power_w == null ? '—' : g.power_w.toFixed(0), 'W']] : [['GPU', '—', '']];
      case 'ram': return [['Dùng', gb(S.ramUsed), `/${gb(S.ramTotal, 0)} GB`], ['Nhiệt', '—', ''], ['Chờ ghi', mb(S.modMB), 'MB'], ['Cache', S.standbyGB.toFixed(1).replace('.', ','), 'GB']];
      case 'ssd': return [['Ghi', mb(S.speed), 'MB/s'], ['Đọc', mb(S.read), 'MB/s'], ['Nhiệt', '—', ''], ['Bận', S.busy.toFixed(0), '%']];
      default: return [['Xuống', vn(S.netD, S.netD < 10 ? 1 : 0), 'Mb/s'], ['Lên', vn(S.netU, S.netU < 10 ? 1 : 0), 'Mb/s'], ['Chipset', '—', '']];
    }
  });
  const head = $derived.by(() => {
    switch (cur) {
      case 'cpu': return { name: 'CPU', model: `${info?.cpu_name ?? ''} · ${info?.cores.length ?? 0} nhân${S.hybrid ? ` (${pCores.length} P + ${eCores.length} E)` : ''} · ${info?.threads ?? 0} luồng`, graphL: 'Mức dùng CPU · %' };
      case 'gpu': return { name: 'GPU', model: info?.gpu_name ? `${info.gpu_name} · ${gb(info.vram_total ?? 0, 0)} GB VRAM` : 'Không thấy GPU NVIDIA (NVML)', graphL: 'Mức dùng GPU · %' };
      case 'ram': return { name: 'RAM', model: `${gb(S.ramTotal, 0)} GB`, graphL: 'RAM đang dùng · %' };
      case 'ssd': return { name: `SSD · ${driveName(S.drive)}`, model: S.drive ? `${gb(S.drive.total, 0)} GB · ${S.drive.bus} · ${S.drive.fs}${S.drive.serial ? ' · serial ' + S.drive.serial : ''}` : 'Chưa cắm ổ USB', graphL: 'Tốc độ ghi · MB/s' };
      default: return { name: 'Mạng', model: S.netName || '—', graphL: 'Tải xuống · Mb/s' };
    }
  });
  const mainGraph = () => {
    switch (cur) {
      case 'cpu': return { color: CAT.cpu, bars: H.cpu, max: 100, unit: '%', line: S.cpuT != null ? H.cpuT : null };
      case 'gpu': return { color: CAT.gpu, bars: H.gpu, max: 100, unit: '%', line: S.gpuT != null ? H.gpuT : null };
      case 'ram': return { color: CAT.ram, bars: H.ram, max: 100, unit: '%' };
      case 'ssd': return { color: CAT.ssd, bars: H.ssd, max: stableMax('dt-ssd', H.ssd, 20), unit: 'MB/s' };
      default: return { bars: H.net, max: stableMax('dt-net', H.net, 10), unit: 'Mb/s', color: CAT.net };
    }
  };

  // RAM: biểu đồ vùng chồng theo thời gian (đang dùng · chờ ghi · cache; phía trên = trống)
  const drawRam = () => stackChart(ramComp, {
    layers: [{ data: H.ramUseG, color: C.ok, label: 'đang dùng' }, { data: H.ramModG, color: C.warn, label: 'chờ ghi' }, { data: H.ramCacheG, color: '#3e6db5', label: 'cache' }],
    max: Math.round(S.ramTotal / 2 ** 30) || 32, unit: 'GB',
  });
  let ramComp: HTMLCanvasElement | null = $state(null);
  const ramSeg = $derived.by(() => {
    const tot = S.ramTotal / 2 ** 30 || 1, used = S.ramUsed / 2 ** 30, mod = Math.min(used, S.modMB / 1024), cache = Math.min(S.standbyGB, Math.max(0, tot - used));
    return [[used - mod, C.ok, 'Đang dùng'], [mod, C.warn, 'Chờ ghi xuống ổ'], [cache, '#3e6db5', 'Cache (Windows dùng lại được)'], [Math.max(0, tot - used - cache), null, 'Trống']] as [number, string | null, string][];
  });

  $effect(() => {
    S.tick; cur;   // mỗi nhịp dữ liệu: vẽ lại các biểu đồ
    redrawGraphs();
    if (cur === 'ram' && ramComp) drawRam();
  });
  const tu = (t: number) => (D.threads[t]?.u ?? 0);
</script>

<div class="dt-back show" onclick={e => { if (e.target === e.currentTarget) cur = null as any; }} role="none">
  <div class="dt">
    <div class="dt-top">
      <div class="seg">
        {#each ORDER as k}<button class:on={k === cur} onclick={() => (cur = k)}><CatIco kind={k} load={LOAD[k]} on={k === cur} />{LABEL[k]} <TChip kind={k} t={TEMP[k]} /></button>{/each}
      </div>
      <span style="flex:1"></span>
      <div class="rate" title="Tốc độ cập nhật biểu đồ (số liệu và tháo ổ vẫn theo thời gian thực)">
        <span>Cập nhật</span>
        {#each RATES as r}<button class:on={UI.rate === r.id} onclick={() => setRate(r.id)}>{r.label}</button>{/each}
      </div>
      <span class="hint">Esc đóng · ← → chuyển mục</span>
      <button class="dt-close" onclick={() => (cur = null as any)} title="Đóng" aria-label="Đóng"><Gi k="x" size={13} /></button>
    </div>
    <div class="dt-head">
      <div style="min-width:0"><div class="dt-name">{head.name}</div><div class="drive-meta">{head.model}</div></div>
      <span style="flex:1"></span>
      <div class="kpis">
        {#each kpis as [k, v, u, tk, t]}<div class="kpi"><div class="k">{k}</div><div class="v" class:na={v === '—'} style={tk ? 'color:' + tColor(tcls(tk, t ?? null)) : ''}>{v}<small>{u}</small></div></div>{/each}
      </div>
    </div>
    <div class="lcd-wrap dt-graph">
      {#key cur}<canvas use:graph={mainGraph}></canvas>{/key}
      <span class="lcd-label" style="left:14px;top:8px">{head.graphL}</span>
      <span class="lcd-label" style="right:14px;top:8px"><span class="lg"><i style="background:{cur === 'net' ? 'var(--acc)' : 'var(--ok)'}"></i>{cur === 'net' ? 'tải xuống' : 'mức dùng'}</span>{#if TEMP[cur] != null}<span class="lg"><i style="background:var(--temp)"></i>nhiệt độ</span>{/if}<span class="lg">· {UI.rate === 'dung' ? 'đã tạm dừng' : `${Math.round(60 * clock.stepMs / 1000)} giây`}</span></span>
    </div>
    <StatRow data={H[ROW[cur][0]]} unit={ROW[cur][1]} />

    <div class="dt-body">
      {#if cur === 'cpu'}
        <div class="sec-h">{S.hybrid ? `Nhân P — hiệu năng · ${pCores.length} nhân / ${pThreads.length} luồng` : `Các nhân · ${pCores.length} nhân / ${pThreads.length} luồng`}</div>
        <div class="cores">
          {#each pThreads as th (th.t)}<div class="core"><div class="core-h"><b>{th.label}</b><span class="na">—</span></div><canvas use:graph={() => ({ sharp: true, bars: D.threads[th.t]?.h ?? [], max: 100, unit: '%' })}></canvas><div class="core-f"><span>{S.tick >= 0 ? tu(th.t).toFixed(0) : ''}%</span><span></span></div></div>{/each}
        </div>
        {#if S.hybrid}
          <div class="sec-h">Nhân E — tiết kiệm · {eCores.length} nhân</div>
          <div class="cores">
            {#each eThreads as th (th.t)}<div class="core"><div class="core-h"><b>{th.label}</b><span class="na">—</span></div><canvas use:graph={() => ({ sharp: true, bars: D.threads[th.t]?.h ?? [], max: 100, unit: '%' })}></canvas><div class="core-f"><span>{S.tick >= 0 ? tu(th.t).toFixed(0) : ''}%</span><span></span></div></div>{/each}
          </div>
        {/if}
        <div class="note info"><i></i><span>Nhiệt CPU cần driver đọc cảm biến (LibreHardwareMonitor / PawnIO) — máy này chưa có nên hiện “—”, không hiện số giả. Xung đang chạy: sẽ đọc qua PDH ở bản sau.</span></div>

      {:else if cur === 'gpu'}
        {#if S.gpuX}
          <div class="sec-h">Các bộ xử lý trong GPU<span class="sp"></span><span>Premiere dùng Video Encode / Decode khi xuất video</span></div>
          <div class="engines" style="grid-template-columns:repeat(auto-fit,minmax(150px,1fr))">
            {#each D.eng as e}<div class="core"><div class="core-h"><b>{e.n}</b><span></span></div><canvas class="tall" use:graph={() => ({ sharp: true, bars: e.h, max: 100, unit: '%' })}></canvas><div class="core-f"><span>{S.tick >= 0 ? e.u.toFixed(0) : ''}%</span><span></span></div></div>{/each}
          </div>
          <div class="box"><div class="sec-h">Thông số</div><div class="kv">
            <span class="k">Nhiệt lõi</span><span class="v"><TChip kind="gpu" t={S.gpuT} /></span>
            <span class="k">Hotspot / VRAM</span><span class="v na">— (NVML không cho đọc trên card GeForce)</span>
            <span class="k">Xung lõi</span><span class="v">{S.gpuX.clock_mhz ?? '—'} MHz</span>
            <span class="k">Quạt</span><span class="v">{S.gpuX.fan == null ? '—' : S.gpuX.fan === 0 ? '0 % (đứng quạt)' : S.gpuX.fan + ' %'}</span>
            <span class="k">Điện</span><span class="v">{S.gpuX.power_w == null ? '—' : S.gpuX.power_w.toFixed(0) + ' W'}</span>
          </div></div>
        {:else}<div class="note"><i></i><span>Không đọc được GPU qua NVML (máy không có card NVIDIA hoặc thiếu driver). GPU khác sẽ thêm sau.</span></div>{/if}

      {:else if cur === 'ram'}
        <div class="sec-h">Phân bổ bộ nhớ</div>
        <div class="lcd-wrap ram-stack"><canvas bind:this={ramComp}></canvas></div>
        <div class="clg">{#each ramSeg as [g, col, n]}<span><i style="background:{col || C.off}"></i>{n} <b>{g.toFixed(1).replace('.', ',')} GB</b></span>{/each}</div>
        <div class="note"><i></i><span><b>Chờ ghi xuống ổ</b> là dữ liệu đã sửa còn nằm trong RAM. S.ynk luôn ép ghi hết trước khi tháo. Nhiệt RAM chỉ có trên thanh DDR5 có cảm biến — chưa đọc ở bản này.</span></div>
        <RamApps />

      {:else if cur === 'ssd'}
        <div class="two">
          <div class="box"><div class="sec-h">Ổ này</div><div class="kv">
            {#if S.drive}
              <span class="k">Chữ cái</span><span class="v">{S.drive.letter}: · {S.drive.label || 'không tên'}</span>
              <span class="k">Nhiệt độ</span><span class="v na">— (T7 không cho đọc qua cầu USB)</span>
              <span class="k">Trạng thái</span><span class="v">đang gắn</span>
              <span class="k">Trống</span><span class="v">{gb(S.drive.free, 0)} GB / {gb(S.drive.total, 0)} GB</span>
              <span class="k">Đệm chưa ghi</span><span class="v">{mb(S.dirty)} MB (toàn máy)</span>
            {:else}<span class="k">Ổ</span><span class="v na">chưa cắm ổ USB</span>{/if}
          </div></div>
          <div style="display:flex;flex-direction:column;gap:8px">
            <div class="engines" style="grid-template-columns:1fr 1fr">
              <div class="core"><div class="core-h"><b>Ghi</b><span></span></div><canvas class="tall" use:graph={() => ({ sharp: true, bars: H.ssd, max: stableMax('dt-sw', H.ssd, 20), unit: 'MB/s' })}></canvas><div class="core-f"><span>{mb(S.speed)} MB/s</span><span></span></div></div>
              <div class="core"><div class="core-h"><b>Đọc</b><span></span></div><canvas class="tall" use:graph={() => ({ sharp: true, bars: H.rd, max: stableMax('dt-sr', H.rd, 20), unit: 'MB/s', color: CAT2.ssd })}></canvas><div class="core-f"><span>{mb(S.read)} MB/s</span><span></span></div></div>
            </div>
            <div class="box"><div class="note"><i></i><span><b>Chế độ Quick removal</b> làm ghi file lớn chậm (đo thật: 12 MB/s). Khi S.ynk tháo được ổ đúng quy trình (giai đoạn 3) có thể chuyển sang <b>Better performance</b>.</span></div></div>
          </div>
        </div>

      {:else}
        <div class="two">
          <div style="display:flex;flex-direction:column;gap:8px">
            <div class="engines" style="grid-template-columns:1fr 1fr">
              <div class="core"><div class="core-h"><b>Tải xuống</b><span></span></div><canvas class="tall" use:graph={() => ({ sharp: true, bars: H.net, max: stableMax('dt-net', H.net, 10), unit: 'Mb/s', color: CAT.net })}></canvas><div class="core-f"><span>{vn(S.netD, 1)} Mb/s</span><span></span></div></div>
              <div class="core"><div class="core-h"><b>Tải lên</b><span></span></div><canvas class="tall" use:graph={() => ({ sharp: true, bars: H.netU, max: stableMax('dt-nu', H.netU, 2), unit: 'Mb/s', color: CAT2.net })}></canvas><div class="core-f"><span>{vn(S.netU, 1)} Mb/s</span><span></span></div></div>
            </div>
          </div>
          <div class="box"><div class="note info"><i></i><span>Card mạng hầu như không có cảm biến nhiệt. Nhiệt chipset cần driver đọc cảm biến — chưa có ở bản này. App dùng mạng: bản sau.</span></div></div>
        </div>
      {/if}
    </div>
  </div>
</div>
