<script lang="ts">
  // 1.0.18 — trang chủ · Âm thanh: các nguồn phát / thu của Windows, đổi mặc định 1 chạm, thanh kéo âm lượng, tắt tiếng, mức tiếng sống
  import { A, sorted, split, kind, KIND_NAME, setVol, toggleMute, setDefault, type AuKind } from './amthanh.svelte';
  const list = $derived(sorted(A.cap));
  const nOut = $derived(A.list.filter(a => !a.capture).length);
  const nIn = $derived(A.list.filter(a => a.capture).length);
  const ICO: Record<AuKind, string> = {
    head: 'M4 14v-2a8 8 0 0 1 16 0v2M4 14h3v6H5a1 1 0 0 1-1-1zM20 14h-3v6h2a1 1 0 0 0 1-1z',
    spk: 'M11 5 6 9H3v6h3l5 4zM15.5 8.5a5 5 0 0 1 0 7M18.5 5.5a9 9 0 0 1 0 13',
    hdmi: 'M3 4h18v12H3zM8 20h8M12 16v4',
    bt: 'm7 7 10 10-5 4V3l5 4L7 17',
    digital: 'M4 8h16v8H4zM8 12h.01M12 12h.01M16 12h.01',
    mic: 'M12 3a3 3 0 0 1 3 3v6a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3zM5 11a7 7 0 0 0 14 0M12 18v3',
  };
  function wheel(e: WheelEvent, id: string, v: number) { e.preventDefault(); setVol(id, v + (e.deltaY < 0 ? 2 : -2)); }
</script>

<div class="au">
  <div class="au-top">
    <div class="seg mini">
      <button class:on={!A.cap} onclick={() => (A.cap = false)}>Loa · tai nghe <span class="n">{nOut}</span></button>
      <button class:on={A.cap} onclick={() => (A.cap = true)}>Micro <span class="n">{nIn}</span></button>
    </div>
    <span class="sp"></span>
    {#if A.msg}<span class="msg">{A.msg}</span>{:else}<span class="tip">Bấm tên để dùng làm mặc định · lăn chuột trên thanh để chỉnh</span>{/if}
  </div>
  <div class="rows">
    {#each list as a (a.id)}
      {@const s = split(a.name)}
      {@const k = kind(a)}
      {@const live = a.peak > 0.02}
      <div class="row" class:def={a.def} class:mute={a.muted}>
        <button class="who" onclick={() => !a.def && setDefault(a.id)} title={a.def ? 'Đang là mặc định' : 'Dùng làm ' + (a.capture ? 'mic' : 'âm thanh') + ' mặc định'}>
          <span class="ico" class:live><svg viewBox="0 0 24 24"><path d={ICO[k]} /></svg></span>
          <span class="nm"><b>{s.dev}</b><em>{KIND_NAME[k]}{a.muted ? ' · đã tắt tiếng' : live ? (a.capture ? ' · đang thu' : ' · đang phát') : ''}</em></span>
          {#if a.def}<span class="badge">Mặc định</span>{:else}<span class="use">Dùng</span>{/if}
        </button>
        <div class="ctl">
          <button class="mbtn" class:on={a.muted} onclick={() => toggleMute(a.id)} title={a.muted ? 'Bật tiếng' : 'Tắt tiếng'}>
            <svg viewBox="0 0 24 24">{#if a.muted}<path d="M11 5 6 9H3v6h3l5 4zM22 9l-6 6M16 9l6 6" />{:else if a.capture}<path d={ICO.mic} />{:else}<path d="M11 5 6 9H3v6h3l5 4zM15.5 8.5a5 5 0 0 1 0 7" />{/if}</svg>
          </button>
          <div class="vol" onwheel={e => wheel(e, a.id, a.volume)}>
            <div class="meter"><i style="width:{a.muted ? 0 : Math.min(100, a.peak * 100)}%"></i></div>
            <input type="range" min="0" max="100" value={a.volume} style="--v:{a.volume}%" oninput={e => setVol(a.id, +e.currentTarget.value)} aria-label="Âm lượng {s.dev}" />
          </div>
          <span class="pct">{a.muted ? '—' : a.volume}</span>
        </div>
      </div>
    {/each}
  </div>
</div>

<style>
  .au{flex:1;min-height:0;display:flex;flex-direction:column;gap:8px}
  .au-top{display:flex;align-items:center;gap:10px}
  .au-top .n{font:400 10.5px var(--mono);color:var(--t3)}
  .sp{flex:1}
  .tip{font-size:10.5px;color:var(--t3);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .msg{font-size:11px;color:var(--ok);white-space:nowrap}
  .rows{flex:1;min-height:0;overflow:auto;display:flex;flex-direction:column;gap:6px}
  .row{display:grid;grid-template-columns:minmax(0,1fr) minmax(170px,1.15fr);align-items:center;gap:14px;padding:8px 10px 8px 8px;border-radius:12px;background:var(--s3);border:1px solid transparent;transition:background .15s}
  .row:hover{background:var(--s1)}
  .row.def{border-color:color-mix(in srgb,var(--ok) 35%,transparent)}
  .row.mute .nm b{color:var(--t2)}
  .who{all:unset;cursor:pointer;display:flex;align-items:center;gap:10px;min-width:0}
  .row.def .who{cursor:default}
  .ico{width:32px;height:32px;flex:none;border-radius:9px;display:grid;place-items:center;background:var(--s2);color:var(--t2);transition:color .2s,box-shadow .2s}
  .ico.live{color:var(--ok);box-shadow:0 0 0 1px color-mix(in srgb,var(--ok) 40%,transparent)}
  .ico svg{width:17px;height:17px;fill:none;stroke:currentColor;stroke-width:1.7;stroke-linecap:round;stroke-linejoin:round}
  .nm{display:flex;flex-direction:column;gap:1px;min-width:0;flex:1}
  .nm b{font-size:12.5px;font-weight:600;color:var(--t1);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .nm em{font-style:normal;font-size:10px;color:var(--t3);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .badge{flex:none;font-size:10px;font-weight:600;padding:2px 8px;border-radius:999px;color:var(--ink,#111);background:var(--ok)}
  .use{flex:none;font-size:10.5px;padding:2px 9px;border-radius:999px;color:var(--t2);border:1px solid var(--line2);opacity:0;transition:opacity .15s}
  .row:hover .use{opacity:1}
  .ctl{display:flex;align-items:center;gap:8px;min-width:0}
  .mbtn{all:unset;cursor:pointer;width:28px;height:28px;flex:none;border-radius:8px;display:grid;place-items:center;color:var(--t2)}
  .mbtn:hover{background:var(--s2);color:var(--t1)}
  .mbtn.on{color:var(--bad)}
  .mbtn svg{width:15px;height:15px;fill:none;stroke:currentColor;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}
  .vol{flex:1;min-width:0;display:flex;flex-direction:column;gap:3px}
  .meter{height:3px;border-radius:2px;background:var(--s2);overflow:hidden}
  .meter i{display:block;height:100%;background:linear-gradient(90deg,var(--ok) 70%,var(--warn) 88%,var(--bad));transition:width .09s linear}
  input[type=range]{-webkit-appearance:none;appearance:none;width:100%;height:16px;margin:0;background:transparent;cursor:pointer}
  input[type=range]::-webkit-slider-runnable-track{height:5px;border-radius:3px;background:linear-gradient(90deg,var(--t1) var(--v),var(--s2) var(--v))}
  .row.mute input[type=range]::-webkit-slider-runnable-track{background:linear-gradient(90deg,var(--t3) var(--v),var(--s2) var(--v))}
  input[type=range]::-webkit-slider-thumb{-webkit-appearance:none;width:14px;height:14px;margin-top:-4.5px;border-radius:50%;background:var(--t1);box-shadow:0 1px 4px rgba(0,0,0,.4);transition:transform .12s}
  input[type=range]:hover::-webkit-slider-thumb{transform:scale(1.15)}
  .pct{width:28px;flex:none;text-align:right;font:500 12px var(--mono);color:var(--t1)}
</style>
