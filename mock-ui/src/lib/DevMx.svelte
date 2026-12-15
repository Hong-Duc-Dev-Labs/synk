<script lang="ts">
  // 09/12 — trang Logitech MX Master 3 (mẫu giao diện, dữ liệu giả). Bản thật: HID++ 2.0 qua đầu thu Bolt / Bluetooth.
  // sec: 'btn' nút bấm theo từng app (chú thích chỉ vào ảnh thật) · 'point' trỏ & cuộn · 'power' pin & Easy-Switch · 'flow'.
  import { D, MX_BTNS, MX_APPS, MX_GROUPS, mxCustomApp, MX_ACTS, actName, mxMap, mxAddApp, mxDelApp, mxSet, mxFlow, type MxBtn } from './thietbi.svelte';
  import Lin from './Lin.svelte';
  import Pin from './Pin.svelte';
  import img from '../assets/devices/mx-master-3.png';
  let { sec, app = $bindable('all'), compact = false }: { sec: string; app?: string; compact?: boolean } = $props();   // compact = gọn 1 màn
  const m = $derived(D.mx!);
  const cur = $derived(m.apps.includes(app) ? app : 'all');
  const num = (e: Event) => +(e.target as HTMLInputElement).value;

  /** vị trí chú thích (% theo ảnh): chấm (x,y) → nhãn (lx,ly), nhãn nằm trái / phải điểm neo */
  const LBL: Record<MxBtn, [number, number, 'l' | 'r']> = {
    middle: [80, 20, 'r'], shift: [80, 39, 'r'], hscroll: [80, 58, 'r'],
    fwd: [16, 36, 'l'], gesture: [16, 55, 'l'], back: [16, 74, 'l'],
  };
  let open = $state<MxBtn | null>(null);
  let adding = $state(false);
  const free = $derived(Object.keys(MX_APPS).filter(a => a !== 'all' && !m.apps.includes(a)));
  let aq = $state('');
  const fq = $derived(free.filter(a => !aq || (MX_APPS[a].name + ' ' + (MX_APPS[a].exe ?? '')).toLowerCase().includes(aq.toLowerCase())));
  const addApp = (a: string) => { mxAddApp(a); app = a; adding = false; aq = ''; };
  function pickExe() {
    const i = document.createElement('input'); i.type = 'file'; i.accept = '.exe';
    i.onchange = () => { const f = i.files?.[0]; if (f) addApp(mxCustomApp(f.name)); };
    i.click();
  }
  const hrs = $derived(Math.round((m.battery / 100) * 70));
</script>

<svelte:window onpointerdown={e => { if (!(e.target as Element).closest?.('.pop,.lb,.addw')) { open = null; adding = false; } }} />

{#if sec === 'top'}
  <!-- phần phải THẺ TRÊN theo kiểu TP35 — trạng thái lớn · hàng ô chọn · hàng 3 ô điều khiển · hàng dài · 2 ô thông tin -->
  <div class="tq">
    <div class="tq-now"><Pin pct={m.battery} charging={m.charging} size={26} />
      <div><b>{m.battery} %</b><span>{m.charging ? 'đang sạc · USB-C' : `còn khoảng ${hrs} ngày`}{compact ? ` · FW ${m.firmware}` : ''} · {m.channels[m.channel - 1]?.conn === 'Bolt' ? 'đầu thu Logi Bolt' : m.channels[m.channel - 1]?.conn || '—'}</span></div></div>
    <div class="tq-tiles" style="--n:3">
      {#each m.channels as c, i}
        <button class="tq-t" class:on={m.channel === i + 1} class:off={!c.conn} style="--c:var(--ok)" onclick={() => c.conn && mxSet(`Easy-Switch ${i + 1}`, 'channel', i + 1)}
          title={c.conn ? 'Chuyển chuột sang máy này' : 'Giữ nút Easy-Switch 3 giây để ghép máy mới'}>
          <i></i><b>{i + 1} · {c.name || 'Trống'}</b><span>{c.conn ? (c.conn === 'Bolt' ? 'Logi Bolt' : c.conn) : 'chưa ghép'}</span></button>
      {/each}
    </div>
    <div class="tq-ctl">
      <div class="tq-c"><span class="tq-k"><Lin k="pointer" size={13} />Tốc độ trỏ</span>
        <div class="tq-vr"><button class="btn sm" onclick={() => mxSet('Tốc độ trỏ', 'speed', Math.max(0, m.speed - 5))} aria-label="Giảm">−</button>
          <input type="range" min="0" max="100" value={m.speed} onchange={e => mxSet(`Tốc độ trỏ ${num(e)}%`, 'speed', num(e))} />
          <button class="btn sm" onclick={() => mxSet('Tốc độ trỏ', 'speed', Math.min(100, m.speed + 5))} aria-label="Tăng">+</button><em>{m.speed}%</em></div></div>
      <div class="tq-c"><span class="tq-k"><Lin k="ring" size={13} />Chiều cuộn</span>
        <div class="tq-seg"><button class:on={!m.natural} onclick={() => mxSet('Cuộn chuẩn', 'natural', false)}>Chuẩn</button><button class:on={m.natural} onclick={() => mxSet('Cuộn tự nhiên', 'natural', true)}>Tự nhiên</button></div></div>
      <div class="tq-c"><span class="tq-k"><Lin k="sparkle" size={13} />SmartShift</span>
        <button class="tg" class:on={m.smartShift} onclick={() => mxSet('SmartShift', 'smartShift', !m.smartShift)} aria-label="SmartShift"></button></div>
    </div>
    <div class="tq-wide" class:on={m.smooth}>
      <div class="lt"><span class="tq-k"><Lin k="ring" size={13} />Cuộn mượt</span><em>{m.smooth ? 'Trang trôi nhẹ thay vì nhảy từng nấc' : 'Đang cuộn từng nấc'}</em></div>
      <div class="tq-seg" class:dim={!m.smooth}>{#each [['Chậm', 30], ['Vừa', 60], ['Nhanh', 90]] as [n, v]}<button class:on={Math.abs(m.wheelSpeed - (v as number)) < 15} onclick={() => mxSet(`Tốc độ cuộn ${n}`, 'wheelSpeed', v as number)}>{n}</button>{/each}</div>
      <button class="tg" class:on={m.smooth} onclick={() => mxSet('Cuộn mượt', 'smooth', !m.smooth)} aria-label="Cuộn mượt"></button>
    </div>
    <div class="tq-outs" class:gone={compact}>
      <div class="tq-o"><Lin k="power" size={14} /><div><b>Sạc USB-C</b><span>1 phút ≈ 3 giờ · đầy ≈ 70 ngày</span></div></div>
      <div class="tq-o"><Lin k="chip" size={14} /><div><b>Firmware</b><span>{m.firmware}</span></div></div>
    </div>
  </div>
{:else if sec === 'btn'}
  <section class="card" class:cp={compact}>
    <div class="apps">
      <span class="lab">Áp cho</span>
      {#each m.apps as a}
        <span class="ap" class:on={cur === a}>
          <button onclick={() => (app = a)} title={MX_APPS[a].name}>
            {#if a === 'all'}<Lin k="dots" size={13} />Mọi app{:else}<i style="--c:{MX_APPS[a].color}">{MX_APPS[a].short}</i>{MX_APPS[a].name.replace('Adobe ', '').replace('Microsoft ', '').replace('Google ', '')}{/if}
          </button>
          {#if a !== 'all' && cur === a}<button class="del" onclick={() => { mxDelApp(a); app = 'all'; }} title="Bỏ bộ nút riêng của app này">×</button>{/if}
        </span>
      {/each}
      {#if free.length}
        <span class="addw">
          <button class="add" onclick={() => (adding = !adding)} title="Thêm bộ nút riêng cho một app"><span>+</span>Thêm app</button>
          {#if adding}
            <div class="pop apps-pop">
              <input class="aq" placeholder="Tìm app trên máy…" bind:value={aq} autofocus onkeydown={e => e.key === 'Enter' && fq[0] && addApp(fq[0])} />
              <div class="al">
                {#if fq.some(a => MX_APPS[a].run)}
                  <div class="g">Đang mở</div>
                  {#each fq.filter(a => MX_APPS[a].run) as a}<button onclick={() => addApp(a)}><i style="--c:{MX_APPS[a].color}">{MX_APPS[a].short}</i>{MX_APPS[a].name}<em class="run"></em></button>{/each}
                {/if}
                {#each [...MX_GROUPS, 'Khác'] as g}
                  {@const list = fq.filter(a => MX_APPS[a].g === g && !MX_APPS[a].run)}
                  {#if list.length}
                    <div class="g">{g}</div>
                    {#each list as a}<button onclick={() => addApp(a)} title={MX_APPS[a].exe}><i style="--c:{MX_APPS[a].color}">{MX_APPS[a].short}</i>{MX_APPS[a].name}</button>{/each}
                  {/if}
                {/each}
                {#if !fq.length}<div class="none">Không thấy "{aq}" — chọn file .exe bên dưới</div>{/if}
              </div>
              <button class="exe" onclick={pickExe}><span>+</span>Chọn file .exe khác…</button>
            </div>
          {/if}
        </span>
      {/if}
    </div>
    <p class="sub" class:gone={compact}>{cur === 'all' ? 'Nút hoạt động thế này ở mọi app (trừ app có bộ nút riêng).' : `Khi đang dùng ${MX_APPS[cur].name}, nút đổi theo bộ này.`} Bấm vào ô chú thích để đổi.</p>

    <div class="stage">
      <div class="pic">
        <img src={img} alt="MX Master 3" draggable="false" />
        <svg class="lines" viewBox="0 0 100 100" preserveAspectRatio="none">
          {#each MX_BTNS as b}{@const L = LBL[b.k]}<line x1={b.x} y1={b.y} x2={L[0]} y2={L[1]} vector-effect="non-scaling-stroke" />{/each}
        </svg>
        {#each MX_BTNS as b}
          {@const L = LBL[b.k]}
          {@const a = m.map[cur][b.k]}
          <span class="dot" class:on={open === b.k} style="left:{b.x}%;top:{b.y}%"></span>
          <button class="lb {L[2]}" class:on={open === b.k} class:chg={a !== m.map.all[b.k] && cur !== 'all'} style="left:{L[0]}%;top:{L[1]}%" onclick={() => (open = open === b.k ? null : b.k)}>
            <b>{actName(a)}</b><span>{b.name}</span>
          </button>
          {#if open === b.k}
            <div class="pop acts {L[2]}" style="left:{L[0]}%;top:{L[1]}%">
              {#each MX_ACTS as g}
                <div class="g">{g.g}</div>
                {#each g.items as [k, n]}<button class:on={a === k} onclick={() => { mxMap(cur, b.k, k); open = null; }}>{n}</button>{/each}
              {/each}
            </div>
          {/if}
        {/each}
      </div>
    </div>
  </section>

{:else if sec === 'point'}
  <section class="card" class:cp={compact}>
    <h4><Lin k="pointer" size={14} />{compact ? 'Con trỏ & cuộn' : 'Con trỏ'}</h4>
    {#if !compact}<div class="kr"><span>Tốc độ trỏ</span><div class="sl"><small>chậm</small><input type="range" min="0" max="100" value={m.speed} onchange={e => mxSet(`Tốc độ trỏ ${num(e)}%`, 'speed', num(e))} /><small>nhanh</small><em>{m.speed}%</em></div></div>{/if}
    <div class="kr"><span class="tx"><b>Tăng tốc con trỏ</b><em>Rê nhanh thì trỏ đi xa hơn</em></span><button class="tg" class:on={m.accel} onclick={() => mxSet('Tăng tốc con trỏ', 'accel', !m.accel)} aria-label="Tăng tốc"></button></div>

    {#if !compact}<h4><Lin k="ring" size={14} />Bánh xe cuộn</h4>{/if}
    {#if !compact}<div class="kr"><span class="tx"><b>SmartShift</b><em>Lăn mạnh thì bánh xe tự quay tự do, lăn chậm thì từng nấc</em></span><button class="tg" class:on={m.smartShift} onclick={() => mxSet('SmartShift', 'smartShift', !m.smartShift)} aria-label="SmartShift"></button></div>{/if}
    <div class="kr" class:dim={!m.smartShift}><span>Độ nhạy SmartShift</span><div class="sl"><input type="range" min="1" max="50" value={m.shiftAt} onchange={e => mxSet(`Độ nhạy SmartShift ${num(e)}`, 'shiftAt', num(e))} /><em>{m.shiftAt}</em></div></div>
    <div class="kr"><span>Tốc độ cuộn</span><div class="sl"><input type="range" min="0" max="100" value={m.wheelSpeed} onchange={e => mxSet(`Tốc độ cuộn ${num(e)}%`, 'wheelSpeed', num(e))} /><em>{m.wheelSpeed}%</em></div></div>
    {#if !compact}<div class="kr"><span>Chiều cuộn</span><div class="seg"><button class:on={!m.natural} onclick={() => mxSet('Cuộn chuẩn', 'natural', false)}>Chuẩn</button><button class:on={m.natural} onclick={() => mxSet('Cuộn tự nhiên', 'natural', true)}>Tự nhiên</button></div></div>{/if}
    {#if !compact}<div class="kr"><span class="tx"><b>Cuộn mượt</b><em>Trang trôi nhẹ thay vì nhảy từng nấc</em></span><button class="tg" class:on={m.smooth} onclick={() => mxSet('Cuộn mượt', 'smooth', !m.smooth)} aria-label="Cuộn mượt"></button></div>{/if}

    <h4 class:gone={compact}><Lin k="repeat" size={14} />Bánh xe ngón cái (cuộn ngang)</h4>
    <div class="kr"><span>{compact ? 'Cuộn ngang' : 'Tốc độ'}</span><div class="sl"><input type="range" min="0" max="100" value={m.hSpeed} onchange={e => mxSet(`Tốc độ cuộn ngang ${num(e)}%`, 'hSpeed', num(e))} /><em>{m.hSpeed}%</em></div></div>
    <div class="kr"><span>{compact ? 'Đảo chiều cuộn ngang' : 'Đảo chiều'}</span><button class="tg" class:on={m.hInvert} onclick={() => mxSet('Đảo chiều cuộn ngang', 'hInvert', !m.hInvert)} aria-label="Đảo chiều"></button></div>
  </section>

{:else if sec === 'power'}
  <section class="card" class:cp={compact}>
    <div class="bat"><Pin pct={m.battery} charging={m.charging} size={26} /><div><b>{m.battery} %</b><span>{m.charging ? 'Đang sạc (USB-C)' : `Còn khoảng ${hrs} ngày dùng`}</span></div></div>
    <p class="sub">Sạc 1 phút dùng được ~3 giờ. Đầy pin dùng ~70 ngày.</p>
    <h4><Lin k="layers" size={14} />Easy-Switch — 3 máy, bấm nút dưới chuột để đổi</h4>
    <div class="chs">
      {#each m.channels as c, i}
        <div class="ch" class:on={m.channel === i + 1} class:empty={!c.conn}>
          <span class="n">{i + 1}</span>
          <div><b>{c.name || 'Trống'}</b><span>{c.conn ? (c.conn === 'Bolt' ? 'Đầu thu Logi Bolt' : c.conn) : 'Giữ nút 3 giây để ghép máy mới'}</span></div>
          {#if m.channel === i + 1}<em>đang dùng</em>{/if}
        </div>
      {/each}
    </div>
    <div class="kr"><span>Firmware</span><span class="v">{m.firmware}</span></div>
  </section>

{:else}
  <section class="card" class:cp={compact}>
    <div class="kr first"><span class="tx"><b>Bật Flow{#if compact}<small class="pl"> · Máy này ⇄ {m.flow.peers.join(', ')}</small>{/if}</b><em>Rê chuột qua mép màn hình là sang máy kia — chuột, bàn phím, chép dán đi theo</em></span><button class="tg" class:on={m.flow.on} onclick={() => mxFlow(m.flow.on ? 'Tắt Flow' : 'Bật Flow', 'on', !m.flow.on)} aria-label="Bật Flow"></button></div>
    <div class:dim={!m.flow.on}>
      <div class="peers" class:gone={compact}>
        <div class="pc on"><Lin k="anchor" size={22} /><b>Máy này</b></div>
        <span class="lk">⇄</span>
        {#each m.flow.peers as p}<div class="pc"><Lin k="anchor" size={22} /><b>{p}</b></div>{/each}
      </div>
      <div class="kr"><span>{compact ? 'Chuyển máy' : 'Cách chuyển máy'}</span><div class="seg"><button class:on={!m.flow.ctrl} onclick={() => mxFlow('Chuyển khi chạm mép', 'ctrl', false)}>{compact ? 'Chạm mép' : 'Chạm mép màn hình'}</button><button class:on={m.flow.ctrl} onclick={() => mxFlow('Chuyển khi giữ Ctrl', 'ctrl', true)}>{compact ? 'Giữ Ctrl' : 'Giữ Ctrl + chạm mép'}</button></div></div>
      <div class="kr"><span class="tx"><b>Chép & dán giữa 2 máy</b><em>Chữ, ảnh, file nhỏ</em></span><button class="tg" class:on={m.flow.clip} onclick={() => mxFlow('Chép dán giữa 2 máy', 'clip', !m.flow.clip)} aria-label="Chép dán"></button></div>
    </div>
    <p class="sub" class:gone={compact}><Lin k="info" size={12} />Hai máy cần cùng mạng và cùng mở S.ynk (bản mẫu — chưa nối thật).</p>
  </section>
{/if}

<style>
  section{flex:none;display:flex;flex-direction:column}
  .lab{font-size:11px;color:var(--t3);margin-right:2px}
  .sub{display:flex;align-items:center;gap:6px;margin:6px 0 0;font-size:11px;color:var(--t3)}
  h4{display:flex;align-items:center;gap:7px;margin:16px 0 2px;font-size:11px;font-weight:600;color:var(--t2)} h4:first-child{margin-top:0}
  h4 :global(.lin){color:var(--t3)}
  .dim{opacity:.5}
  /* gọn 1 màn */
  .gone{display:none !important}
  .tq .gone{display:none !important}
  .cp{padding:12px 14px}
  .cp h4{margin:0}
  .cp .kr{padding-top:5px;margin-top:5px}
  .cp .kr.first{padding-top:0;margin-top:0}
  .cp .tx em{display:none}
  .cp .stage{padding:6px 0 0}
  .cp .pic{width:auto;height:254px}
  .cp .apps .lab{display:none}
  .pl{font-weight:400;color:var(--t3);font-size:11px}
  .cp .peers{gap:10px;padding:4px 0 0}
  .cp .pc{flex-direction:row;gap:6px;padding:6px 12px}
  .cp .pc :global(svg){width:15px;height:15px}   /* 09/12: không khoá ngầm (người dùng tưởng nút hỏng) — vẫn chỉnh được khi tắt */

  .apps{display:flex;flex-wrap:wrap;align-items:center;gap:6px}
  .ap{display:inline-flex;align-items:center;border-radius:999px;border:1px solid var(--line2);background:var(--s1)}
  .ap button{all:unset;cursor:pointer;display:inline-flex;align-items:center;gap:6px;padding:4px 11px 4px 6px;font-size:11px;color:var(--t2)}
  .ap:first-child button{padding-left:10px}
  .ap.on{background:var(--ok);border-color:transparent} .ap.on button{color:#000;font-weight:600}
  .ap .del{padding:4px 9px 4px 0 !important;font-size:13px;opacity:.6} .ap .del:hover{opacity:1}
  i{font-style:normal;display:inline-grid;place-items:center;width:18px;height:18px;border-radius:5px;background:#0c1220;color:var(--c);font:600 10px var(--font-ui, sans-serif);box-shadow:inset 0 0 0 1px color-mix(in srgb,var(--c) 45%,transparent)}
  .addw{position:relative}
  .add{all:unset;cursor:pointer;display:inline-flex;align-items:center;gap:5px;padding:4px 11px;border-radius:999px;border:1px dashed var(--line2);font-size:11px;color:var(--t2)}
  .add span{font-size:14px;line-height:1} .add:hover{color:var(--t1);border-color:var(--t3)}

  .pop{position:absolute;z-index:20;background:var(--s2);border:1px solid var(--line2);border-radius:10px;padding:5px;box-shadow:0 12px 32px rgba(0,0,0,.5);display:flex;flex-direction:column;min-width:190px}
  .pop button{all:unset;cursor:pointer;display:flex;align-items:center;gap:8px;padding:5px 9px;border-radius:6px;font-size:11px;color:var(--t2);white-space:nowrap}
  .pop button:hover{background:var(--s3);color:var(--t1)} .pop button.on{color:var(--ok);font-weight:600}
  .pop .g{font-size:10px;color:var(--t3);padding:6px 9px 2px}
  /* 09/12: menu Thêm app — tìm + nhóm + đang mở, bo 14 như menu S.ynk */
  .apps-pop{width:250px;border-radius:14px;padding:6px;gap:4px}
  .apps-pop .aq{all:unset;box-sizing:border-box;height:26px;padding:0 13px;border-radius:999px;background:var(--s1);border:1px solid var(--line2);font-size:11px;color:var(--t1)}
  .apps-pop .aq:focus{border-color:color-mix(in srgb,var(--ok) 45%,transparent)}
  .apps-pop .al{max-height:300px;overflow-y:auto;display:flex;flex-direction:column}
  .apps-pop .al button{border-radius:9px}
  .apps-pop .run{margin-left:auto;width:6px;height:6px;border-radius:50%;background:var(--ok);box-shadow:0 0 6px var(--ok)}
  .apps-pop .none{padding:10px 9px;font-size:10px;color:var(--t3)}
  .apps-pop .exe{border-top:1px solid var(--line);border-radius:0 0 9px 9px !important;padding-top:8px !important;color:var(--t2)}
  .apps-pop .exe span{width:20px;text-align:center;font-size:14px}
  .apps-pop{top:calc(100% + 4px);left:0}

  .stage{display:flex;justify-content:center;padding:4px 0 0}
  .pic{position:relative;width:min(560px,60%);aspect-ratio:1000/864;user-select:none}
  .pic img{width:100%;height:100%;object-fit:contain;display:block;pointer-events:none;filter:drop-shadow(0 22px 30px rgba(0,0,0,.55))}
  .lines{position:absolute;inset:0;width:100%;height:100%;overflow:visible;pointer-events:none}
  .lines line{stroke:rgba(255,255,255,.35);stroke-width:1}
  .dot{position:absolute;width:12px;height:12px;margin:-6px 0 0 -6px;border-radius:50%;border:2px solid #fff;background:rgba(0,0,0,.35);box-sizing:border-box;pointer-events:none}
  .dot.on{background:var(--ok);border-color:var(--ok)}
  .lb{all:unset;cursor:pointer;position:absolute;transform:translateY(-50%);display:flex;flex-direction:column;gap:1px;padding:7px 11px;border-radius:8px;background:var(--s2);border:1px solid var(--line2);min-width:110px;max-width:170px;box-sizing:border-box;transition:border-color .12s}
  .lb.l{transform:translate(-100%,-50%)}
  .lb b{font-size:13px;font-weight:600;color:var(--t1);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .lb span{font-size:10px;color:var(--t3)}
  .lb:hover{border-color:var(--t3)} .lb.on{border-color:var(--ok)}
  .lb.chg b{color:var(--ok)}
  .acts{max-height:300px;overflow:auto;transform:translateY(24px)} .acts.l{transform:translate(-100%,24px)}

  .kr{display:flex;align-items:center;justify-content:space-between;gap:12px;padding:9px 0 0;margin-top:9px;border-top:1px solid var(--line);font-size:11px;color:var(--t2)}
  .kr.first{border-top:0;margin-top:0;padding-top:0}
  .tx{display:flex;flex-direction:column;gap:2px;flex:1;min-width:0}
  .tx b{font-weight:400;color:var(--t2)} .tx em{font-style:normal;font-size:10px;color:var(--t3)}
  .sl{display:flex;align-items:center;gap:8px;flex:none} .sl input{width:170px;accent-color:var(--ok)}
  .sl small{font-size:10px;color:var(--t3)}
  .sl em{font:500 11px var(--mono);color:var(--t2);font-style:normal;min-width:40px;text-align:right}
  .v{font:500 11px var(--mono);color:var(--t1)}

  .bat{display:flex;align-items:center;gap:14px;padding:12px 14px;border-radius:10px;background:var(--s1);border:1px solid var(--line)}
  .bat div{display:flex;flex-direction:column} .bat b{font:500 15px var(--mono);color:var(--t1)} .bat span{font-size:11px;color:var(--t2)}
  .chs{display:grid;grid-template-columns:repeat(3,1fr);gap:8px;margin-top:8px}
  .ch{display:flex;align-items:center;gap:10px;padding:10px 12px;border-radius:10px;background:var(--s1);border:1px solid var(--line);position:relative}
  .ch.on{border-color:color-mix(in srgb,var(--ok) 55%,transparent)} .ch.empty{opacity:.6}
  .ch .n{width:24px;height:24px;border-radius:12px;display:grid;place-items:center;background:var(--s3);font:500 11px var(--mono);color:var(--t2);flex:none}
  .ch.on .n{background:var(--ok);color:#000}
  .ch div{display:flex;flex-direction:column;min-width:0} .ch b{font-size:11px;font-weight:600;color:var(--t1)} .ch span{font-size:10px;color:var(--t3)}
  .ch em{position:absolute;top:6px;right:9px;font-style:normal;font-size:10px;color:var(--ok)}

  .peers{display:flex;align-items:center;justify-content:center;gap:18px;padding:20px 0 6px}
  .pc{display:flex;flex-direction:column;align-items:center;gap:6px;padding:14px 22px;border-radius:12px;background:var(--s1);border:1px solid var(--line);color:var(--t2)}
  .pc.on{border-color:color-mix(in srgb,var(--ok) 55%,transparent);color:var(--ok)} .pc b{font-size:11px;font-weight:600;color:var(--t1)}
  .lk{font-size:18px;color:var(--t3)}
</style>
