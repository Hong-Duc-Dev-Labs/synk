<script lang="ts">
  // 09/12 (v3) — tab "Hiện phím" theo phong cách Keyviz, cải tiến:
  //  · Trái: thẻ lớn xem trước (nền lưới chấm) + 3 thẻ minh hoạ kiểu bento Keyviz (Kiểu phím · Riêng tư · Chuột) — bấm để đổi nhanh.
  //  · Phải: bảng cài đặt Keyviz — thanh icon dọc (Màn hình · Phím · Chuột · Chung), mỗi hàng = tên to + mô tả bên trái,
  //    điều khiển bên phải; lưới vị trí ô vuông có mũi tên, thanh trượt có số to + đơn vị, menu hiệu ứng bo góc.
  //  · Cải tiến so với Keyviz: mọi thay đổi hiện ngay trên khung xem trước (phát lại tổ hợp mẫu khi đổi hiệu ứng), tiếng Việt,
  //    lề ngang / dọc riêng, kiểu phím Trắng như ảnh Keyviz.
  import { onMount } from 'svelte';
  import { KV, DEFAULT, change, reset, setEnabled, type Config } from './hienphim.svelte';
  import KeyViz from './KeyViz.svelte';
  import Lin from './Lin.svelte';
  onMount(() => { KV.preview = true; return () => { KV.preview = false; KV.groups = []; KV.clicks = []; }; });
  const c = $derived(KV.cfg);
  let stageW = $state(800);
  const scale = $derived(Math.max(0.45, Math.min(1, stageW / 1100)));
  const num = (k: keyof typeof DEFAULT) => (e: Event) => change(x => ((x as any)[k] = +(e.target as HTMLInputElement).value));
  const col = (k: 'key_color' | 'modifier_color' | 'text_color' | 'border_color') => (e: Event) => {
    const a = c[k].slice(7) || 'ff'; change(x => (x[k] = (e.target as HTMLInputElement).value + a));
  };
  /** tổ hợp mẫu: đổi `replay` → id mới → khối phím hiện lại (chạy lại hiệu ứng xuất hiện) */
  let replay = $state(0);
  const far = performance.now() + 1e9;
  const sample = $derived([
    { keys: [['Ctrl', true], ['C', false]], count: 1, last: far, held: true, id: -1 - replay * 10 },
    { keys: [['Ctrl', true], ['Shift', true], ['S', false]], count: 2, last: far, held: true, id: -2 - replay * 10 },
    { keys: [['Alt', true], ['Drag', false]], count: 1, last: far, held: true, id: -3 - replay * 10 },
  ].slice(-c.max_history) as typeof KV.groups);
  const last = $derived(KV.groups.at(-1));
  /** lưới vị trí 3 × 2 (S.ynk neo trên / dưới) */
  const ANCH = [['top_left', 'M17 17L7 7M7 15V7h8'], ['top_center', 'M12 19V5M6 11l6-6 6 6'], ['top_right', 'M7 17L17 7M9 7h8v8'],
    ['bottom_left', 'M17 7L7 17M7 9v8h8'], ['bottom_center', 'M12 5v14M6 13l6 6 6-6'], ['bottom_right', 'M7 7l10 10M17 9v8H9']] as const;
  const ANAME: Record<string, string> = { top_left: 'trên trái', top_center: 'trên giữa', top_right: 'trên phải', bottom_left: 'dưới trái', bottom_center: 'dưới giữa', bottom_right: 'dưới phải' };
  const STYLE: Record<Config['key_style'], string> = { keycap: 'Keycap', paper: 'Trắng', flat: 'Phẳng', minimal: 'Gọn' };
  const MOUSE: Record<string, string> = { outline: 'Viền', wheel: 'Bánh xe', split: 'Chia đôi', shield: 'Khiên' };
  const ANIM: [Config['anim'], string, string][] = [['none', 'None', 'hiện ngay'], ['fade', 'Fade', 'mờ dần vào'], ['wham', 'Wham', 'đập vào, nảy nhẹ'], ['grow', 'Grow', 'phóng to từ nhỏ'], ['slide', 'Slide', 'trượt lên']];
  const COLS = [['key_color', 'Nền phím'], ['modifier_color', 'Ctrl / Alt'], ['text_color', 'Chữ'], ['border_color', 'Viền']] as const;
  const TABS = [['screen', 'Màn hình'], ['keys', 'Phím'], ['mouse', 'Chuột'], ['gen', 'Chung']] as const;
  let tab = $state<(typeof TABS)[number][0]>('screen');
  let stage = $state<HTMLDivElement>();
  let animOpen = $state(false);
  const setAnim = (a: Config['anim']) => { change(x => (x.anim = a)); animOpen = false; replay++; };
  const pct = (v: number, a: number, b: number) => `--p:${((v - a) / (b - a)) * 100}%`;
  const cycleStyle = () => { const k = Object.keys(STYLE) as Config['key_style'][]; change(x => (x.key_style = k[(k.indexOf(x.key_style) + 1) % k.length])); };
</script>

<svelte:window onpointerdown={e => animOpen && !(e.target as HTMLElement).closest('.am-wrap') && (animOpen = false)} />

<div class="body kp-body">
  <div class="kp-l">
    <div class="card hero kp-hero">
      <div class="hero-top">
        <div class="drive-ic"><Lin k="keyboard" size={20} /></div>
        <div class="drive-info">
          <div class="drive-name"><span class="dn">Hiện phím / chuột</span></div>
          <div class="drive-meta">{STYLE[c.key_style]} · {c.key_size} px · {ANAME[c.anchor]} · {c.filter === 'all' ? 'mọi phím' : 'chỉ phím tắt'} · hiệu ứng {ANIM.find(a => a[0] === c.anim)?.[1]}</div>
        </div>
        <!-- 1.0.9: công tắc bật / tắt rõ ràng — bật = hiện trong khung xem trước + ở góc màn hình -->
        <button class="kp-go" class:on={c.enabled} onclick={() => setEnabled(!c.enabled)} role="switch" aria-checked={c.enabled}
          title={c.enabled ? 'Bấm để tắt hiện phím' : 'Bấm để bật: hiện phím ở khung xem trước và góc màn hình'}>
          <span class="kg-t"><b>{c.enabled ? 'Đang bật' : 'Đang tắt'}</b><em>{c.enabled ? 'hiện ở góc ' + ANAME[c.anchor] : 'không hiện phím'}</em></span>
          <span class="tg kg-sw" class:on={c.enabled}></span>
        </button>
      </div>

      <div class="kp-stage kv-pad" class:off={!c.enabled} bind:this={stage} bind:clientWidth={stageW} tabindex="0" role="application" aria-label="Khung xem trước — bấm vào rồi gõ phím tắt"
        onmousedown={() => stage?.focus()}>
        <KeyViz stage {scale} {sample} />
        <span class="lcd-label kp-lbl">XEM TRƯỚC · cỡ {Math.round(scale * 100)} %{KV.groups.length ? '' : ' · tổ hợp mẫu'}</span>
        <span class="kp-tip">Bấm vào khung rồi gõ Ctrl+C, Ctrl+Shift+S, giữ Alt kéo chuột… — hiện y như lúc quay</span>
        {#if !c.enabled}<button class="kp-off" onclick={e => { e.stopPropagation(); setEnabled(true); }}><b>Hiện phím đang tắt</b><span>Bấm để bật — phím bấm hiện ở đây và ở góc {ANAME[c.anchor]} màn hình</span></button>{/if}
        <button class="kp-replay" onclick={e => { e.stopPropagation(); KV.groups = []; replay++; }} title="Phát lại hiệu ứng xuất hiện"><svg viewBox="0 0 24 24"><path d="M4 12a8 8 0 1 0 2.3-5.7M4 4v5h5" /></svg></button>
      </div>

      <div class="hero-foot kp-foot">
        <div class="stat sstat"><div class="k">Vừa bấm</div><div class="v kp-last">{last ? last.keys.map(k => k[0]).join(' + ') : '—'}</div></div>
        <div class="stat sstat"><div class="k">Lặp</div><div class="v">{last ? '×' + last.count : '—'}</div></div>
        <div class="stat sstat"><div class="k">Hiện trong</div><div class="v">{(c.linger_ms / 1000).toFixed(c.linger_ms % 1000 ? 1 : 0)}<small>s</small></div></div>
        <div class="stat sstat"><div class="k">Chuột</div><div class="v">{c.show_mouse ? MOUSE[c.mouse_variant] : 'Ẩn'}</div></div>
      </div>
    </div>

    <!-- thẻ minh hoạ kiểu bento Keyviz: bấm để đổi nhanh -->
    <div class="feat">
      <button class="card ft" onclick={cycleStyle} title="Bấm để đổi kiểu phím">
        <div class="ft-art caps {c.key_style}">
          <span class="cap wide"><small>^</small>Ctrl</span><span class="cap">K</span>
        </div>
        <b>Kiểu phím · {STYLE[c.key_style]}</b><span>Keycap, Trắng, Phẳng hay Gọn — bấm để đổi, khung xem trước đổi theo.</span>
      </button>
      <button class="card ft" class:on={c.filter === 'shortcuts'} onclick={() => change(x => (x.filter = x.filter === 'all' ? 'shortcuts' : 'all'))} title="Bấm để đổi lọc phím">
        <div class="ft-art dots">
          <svg class="shield" viewBox="0 0 24 24"><path d="M12 3l7 3v5.5c0 4.5-3 8-7 9.5-4-1.5-7-5-7-9.5V6z" />{#if c.filter === 'shortcuts'}<path d="M8.5 12l2.5 2.5 4.5-5" />{:else}<path d="M9 12h6" />{/if}</svg>
        </div>
        <b>Riêng tư · {c.filter === 'shortcuts' ? 'chỉ phím tắt' : 'mọi phím'}</b><span>Xử lý ngay trong máy, không ghi, không gửi đi.{c.filter === 'shortcuts' ? ' Chữ thường, mật khẩu không hiện.' : ' Gõ chữ cũng hiện — cẩn thận mật khẩu.'}</span>
      </button>
      <button class="card ft" class:on={c.show_mouse} onclick={() => change(x => (x.show_mouse = !x.show_mouse))} title="Bấm để bật / tắt hiện chuột">
        <div class="ft-art msart">
          <span class="bars"><i></i><i></i><i></i></span>
          <svg class="cur" viewBox="0 0 24 24"><path d="M5 3l14 8-6 1.6L10 19z" /></svg>
          {#if c.show_mouse}<span class="mbadge"><svg viewBox="0 0 24 24"><rect x="7" y="3.5" width="10" height="17" rx="5" /><path d="M12 3.5v5" /></svg><i></i></span>{/if}
        </div>
        <b>Chuột · {c.show_mouse ? 'đang hiện' : 'ẩn'}</b><span>Click, cuộn bánh xe hiện cạnh con trỏ, có vòng sáng khi bấm.</span>
      </button>
    </div>
  </div>

  <!-- ===== bảng cài đặt kiểu Keyviz ===== -->
  <div class="card kset">
    <nav class="rail">
      {#each TABS as [k, n]}
        <button class:on={tab === k} onclick={() => (tab = k)} title={n} aria-label={n}>
          {#if k === 'screen'}<svg viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="12.5" rx="2.5" /><path d="M9 20.5h6M12 16.5v4" /></svg>
          {:else if k === 'keys'}<Lin k="keyboard" size={18} />
          {:else if k === 'mouse'}<Lin k="mouse" size={18} />
          {:else}<Lin k="gear" size={18} />{/if}
          <span>{n}</span>
        </button>
      {/each}
    </nav>

    <div class="rows">
      {#if tab === 'screen'}
        <div class="row">
          <div class="rt"><b>Vị trí</b><span>Chỗ hiện dải phím trên màn hình — tổ hợp mới nhất nằm sát mép. Đang: {ANAME[c.anchor]}.</span></div>
          <div class="agrid">{#each ANCH as [v, d]}<button class:on={c.anchor === v} onclick={() => change(x => (x.anchor = v))} title={ANAME[v]}><svg viewBox="0 0 24 24"><path {d} /></svg></button>{/each}</div>
        </div>
        <div class="row">
          <div class="rt"><b>Lề</b><span>Khoảng cách từ dải phím tới mép màn hình.</span></div>
          <div class="rc col">
            <label class="rs"><em>ngang</em><input type="range" min="0" max="400" step="4" value={c.margin_x} oninput={num('margin_x')} style={pct(c.margin_x, 0, 400)} /><b>{c.margin_x}<small>px</small></b></label>
            <label class="rs"><em>dọc</em><input type="range" min="0" max="400" step="4" value={c.margin_y} oninput={num('margin_y')} style={pct(c.margin_y, 0, 400)} /><b>{c.margin_y}<small>px</small></b></label>
          </div>
        </div>
        <div class="row">
          <div class="rt"><b>Thời gian hiện</b><span>Phím đứng lại bao lâu rồi mới mờ đi.</span></div>
          <label class="rs"><input type="range" min="500" max="6000" step="250" value={c.linger_ms} oninput={num('linger_ms')} style={pct(c.linger_ms, 500, 6000)} /><b>{(c.linger_ms / 1000).toFixed(c.linger_ms % 1000 ? (c.linger_ms % 500 ? 2 : 1) : 0).replace('.', ',')}<small>s</small></b></label>
        </div>
        <div class="row">
          <div class="rt"><b>Hiệu ứng</b><span>Cách tổ hợp phím xuất hiện.</span></div>
          <div class="am-wrap">
            <button class="am-btn" class:on={animOpen} onclick={() => (animOpen = !animOpen)}>{ANIM.find(a => a[0] === c.anim)?.[1]}<svg viewBox="0 0 24 24"><path d="M7 10l5 5 5-5" /></svg></button>
            {#if animOpen}
              <div class="am-menu" role="menu">
                {#each ANIM as [v, n, d]}
                  <button class:on={c.anim === v} role="menuitemradio" aria-checked={c.anim === v} onclick={() => setAnim(v)}><b>{n}</b><span>{d}</span></button>
                {/each}
              </div>
            {/if}
          </div>
        </div>
        <div class="row" class:dim={c.anim === 'none'}>
          <div class="rt"><b>Tốc độ hiệu ứng</b><span>Số càng lớn, hiệu ứng càng chậm.</span></div>
          <label class="rs"><input type="range" min="80" max="800" step="20" value={c.anim_ms} oninput={num('anim_ms')} onchange={() => replay++} style={pct(c.anim_ms, 80, 800)} /><b>{c.anim_ms}<small>ms</small></b></label>
        </div>

      {:else if tab === 'keys'}
        <div class="row">
          <div class="rt"><b>Lọc phím</b><span>Phím tắt = chỉ tổ hợp có Ctrl / Alt / Win, Enter, F1…; Mọi phím = cả chữ thường.</span></div>
          <div class="seg">{#each [['shortcuts', 'Phím tắt'], ['all', 'Mọi phím']] as [v, n]}<button class:on={c.filter === v} onclick={() => change(x => (x.filter = v as Config['filter']))}>{n}</button>{/each}</div>
        </div>
        <div class="row">
          <div class="rt"><b>Kiểu phím</b><span>Hình dáng từng phím.</span></div>
          <div class="seg">{#each Object.entries(STYLE) as [v, n]}<button class:on={c.key_style === v} onclick={() => change(x => (x.key_style = v as Config['key_style']))}>{n}</button>{/each}</div>
        </div>
        <div class="row">
          <div class="rt"><b>Cỡ chữ</b><span>Cỡ chữ trên phím khi quay (100 %).</span></div>
          <label class="rs"><input type="range" min="14" max="48" step="1" value={c.key_size} oninput={num('key_size')} style={pct(c.key_size, 14, 48)} /><b>{c.key_size}<small>px</small></b></label>
        </div>
        <div class="row" class:dim={c.key_style === 'paper'}>
          <div class="rt"><b>Màu</b><span>{c.key_style === 'paper' ? 'Kiểu Trắng dùng màu cố định.' : 'Nền phím, phím Ctrl / Alt, chữ, viền.'}</span></div>
          <div class="cols">{#each COLS as [k, n]}<label title={n}><input type="color" value={c[k].slice(0, 7)} oninput={col(k)} /><span>{n}</span></label>{/each}</div>
        </div>
        <div class="row">
          <div class="rt"><b>Xếp chồng</b><span>Số tổ hợp hiện cùng lúc.</span></div>
          <label class="rs"><input type="range" min="1" max="5" step="1" value={c.max_history} oninput={num('max_history')} style={pct(c.max_history, 1, 5)} /><b>{c.max_history}<small>tổ hợp</small></b></label>
        </div>
        <div class="row">
          <div class="rt"><b>Đếm lặp</b><span>"Ctrl + Z ×3" thay cho 3 dòng giống nhau.</span></div>
          <button class="tg" class:on={c.show_press_count} onclick={() => change(x => (x.show_press_count = !x.show_press_count))} aria-label="Đếm lặp"></button>
        </div>

      {:else if tab === 'mouse'}
        <div class="row">
          <div class="rt"><b>Hiện chuột</b><span>Hình chuột nhỏ cạnh con trỏ, sáng nút đang bấm.</span></div>
          <button class="tg" class:on={c.show_mouse} onclick={() => change(x => (x.show_mouse = !x.show_mouse))} aria-label="Hiện chuột"></button>
        </div>
        <div class="row" class:dim={!c.show_mouse}>
          <div class="rt"><b>Hình chuột</b><span>Viền, Bánh xe, Chia đôi hay Khiên.</span></div>
          <div class="seg">{#each Object.entries(MOUSE) as [v, n]}<button class:on={c.mouse_variant === v} onclick={() => change(x => (x.mouse_variant = v as Config['mouse_variant']))}>{n}</button>{/each}</div>
        </div>
        <div class="row" class:dim={!c.show_mouse}>
          <div class="rt"><b>Cỡ chuột</b><span>To nhỏ của hình chuột.</span></div>
          <label class="rs"><input type="range" min="32" max="128" step="4" value={c.mouse_size} oninput={num('mouse_size')} style={pct(c.mouse_size, 32, 128)} /><b>{c.mouse_size}<small>px</small></b></label>
        </div>
        <div class="row" class:dim={!c.show_mouse}>
          <div class="rt"><b>Cách con trỏ</b><span>Đặt hình chuột lệch khỏi con trỏ bao xa. <button class="lk" class:on={c.mouse_offset_linked} onclick={() => change(x => (x.mouse_offset_linked = !x.mouse_offset_linked))}>{c.mouse_offset_linked ? 'ngang = dọc' : 'ngang ≠ dọc'}</button></span></div>
          <div class="rc col">
            <label class="rs"><em>{c.mouse_offset_linked ? '' : 'ngang'}</em><input type="range" min="0" max="160" step="2" value={c.mouse_offset_x} oninput={num('mouse_offset_x')} style={pct(c.mouse_offset_x, 0, 160)} /><b>{c.mouse_offset_x}<small>px</small></b></label>
            {#if !c.mouse_offset_linked}<label class="rs"><em>dọc</em><input type="range" min="0" max="160" step="2" value={c.mouse_offset_y} oninput={num('mouse_offset_y')} style={pct(c.mouse_offset_y, 0, 160)} /><b>{c.mouse_offset_y}<small>px</small></b></label>{/if}
          </div>
        </div>
        <div class="row">
          <div class="rt"><b>Vòng sáng khi click</b><span>Vòng tròn loang ra chỗ vừa bấm.</span></div>
          <button class="tg" class:on={c.show_clicks} onclick={() => change(x => (x.show_clicks = !x.show_clicks))} aria-label="Vòng sáng"></button>
        </div>
        <div class="row">
          <div class="rt"><b>Click / kéo / cuộn vào dải phím</b><span>Hiện "Click", "Drag", "Scroll" như một phím.</span></div>
          <button class="tg" class:on={c.mouse_events_in_keys} onclick={() => change(x => (x.mouse_events_in_keys = !x.mouse_events_in_keys))} aria-label="Chuột vào dải phím"></button>
        </div>
        <div class="row" class:dim={!c.mouse_events_in_keys}>
          <div class="rt"><b>Ngưỡng thành "Drag"</b><span>Kéo xa hơn ngần này mới tính là kéo.</span></div>
          <label class="rs"><input type="range" min="5" max="200" step="5" value={c.drag_threshold} oninput={num('drag_threshold')} style={pct(c.drag_threshold, 5, 200)} /><b>{c.drag_threshold}<small>px</small></b></label>
        </div>

      {:else}
        <div class="row">
          <div class="rt"><b>Lớp phủ</b><span>Bật trước khi bấm quay. Lớp phủ bấm xuyên, không cản chuột.</span></div>
          <button class="tg" class:on={c.enabled} onclick={() => setEnabled(!c.enabled)} aria-label="Bật lớp phủ"></button>
        </div>
        <div class="row">
          <div class="rt"><b>Về mặc định</b><span>Đưa mọi tuỳ chỉnh về ban đầu (giữ bật / tắt).</span></div>
          <button class="btn ghost" onclick={() => { reset(); replay++; }}>Khôi phục</button>
        </div>
        <div class="about">
          <div class="ab-key">K</div>
          <div><b>Hiện phím S.ynk</b><span>Phím chỉ xử lý trong máy, không ghi ra file, không gửi đi. Bản web không bắt được phím Win và vài tổ hợp như Ctrl+W — bản thật bắt toàn máy.</span></div>
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  /* bảng cài đặt cần rộng hơn cột cảm biến 330 px của Trang chủ */
  .kp-body{align-items:start;grid-template-columns:minmax(0,1fr) clamp(360px,40%,470px) !important}
  @container win (max-width:900px){ .kp-body{grid-template-columns:1fr !important} }
  .kp-l{display:flex;flex-direction:column;gap:14px;min-width:0}
  .kp-stage{position:relative;margin:10px 16px 0;border-radius:12px;border:1px solid var(--line);aspect-ratio:16/9;overflow:hidden;outline:none;cursor:crosshair;
    background:radial-gradient(circle,rgba(255,255,255,.13) 1px,transparent 1.4px) 0 0/16px 16px,#0b0b0c}
  .kp-stage:focus-visible,.kp-stage:focus{border-color:color-mix(in srgb,var(--ok) 55%,transparent)}
  .kp-lbl{position:absolute;left:14px;top:9px}
  .kp-tip{position:absolute;right:12px;top:9px;font-size:10px;color:rgba(255,255,255,.4);pointer-events:none;max-width:55%;text-align:right}
  .kp-replay{all:unset;position:absolute;left:10px;bottom:10px;z-index:2;width:28px;height:28px;border-radius:8px;display:grid;place-items:center;cursor:pointer;background:rgba(255,255,255,.06);border:1px solid rgba(255,255,255,.1);color:rgba(255,255,255,.6)}
  .kp-replay:hover{background:rgba(255,255,255,.12);color:#fff}
  .kp-replay svg{width:14px;height:14px;fill:none;stroke:currentColor;stroke-width:1.9;stroke-linecap:round;stroke-linejoin:round}
  .kp-foot .v{white-space:nowrap;overflow:hidden;text-overflow:ellipsis;padding-right:8px}
  .kp-last{font-size:14px}
  .kp-go{all:unset;box-sizing:border-box;height:40px;border-radius:999px;display:flex;align-items:center;gap:12px;padding:0 6px 0 16px;cursor:pointer;
    background:var(--s3);border:1px solid var(--line2);color:var(--t1);white-space:nowrap;flex:none}
  .kp-go:hover{border-color:var(--t3)}
  .kp-go .kg-t{display:flex;flex-direction:column;line-height:1.2;text-align:right}
  .kp-go .kg-t b{font-size:12px;font-weight:600;color:var(--t2)}
  .kp-go .kg-t em{font-style:normal;font-size:10px;color:var(--t3)}
  .kp-go.on{background:color-mix(in srgb,var(--ok) 14%,var(--s2));border-color:color-mix(in srgb,var(--ok) 55%,transparent)}
  .kp-go.on .kg-t b{color:var(--ok)}
  .kp-go .kg-sw{pointer-events:none;width:44px;height:26px}
  .kp-go .kg-sw::after{width:18px;height:18px;top:3px;left:4px}
  .kp-go .kg-sw.on::after{left:21px}
  .kp-stage.off > :global(*:not(.kp-off):not(.kp-lbl)){opacity:.18;filter:grayscale(1)}
  .kp-off{all:unset;position:absolute;inset:0;margin:auto;width:max-content;height:max-content;display:flex;flex-direction:column;align-items:center;gap:4px;
    padding:14px 22px;border-radius:14px;background:rgba(20,20,22,.88);border:1px solid var(--line2);cursor:pointer;z-index:3}
  .kp-off:hover{border-color:color-mix(in srgb,var(--ok) 55%,transparent)}
  .kp-off b{font-size:13px;font-weight:600;color:var(--t1)}
  .kp-off span{font-size:11px;color:var(--t3)}

  /* ---- thẻ minh hoạ (bento Keyviz) ---- */
  .feat{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:14px}
  @container win (max-width:900px){ .feat{grid-template-columns:1fr} }
  .ft{all:unset;box-sizing:border-box;cursor:pointer;display:flex;flex-direction:column;gap:4px;padding:12px 14px 14px;border-radius:var(--r-card,18px);background:var(--s2);border:1px solid var(--line);transition:border-color .15s,transform .15s}
  .ft:hover{border-color:var(--line2);transform:translateY(-1px)}
  .ft b{font-size:13px;font-weight:600;color:var(--t1);margin-top:8px}
  .ft > span{font-size:11px;color:var(--t3);line-height:1.45}
  .ft-art{height:96px;border-radius:12px;display:flex;align-items:center;justify-content:center;position:relative;overflow:hidden;background:#0b0b0c}
  .ft-art.dots,.ft-art.msart{background:radial-gradient(circle,rgba(255,255,255,.1) 1px,transparent 1.4px) 0 0/12px 12px,radial-gradient(60% 70% at 50% 50%,#16181a,#0b0b0c)}
  /* phím minh hoạ — theo kiểu đang chọn */
  .caps{gap:8px;padding:0 10px}
  .cap{position:relative;min-width:52px;height:52px;padding:0 12px;box-sizing:border-box;display:flex;align-items:flex-end;justify-content:center;padding-bottom:8px;border-radius:12px;font:600 18px var(--ui);transition:all .25s}
  .cap.wide{min-width:84px;justify-content:flex-end;font-size:14px}
  .cap small{position:absolute;right:12px;top:6px;font-size:12px;opacity:.7}
  .caps.paper .cap{background:#fafafa;color:#111;box-shadow:0 5px 0 #000,0 0 0 4px #e9e9e9}
  .caps.keycap .cap{background:#1c1c1e;color:#fff;border:1px solid rgba(255,255,255,.2);box-shadow:0 4px 0 #000}
  .caps.keycap .cap.wide{background:#2b2440}
  .caps.flat .cap{background:#1c1c1e;color:#fff;border:1px solid rgba(255,255,255,.2)}
  .caps.minimal .cap{background:rgba(0,0,0,.72);color:#fff;border:1px solid transparent;height:40px;padding-bottom:9px}
  .shield{width:58px;height:58px;fill:none;stroke:var(--ok);stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round;filter:drop-shadow(0 0 14px color-mix(in srgb,var(--ok) 45%,transparent));transition:stroke .2s}
  .ft:not(.on) .shield{stroke:var(--warn);filter:drop-shadow(0 0 14px color-mix(in srgb,var(--warn) 35%,transparent))}
  .bars{display:flex;flex-direction:column;gap:6px;width:62%} .bars i{height:14px;border-radius:7px;background:rgba(255,255,255,.08)} .bars i:first-child{background:rgba(255,255,255,.16)}
  .cur{position:absolute;left:44%;top:22%;width:26px;height:26px;fill:#111;stroke:#fff;stroke-width:1.6;stroke-linejoin:round}
  .mbadge{position:absolute;left:calc(44% + 22px);top:calc(22% + 24px);width:28px;height:28px;border-radius:8px;background:#1d1e20;display:grid;place-items:center}
  .mbadge svg{width:18px;height:18px;fill:none;stroke:#fff;stroke-width:1.7}
  .mbadge i{position:absolute;left:5px;top:5px;width:6px;height:6px;border-radius:50%;border:1.5px solid var(--ok)}
  .ft.on .ft-art{box-shadow:0 0 0 1px color-mix(in srgb,var(--ok) 25%,transparent) inset}

  /* ---- bảng cài đặt Keyviz ---- */
  .kset{display:flex;gap:0;padding:8px;min-width:0;position:sticky;top:0}
  .rail{display:flex;flex-direction:column;gap:6px;padding:4px 8px 4px 0;border-right:1px solid var(--line);margin-right:4px}
  .rail button{all:unset;cursor:pointer;width:52px;padding:8px 0 6px;border-radius:12px;display:flex;flex-direction:column;align-items:center;gap:4px;color:var(--t3);transition:background .15s,color .15s}
  .rail button svg{width:18px;height:18px;fill:none;stroke:currentColor;stroke-width:1.7;stroke-linecap:round;stroke-linejoin:round}
  .rail button span{font-size:10px}
  .rail button:hover{color:var(--t1);background:var(--s3)}
  .rail button.on{color:var(--t1);background:var(--s3);box-shadow:inset 0 0 0 1px var(--line2)}
  .rows{flex:1;min-width:0;padding:0 12px}
  .row{display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:10px 16px;padding:14px 0;border-top:1px solid var(--line);transition:opacity .2s}
  .row:first-child{border-top:0}
  .row.dim{opacity:.45}
  .rt{min-width:0;flex:1 1 150px}
  .rt b{display:block;font-size:13px;font-weight:600;color:var(--t1)}
  .rt span{display:block;font-size:11px;color:var(--t3);line-height:1.45;margin-top:2px}
  .rc.col{display:flex;flex-direction:column;gap:6px}
  /* thanh trượt kiểu Keyviz: rãnh mảnh, phần đã kéo sáng, núm trắng; số to + đơn vị */
  .rs{display:flex;align-items:center;gap:10px;flex:none}
  .rs em{font-style:normal;font-size:10px;color:var(--t3);width:30px;text-align:right}
  .rs em:empty{display:none}
  .rs b{font:500 17px var(--mono);color:var(--t1);min-width:62px;letter-spacing:-.3px}
  .rs b small{font:400 10px var(--ui);color:var(--t3);margin-left:2px}
  .rs input{appearance:none;-webkit-appearance:none;width:130px;height:4px;border-radius:999px;margin:0;cursor:pointer;
    background:linear-gradient(90deg,var(--t1) 0 var(--p,50%),var(--line2) var(--p,50%) 100%)}
  .rs input::-webkit-slider-thumb{-webkit-appearance:none;width:16px;height:16px;border-radius:50%;background:#fff;box-shadow:0 1px 4px rgba(0,0,0,.5);transition:transform .12s}
  .rs input:hover::-webkit-slider-thumb{transform:scale(1.15)}
  /* lưới vị trí */
  .agrid{display:grid;grid-template-columns:repeat(3,40px);grid-auto-rows:40px;border-radius:12px;overflow:hidden;border:1px solid var(--line2);flex:none}
  .agrid button{all:unset;cursor:pointer;display:grid;place-items:center;color:var(--t2);border-right:1px solid var(--line2);border-bottom:1px solid var(--line2);transition:background .12s,color .12s}
  .agrid button:nth-child(3n){border-right:0} .agrid button:nth-child(n+4){border-bottom:0}
  .agrid button:hover{background:var(--s3);color:var(--t1)}
  .agrid button.on{background:#fff;color:#111}
  .agrid svg{width:18px;height:18px;fill:none;stroke:currentColor;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}
  /* menu hiệu ứng */
  .am-wrap{position:relative;flex:none}
  .am-btn{all:unset;box-sizing:border-box;cursor:pointer;display:inline-flex;align-items:center;gap:6px;height:30px;padding:0 8px 0 14px;border-radius:999px;background:var(--s3);border:1px solid var(--line2);color:var(--t1);font-size:11px;font-weight:600}
  .am-btn:hover,.am-btn.on{border-color:color-mix(in srgb,var(--ok) 45%,transparent)}
  .am-btn svg{width:14px;height:14px;fill:none;stroke:var(--t3);stroke-width:1.8;transition:transform .15s} .am-btn.on svg{transform:rotate(180deg)}
  .am-menu{position:absolute;right:0;top:36px;z-index:30;min-width:200px;padding:6px;border-radius:14px;background:var(--s2);border:1px solid var(--line2);box-shadow:0 18px 50px rgba(0,0,0,.55);display:flex;flex-direction:column;gap:2px;animation:am-in .12s ease-out}
  @keyframes am-in{from{opacity:0;transform:translateY(-4px)}}
  .am-menu button{all:unset;cursor:pointer;display:flex;align-items:baseline;gap:8px;padding:8px 10px;border-radius:9px;color:var(--t2)}
  .am-menu button b{font-size:12px;font-weight:600;color:var(--t1);width:46px} .am-menu button span{font-size:10px;color:var(--t3)}
  .am-menu button:hover{background:var(--s3)}
  .am-menu button.on{background:color-mix(in srgb,var(--ok) 14%,transparent)} .am-menu button.on b{color:var(--ok)}
  .cols{display:flex;gap:10px;flex-wrap:wrap;justify-content:flex-end;flex:none}
  .cols label{display:flex;flex-direction:column;align-items:center;gap:3px;font-size:10px;color:var(--t3);cursor:pointer}
  .cols input{width:30px;height:30px;padding:0;border:1px solid var(--line2);border-radius:50%;background:none;cursor:pointer;overflow:hidden}
  .cols input::-webkit-color-swatch-wrapper{padding:0} .cols input::-webkit-color-swatch{border:0;border-radius:50%}
  .lk{all:unset;cursor:pointer;display:inline-block;margin-left:4px;padding:0 7px;border-radius:999px;border:1px solid var(--line2);font-size:10px;color:var(--t2)}
  .lk.on{border-color:color-mix(in srgb,var(--ok) 50%,transparent);color:var(--ok)}
  .about{display:flex;gap:14px;align-items:center;margin-top:6px;padding:14px;border-radius:14px;border:1px solid var(--line)}
  .about b{display:block;font-size:13px} .about span{display:block;font-size:11px;color:var(--t3);line-height:1.5;margin-top:3px}
  .ab-key{width:48px;height:48px;flex:none;border-radius:12px;background:#fafafa;color:#111;display:grid;place-items:center;font:600 22px var(--ui);box-shadow:0 4px 0 #000,0 0 0 3px #e9e9e9}
</style>
