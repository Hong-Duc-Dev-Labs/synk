<script lang="ts">
  // 1.0.25 — màn "Quản lý font": font đã cài trong Windows (chỉ xem). Mở từ ô tiện ích ở Trang chủ
  // hoặc Cài đặt › Font đã cài trong Windows. Rust 1:1: synk/src/fontmay.rs.
  import { FM, scan, fsz } from './fontmay.svelte';
  import Lin from './Lin.svelte';

  let { onClose }: { onClose: () => void } = $props();
  let q = $state('');
  let open = $state<string | null>(null);
  let all = $state(false);
  let toast = $state(''), toastT = 0;
  const say = (m: string) => { toast = m; clearTimeout(toastT); toastT = setTimeout(() => (toast = ''), 2600) as unknown as number; };
  const onEsc = (e: KeyboardEvent) => { if (e.key === 'Escape' && !(e.target as HTMLElement)?.closest?.('input')) onClose(); };

  const hits = $derived(FM.fams.filter(f => {
    const k = q.trim().toLowerCase();
    return !k || f.name.toLowerCase().includes(k) || f.files.some(x => x.name.toLowerCase().includes(k));
  }));
  const shown = $derived(all || q.trim() ? hits : hits.slice(0, 150));
  const nSys = $derived(FM.fams.filter(f => f.sys).length);
  const nUser = $derived(FM.fams.filter(f => f.user).length);
  const scanN = FM.status === 'scanning';

  async function chép(path: string, name: string) {
    try {
      await navigator.clipboard.writeText(path);
      say(`Đã chép ${name}`);
    } catch { say('Không chép được — trình duyệt chặn clipboard'); }
  }
  function moThuMuc() {
    // bản chạy thật: Explorer mở đúng file (fontmay::reveal / open_dir). Trình duyệt: chỉ báo đường dẫn.
    say('Bản chạy thật mở Explorer — ở đây là giao diện mẫu');
  }
</script>

<svelte:window onkeydown={onEsc} />

<div class="pane fm2">
  <div class="set-top">
    <div class="fm-h">
      <Lin k="font" />
      <b>Quản lý font</b>
      <span class="fm-hs">font đã cài trong Windows</span>
    </div>
    <div class="fm-ha">
      <button class="btn ghost sm" onclick={() => scan(true)} disabled={scanN}>
        <svg class="ri" viewBox="0 0 24 24"><path d="M20 11a8 8 0 1 0-2.3 5.7"/><path d="M20 4v7h-7"/></svg>
        {scanN ? 'Đang quét…' : 'Quét lại'}
      </button>
      <button class="set-x" onclick={onClose} title="Đóng (Esc)" aria-label="Đóng"><svg viewBox="0 0 16 16"><path d="M4 4l8 8M12 4l-8 8"/></svg></button>
    </div>
  </div>

  <div class="fm-stats">
    <div class="fm-st"><b>{FM.fams.length}</b><span>họ font</span></div>
    <div class="fm-st"><b>{FM.faces}</b><span>mặt chữ</span></div>
    <div class="fm-st"><b>{FM.files}</b><span>file</span></div>
    <div class="fm-st"><b>{fsz(FM.bytes)}</b><span>dung lượng</span></div>
  </div>

  <div class="fm-src">
    <span class="fm-tag">máy · {nSys} họ</span>
    <span class="fm-tag me">chỉ tôi · {nUser} họ</span>
    <span class="fm-sp"></span>
    <button class="btn ghost sm" onclick={moThuMuc} title="C:\Windows\Fonts">
      <svg class="ri" viewBox="0 0 24 24"><path d="M3 6.5h6l2 2h10V20H3z"/></svg>
      Mở thư mục Fonts
    </button>
  </div>

  <section class="card fm-list">
    <div class="fl-h">
      <label class="fm-q">
        <svg viewBox="0 0 24 24"><circle cx="11" cy="11" r="6.5"/><path d="M16 16l4 4"/></svg>
        <input bind:value={q} placeholder="Tìm font theo tên họ hoặc tên file…" spellcheck="false" />
        {#if q}<button class="fm-qx" onclick={() => (q = '')} title="Xoá ô tìm" aria-label="Xoá"><svg viewBox="0 0 16 16"><path d="M4 4l8 8M12 4l-8 8"/></svg></button>{/if}
      </label>
      <span>{q.trim() ? `${hits.length} / ${FM.fams.length} họ` : `${FM.fams.length} họ`}</span>
    </div>

    {#if scanN && !FM.fams.length}
      <div class="fm-empty"><i class="spin"></i>Đang quét font đã cài trong Windows…</div>
    {:else if !hits.length}
      <div class="fm-empty">Không có họ font nào khớp “{q.trim()}”</div>
    {:else}
      <div class="fm-rows">
        {#each shown as f (f.name)}
          <div class="fm-row" class:open={open === f.name}>
            <div class="fm-line">
            <button class="fm-main" onclick={() => (open = open === f.name ? null : f.name)} aria-expanded={open === f.name}>
              <span class="fm-aa" style="font-family:'{f.name}',var(--ui)">Aa</span>
              <span class="fm-txt">
                <b>{f.name}</b>
                <em>{f.styles.length} kiểu · {f.files.length} file · {f.files.map(x => x.name).join(' · ')}</em>
              </span>
              <span class="fm-tag" class:me={!f.sys}>{f.sys && f.user ? 'máy + tôi' : f.sys ? 'máy' : 'chỉ tôi'}</span>
              <span class="fm-sz">{fsz(f.files.reduce((a, x) => a + x.bytes, 0))}</span>
            </button>
            <span class="fm-acts">
              {#if f.files[0]}
                <button onclick={() => moThuMuc()} title="Mở thư mục chứa file" aria-label="Mở thư mục"><svg viewBox="0 0 24 24"><path d="M3 6.5h6l2 2h10V20H3z"/></svg></button>
                <button onclick={() => chép(f.files[0].path, f.files[0].name)} title="Chép đường dẫn file" aria-label="Chép đường dẫn"><svg viewBox="0 0 24 24"><path d="M8 8h12v12H8z"/><path d="M4 16V4h12"/></svg></button>
              {/if}
              <button class:up={open === f.name} onclick={() => (open = open === f.name ? null : f.name)} title={open === f.name ? 'Thu gọn' : 'Xem kiểu + file'} aria-label="Mở rộng"><svg viewBox="0 0 24 24"><path d="M7 10l5 5 5-5"/></svg></button>
            </span>
            </div>
          {#if open === f.name}
            <div class="fm-det">
              <div class="fm-styles">{#each f.styles as s (s)}<span>{s}</span>{/each}</div>
              {#each f.files as ff (ff.path)}
                <div class="fm-file">
                  <code title={ff.path}>{ff.path}</code>
                  <span class="fm-tag" class:me={!ff.sys}>{ff.sys ? 'máy' : 'chỉ tôi'}</span>
                  <span class="fm-sz">{fsz(ff.bytes)}</span>
                  <button onclick={() => moThuMuc()} title="Mở thư mục" aria-label="Mở thư mục"><svg viewBox="0 0 24 24"><path d="M3 6.5h6l2 2h10V20H3z"/></svg></button>
                  <button onclick={() => chép(ff.path, ff.name)} title="Chép đường dẫn" aria-label="Chép đường dẫn"><svg viewBox="0 0 24 24"><path d="M8 8h12v12H8z"/><path d="M4 16V4h12"/></svg></button>
                </div>
              {/each}
            </div>
          {/if}
          </div>
        {/each}
      </div>
      {#if hits.length > shown.length}<button class="lnk more" onclick={() => (all = true)}>Hiện tất cả {hits.length} họ</button>{/if}
      {#if all && hits.length > 150}<button class="lnk more" onclick={() => (all = false)}>Thu gọn</button>{/if}
    {/if}
  </section>

  <div class="note-box">Danh sách đọc từ sổ đăng ký Windows — font của máy (<code>C:\Windows\Fonts</code>) và font cài riêng cho bạn (<code>%LOCALAPPDATA%\Microsoft\Windows\Fonts</code>). Font trên ổ USB nạp tạm không nằm ở đây: xem Cài đặt › <b>Font đi theo ổ</b>.</div>
  {#if toast}<div class="pill ok toast"><i></i>{toast}</div>{/if}
</div>

<style>
  .fm2{gap:10px}
  .set-top{position:sticky;top:0;z-index:6;display:flex;align-items:center;justify-content:space-between;padding:6px 6px 6px 14px;border-radius:999px;background:color-mix(in srgb,var(--s2) 90%,transparent);backdrop-filter:blur(12px)}
  .fm-h{display:flex;align-items:center;gap:8px;min-width:0}
  .fm-h b{font-size:13px;font-weight:600;color:var(--t1)}
  .fm-hs{font-size:10px;color:var(--t3);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .fm-ha{display:flex;align-items:center;gap:8px}
  .ri{width:12px;height:12px;fill:none;stroke:currentColor;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}
  .set-x{all:unset;cursor:pointer;width:28px;height:28px;border-radius:50%;display:grid;place-items:center;color:var(--t2);background:var(--s3);transition:background .12s,color .12s}
  .set-x:hover{background:#e5484d;color:#fff}
  .set-x svg{width:13px;height:13px;fill:none;stroke:currentColor;stroke-width:1.8;stroke-linecap:round}
  .btn.ghost.sm{display:inline-flex;align-items:center;gap:6px;padding:3px 10px;font-size:11px}
  .fm-stats{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:6px}
  .fm-st{display:flex;flex-direction:column;gap:1px;padding:8px 10px;border-radius:10px;background:var(--s1)}
  .fm-st b{font-size:15px;font-weight:600;color:var(--t1);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .fm-st span{font-size:9.5px;color:var(--t3)}
  .fm-src{display:flex;align-items:center;gap:8px}
  .fm-sp{flex:1}
  .fm-tag{flex:none;padding:1px 6px;border-radius:999px;background:color-mix(in srgb,var(--t2) 14%,transparent);color:var(--t2);font-size:9.5px;white-space:nowrap}
  .fm-tag.me{background:color-mix(in srgb,#64d5f0 16%,transparent);color:#64d5f0}
  .fm-list{padding:10px;border-radius:18px;display:flex;flex-direction:column;gap:8px}
  .fl-h{display:flex;align-items:center;gap:10px}
  .fl-h>span{font-size:10px;color:var(--t3);white-space:nowrap}
  .fm-q{flex:1;min-width:0;display:flex;align-items:center;gap:7px;height:26px;padding:0 8px 0 10px;border-radius:999px;background:var(--s1);border:1px solid var(--line);cursor:text}
  .fm-q:focus-within{border-color:color-mix(in srgb,var(--ok) 50%,var(--line))}
  .fm-q svg{width:13px;height:13px;flex:none;fill:none;stroke:var(--t3);stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}
  .fm-q input{all:unset;flex:1;min-width:0;font-size:11px;color:var(--t1)}
  .fm-q input::placeholder{color:var(--t3)}
  .fm-qx{all:unset;cursor:pointer;width:16px;height:16px;border-radius:8px;display:grid;place-items:center}
  .fm-qx:hover{background:var(--s3)}
  .fm-qx svg{width:9px;height:9px;stroke:var(--t2)}
  .fm-rows{display:flex;flex-direction:column;gap:6px}
  .fm-row{display:flex;flex-direction:column;gap:4px;padding:6px 10px;border-radius:8px;background:var(--s1);transition:background .12s}
  .fm-row:hover,.fm-row.open{background:var(--s2)}
  .fm-line{display:flex;align-items:center;gap:6px}
  .fm-main{all:unset;cursor:pointer;flex:1;min-width:0;display:flex;align-items:center;gap:10px}
  .fm-aa{width:36px;flex:none;text-align:center;font-size:20px;line-height:1.1;color:var(--t1)}
  .fm-txt{flex:1;min-width:0;display:flex;flex-direction:column;gap:1px}
  .fm-txt b{font-size:12px;font-weight:600;color:var(--t1);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .fm-txt em{font-style:normal;font-size:10px;color:var(--t3);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .fm-sz{flex:none;width:52px;text-align:right;font-size:10px;color:var(--t3)}
  .fm-acts{display:flex;align-items:center;gap:2px;flex:none}
  .fm-acts button,.fm-file button{all:unset;cursor:pointer;width:24px;height:24px;border-radius:6px;display:grid;place-items:center}
  .fm-acts button:hover,.fm-file button:hover{background:var(--s3)}
  .fm-acts svg,.fm-file svg{width:14px;height:14px;fill:none;stroke:var(--t3);stroke-width:1.7;stroke-linecap:round;stroke-linejoin:round}
  .fm-acts button:last-child svg{width:12px;height:12px;transition:transform .15s}
  .fm-acts button:last-child.up svg{transform:rotate(180deg)}
  .fm-det{display:flex;flex-direction:column;gap:4px;padding:0 0 2px 46px}
  .fm-styles{display:flex;flex-wrap:wrap;gap:4px}
  .fm-styles span{padding:1px 6px;border-radius:999px;background:color-mix(in srgb,var(--t2) 12%,transparent);color:var(--t2);font-size:9.5px}
  .fm-file{display:flex;align-items:center;gap:8px}
  .fm-file code{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font:9.5px var(--mono);color:var(--t2)}
  .fm-empty{display:flex;align-items:center;gap:8px;padding:16px;font-size:11px;color:var(--t3)}
  .fm-list .lnk.more{align-self:flex-start}
  .note-box{padding:10px;border-radius:8px;background:var(--s1);font-size:10px;line-height:1.5;color:var(--t3)}
  .note-box code{font:9.5px var(--mono);color:var(--t2)}
</style>
