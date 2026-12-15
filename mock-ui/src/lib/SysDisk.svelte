<script lang="ts">
  // ô "Ổ đĩa" Trang chủ: chọn ổ bằng chip (C: D: G: …, nhớ lựa chọn), dung lượng theo loại = 1 thanh nhiều màu,
  // rê lên đoạn màu / chú thích để sáng cùng nhau. Nút theo loại ổ: ổ hệ thống → Quét rác (tab Dọn dẹp); ổ khác → Mở trong Explorer.
  // Tổng / trống = số thật của ổ; chia theo loại = dữ liệu giả (bản thật: quét thư mục như tab Dọn dẹp, lưu đệm theo ổ).
  import { S, isTauri } from './state.svelte';
  let { onScan }: { onScan?: () => void } = $props();
  const GB = 2 ** 30;
  const drives = $derived([...S.drives].sort((a, b) => (b.system ? 1 : 0) - (a.system ? 1 : 0) || a.letter.localeCompare(b.letter)));
  let pick = $state(localStorage.getItem('synk.diskPick') || '');
  const d = $derived(drives.find(x => x.letter === pick) ?? drives.find(x => x.system) ?? drives[0]);
  function choose(l: string) { pick = l; localStorage.setItem('synk.diskPick', l); hot = ''; }

  const total = $derived(d?.total ? d.total / GB : 930);
  const free = $derived(d?.total ? d.free / GB : 370);
  const used = $derived(total - free);
  const pctUsed = $derived(Math.round((100 * used) / total));
  type P = { t: string; v: number; c: string };
  const MIX: Record<'sys' | 'data' | 'usb', [string, number, string][]> = {
    sys: [['Hệ thống', 41, '#8e8cff'], ['Ứng dụng', 168, '#ff9f43'], ['Game', 97, '#f5d14f'], ['Ảnh & video', 75, '#ff6b81'], ['Tài liệu', 58, '#4cd97b'], ['Dữ liệu app', 203, '#4aa8ff'], ['Khác', 138, '#8a8d99']],
    data: [['Video', 420, '#ff6b81'], ['Dự án', 260, '#d984f7'], ['Ảnh', 120, '#ff9f43'], ['Nhạc', 30, '#4cd97b'], ['Khác', 33, '#8a8d99']],
    usb: [['Dự án Premiere', 1900, '#d984f7'], ['Video gốc', 900, '#ff6b81'], ['Font', 4, '#64d5f0'], ['Khác', 300, '#8a8d99']],
  };
  const parts = $derived.by((): P[] => {
    const raw = MIX[d?.system ? 'sys' : d?.usb ? 'usb' : 'data'];
    const k = used / raw.reduce((a, r) => a + r[1], 0);   // co theo dung lượng đã dùng thật của ổ
    return raw.map(([t, v, c]) => ({ t, v: v * k, c })).sort((a, b) => b.v - a.v);
  });
  let hot = $state('');
  const fmt = (v: number) => (v >= 1000 ? (v / 1024).toFixed(2).replace('.', ',') + ' TB' : (v < 10 ? v.toFixed(1) : v.toFixed(0)).replace('.', ',') + ' GB');
  const kind = $derived(d?.system ? 'Hệ thống' : d?.usb ? 'USB' : d?.label || 'Ổ');
  const warn = $derived(pctUsed >= 90 ? 'bad' : pctUsed >= 80 ? 'warn' : '');
  async function explore() {
    if (!d) return;
    if (isTauri) { try { const { invoke } = await import('@tauri-apps/api/core'); await invoke('reveal_path', { path: d.letter + ':\\' }); } catch { /* bản thật nối sau */ } }
  }
</script>

<div class="card dsk">
  <div class="dh">
    <div class="chips" role="tablist" aria-label="Chọn ổ">
      {#each drives as x (x.letter)}
        {@const p = x.total ? Math.round((100 * (x.total - x.free)) / x.total) : 0}
        <button role="tab" aria-selected={x.letter === d?.letter} class:on={x.letter === d?.letter} onclick={() => choose(x.letter)}
          title="{x.letter}: {x.system ? 'Hệ thống' : x.label || (x.usb ? 'USB' : x.bus)} · {x.product || ''} · đã dùng {p}%">
          <b>{x.letter}:</b><i class="mini" class:hi={p >= 90}><s style="width:{p}%"></s></i></button>
      {/each}
    </div>
    <span class="sp"></span>
    {#if d?.system}<button class="act" onclick={() => onScan?.()} title="Quét rác ổ hệ thống (tab Dọn dẹp)">Quét rác</button>
    {:else}<button class="act ghost" onclick={explore} title="Mở ổ {d?.letter}: trong Explorer">Mở ổ</button>{/if}
  </div>

  <div class="sum">
    <span class="nm">{kind}</span>
    <b>{fmt(used)}</b><span class="of">/ {fmt(total)}</span>
    <span class="sp"></span>
    <span class="fr {warn}">trống <b>{fmt(free)}</b> · {100 - pctUsed}%</span>
  </div>

  <div class="bar" onpointerleave={() => (hot = '')} role="img" aria-label="Dung lượng theo loại">
    {#each parts as p (p.t)}<i style="flex:{p.v} 1 0;background:{p.c}" class:dim={hot && hot !== p.t} onpointerenter={() => (hot = p.t)} title="{p.t} · {fmt(p.v)}"></i>{/each}
    <i class="free" style="flex:{free} 1 0" class:dim={hot && hot !== 'free'} onpointerenter={() => (hot = 'free')} title="Trống · {fmt(free)}"></i>
  </div>

  <div class="lg" onpointerleave={() => (hot = '')} role="list">
    {#each parts.slice(0, 4) as p (p.t)}<span role="listitem" class:dim={hot && hot !== p.t} onpointerenter={() => (hot = p.t)}><i style="background:{p.c}"></i>{p.t}<em>{fmt(p.v)}</em></span>{/each}
    {#if parts.length > 4}<span class="more" title={parts.slice(4).map(p => `${p.t} · ${fmt(p.v)}`).join('\n')}>+{parts.length - 4}</span>{/if}
  </div>
</div>

<style>
  .dsk{flex:1;min-height:0;display:flex;flex-direction:column;gap:7px;padding:10px 12px;overflow:hidden}
  .dh{display:flex;align-items:center;gap:6px;flex:none}
  .chips{display:flex;gap:4px;padding:3px;border-radius:999px;background:var(--s3);overflow-x:auto;scrollbar-width:none}
  .chips button{all:unset;cursor:pointer;display:flex;flex-direction:column;align-items:center;gap:2px;padding:3px 10px 4px;border-radius:999px;color:var(--t2);transition:background .15s,color .15s}
  .chips button:hover{color:var(--t1)}
  .chips button.on{background:var(--ok);color:#111}
  .chips b{font:600 11px var(--mono);line-height:1}
  .mini{display:block;width:18px;height:2px;border-radius:1px;background:color-mix(in srgb,currentColor 25%,transparent);overflow:hidden}
  .mini s{display:block;height:100%;background:currentColor}
  .mini.hi s{background:var(--bad)}
  .sp{flex:1}
  .act{all:unset;cursor:pointer;height:24px;padding:0 12px;border-radius:999px;font:600 11px var(--ui);background:var(--ok);color:#111;flex:none}
  .act.ghost{background:var(--s3);color:var(--t1)}
  .act:hover{filter:brightness(1.08)}
  .sum{display:flex;align-items:baseline;gap:6px;flex:none;min-width:0}
  .sum .nm{font-size:10px;color:var(--t3);margin-right:2px}
  .sum > b{font:500 17px/1 var(--mono);color:var(--t1)}
  .of{font:400 10px var(--mono);color:var(--t3)}
  .fr{font:400 10px var(--mono);color:var(--t3);white-space:nowrap}
  .fr b{font-weight:600;color:var(--t1)}
  .fr.warn b{color:var(--warn)} .fr.bad b{color:var(--bad)}
  .bar{display:flex;gap:2px;height:10px;flex:none}
  .bar i{border-radius:3px;min-width:3px;transition:opacity .15s}
  .bar i.free{background:repeating-linear-gradient(135deg,var(--s3) 0 3px,transparent 3px 6px)}
  .dim{opacity:.25}
  .lg{display:flex;flex-wrap:nowrap;gap:2px 10px;flex:none;font-size:10px;color:var(--t3);min-height:0;overflow:hidden}
  .lg span{display:flex;align-items:center;gap:4px;white-space:nowrap;cursor:default;transition:opacity .15s}
  .lg i{width:6px;height:6px;border-radius:50%;flex:none}
  .lg .more{cursor:help;color:var(--t2);padding:0 6px;border-radius:999px;background:var(--s3)}
  .lg em{font-style:normal;font-family:var(--mono);color:var(--t2)}
</style>
