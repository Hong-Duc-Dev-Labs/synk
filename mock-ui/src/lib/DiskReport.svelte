<script lang="ts">
  // Report page: one dot matrix split by folder, extension, category or age, then highlights.
  import { breakdown, largest, size, parts, pct, count, path, PALETTE, type Group, type Node, type Query } from './dung-luong';
  import Pix from './Pix.svelte';
  import DiskIcon from './DiskIcon.svelte';
  let { node, rev, onfolder, onfilter, onfile }:
    { node: Node; rev: number; onfolder: (n: Node) => void; onfilter: (q: Partial<Query>) => void; onfile: (n: Node) => void } = $props();

  const TABS: [Group, string][] = [['folder', 'Thư mục'], ['ext', 'Đuôi file'], ['cat', 'Loại'], ['age', 'Thời gian']];
  const COLS = 70, ROWS = 12, DOTS = COLS * ROWS;
  let by = $state<Group>('folder');
  let hover = $state(-1), pinned = $state(-1);

  const shares = $derived((rev, breakdown(node, by)));
  const total = $derived((rev, node.bytes || 1));
  /* cumulative rounding keeps the dot count exact */
  const dots = $derived.by(() => {
    const out: number[] = [];
    let acc = 0, i = 0;
    for (const s of shares) {
      acc += s.bytes;
      while (out.length < Math.round((acc / total) * DOTS)) out.push(i);
      i++;
    }
    return out;
  });
  const lit = $derived(hover >= 0 ? hover : pinned);
  const shown = $derived(lit >= 0 ? shares[lit] : null);
  const big = $derived((rev, largest(node, 1)[0]));
  const top = $derived((rev, node.kids[0]));

  function open(i: number) {
    const s = shares[i];
    if (s?.node?.dir) onfolder(s.node);
    else if (s?.node) onfile(s.node);
    else if (s?.query) onfilter(s.query);
  }
</script>

<div class="rp">
  <div class="page">
    <header>
      <span class="crumb"><i></i>Báo cáo dung lượng <em>/</em> {path(node)}</span>
      {#if pinned >= 0 && shares[pinned]}
        <span class="pin">
          <button class="chip" onclick={() => (pinned = -1)}>{shares[pinned].name} <DiskIcon name="x" s={11} /></button>
          <button class="view" onclick={() => open(pinned)}>Xem file <DiskIcon name="diag" s={11} /></button>
        </span>
      {/if}
    </header>
    <div class="head">
      <div>
        <Pix text={parts(shown ? shown.bytes : total)[0]} unit={parts(shown ? shown.bytes : total)[1]} px={50} />
        <p>{shown ? `${shown.name} · ${pct(shown.bytes, total)} · ${count(shown.files)} file` : `Kích thước logic · ${count((rev, node.files))} file · ${count(node.dirs)} thư mục`}</p>
      </div>
      <div class="vs">{#each TABS as [id, name]}<button class:on={by === id} onclick={() => { by = id; hover = pinned = -1; }}>{name}</button>{/each}</div>
    </div>
    <div class="matrix" style="grid-template-rows:repeat({ROWS},1fr)" aria-hidden="true">
      {#each dots as g, i (i)}<i style="background:{PALETTE[g % 8]}" class:dim={lit >= 0 && lit !== g} onpointerenter={() => (hover = g)} onpointerleave={() => (hover = -1)}></i>{/each}
    </div>
    <div class="legend">
      {#each shares as s, i}
        <button class:on={lit === i} onpointerenter={() => (hover = i)} onpointerleave={() => (hover = -1)} onclick={() => (pinned = pinned === i ? -1 : i)} ondblclick={() => open(i)}>
          <i style="background:{PALETTE[i % 8]}"></i><span>{s.name}</span><em>{pct(s.bytes, total)}</em>
        </button>
      {/each}
    </div>
    <h3>Đáng chú ý</h3>
    {#if top}
      <button class="hl" onclick={() => (top.dir ? onfolder(top) : onfile(top))}>
        <small>01</small><span>{top.name} chứa {count(top.files)} file, chiếm {pct(top.bytes, total)} tổng dung lượng</span><b>{size(top.bytes)}</b><DiskIcon name="diag" s={13} />
      </button>
    {/if}
    {#if big}
      <button class="hl" onclick={() => onfile(big)}>
        <small>02</small><span>File lớn nhất là {big.name}</span><b>{size(big.bytes)}</b><DiskIcon name="diag" s={13} />
      </button>
    {/if}
  </div>
</div>

<style>
  .rp{flex:1;min-width:0;overflow:auto;background:var(--white);border-radius:var(--r-card)}
  button{all:unset;box-sizing:border-box;cursor:pointer}
  button:focus-visible{outline:2px solid var(--ok);outline-offset:-2px}
  .page{max-width:740px;margin:0 auto;padding:24px 28px 28px}
  header{display:flex;justify-content:space-between;align-items:center;min-height:26px;margin-bottom:10px;gap:10px}
  .crumb{display:flex;align-items:center;gap:8px;font-size:12px;color:var(--ink2);min-width:0;white-space:nowrap;overflow:hidden}
  .crumb i{width:7px;height:7px;border-radius:9px;background:var(--ok);flex:none}
  .crumb em{font-style:normal;color:var(--muted)}
  .pin{display:flex;gap:10px;align-items:center;font-size:12px}
  .chip,.view{display:flex;align-items:center;gap:6px;padding:4px 10px;border-radius:8px;white-space:nowrap}
  .chip{background:color-mix(in srgb,var(--ok) 20%,transparent)}
  .view:hover{background:var(--soft)}
  .head{display:flex;justify-content:space-between;align-items:flex-end;gap:12px;flex-wrap:wrap}
  p{margin:10px 0 0;font-size:12px;color:var(--ink2)}
  .vs{display:flex;gap:2px;padding:3px;background:var(--soft);border-radius:var(--r-pill)}
  .vs button{padding:5px 13px;border-radius:var(--r-pill);font-size:12px;color:var(--ink2)}
  .vs button.on{background:var(--white);color:var(--ink);box-shadow:0 1px 3px rgba(0,0,0,.09)}
  .matrix{display:grid;grid-auto-flow:column;grid-auto-columns:1fr;height:118px;margin:20px 0 16px}
  .matrix i{place-self:center;width:6.6px;height:6.6px;border-radius:50%;transition:opacity .25s}
  .matrix i.dim{opacity:.13}
  .legend{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:4px 14px}
  .legend button{color:var(--ink);display:flex;align-items:center;gap:8px;padding:6px 8px;border-radius:8px;font-size:12px}
  .legend button.on{background:color-mix(in srgb,var(--ok) 20%,transparent)}
  .legend i{width:7px;height:7px;border-radius:9px;flex:none}
  .legend span{flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .legend em{font-style:normal;font-family:var(--mono);font-size:11px;color:var(--ink2)}
  h3{margin:22px 0 6px;padding-top:18px;border-top:1px solid var(--stroke);font-size:14px;font-weight:600}
  .hl{display:flex;align-items:center;gap:12px;width:100%;padding:9px 6px;border-radius:8px;font-size:12.5px}
  .hl:hover{background:var(--soft)}
  .hl small{font-family:var(--mono);color:var(--muted)}
  .hl span{flex:1;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .hl b{font-weight:600}
  @container win (max-width:760px){ .legend{grid-template-columns:repeat(2,minmax(0,1fr))} }
</style>
