<script lang="ts">
  import { ask, say } from './dlg.svelte';
  // Bảng RAM theo app trong chi tiết RAM — số giống cột Memory của Task Manager (Private Working Set), gộp theo app,
  // % CPU, sắp xếp theo cột, tìm tên, mở nhóm xem từng tiến trình, Đóng (hỏi trước, app tự hỏi lưu). 2 s cập nhật 1 lần.
  import { onMount } from 'svelte';
  import { S, isTauri } from './state.svelte';

  type Proc = { pid: number; ram: number; cpu: number };
  type App = { exe: string; name: string; ram: number; cpu: number; count: number; exact: boolean; procs: Proc[] };
  let apps = $state<App[]>([]), total = $state(0), q = $state(''), sort = $state<'ram' | 'cpu' | 'name'>('ram');
  let open = $state<string | null>(null), sent = $state<Record<string, boolean>>({}), loaded = $state(false);

  const MB = 2 ** 20;
  const fmt = (b: number) => (b >= 1024 * MB ? (b / 1024 / MB).toFixed(1).replace('.', ',') + ' GB' : (b / MB).toFixed(b >= 100 * MB ? 0 : 1).replace('.', ',') + ' MB');
  async function call<T>(cmd: string, args?: unknown): Promise<T> {
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<T>(cmd, args as any);
  }
  const MOCK = (): App[] => [
    ['Adobe Premiere Pro', 'Adobe Premiere Pro.exe', 5800, 22, 1], ['Google Chrome', 'chrome.exe', 2400, 6, 38], ['Adobe Photoshop', 'Photoshop.exe', 3100, 4, 1],
    ['Claude', 'claude.exe', 1100, 2, 6], ['Desktop Window Manager', 'dwm.exe', 240, 1.5, 1], ['Windows Explorer', 'explorer.exe', 180, 0.4, 1], ['S.ynk', 'S.ynk.exe', 32, 0.3, 1],
  ].map(([n, e, r, c, k]) => ({ name: n as string, exe: e as string, ram: (r as number) * MB * (0.97 + Math.random() * 0.06), cpu: (c as number) * (0.6 + Math.random() * 0.8), count: k as number, exact: true,
    procs: Array.from({ length: k as number }, (_, i) => ({ pid: 1000 + i * 4, ram: ((r as number) * MB) / (k as number), cpu: (c as number) / (k as number) })) }));

  async function refresh() {
    try {
      if (isTauri) { const r = await call<{ apps: App[]; total: number }>('ram_apps'); apps = r.apps; total = r.total; }
      else { apps = MOCK(); total = apps.reduce((a, x) => a + x.ram, 0); }
      loaded = true;
    } catch { /* bỏ qua 1 nhịp */ }
  }
  onMount(() => { refresh(); const t = setInterval(() => { if (document.visibilityState === 'visible') refresh(); }, 2000); return () => clearInterval(t); });

  const rows = $derived.by(() => {
    const f = q.trim().toLowerCase();
    const list = apps.filter(a => !f || a.name.toLowerCase().includes(f) || a.exe.toLowerCase().includes(f));
    return [...list].sort((a, b) => (sort === 'name' ? a.name.localeCompare(b.name, 'vi') : sort === 'cpu' ? b.cpu - a.cpu : b.ram - a.ram));
  });
  const maxRam = $derived(Math.max(1, ...apps.map(a => a.ram)));
  const partial = $derived(apps.some(a => !a.exact));

  async function close(a: App) {
    if (!(await ask({ title: `Đóng ${a.name}${a.count > 1 ? ` (${a.count} tiến trình)` : ''}?`, body: 'Giống bấm ✕: app tự hỏi lưu nếu có file chưa lưu.', ok: 'Đóng' }))) return;
    const n = isTauri ? await call<number>('cl_close_app', { pids: a.procs.map(p => p.pid) }) : 1;
    sent[a.exe] = true;
    if (!n) say({ title: `${a.name} không có cửa sổ để đóng`, body: 'App đang chạy nền — dùng Task Manager nếu thật sự cần tắt.' });
  }
  const initial = (n: string) => (n.replace(/^(Microsoft|Adobe|Windows|Google|NVIDIA)\s+/i, '')[0] || '?').toUpperCase();
</script>

<div class="ra">
  <div class="ra-head">
    <div class="sec-h">App đang dùng RAM <span class="muted">· {fmt(total)} riêng của {apps.length} app · máy đang dùng {(S.ramUsed / 1024 / MB).toFixed(1).replace('.', ',')} GB</span></div>
    <input class="ra-q" placeholder="Tìm app…" bind:value={q} />
  </div>
  <div class="ra-row ra-th">
    <span></span>
    <button class:on={sort === 'name'} onclick={() => (sort = 'name')}>Tên</button>
    <button class:on={sort === 'ram'} onclick={() => (sort = 'ram')} title="Giống cột Memory của Task Manager (Private Working Set)">RAM</button>
    <button class:on={sort === 'cpu'} onclick={() => (sort = 'cpu')}>CPU</button>
    <span></span>
  </div>
  <div class="ra-list">
    {#each rows as a (a.exe)}
      <div class="ra-row" class:sent={sent[a.exe]} onclick={() => (open = open === a.exe ? null : a.exe)} role="none" title={a.count > 1 ? 'Bấm để xem từng tiến trình' : a.exe}>
        <span class="ai">{initial(a.name)}</span>
        <div class="nm"><b>{a.name}{#if a.count > 1}<span class="cnt">× {a.count}</span>{/if}</b>
          <i class="bar"><s style="width:{((a.ram / maxRam) * 100).toFixed(1)}%"></s></i></div>
        <span class="n">{fmt(a.ram)}{#if !a.exact}<sup title="Thiếu quyền đọc số chính xác — đây là Working Set (thường lớn hơn)">~</sup>{/if}</span>
        <span class="n">{a.cpu.toFixed(1).replace('.', ',')} %</span>
        <button class="btn ghost" disabled={sent[a.exe]} onclick={e => { e.stopPropagation(); close(a); }}>{sent[a.exe] ? 'Đã gửi' : 'Đóng'}</button>
      </div>
      {#if open === a.exe && a.count > 1}
        {#each a.procs as p}
          <div class="ra-row sub"><span></span><div class="nm"><span>{a.exe} · PID {p.pid}</span></div><span class="n">{fmt(p.ram)}</span><span class="n">{p.cpu.toFixed(1).replace('.', ',')} %</span><span></span></div>
        {/each}
      {/if}
    {:else}<div class="muted" style="padding:10px">{loaded ? 'Không có app khớp.' : 'Đang đọc…'}</div>{/each}
  </div>
  {#if partial}<div class="muted" style="margin-top:6px">Dấu ~ = app của hệ thống, chạy quyền thường không đọc được số chính xác (hiện Working Set, thường lớn hơn Task Manager).</div>{/if}
</div>
