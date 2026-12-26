<script lang="ts">
  // Corner cards for plug / unplug / charging. Mock only: the buttons stand in for Windows device events.
  import Lin from './Lin.svelte';

  type Kind = 'in' | 'out' | 'charge' | 'low';
  type Note = { id: number; key: string; kind: Kind; icon: string; name: string; text: string; pct?: number };

  const DEMO: [string, Omit<Note, 'id'>][] = [
    ['Cắm TP35 Pro', { key: 'tp35', kind: 'in', icon: 'dac', name: 'TP35 Pro', text: 'Đã kết nối' }],
    ['Rút TP35 Pro', { key: 'tp35', kind: 'out', icon: 'dac', name: 'TP35 Pro', text: 'Đã rút' }],
    ['Cắm cáp sạc chuột', { key: 'viper', kind: 'charge', icon: 'mouse', name: 'Razer Viper V3 Pro', text: 'Đang sạc', pct: 64 }],
    ['Chuột sắp hết pin', { key: 'viper', kind: 'low', icon: 'mouse', name: 'Razer Viper V3 Pro', text: 'Pin yếu, nên cắm sạc', pct: 15 }],
    ['Cắm SSD', { key: 't7', kind: 'in', icon: 'stack', name: 'T7 Shield (G:)', text: 'Đã nhận ổ · còn trống 412 GB' }],
    ['Rút SSD', { key: 't7', kind: 'out', icon: 'stack', name: 'T7 Shield (G:)', text: 'Đã rút' }],
  ];
  const LIFE = 4000;

  let notes = $state<Note[]>([]);
  let seq = 0;
  const timers = new Map<number, number>();

  const drop = (id: number) => { clearTimeout(timers.get(id)); timers.delete(id); notes = notes.filter(n => n.id !== id); };
  const arm = (id: number) => { clearTimeout(timers.get(id)); timers.set(id, setTimeout(() => drop(id), LIFE)); };
  const hold = (id: number) => clearTimeout(timers.get(id));
  function push(n: Omit<Note, 'id'>) {
    // one card per device: a new event replaces the old one instead of piling up
    notes.filter(x => x.key === n.key).forEach(x => drop(x.id));
    const id = ++seq;
    notes = [...notes, { ...n, id }].slice(-3);
    arm(id);
  }
</script>

<div class="demo">
  <b>Thử thẻ thông báo thiết bị</b>
  <small>Bấm để giả lập. Thẻ hiện ở góc dưới bên phải, tự ẩn sau 4 giây, rê chuột vào thì giữ lại.</small>
  <div>{#each DEMO as [label, n]}<button onclick={() => push(n)}>{label}</button>{/each}</div>
</div>

<div class="stack" aria-live="polite">
  {#each notes as n (n.id)}
    <div class="note {n.kind}" role="status" onpointerenter={() => hold(n.id)} onpointerleave={() => arm(n.id)}>
      <span class="ic"><Lin k={n.icon} size={18} /></span>
      <span class="tx"><b>{n.name}</b><small>{n.text}</small>
        {#if n.pct != null}<span class="dtlvl"><span style="width:{n.pct}%"></span></span>{/if}
      </span>
      {#if n.pct != null}<em>{n.kind === 'charge' ? '⚡ ' : ''}{n.pct}%</em>{/if}
      <button onclick={() => drop(n.id)} aria-label="Ẩn thông báo" title="Ẩn">✕</button>
    </div>
  {/each}
</div>

<style>
  .demo { max-width: 460px; margin: 40px auto; display: flex; flex-direction: column; gap: 8px; padding: 16px; border-radius: 18px; background: var(--s1); color: var(--t1); }
  .demo b { font-size: 13px; } .demo small { font-size: 11px; color: var(--t3); }
  .demo div { display: flex; flex-wrap: wrap; gap: 8px; }
  .demo button { all: unset; cursor: pointer; padding: 7px 12px; border-radius: 999px; background: var(--s3); font-size: 12px; }
  .demo button:focus-visible, .note button:focus-visible { outline: 2px solid var(--ok); }
  .stack { position: fixed; right: 16px; bottom: 16px; z-index: 50; display: flex; flex-direction: column; gap: 8px; width: 296px; }
  .note { display: flex; align-items: center; gap: 10px; padding: 10px; border-radius: 18px; background: var(--s2); border: 1px solid var(--line2); box-shadow: 0 14px 34px rgba(0,0,0,.5); color: var(--t1); animation: in .2s ease-out; }
  /* concentric: card radius 18 = icon tile radius 8 + 10 padding */
  .ic { flex: none; width: 36px; height: 36px; border-radius: 8px; display: grid; place-items: center; background: var(--s3); color: var(--ok); }
  .out .ic { color: var(--t3); }
  .low .ic, .low em { color: #eb947f; }
  .low .dtlvl span { background: #eb947f; }
  .tx { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .tx b { font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .tx small { font-size: 11px; color: var(--t2); }
  .dtlvl { height: 3px; margin-top: 3px; border-radius: 2px; background: var(--s3); overflow: hidden; }
  .dtlvl span { display: block; height: 100%; background: var(--ok); }
  em { flex: none; font-style: normal; font: 600 12px var(--mono); }
  .note button { all: unset; cursor: pointer; flex: none; width: 20px; height: 20px; border-radius: 999px; display: grid; place-items: center; color: var(--t3); font-size: 11px; align-self: flex-start; }
  .note button:hover { background: var(--s3); color: var(--t1); }
  @keyframes in { from { opacity: 0; transform: translateY(8px); } }
  @media (prefers-reduced-motion: reduce) { .note { animation: none; } }
</style>
