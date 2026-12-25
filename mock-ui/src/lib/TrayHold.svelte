<script lang="ts">
  // Khay: app và tiến trình nền đang giữ ổ, tắt được ngay tại đây (trước: phải mở cửa sổ chính mới tắt được).
  import { E, active, isTool, resolve, kill, killTools, closeAll } from './eject.svelte';
  let open = $state(false);
  const list = $derived(E.blockers.filter(b => !b.gone && !isTool(b)));
  const tools = $derived(E.blockers.filter(b => !b.gone && isTool(b)));
  const n = $derived(active().length);
  const live = $derived(tools.filter(b => !b.resolved));
</script>
{#if E.phase === 'live' && E.blockers.some(b => !b.gone)}
  <div class="hold">
    <div class="h"><button class="who" onclick={() => (open = !open)} aria-expanded={open}><svg class:open viewBox="0 0 16 16"><path d="M6 4l4 4-4 4" /></svg><b>{n ? `${n} app đang giữ ổ` : 'Đã nhả ổ'}</b></button>
      {#if n}<button class="b" onclick={() => { killTools(); closeAll(); }} title="Tắt tiến trình nền, đóng lịch sự các app còn lại (app tự hỏi lưu)">Đóng hết</button>{/if}</div>
    {#if open}<div class="l">
      {#if tools.length}<div class="r" class:gone={!live.length}><i style="background:#1d2230;color:#9aa7c7">{'>_'}</i><span><b>{tools.length} tiến trình nền</b><em>{tools.map(t => t.name).join(', ')}</em></span>
        {#if live.length}<button class="b" onclick={killTools}>Tắt</button>{:else}<em class="ok">đã tắt</em>{/if}</div>{/if}
      {#each list as b (b.id)}<div class="r" class:gone={b.resolved}><i style="background:{b.bg};color:{b.fg}">{b.short}</i><span title={b.files}><b>{b.name}</b><em>{b.msg || b.why}</em></span>
        {#if b.resolved}<em class="ok">đã nhả</em>
        {:else if b.stuck || b.kind === 'host'}<button class="b bad" disabled={b.busy} onclick={() => kill(b.id)}>{b.kind === 'host' ? 'Thoát hẳn' : 'Buộc tắt'}</button>
        {:else}<button class="b" disabled={b.busy} onclick={() => resolve(b.id)} title="Đóng lịch sự, app tự hỏi lưu">{b.busy ? 'Đang đóng' : 'Đóng'}</button>{/if}</div>{/each}
    </div>{/if}
  </div>
{/if}
<style>
  .hold{border-radius:14px;background:var(--s2);padding:4px;flex:none} .h{display:flex;align-items:center;gap:6px;padding-right:4px}
  .who{all:unset;cursor:pointer;flex:1;min-width:0;display:flex;align-items:center;gap:6px;height:28px;padding-left:6px;font-size:11px;color:var(--t1)} .who b{font-weight:600}
  .who svg{width:12px;height:12px;fill:none;stroke:var(--t2);stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round;transition:transform .15s} .who svg.open{transform:rotate(90deg)}
  .l{max-height:150px;overflow-y:auto;scrollbar-width:thin}
  .r{display:flex;align-items:center;gap:8px;padding:4px 4px 4px 6px;border-radius:10px} .r:hover{background:var(--s3)} .r.gone{opacity:.5}
  .r i{width:22px;height:22px;flex:none;border-radius:7px;display:grid;place-items:center;font:600 9px var(--ui)}
  .r span{flex:1;min-width:0} .r b,.r em{display:block;white-space:nowrap;overflow:hidden;text-overflow:ellipsis} .r b{font-size:11px;font-weight:600;color:var(--t1)} .r em{font-style:normal;font-size:10px;color:var(--t3)} .r em.ok{color:var(--ok)}
  .b{all:unset;cursor:pointer;flex:none;height:22px;padding:0 10px;border-radius:999px;background:var(--s3);color:var(--t1);font-size:10px;font-weight:600} .r:hover .b{background:var(--line2)} .b:hover{color:#fff;background:#c42b1c!important} .b:disabled{opacity:.5} .b.bad{color:var(--bad)} .b:focus-visible,.who:focus-visible{outline:2px solid var(--ok)}
</style>
