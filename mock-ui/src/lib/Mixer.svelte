<script lang="ts">
  // ô Mixer Trang chủ: mọi app đang phát tiếng (như Volume Mixer của Windows).
  // Bản web: dữ liệu giả. Bản thật (Rust): WASAPI IAudioSessionManager2 → mỗi app 1 session,
  // ISimpleAudioVolume (âm lượng / tắt tiếng), IAudioMeterInformation (mức tiếng sống).
  import { onMount } from 'svelte';
  import { A } from './amthanh.svelte';
  type Src = { id: string; name: string; sub: string; short: string; bg: string; fg: string; vol: number; muted: boolean; peak: number; base: number };
  let src = $state<Src[]>([
    { id: 'sys', name: 'Âm thanh hệ thống', sub: 'Windows', short: '♪', bg: '#26282f', fg: '#c8cad4', vol: 60, muted: false, peak: 0, base: 0.05 },
    { id: 'yt', name: 'YouTube', sub: 'Chrome · đang phát', short: '▶', bg: '#3a1515', fg: '#ff6b6b', vol: 80, muted: false, peak: 0, base: 0.7 },
    { id: 'pr', name: 'Premiere Pro', sub: 'xem lại timeline', short: 'Pr', bg: '#2a1a4a', fg: '#c9a2ff', vol: 100, muted: false, peak: 0, base: 0.5 },
    { id: 'sp', name: 'Spotify', sub: 'tạm dừng', short: 'S', bg: '#12301d', fg: '#4cd97b', vol: 45, muted: false, peak: 0, base: 0 },
    { id: 'dc', name: 'Discord', sub: 'cuộc gọi', short: 'D', bg: '#1f2350', fg: '#8c96ff', vol: 70, muted: true, peak: 0, base: 0.35 },
  ]);
  const out = $derived(A.list.find(a => !a.capture && a.def));
  const playing = $derived(src.filter(s => s.base > 0.02 && !s.muted).length);
  let master = $state(72);
  /* "nảy theo nhạc" — phổ 24 cột ở đầu ô + 4 cột nhỏ cạnh mỗi app đang phát + icon app đập theo nhịp.
     Web: nhịp giả ~118 BPM; bản thật: tổng peak các session (IAudioMeterInformation), phổ = FFT mẫu loopback WASAPI. */
  const NB = 24;
  let spec = $state<number[]>(Array(NB).fill(0));
  let beat = $state(0);
  let bars = $state<Record<string, number[]>>({});
  onMount(() => {
    const t0 = performance.now();
    const t = setInterval(() => {
      const tt = (performance.now() - t0) / 1000;
      beat = Math.pow(Math.max(0, Math.sin(tt * Math.PI * 2 * (118 / 60))), 8);
      let sum = 0;
      for (const s of src) {
        const on = s.base > 0.02 && !s.muted;
        s.peak = on ? Math.max(0, Math.min(1, s.base * (0.5 + 0.45 * beat + Math.random() * 0.35))) : 0;
        if (on) sum += s.peak * s.vol / 100;
        const old = bars[s.id] ?? [0, 0, 0, 0];
        bars[s.id] = old.map((v, k) => { const g = on ? Math.min(1, s.peak * (0.55 + Math.random() * 0.7) + (k === 0 ? beat * 0.3 : 0)) : 0; return g > v ? g : v * 0.7; });
      }
      const lvl = Math.min(1, (sum * master) / 100);
      spec = spec.map((v, i) => {
        const f = i / (NB - 1);   // trái = trầm (nảy theo nhịp), phải = bổng (lăn tăn)
        const g = lvl * ((1 - f) * (0.35 + 0.65 * beat) + f * 0.55 * Math.random() + 0.25 * Math.random()) * (1.1 - f * 0.45);
        const c = Math.max(0, Math.min(1, g));
        return c > v ? c : v * 0.78;
      });
    }, 70);
    return () => clearInterval(t);
  });
  const wheel = (e: WheelEvent, s: Src) => { e.preventDefault(); s.vol = Math.max(0, Math.min(100, s.vol + (e.deltaY < 0 ? 2 : -2))); };
</script>

<div class="card mixer">
  <div class="mx-h">
    <b>Mixer</b><span class="n">{playing} đang phát</span>
    <div class="spec" class:idle={!playing} aria-hidden="true">
    {#each spec as v, i}<i style="height:{Math.max(6, v * 100)}%;--h:{150 - i * 4}"></i>{/each}
    </div>
    <span class="apps">
      {#each src as s (s.id)}
        <button class="ic" class:mute={s.muted} class:live={s.peak > 0.05} style="background:{s.bg};color:{s.fg}" onclick={() => (s.muted = !s.muted)} onwheel={e => wheel(e, s)}
          title="{s.name} · {s.muted ? 'đã tắt tiếng' : s.vol} — bấm để tắt / bật, lăn chuột chỉnh âm lượng">{s.short}</button>
      {/each}
    </span>
    <span class="out" title="Thiết bị phát mặc định">{out ? out.name.split('(')[0].trim() : 'Loa mặc định'}</span>
  </div>
  <div class="mrow master">
    <span class="ic m"><svg viewBox="0 0 24 24"><path d="M11 5 6 9H3v6h3l5 4zM15.5 8.5a5 5 0 0 1 0 7M18.5 5.5a9 9 0 0 1 0 13" /></svg></span>
    <span class="nm"><b>Tổng</b></span>
    <input type="range" min="0" max="100" bind:value={master} style="--v:{master}%" aria-label="Âm lượng tổng" />
    <span class="pct">{master}</span>
  </div>
  <div class="list">
    {#each src as s (s.id)}
      <div class="mrow" class:mute={s.muted} onwheel={e => wheel(e, s)}>
        <button class="ic" class:live={s.peak > 0.05} style="background:{s.bg};color:{s.fg};--k:{1 + (s.muted ? 0 : s.peak * 0.14)}" onclick={() => (s.muted = !s.muted)} title={s.muted ? 'Bật tiếng ' + s.name : 'Tắt tiếng ' + s.name}>
          {#if s.muted}<svg viewBox="0 0 24 24"><path d="M11 5 6 9H3v6h3l5 4zM22 9l-6 6M16 9l6 6" /></svg>{:else}{s.short}{/if}
        </button>
        <span class="nm" title="{s.name} · {s.sub}"><b>{s.name}{#if s.peak > 0.05}<span class="eqb" aria-hidden="true">{#each bars[s.id] ?? [] as v}<i style="height:{Math.max(15, v * 100)}%;background:{s.fg}"></i>{/each}</span>{/if}</b><em>{s.muted ? 'đã tắt tiếng' : s.sub}</em></span>
        <div class="vol">
          <input type="range" min="0" max="100" bind:value={s.vol} style="--v:{s.vol}%" aria-label="Âm lượng {s.name}" />
          <div class="meter"><i style="width:{s.muted ? 0 : s.peak * s.vol * master / 100}%"></i></div>
        </div>
        <span class="pct">{s.muted ? '—' : s.vol}</span>
      </div>
    {/each}
  </div>
</div>

<style>
  .mixer{flex:1;min-height:0;display:flex;flex-direction:column;gap:6px;padding:10px 12px;overflow:hidden}
  .spec{flex:1;min-width:40px;height:18px;display:flex;align-items:flex-end;gap:2px;margin:0 4px}
  .spec i{flex:1;border-radius:2px 2px 1px 1px;background:linear-gradient(0deg,hsl(var(--h) 75% 55%),hsl(calc(var(--h) - 40) 85% 70%));transition:height .07s linear;opacity:.9}
  .spec.idle i{opacity:.25}
  .ic{transform:scale(var(--k,1));transition:transform .07s linear}
  .ic.live{box-shadow:0 0 0 1px color-mix(in srgb,currentColor 35%,transparent),0 0 10px color-mix(in srgb,currentColor 30%,transparent)}
  .eqb{display:inline-flex;align-items:flex-end;gap:1.5px;height:9px;margin-left:5px;vertical-align:-1px}
  .eqb i{width:2px;border-radius:1px;transition:height .07s linear}
  .mx-h{display:flex;align-items:center;gap:6px;flex:none}
  .mx-h b{font-size:13px;font-weight:600}
  .n{font:400 10px var(--mono);color:var(--t3)}
  .sp{flex:1}
  .apps{display:none;gap:3px;flex:none}
  .apps .ic{width:18px;height:18px;border-radius:6px;font-size:9px}
  .apps .ic.mute{opacity:.35}
  .out{font-size:10px;color:var(--t3);white-space:nowrap;overflow:hidden;text-overflow:ellipsis;max-width:50%}
  .list{flex:1;min-height:0;overflow:auto;display:flex;flex-direction:column;gap:4px}
  .mrow{display:grid;grid-template-columns:24px minmax(0,1fr) minmax(60px,1.1fr) 24px;align-items:center;gap:8px;flex:none}
  .master{padding-bottom:4px;border-bottom:1px solid var(--line)}
  .ic{all:unset;box-sizing:border-box;cursor:pointer;width:24px;height:24px;border-radius:7px;display:grid;place-items:center;font:700 10px var(--ui)}
  .ic.m{cursor:default;background:var(--s3);color:var(--t2)}
  .ic svg{width:13px;height:13px;fill:none;stroke:currentColor;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}
  .mrow.mute .ic{opacity:.6}
  .nm{display:flex;flex-direction:column;min-width:0}
  .nm b{font-size:11px;font-weight:600;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .nm em{font-style:normal;font-size:10px;color:var(--t3);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .mrow.mute .nm b{color:var(--t2)}
  .vol{display:flex;flex-direction:column;gap:2px;min-width:0}
  .meter{height:3px;border-radius:2px;background:var(--s3);overflow:hidden}
  .meter i{display:block;height:100%;background:linear-gradient(90deg,var(--ok) 70%,var(--warn) 88%,var(--bad));transition:width .1s linear}
  input[type=range]{-webkit-appearance:none;appearance:none;width:100%;height:14px;margin:0;background:transparent;cursor:pointer}
  input[type=range]::-webkit-slider-runnable-track{height:4px;border-radius:2px;background:linear-gradient(90deg,var(--t1) var(--v),var(--s3) var(--v))}
  .mrow.mute input[type=range]::-webkit-slider-runnable-track{background:linear-gradient(90deg,var(--t3) var(--v),var(--s3) var(--v))}
  input[type=range]::-webkit-slider-thumb{-webkit-appearance:none;width:12px;height:12px;margin-top:-4px;border-radius:50%;background:var(--t1);box-shadow:0 1px 4px rgba(0,0,0,.4)}
  .pct{text-align:right;font:500 10px var(--mono);color:var(--t2)}
</style>
