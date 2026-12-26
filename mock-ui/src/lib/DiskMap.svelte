<script lang="ts">
  // Tab Dung lượng: màn chọn ổ → quét → Bản đồ / Danh sách / File lớn / Báo cáo, tìm, lọc, Thùng rác.
  // Bố cục, bảng màu và cách chia ô theo Gridisk (MIT, github.com/dringz/gridisk). Bản web dùng dữ liệu giả.
  import { DRIVES, fakeTree, largest, remove, size, parts, count, pct, ageText, path, chain, find, active, treemap, swatch, ext, CATS, type Node, type Drive, type Query, type Tile } from './dung-luong';
  import { ask } from './dlg.svelte';
  import DiskReport from './DiskReport.svelte';
  import DiskIcon from './DiskIcon.svelte';
  import Pix from './Pix.svelte';

  type View = 'map' | 'list' | 'big' | 'report';
  const VIEWS: [View, string, string][] = [['map', 'Bản đồ', 'map'], ['list', 'Danh sách', 'list'], ['big', 'File lớn', 'file'], ['report', 'Báo cáo', 'report']];
  const NONE: Query = { text: '', cat: -1, min: 0, age: 0 };

  let stage = $state<'home' | 'scan' | 'result'>('home');
  let view = $state<View>('map');
  let q = $state<Query>({ ...NONE });
  let depth = $state(3), panel = $state(true), filters = $state(false), found_as = $state<'list' | 'map'>('list');
  let find_el = $state<HTMLInputElement>();
  let hover = $state<number>(-1);                 // ổ đang rê ở màn đầu
  let root = $state.raw<Node | null>(null), cur = $state.raw<Node | null>(null), sel = $state.raw<Node | null>(null);
  let back = $state.raw<Node[]>([]), fwd = $state.raw<Node[]>([]);
  let hint = $state.raw<{ node: Node; bytes: number; tail: boolean } | null>(null);
  let rev = $state(0);                            // cây là dữ liệu thường: tăng số này sau khi sửa để vẽ lại
  let seen = $state(0), seenBytes = $state(0), target = $state(''), took = $state(0);
  let menu = $state<{ x: number; y: number; node: Node } | null>(null);
  let toast = $state(''), toastT = 0;
  let W = $state(0), H = $state(0);
  let timer = 0;

  const say = (m: string) => { toast = m; clearTimeout(toastT); toastT = setTimeout(() => (toast = ''), 2600) as unknown as number; };

  /* ---- màn đầu: vòng chấm, mỗi ổ một cung theo dung lượng ---- */
  const totals = DRIVES.reduce((a, d) => ({ total: a.total + d.total, used: a.used + d.used }), { total: 0, used: 0 });
  const DIAL = (() => {
    const D = 300, TRACKS = 6, pitch = (0.202 * D) / TRACKS, out: { x: number; y: number; i: number; used: boolean }[] = [];
    let start = 0;
    DRIVES.forEach((d, idx) => {
      const sector = (d.total / totals.total) * Math.PI * 2, span = sector - 0.05;
      for (let t = 0; t < TRACKS; t++) {
        const r = D / 2 - pitch * (t + 0.5), n = Math.round((r * span) / pitch), lit = Math.round((n * d.used) / d.total);
        for (let i = 0; i < n; i++) {
          const a = start + 0.025 + (span * (i + 0.5)) / n - Math.PI / 2;
          out.push({ x: D / 2 + Math.cos(a) * r, y: D / 2 + Math.sin(a) * r, i: idx, used: i < lit });
        }
      }
      start += sector;
    });
    return { dots: out, r: (pitch * 0.65) / 2 };
  })();
  const ticks = (d: Drive) => Math.round((64 * d.used) / d.total);

  function scan(name: string, bytes: number) {
    target = name; stage = 'scan'; seen = 0; seenBytes = 0; sel = null; menu = null; hint = null; q = { ...NONE }; back = []; fwd = [];
    const tree = fakeTree(name, bytes), t0 = performance.now();
    clearInterval(timer);
    timer = setInterval(() => {
      const f = Math.min(1, (performance.now() - t0) / 1500);
      seen = Math.round(tree.files * f); seenBytes = tree.bytes * f;
      if (f >= 1) { clearInterval(timer); root = cur = tree; took = 2.4; stage = 'result'; view = 'map'; }
    }, 50) as unknown as number;
  }
  $effect(() => () => clearInterval(timer));

  /* ---- đi lại ---- */
  function show(n: Node) { cur = n; sel = null; hint = null; q = { ...NONE }; }
  function enter(n: Node) {
    menu = null;
    if (!n.dir || !cur || n === cur) return;
    back = [...back, cur]; fwd = [];
    show(n);
    if (view === 'report' || view === 'big') view = 'map';
  }
  function goBack() { const n = back.at(-1); if (!n || !cur) return; back = back.slice(0, -1); fwd = [...fwd, cur]; show(n); }
  function goFwd() { const n = fwd.at(-1); if (!n || !cur) return; fwd = fwd.slice(0, -1); back = [...back, cur]; show(n); }

  const searching = $derived(active(q));
  const found = $derived((rev, cur && searching ? find(cur, q) : null));
  const filter = (part: Partial<Query>) => { q = { ...NONE, ...part }; sel = null; found_as = 'list'; };
  const kids = $derived((rev, cur ? [...cur.kids] : []));
  const bytes = $derived((rev, cur?.bytes ?? 0));
  const big = $derived((rev, cur && view === 'big' ? largest(cur) : []));
  const crumbs = $derived(cur ? chain(cur) : []);
  const focus = $derived(sel ?? cur);
  const table = $derived(found ? found.list : view === 'big' ? big : kids);
  const tableMax = $derived((rev, table[0]?.bytes ?? 1));
  /** the direct child of the open folder that contains `n`, for its branch colour */
  const under = (n: Node) => { let p = n; while (p.up && p.up !== cur) p = p.up; return p; };
  const showMap = $derived(found ? found_as === 'map' : view === 'map');
  const showReport = $derived(!found && view === 'report');

  /* ---- bản đồ ---- */
  const tiles = $derived((rev, cur ? treemap(cur, { x: 3, y: 3, w: Math.max(0, W - 6), h: Math.max(0, H - 6) }, depth) : []));
  const tailBytes = (t: Tile) => t.node.kids.slice(t.tail!).reduce((a, k) => a + (found?.hits.get(k) ?? 0), 0);
  const dimmed = (t: Tile) => !!found && (t.tail === null ? !found.found.has(t.node) && !(found.hits.get(t.node) ?? 0) : tailBytes(t) === 0);
  const tileName = (t: Tile) => {
    if (t.tail !== null) return `${count(t.node.kids.length - t.tail)} mục khác`;
    return t.w < 102 && !t.node.dir ? t.node.name.replace(/(.)\.[^.]+$/, '$1') : t.node.name;
  };
  const tileSize = (t: Tile) => {
    const hit = found?.hits.get(t.node) ?? 0;
    return t.tail === null && t.node.dir && hit && t.w > 205 ? `${size(t.bytes)} · Khớp ${pct(hit, t.bytes)}` : size(t.bytes);
  };
  function openTile(t: Tile) {
    if (t.tail === null) return enter(t.node);
    if (t.node !== cur) enter(t.node);
    view = 'list'; found_as = 'list';
  }
  function zoom(e: WheelEvent) {
    if (!e.ctrlKey || !e.deltaY) return;
    e.preventDefault();
    depth = Math.max(1, Math.min(6, depth + (e.deltaY < 0 ? 1 : -1)));
  }

  /* ---- khung thông tin ---- */
  const shares = $derived((rev, focus?.dir ? focus.kids.slice(0, 8) : []));
  const iconOf = (n: Node) => (n === root ? 'disk' : n.dir ? 'folder' : 'file');
  const DIALF = (() => {
    const out: { x: number; y: number }[] = [];
    for (let t = 0; t < 5; t++) {
      const r = 72 - t * 6.4, n = Math.round((r * Math.PI * 2) / 6.4);
      for (let i = 0; i < n; i++) { const a = (i / n) * Math.PI * 2 - Math.PI / 2; out.push({ x: 75 + Math.cos(a) * r, y: 75 + Math.sin(a) * r }); }
    }
    return out;
  })();
  const angle = (p: { x: number; y: number }) => ((Math.atan2(p.y - 75, p.x - 75) + Math.PI / 2 + Math.PI * 2) % (Math.PI * 2)) / (Math.PI * 2);
  const created = (days: number) => new Date(Date.now() - days * 864e5).toLocaleDateString('vi');

  /* ---- thao tác ---- */
  function openMenu(e: MouseEvent, node: Node) {
    e.preventDefault(); e.stopPropagation();
    sel = node;
    menu = { x: Math.min(e.clientX, innerWidth - 210), y: Math.min(e.clientY, innerHeight - 170), node };
  }
  function reveal(n: Node) { menu = null; say(`Mở Explorer tại ${path(n)}`); }
  function copy(n: Node) { menu = null; navigator.clipboard?.writeText(path(n)).catch(() => {}); say('Đã chép đường dẫn'); }
  async function trash(n: Node) {
    menu = null;
    if (n === root || n === cur) return;
    const ok = await ask({
      title: `Chuyển vào Thùng rác?`,
      body: `${path(n)}\n${size(n.bytes)}${n.dir ? ` · ${count(n.files)} file` : ''}\nKhôi phục được từ Thùng rác.`,
      ok: 'Chuyển vào Thùng rác', danger: true,
    });
    if (!ok) return;
    remove(n); sel = null; hint = null; rev++;
    say(`Đã chuyển ${n.name} vào Thùng rác (giả lập)`);
  }
  function key(e: KeyboardEvent) {
    if (stage !== 'result') return;
    if (e.ctrlKey && e.key.toLowerCase() === 'f') { e.preventDefault(); find_el?.focus(); return; }
    if ((e.target as HTMLElement).matches('input,select')) { if (e.key === 'Escape') { q = { ...NONE }; (e.target as HTMLElement).blur(); } return; }
    if (e.key === 'Escape') { if (menu) menu = null; else if (filters) filters = false; else if (sel) sel = null; else q = { ...NONE }; }
    else if (e.key === 'Backspace' && cur?.up) enter(cur.up);
    else if (e.altKey && e.key === 'ArrowLeft') goBack();
    else if (e.altKey && e.key === 'ArrowRight') goFwd();
    else if (e.key === 'Delete' && sel) trash(sel);
  }
</script>

<svelte:window onkeydown={key} onclick={() => (menu = null)} />

<div class="dl">
  {#if stage === 'home'}
    <div class="home">
      <section class="hero">
        <header><DiskIcon name="disk" s={18} /><span>Tổng dung lượng</span><b>{size(totals.total)}</b></header>
        <div class="donut">
          <svg viewBox="0 0 300 300" aria-hidden="true">
            {#each DIAL.dots as p}<circle cx={p.x} cy={p.y} r={DIAL.r} fill={p.used ? DRIVES[p.i].color : 'var(--s3)'} opacity={hover >= 0 && hover !== p.i ? 0.33 : 1} />{/each}
          </svg>
          <div class="mid">
            {#if hover >= 0}
              {@const d = DRIVES[hover]}
              <Pix text={parts(d.total - d.used)[0]} unit={parts(d.total - d.used)[1]} px={38} color="var(--t1)" unitColor="var(--t2)" />
              <span style="color:{d.color}">{d.letter} còn trống</span>
            {:else}
              <Pix text={pct(totals.used, totals.total)} px={46} color="var(--t1)" />
              <span>Đã dùng</span>
            {/if}
          </div>
        </div>
        <footer>
          <div><span>Đã dùng</span><Pix text={parts(totals.used)[0]} unit={parts(totals.used)[1]} px={34} color="var(--t1)" unitColor="var(--t2)" /></div>
          <div><span>Còn trống</span><Pix text={parts(totals.total - totals.used)[0]} unit={parts(totals.total - totals.used)[1]} px={34} color="var(--t1)" unitColor="var(--t2)" /></div>
        </footer>
      </section>
      <section class="drives">
        {#each DRIVES as d, i}
          <button class="drive" onclick={() => scan(d.letter + '\\', d.letter === 'D:' ? 946.9e9 : d.used)}
            onpointerenter={() => (hover = i)} onpointerleave={() => (hover = -1)}>
            <span class="nm"><i style="background:{d.color}"></i>{d.name} ({d.letter})</span><span class="go"><DiskIcon name="diag" s={14} /></span>
            <span class="use"><Pix text={parts(d.used)[0]} unit={parts(d.used)[1]} px={32} unitColor="var(--t2)" /><small>/ {size(d.total)}</small><em>{pct(d.used, d.total)}</em></span>
            <span class="ticks">{#each { length: 64 } as _, t}<i style={t < ticks(d) ? `background:${d.color}` : ''}></i>{/each}</span>
          </button>
        {/each}
        <div class="quick">
          <button onclick={() => scan('C:\\Users\\Admin', 186e9)}><DiskIcon name="home" />Thư mục của tôi</button>
          <button onclick={() => scan('C:\\Users\\Admin\\Downloads', 42e9)}><DiskIcon name="download" />Tải về</button>
        </div>
        <button class="pick" onclick={() => scan('D:\\Du_An', 640e9)}><DiskIcon name="folder" s={20} />Chọn thư mục</button>
      </section>
    </div>
  {:else if stage === 'scan'}
    <div class="scan">
      <div class="spin"></div>
      <b>Đang quét {target}</b>
      <span>{count(seen)} file · {size(seenBytes)}</span>
      <button onclick={() => { clearInterval(timer); stage = 'home'; }}>Dừng</button>
    </div>
  {:else if cur && root}
    <div class="toolbar">
      <button class="tool" onclick={() => (stage = 'home')} title="Về danh sách ổ"><DiskIcon name="home" /></button>
      <span class="vr"></span>
      <button class="tool" onclick={goBack} disabled={!back.length} title="Quay lại (Alt ←)"><DiskIcon name="left" /></button>
      <button class="tool" onclick={goFwd} disabled={!fwd.length} title="Tiến (Alt →)"><DiskIcon name="right" /></button>
      <button class="tool" onclick={() => cur?.up && enter(cur.up)} disabled={!cur.up} title="Lên một cấp (Backspace)"><DiskIcon name="up" /></button>
      <button class="tool" onclick={() => root && scan(root.name, root.bytes)} title="Quét lại"><DiskIcon name="refresh" /></button>
      <nav>
        <DiskIcon name="disk" />
        {#each crumbs as c, i}{#if i}<i><DiskIcon name="next" s={11} /></i>{/if}<button class:on={c === cur} onclick={() => enter(c)}>{c.name}</button>{/each}
      </nav>
      <div class="search">
        <DiskIcon name="search" s={14} />
        <input bind:this={find_el} bind:value={q.text} placeholder="Tìm kiếm" aria-label="Tìm theo tên" title="Tìm theo tên, dùng * và ? (Ctrl+F)" />
        {#if q.text}<button onclick={() => (q.text = '')} aria-label="Xoá"><DiskIcon name="x" s={13} /></button>{/if}
        <span class="vr"></span>
        <button class="fl" class:on={filters || q.cat >= 0 || q.min > 0 || q.age > 0} onclick={() => (filters = !filters)}><DiskIcon name="filter" s={13} />Bộ lọc</button>
      </div>
      <button class="primary" onclick={() => (stage = 'home')}><DiskIcon name="open" s={15} />Quét</button>
      {#if filters}
        <div class="pop">
          <label>Loại file<select bind:value={q.cat}><option value={-1}>Mọi loại</option>{#each CATS as c, i}<option value={i}>{c}</option>{/each}</select></label>
          <label>Cỡ tối thiểu<select bind:value={q.min}><option value={0}>Mọi cỡ</option><option value={1e8}>Từ 100 MB</option><option value={1e9}>Từ 1 GB</option><option value={1e10}>Từ 10 GB</option></select></label>
          <label>Sửa lần cuối<select bind:value={q.age}><option value={0}>Mọi thời gian</option><option value={30}>Cũ hơn 1 tháng</option><option value={180}>Cũ hơn 6 tháng</option><option value={365}>Cũ hơn 1 năm</option></select></label>
          <button onclick={() => { q = { ...NONE }; filters = false; }}>Bỏ lọc</button>
        </div>
      {/if}
    </div>

    <div class="main" class:solo={!panel || showReport}>
      <div class="dcol">
        <div class="vt">
          {#if found}
            <div class="result"><b>{count(found.count)} kết quả · {size(found.bytes)} · {pct(found.bytes, bytes)}</b><small>{cur === root ? 'Toàn bộ lượt quét' : path(cur)}</small></div>
            <span class="grow"></span>
            <div class="vs">
              <button class:on={found_as === 'list'} onclick={() => (found_as = 'list')}><DiskIcon name="list" s={14} />Danh sách</button>
              <button class:on={found_as === 'map'} onclick={() => (found_as = 'map')}><DiskIcon name="map" s={14} />Bản đồ</button>
            </div>
          {:else}
            <div class="vs">
              {#each VIEWS as [id, name, icon]}<button class:on={view === id} onclick={() => { view = id; sel = null; }}><DiskIcon name={icon} s={14} />{name}</button>{/each}
            </div>
            <span class="grow"></span>
          {/if}
          {#if showMap}
            <div class="depth" title="Số cấp thư mục trên bản đồ (Ctrl + lăn chuột)">
              <DiskIcon name="layers" s={14} />
              <button onclick={() => (depth = Math.max(1, depth - 1))} disabled={depth <= 1} aria-label="Bớt cấp"><DiskIcon name="minus" s={13} /></button>
              <b>{depth}</b>
              <button onclick={() => (depth = Math.min(6, depth + 1))} disabled={depth >= 6} aria-label="Thêm cấp"><DiskIcon name="plus" s={13} /></button>
            </div>
          {/if}
          {#if !found && view === 'big'}<span class="tally">{count(big.length)} file lớn nhất</span>{/if}
          {#if !showReport}<button class="tool" class:on={panel} onclick={() => (panel = !panel)} title="Ẩn / hiện khung thông tin"><DiskIcon name="panel" /></button>{/if}
        </div>

        {#if showReport}
          <DiskReport node={cur} {rev} onfolder={enter} onfilter={filter} onfile={n => { view = 'big'; sel = n; }} />
        {:else if showMap}
          <div class="map" bind:clientWidth={W} bind:clientHeight={H} onwheel={zoom} onpointerleave={() => (hint = null)}
            onclick={() => (sel = null)} role="presentation">
            {#each tiles as t (t.level + (t.tail === null ? '|' : '~') + path(t.node))}
              {@const on = sel === t.node && t.tail === null}
              <button class="bx" class:group={t.head > 0} class:on class:dim={dimmed(t)}
                style="left:{t.x}px;top:{t.y}px;width:{t.w}px;height:{t.h}px;border-radius:{Math.min(Math.min(t.w, t.h) * 0.16, t.level === 1 ? 12 : 7)}px;background:{t.bg};color:{t.fill.text};--accent:{t.fill.accent};--edge:{t.level === 1 ? '42%' : '26%'}"
                aria-label="{tileName(t)} {size(t.bytes)}"
                onpointerenter={() => (hint = { node: t.node, bytes: t.bytes, tail: t.tail !== null })}
                onclick={e => { e.stopPropagation(); menu = null; if (t.tail !== null) openTile(t); else sel = t.node; }}
                ondblclick={() => openTile(t)} oncontextmenu={e => t.tail === null ? openMenu(e, t.node) : e.preventDefault()}>
                {#if t.w < 46 || t.h < 21}
                  <!-- quá nhỏ: chỉ là khối màu -->
                {:else if t.head > 0}
                  <span class="th" style="height:{t.head}px;padding:0 {t.level === 1 ? 11 : 7}px;font-size:{t.level === 1 ? 14 : 12.5}px">
                    {#if t.w > 152}<DiskIcon name="solid" s={t.level === 1 ? 15 : 12} />{/if}
                    <b>{tileName(t)}</b>
                    {#if t.w > 145}<em style="font-size:{t.level === 1 ? 13 : 11.5}px">{tileSize(t)}</em>{/if}
                  </span>
                {:else if t.w >= 134 && t.h >= 99}
                  <span class="leaf" style="padding:{Math.max(11, Math.min(20, Math.min(t.w, t.h) * 0.103))}px">
                    <span class="cp" style="font-size:{t.w > 187 ? 15 : 13.5}px">{#if t.tail === null}<DiskIcon name={t.node.dir ? 'folder' : 'file'} s={15} />{/if}<b>{tileName(t)}</b></span>
                    <Pix text={parts(t.bytes)[0]} unit={parts(t.bytes)[1]} px={Math.max(22, Math.min(42, Math.min(t.w * 0.158, t.h * 0.29)))} />
                  </span>
                {:else}
                  <span class="ctr" style="font-size:{t.w > 100 ? 13 : t.w > 72 ? 12 : 11}px">
                    {#if t.node.dir && t.tail === null && t.h >= 83 && t.w >= 66}<i><DiskIcon name="folder" s={15} /></i>{/if}
                    <b>{tileName(t)}</b>
                    {#if t.h >= 45 && t.w >= 64}<em>{size(t.bytes)}</em>{/if}
                  </span>
                {/if}
              </button>
            {/each}
          </div>
        {:else}
          <div class="list" onclick={() => (sel = null)} role="presentation">
            <div class="ln head">
              <span></span><span>Tên</span><span class="rt">Sửa lần cuối</span><span class="rt">Cỡ ↓</span><span>So với lớn nhất</span><span class="rt">{found ? 'Của lượt quét' : 'Của thư mục'}</span>
            </div>
            {#if found && !found.count}<p class="nil">Không có mục nào khớp.</p>{/if}
            {#each table as n (path(n))}
              {@const tone = swatch(Math.max(0, kids.indexOf(under(n)))).accent}
              <button class="ln" class:on={sel === n} onclick={e => { e.stopPropagation(); menu = null; sel = n; }} ondblclick={() => enter(n)} oncontextmenu={e => openMenu(e, n)} title={path(n)}>
                <span style="color:{tone}"><DiskIcon name={n.dir ? 'folder' : 'file'} s={15} /></span>
                <span class="n"><b>{n.name}</b>{#if found || view === 'big'}<small>{n.up ? path(n.up) : ''}</small>{/if}</span>
                <span class="rt age">{ageText(n.age)}</span>
                <span class="rt sz">{size(n.bytes)}</span>
                <span class="track"><i style="width:{(n.bytes / tableMax) * 100}%;background:{tone}"></i></span>
                <span class="rt pc">{pct(n.bytes, bytes)}</span>
              </button>
            {/each}
          </div>
        {/if}
      </div>

      {#if panel && !showReport && focus}
        <aside>
          <div class="title">
            <DiskIcon name={iconOf(focus)} s={18} /><b title={path(focus)}>{focus.name}</b>
            {#if sel}<button class="tool sm" onclick={() => (sel = null)} title="Bỏ chọn (Esc)"><DiskIcon name="x" s={14} /></button>{/if}
          </div>
          {#if sel}<small class="where" title={path(focus)}>{path(focus)}</small>{/if}
          <div class="metric"><Pix text={parts((rev, focus.bytes))[0]} unit={parts(focus.bytes)[1]} px={44} unitColor="var(--t2)" /></div>
          {#if focus.dir}
            <div class="counts"><span title="File"><DiskIcon name="file" s={13} />{count((rev, focus.files))}</span><span title="Thư mục"><DiskIcon name="folder" s={14} />{count(focus.dirs)}</span></div>
          {/if}
          <div class="acts">
            {#if sel && focus.dir}
              <button class="primary grow" onclick={() => focus && enter(focus)}><DiskIcon name="enter" s={14} />Vào</button>
              <button class="soft sq" onclick={() => focus && reveal(focus)} title="Mở vị trí"><DiskIcon name="open" s={15} /></button>
            {:else if sel}
              <button class="primary grow" onclick={() => focus && say(`Mở ${focus.name}`)}><DiskIcon name="diag" s={13} />Mở</button>
              <button class="soft sq" onclick={() => focus && reveal(focus)} title="Mở vị trí"><DiskIcon name="open" s={15} /></button>
            {:else}
              <button class="soft grow" onclick={() => focus && reveal(focus)}><DiskIcon name="open" s={15} />Mở vị trí</button>
            {/if}
            <button class="soft sq" onclick={() => focus && copy(focus)} title="Chép đường dẫn"><DiskIcon name="copy" s={14} /></button>
            {#if sel && focus !== root}<button class="soft sq danger" onclick={() => focus && trash(focus)} title="Chuyển vào Thùng rác (Delete)"><DiskIcon name="trash" s={14} /></button>{/if}
          </div>
          {#if focus !== cur}<div class="of"><span>Của thư mục</span><b>{pct(focus.bytes, bytes)}</b></div>{/if}
          {#if focus.dir}
            <div class="bar">
              {#each shares as k, i}<i style="flex:{k.bytes};background:{swatch(i).accent}" title="{k.name} · {size(k.bytes)}"></i>{/each}
              <i class="rest" style="flex:{Math.max(0, focus.bytes - shares.reduce((a, k) => a + k.bytes, 0))}"></i>
            </div>
            <div class="items">
              {#each shares as k, i (path(k))}
                <button onclick={() => (k.dir ? enter(k) : (sel = k))} oncontextmenu={e => openMenu(e, k)} title="{k.name} · {pct(k.bytes, focus.bytes)}">
                  <i style="background:{swatch(i).accent}"></i><span>{k.name}</span><em>{size(k.bytes)}</em>
                </button>
              {/each}
            </div>
            {#if focus.kids.length > shares.length}
              <button class="soft all" onclick={() => { if (focus && focus !== cur) enter(focus); view = 'list'; }}>Xem cả {count(focus.kids.length)} mục <DiskIcon name="next" s={12} /></button>
            {/if}
          {:else}
            <dl>
              <dt>Loại</dt><dd>{ext(focus.name).toUpperCase() || 'File'}</dd>
              <dt>Số byte</dt><dd>{count(focus.bytes)}</dd>
              <dt>Sửa lần cuối</dt><dd>{created(focus.age)}</dd>
              <dt>Ngày tạo</dt><dd>{created(focus.age + 3)}</dd>
              <dt>Chỉ đọc</dt><dd>Không</dd>
            </dl>
            <div class="share">
              <svg viewBox="0 0 150 150" aria-hidden="true">
                {#each DIALF as p}<circle cx={p.x} cy={p.y} r="2" fill={angle(p) < focus.bytes / (bytes || 1) ? 'var(--ok)' : 'var(--s3)'} />{/each}
              </svg>
              <div><Pix text={pct(focus.bytes, bytes)} px={24} /><span>Của thư mục</span></div>
            </div>
          {/if}
        </aside>
      {/if}
    </div>

    <div class="foot">
      <i></i><span>{took.toLocaleString('vi', { minimumFractionDigits: 2 })} s</span><span>2 mục bỏ qua</span>
      {#if sel}<span>{count(root.files)} file · {count(root.dirs)} thư mục</span>{/if}
      <span class="grow"></span>
      {#if hint && showMap}
        <span class="path">{path(hint.node).slice(path(cur).replace(/\\$/, '').length + 1)}{hint.tail ? ' / mục khác' : ''}</span>
        <b>{size(hint.bytes)} · {pct(hint.bytes, bytes)}</b>
      {/if}
      <span title="Bản web dùng số liệu giả. Bản thật chỉ đọc tên, cỡ và ngày của file."><DiskIcon name="info" s={13} /></span>
    </div>
  {/if}

  {#if menu}
    <div class="menu" style="left:{menu.x}px;top:{menu.y}px" role="menu">
      {#if menu.node.dir}<button onclick={() => menu && enter(menu.node)}><DiskIcon name="enter" s={13} />Vào thư mục</button>{/if}
      <button onclick={() => menu && reveal(menu.node)}><DiskIcon name="open" s={13} />Mở vị trí</button>
      <button onclick={() => menu && copy(menu.node)}><DiskIcon name="copy" s={13} />Chép đường dẫn</button>
      <button class="danger" onclick={e => { e.stopPropagation(); menu && trash(menu.node); }}><DiskIcon name="trash" s={13} />Chuyển vào Thùng rác</button>
    </div>
  {/if}
  {#if toast}<div class="tst">{toast}</div>{/if}
</div>

<style>
  /* bảng màu sáng của Gridisk, chỉ dùng trong tab này */
  .dl{--ink:var(--t1);--ink2:var(--t2);--muted:var(--t3);--stroke:var(--line2);--white:var(--s2);--soft:var(--s3);
    display:flex;flex-direction:column;gap:var(--gap-card);margin:0;padding:0 var(--gap-card) var(--gap-card);flex:1;height:100%;box-sizing:border-box;overflow:hidden;min-height:0;min-width:0;position:relative;
    color:var(--ink);font-family:var(--ui);font-variant-numeric:tabular-nums}
  button{all:unset;box-sizing:border-box;cursor:pointer}
  button:focus-visible{outline:2px solid var(--ok);outline-offset:-2px}
  button:disabled{cursor:default;opacity:.38}
  .grow{flex:1;min-width:0}

  /* màn đầu */
  .home{flex:1;min-height:0;display:grid;grid-template-rows:minmax(0,1fr);grid-template-columns:minmax(0,.97fr) minmax(0,1.03fr);gap:var(--gap-card);padding:0}
  section{min-height:0}
  .hero{display:flex;flex-direction:column;gap:6px;background:var(--s2);color:var(--t1);border-radius:var(--r-card);padding:20px 28px 22px}
  .hero header{display:flex;align-items:center;gap:10px;color:var(--t2);font-size:14px}
  .hero header b{margin-left:auto;color:var(--t1);font-family:var(--mono);font-weight:500}
  .donut{flex:1;min-height:0;position:relative;display:grid;place-items:center}
  .donut svg{position:absolute;inset:6px 0;width:100%;height:calc(100% - 12px)}
  .donut circle{transition:opacity .2s}
  .mid{position:relative;display:flex;flex-direction:column;align-items:center;gap:8px;font-size:13px;color:var(--t2)}
  .hero footer{display:flex;justify-content:space-between}
  .hero footer div{display:flex;flex-direction:column;gap:6px;font-size:13px;color:var(--t2)}
  .drives{display:flex;flex-direction:column;gap:var(--gap-card);min-width:0}
  .drive{flex:1;min-height:0;display:grid;grid-template-columns:1fr auto;align-content:space-between;gap:2px 10px;padding:13px 18px 15px;border-radius:var(--r-card);background:var(--white);transition:transform .18s}
  .drive:hover{background:var(--s3)}
  .drive:active{transform:scale(.988)}
  .nm{display:flex;align-items:center;gap:10px;font-size:14px;font-weight:500} .nm i{width:10px;height:10px;border-radius:9px}
  .go{width:28px;height:28px;border-radius:50%;background:var(--soft);display:grid;place-items:center;justify-self:end;transition:background .15s,color .15s}
  .drive:hover .go{background:var(--ink);color:var(--white)}
  .use{grid-column:1/-1;display:flex;align-items:flex-end;gap:8px}
  .use small{font-size:12px;color:var(--muted);line-height:1.1}
  .use em{margin-left:auto;font-style:normal;font-family:var(--mono);font-size:12px;color:var(--ink2)}
  .ticks{grid-column:1/-1;display:flex;justify-content:space-between;height:17px}
  .ticks i{width:3px;border-radius:2px;background:var(--s3)}
  .quick{display:grid;grid-template-columns:1fr 1fr;gap:var(--gap-card)}
  .quick button{display:flex;align-items:center;justify-content:center;gap:8px;height:42px;border-radius:var(--r-pill);background:var(--white);font-size:13px}
  .quick button:hover{background:var(--soft)}
  .pick{flex:none;display:flex;align-items:center;justify-content:center;gap:11px;height:62px;border-radius:var(--r-pill);background:var(--ok);color:var(--on-ok);font-size:16px;font-weight:500}
  .pick:hover{filter:brightness(1.08)} .pick:active{filter:brightness(.95)}
  .scan{flex:1;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:8px}
  .scan span{color:var(--ink2);font-family:var(--mono)}
  .scan button{padding:8px 18px;border-radius:10px;background:var(--white)}
  .spin{width:42px;height:42px;border-radius:50%;border:4px solid var(--stroke);border-top-color:var(--ok);animation:sp .8s linear infinite}
  @keyframes sp{to{transform:rotate(360deg)}}

  /* thanh công cụ */
  .toolbar{display:flex;align-items:center;gap:2px;min-width:0;position:relative}
  .tool{width:30px;height:30px;display:grid;place-items:center;border-radius:var(--r-box);color:var(--ink2);flex:none}
  .tool:hover:not(:disabled){background:var(--s3)}
  .tool.sm{width:24px;height:24px}
  .vr{width:1px;height:16px;background:var(--stroke);margin:0 4px;flex:none}
  nav{flex:1;min-width:0;display:flex;align-items:center;gap:2px;overflow:hidden;white-space:nowrap;margin-left:8px;font-size:13px}
  nav i{color:var(--muted);display:block}
  nav button{padding:3px 7px;border-radius:7px;color:var(--ink2);max-width:150px;overflow:hidden;text-overflow:ellipsis}
  nav button.on{color:var(--ink);font-weight:500} nav button:hover{background:var(--s3)}
  .search{display:flex;align-items:center;gap:6px;width:250px;height:32px;padding:0 4px 0 10px;border-radius:var(--r-pill);background:var(--white);color:var(--muted);flex:none}
  .search input{all:unset;flex:1;min-width:0;font-size:12.5px;color:var(--ink);user-select:text;cursor:text}
  .search input::placeholder{color:var(--muted)}
  .search:focus-within{box-shadow:0 0 0 2px var(--ok)}
  .search .vr{margin:0}
  .fl{display:flex;align-items:center;gap:6px;height:24px;padding:0 8px;border-radius:7px;font-size:12px;color:var(--ink2)}
  .fl:hover,.fl.on{background:var(--soft)} .fl.on{color:var(--ok)}
  .primary{display:flex;align-items:center;justify-content:center;gap:7px;height:32px;padding:0 14px;border-radius:10px;background:var(--ink);color:var(--white);font-size:13px;font-weight:500;flex:none;margin-left:6px}
  .primary:hover{background:var(--t2)}
  .pop{position:absolute;z-index:25;right:80px;top:38px;display:flex;flex-direction:column;gap:9px;width:220px;padding:12px;background:var(--white);border:1px solid var(--stroke);border-radius:12px;box-shadow:0 10px 30px rgba(0,0,0,.16)}
  .pop label{display:flex;flex-direction:column;gap:4px;font-size:11.5px;color:var(--muted)}
  .pop select{font:inherit;font-size:12.5px;color:var(--ink);background:var(--soft);border:0;border-radius:8px;padding:6px 8px;cursor:pointer}
  .pop button{align-self:flex-end;font-size:12px;color:var(--ok)}

  /* thân */
  .main{flex:1;min-height:0;display:grid;grid-template-rows:minmax(0,1fr);grid-template-columns:minmax(0,1fr) 248px;gap:8px}
  .main.solo{grid-template-columns:minmax(0,1fr)}
  .dcol{display:flex;flex-direction:column;gap:8px;min-width:0;min-height:0}
  .vt{display:flex;align-items:center;gap:8px;min-height:32px}
  .vs{display:flex;gap:2px;padding:3px;background:var(--s2);border-radius:var(--r-pill)}
  .vs button{display:flex;align-items:center;gap:7px;padding:5px 13px;border-radius:8px;font-size:12.5px;color:var(--ink2)}
  .vs button.on{background:var(--white);color:var(--ink);box-shadow:0 1px 3px rgba(0,0,0,.09)}
  .vs button:hover:not(.on){background:var(--s3)}
  .depth{display:flex;align-items:center;gap:6px;height:30px;padding:0 6px 0 10px;border-radius:var(--r-pill);background:var(--s2);color:var(--ink2)}
  .depth button{width:22px;height:22px;display:grid;place-items:center;border-radius:6px}
  .depth button:hover:not(:disabled){background:var(--white)}
  .depth b{min-width:12px;text-align:center;font-size:12.5px;color:var(--ink)}
  .tool.on{background:var(--s3)}
  .result{display:flex;flex-direction:column;line-height:1.3;min-width:0} .result b{font-size:12.5px;font-weight:600} .result small{font-size:10.5px;color:var(--muted)}
  .tally{font-size:12px;color:var(--ink2)}

  .map{position:relative;flex:1;min-height:0;overflow:hidden;background:var(--white);border-radius:12px}
  .bx{position:absolute;overflow:hidden;box-shadow:inset 0 0 0 1px color-mix(in srgb,var(--accent) var(--edge),transparent);display:flex;flex-direction:column;justify-content:flex-start;align-items:stretch}
  .bx:hover:not(.group){filter:brightness(1.05);box-shadow:inset 0 0 0 1px currentColor}
  .bx.on,.bx.on:hover{box-shadow:inset 0 0 0 2.5px currentColor}
  .bx.dim{opacity:.26}
  .th{display:flex;align-items:center;gap:6px;white-space:nowrap;font-weight:500}
  .th b,.cp b{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;font-weight:500} .th em{font-style:normal;font-weight:500}
  .leaf{position:absolute;inset:0;display:flex;flex-direction:column;justify-content:space-between;align-items:flex-start}
  .cp{display:flex;align-items:center;gap:7px;width:100%;white-space:nowrap}
  .ctr{position:absolute;inset:0;padding:0 5px;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:3px;text-align:center}
  .ctr i{opacity:.8}
  .ctr b{max-width:100%;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-weight:450}
  .ctr em{font-style:normal;font-size:.92em;opacity:.83;white-space:nowrap}

  .list{flex:1;min-height:0;overflow:auto;background:var(--white);border-radius:12px;padding:0 8px 8px}
  .ln{display:grid;grid-template-columns:18px minmax(0,1fr) 86px 70px 110px 74px;gap:10px;align-items:center;width:100%;min-height:42px;padding:3px 10px;border-radius:9px;font-size:12.5px}
  .ln:not(.head):hover{background:var(--soft)}
  .ln.on,.ln.on:hover{background:color-mix(in srgb,var(--ok) 20%,transparent)}
  .ln.head{position:sticky;top:0;z-index:1;background:var(--white);color:var(--muted);font-size:11px;min-height:32px;border-radius:0;border-bottom:1px solid var(--stroke);cursor:default}
  .rt{text-align:right}
  .n{display:flex;flex-direction:column;min-width:0;line-height:1.3}
  .n b{font-weight:450;overflow:hidden;text-overflow:ellipsis;white-space:nowrap} .n small{color:var(--muted);font-size:10.5px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .age{color:var(--ink2);font-size:11.5px;white-space:nowrap} .sz{font-weight:600;white-space:nowrap} .pc{font-family:var(--mono);font-size:11px}
  .track{height:5px;border-radius:9px;background:var(--s3);overflow:hidden} .track i{display:block;height:100%;border-radius:9px}
  .nil{text-align:center;color:var(--muted);font-size:12px}

  aside{min-height:0;overflow:auto;display:flex;flex-direction:column;background:var(--white);border-radius:12px;padding:16px 15px 12px}
  .title{display:flex;align-items:center;gap:9px;min-height:28px}
  .title b{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-size:15px;font-weight:500}
  .where{color:var(--muted);font-size:11px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;margin-top:3px;flex:none}
  .metric{margin-top:14px;flex:none}
  .counts{display:flex;gap:16px;margin-top:9px;font-family:var(--mono);font-size:12px;color:var(--ink2)}
  .counts span{display:flex;align-items:center;gap:6px}
  .acts{display:flex;gap:6px;margin-top:14px;flex:none}
  .acts .primary{margin:0}
  .soft{display:flex;align-items:center;justify-content:center;gap:7px;height:32px;border-radius:10px;background:var(--soft);font-size:12.5px;flex:none}
  .soft:hover{background:var(--s3)}
  .sq{width:34px}
  .soft.danger{color:var(--bad)}
  .of{display:flex;justify-content:space-between;align-items:center;margin-top:14px;font-size:12px;color:var(--muted)} .of b{font-family:var(--mono);font-weight:500;color:var(--ink)}
  .bar{display:flex;height:9px;margin-top:14px;border-radius:5px;overflow:hidden;background:var(--stroke);flex:none}
  .bar i{flex-basis:0;min-width:0;opacity:.76} .bar i.rest{background:var(--stroke)}
  .items{display:flex;flex-direction:column;margin-top:10px;flex:none}
  .items button{display:flex;align-items:center;gap:10px;min-height:34px;padding:0 6px;margin:0 -6px;border-radius:8px;font-size:12.5px;width:calc(100% + 12px)}
  .items button:hover{background:var(--soft)}
  .items i{width:8px;height:8px;border-radius:9px;flex:none}
  .items span{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .items em{font-style:normal;font-size:12px;font-weight:500;color:var(--ink2);white-space:nowrap}
  .all{margin-top:8px}
  .acts .grow{flex:1}
  dl{display:grid;grid-template-columns:auto minmax(0,1fr);gap:10px 10px;margin:16px 0 0;padding-top:14px;border-top:1px solid var(--stroke);font-size:12px}
  dt{color:var(--muted)} dd{margin:0;text-align:right;font-weight:500;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .share{position:relative;display:grid;place-items:center;margin-top:14px;padding-top:12px;border-top:1px solid var(--stroke);flex:none}
  .share svg{width:150px;height:150px}
  .share>div{position:absolute;display:flex;flex-direction:column;align-items:center;gap:5px;font-size:11px;color:var(--muted)}

  .foot{display:flex;align-items:center;gap:14px;min-height:18px;padding:0 4px;font-size:11px;color:var(--muted);white-space:nowrap}
  .foot>i{width:6px;height:6px;border-radius:9px;background:var(--ok);margin-right:-7px}
  .foot span:first-of-type{font-family:var(--mono);color:var(--ink2)}
  .foot .path{overflow:hidden;text-overflow:ellipsis;max-width:320px;color:var(--ink2)} .foot b{color:var(--ink);font-weight:600}

  .menu{position:fixed;z-index:40;display:flex;flex-direction:column;min-width:190px;padding:5px;background:var(--white);color:var(--ink);border:1px solid var(--stroke);border-radius:11px;box-shadow:0 12px 32px rgba(0,0,0,.2)}
  .menu button{display:flex;align-items:center;gap:9px;padding:7px 10px;border-radius:7px;font-size:12.5px} .menu button:hover{background:var(--soft)}
  .menu .danger{color:var(--bad)}
  .tst{position:absolute;left:50%;bottom:30px;transform:translateX(-50%);max-width:80%;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;padding:8px 14px;border-radius:999px;background:var(--ink);color:var(--white);font-size:12px;z-index:30}
  @container win (max-width:900px){ .main{grid-template-columns:minmax(0,1fr)} aside{display:none} nav{display:none} .search{margin-left:auto} }
  @container win (max-width:760px){ .home{grid-template-columns:1fr;padding:6px} .hero{display:none} }
</style>
