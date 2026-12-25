<script lang="ts">
  // 0.7.3 — Cài đặt chung + Giới thiệu. Phiên bản lấy thẳng từ app (tauri.conf.json qua getVersion) — không gõ tay.
  // "Có gì mới" = CHANGELOG.md ở gốc kho nhúng lúc build (một bản duy nhất, dùng chung với app Rust). Kiểm tra bản mới: chờ S.ynk lên GitHub Releases.
  import { onMount } from 'svelte';
  import { isTauri } from './state.svelte';
  import Logo from './Logo.svelte';
  import Lin from './Lin.svelte';
  import Gi from './Gi.svelte';
  import WaveSpeed from './WaveSpeed.svelte';
  import { F, fontDir, famCount, loadFonts, unloadFonts, setFontsOn, setFontDir, openFontDir } from './fonts.svelte';
  import { S as SS } from './state.svelte';
  import { B, MAX_SRC, busy as bkBusy, destOf, ago as bkAgo, fsz as bkSz, pct as bkPct, setBackupOn, addSource, removeSource, pickDest, openDest, runBackup, cancelBackup } from './backup.svelte';
  import changelog from '../../../CHANGELOG.md?raw';
  import { KV, setEnabled as hpOn } from './hienphim.svelte';

  let { onKeys, onHienPhim, onClose, onFonts }: { onKeys: () => void; onHienPhim: () => void; onClose: () => void; onFonts: () => void } = $props();
  // 09/12: nút ✕ đóng Cài đặt (thói quen UX) + phím Esc
  const onEsc = (e: KeyboardEvent) => { if (e.key === 'Escape' && !(e.target as HTMLElement)?.closest?.('input,textarea,select')) onClose(); };

  type SetOut = { autostart: boolean; save_dir: string; default_dir: boolean; prune: boolean; exe_dir: string; log_dir: string };
  let st = $state<SetOut>({ autostart: true, save_dir: 'C:\\Users\\…\\Pictures\\S.ynk', default_dir: true, prune: true, exe_dir: 'C:\\Users\\…\\AppData\\Local\\Programs\\S.ynk', log_dir: 'C:\\Users\\…\\AppData\\Local\\S.ynk' });
  let ver = $state(__APP_VERSION__);
  let trTo = $state(localStorage.getItem('synk.trTo') ?? 'vi');
  let busy = $state(false), toast = $state(''), toastT = 0;
  const say = (m: string) => { toast = m; clearTimeout(toastT); toastT = setTimeout(() => (toast = ''), 2600) as unknown as number; };
  async function call<T>(cmd: string, args?: unknown): Promise<T> {
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<T>(cmd, args as any);
  }
  onMount(async () => {
    if (!isTauri) return;
    st = await call<SetOut>('set_get');
    try { const { getVersion } = await import('@tauri-apps/api/app'); ver = await getVersion(); } catch { /* giữ số lúc build */ }
  });

  const built = new Date(__BUILD_TIME__);
  const builtTxt = `${built.getDate()}/${built.getMonth() + 1}/${built.getFullYear()} ${String(built.getHours()).padStart(2, '0')}:${String(built.getMinutes()).padStart(2, '0')}`;

  async function setAuto(on: boolean) {
    if (!isTauri) { st = { ...st, autostart: on }; return; }
    try { st = await call<SetOut>('set_autostart', { on }); say(on ? 'S.ynk sẽ tự chạy ẩn dưới khay khi mở máy' : 'Đã bỏ tự chạy cùng Windows'); }
    catch (e) { say('Lỗi: ' + e); }
  }
  async function setPrune(on: boolean) {
    st = isTauri ? await call<SetOut>('set_prune', { on }) : { ...st, prune: on };
    say(on ? 'Ảnh / video của S.ynk cũ hơn 30 ngày sẽ tự xoá' : 'Giữ ảnh / video mãi, không tự xoá');
  }
  async function pickDir() {
    if (!isTauri) { say('Bản thử: hộp chọn thư mục chỉ có trong app'); return; }
    busy = true;
    try { const before = st.save_dir; st = await call<SetOut>('set_pick_dir'); if (st.save_dir !== before) say('Ảnh / video mới sẽ lưu vào ' + st.save_dir); }
    catch (e) { say('' + e); } finally { busy = false; }
  }
  async function resetDir() {
    st = isTauri ? await call<SetOut>('set_reset_dir') : { ...st, default_dir: true };
    say('Về thư mục mặc định Pictures\\S.ynk');
  }
  const open = (which: 'save' | 'log' | 'exe') => { if (isTauri) call('set_open', { which }); };
  function setTr(l: string) { trTo = l; localStorage.setItem('synk.trTo', l); }

  /* ---------- Có gì mới: đọc CHANGELOG.md (## [x.y.z] — ngày / ### mục / - dòng, có thể xuống dòng thụt lề) ---------- */
  type Rel = { v: string; date: string; groups: { h: string; items: string[] }[] };
  const GROUP: Record<string, string> = { Added: 'Thêm', Changed: 'Thay đổi', Fixed: 'Sửa lỗi', Removed: 'Bỏ', Security: 'Bảo mật', Deprecated: 'Sắp bỏ' };
  function parse(md: string): Rel[] {
    const out: Rel[] = [];
    for (const line of md.replace(/^\uFEFF/, '').split(/\r?\n/)) {   // file có BOM ở đầu
      const v = line.match(/^## \[([^\]]+)\]\s*[—-]?\s*(.*)$/);
      if (v) { out.push({ v: v[1], date: v[2].trim(), groups: [] }); continue; }
      const r = out.at(-1); if (!r) continue;
      const h = line.match(/^### (.+)$/);
      if (h) { r.groups.push({ h: GROUP[h[1].trim()] ?? h[1].trim(), items: [] }); continue; }
      if (/^- /.test(line) && !r.groups.length) r.groups.push({ h: '', items: [] });   // bản chỉ có gạch đầu dòng, không có ### mục
      const g = r.groups.at(-1);
      if (!g) continue;
      if (/^- /.test(line)) g.items.push(line.slice(2).trim());
      else if (/^\s{2,}\S/.test(line) && g.items.length) g.items[g.items.length - 1] += ' ' + line.trim();
    }
    return out;
  }
  const rels = parse(changelog);
  let showAll = $state(false);

  /* ---------- 09/12 Kiểm tra bản mới (capnhat.rs: GitHub Releases của kho trong ui.json update_repo) ---------- */
  type Upd = { st: 'idle' | 'norepo' | 'checking' | 'latest' | 'newer' | 'err'; at?: string; ver?: string; notes?: string; e?: string };
  let upd = $state<Upd>({ st: 'idle' });
  let updAuto = $state(localStorage.getItem('synk.updAuto') !== '0');
  let updSim = $state<'norepo' | 'latest' | 'newer' | 'err'>('norepo');   // chỉ bản web: chọn kết quả giả lập
  function checkUpd() {
    if (upd.st === 'checking') return;
    if (updSim === 'norepo') { upd = { st: 'norepo' }; return; }
    upd = { st: 'checking' };
    setTimeout(() => {
      const at = new Date().toTimeString().slice(0, 5);
      upd = updSim === 'latest' ? { st: 'latest', at } : updSim === 'newer' ? { st: 'newer', at, ver: '1.0.0-alpha.2', notes: 'Tab Thiết bị · Cài đặt Hiện phím · bento kéo khe' }
        : { st: 'err', e: 'không kết nối được GitHub (curl: (6) Could not resolve host)' };
    }, 900);
  }
  const updHead = $derived(({
    idle: ['Chưa kiểm tra', 'Bấm Kiểm tra để hỏi GitHub Releases.'],
    norepo: ['Chưa có nơi phát hành', 'Khi S.ynk lên GitHub: thêm "update_repo": "chủ/tên-kho" vào ui.json rồi bấm Kiểm tra.'],
    checking: ['Đang kiểm tra…', 'Hỏi GitHub Releases'],
    latest: [`Đang là bản mới nhất · kiểm lúc ${upd.at}`, ''],
    newer: [`Có bản mới ${upd.ver} · kiểm lúc ${upd.at}`, upd.notes ?? ''],
    err: ['Không kiểm tra được', upd.e ?? ''],
  } as Record<string, string[]>)[upd.st]);

  /* ---------- 09/12 Hiện phím / chuột (inputviz.rs Config) ---------- */
  const hp = $derived(KV.cfg);

  /* ---------- Font đi theo ổ ---------- */
  let fq = $state(''), fAll = $state(false), dirEdit = $state(false), dirVal = $state('');
  const fFams = $derived(F.fams.filter(f => !fq || f.name.toLowerCase().includes(fq.toLowerCase())));
  const fShown = $derived(fAll || fq ? fFams : fFams.slice(0, 12));
  const fTime = $derived(F.at ? new Date(F.at).toLocaleTimeString('vi-VN', { hour: '2-digit', minute: '2-digit' }) : '');
  const srcPath = (s: string) => (SS.drive ? SS.drive.letter + ':\\' : '') + s;
  const bkDur =(ms: number) => ms < 60e3 ? `${Math.max(1, Math.round(ms / 1e3))} giây` : `${Math.round(ms / 60e3)} phút`;
  const bkHead = $derived<[string, string]>(
    B.status === 'scanning' ? ['Đang so file…', `${B.prog.seen.toLocaleString('vi-VN')} file đã xem`]
    : B.status === 'copying' ? [`Đang chép ${B.prog.done} / ${B.prog.total} file · ${bkPct()}%`, `${bkSz(B.prog.bytes)} / ${bkSz(B.prog.totalBytes)} · ${B.prog.cur}`]
    : B.status === 'error' ? ['Sao lưu lỗi', B.err]
    : B.status === 'cancelled' ? ['Đã dừng', 'Phần đã chép vẫn giữ ở nơi lưu — lần sau chép tiếp phần còn lại.']
    : B.last ? [`Lần cuối ${bkAgo(B.last.at)}`, `chép ${B.last.copied} file · ${bkSz(B.last.bytes)} · ${B.last.same.toLocaleString('vi-VN')} file không đổi${B.last.failed ? ` · ${B.last.failed} file lỗi` : ''} · ${bkDur(B.last.ms)}`]
    : ['Chưa sao lưu lần nào', B.sources.length ? 'Bấm Sao lưu ngay, hoặc trượt tháo khi đã bật tự sao lưu.' : 'Chọn thư mục ở trên trước.']);
  const fHead = $derived(({
    off: ['Đang tắt', 'Bật để dùng font trong ổ như đã cài.'],
    nodrive: ['Chưa cắm ổ USB', 'Cắm ổ có thư mục font — S.ynk nạp ngay.'],
    nodir: [`Chưa có thư mục ${fontDir()}`, 'Bấm Mở để tạo thư mục, rồi chép font .ttf / .otf vào.'],
    empty: [`${fontDir()} chưa có font`, 'Chép font .ttf / .otf / .ttc vào (thư mục con cũng được) rồi bấm Nạp lại.'],
    loading: ['Đang nạp font…', fontDir()],
    loaded: [`Đang dùng ${F.count} font · ${famCount()} họ`, `nạp lúc ${fTime} từ ${fontDir()}${F.skipped ? ` · bỏ qua ${F.skipped} file lỗi` : ''}`],
    unloaded: ['Đã gỡ font', 'Bấm Nạp lại để dùng tiếp.'],
    error: ['Không nạp được font', F.err],
  } as Record<string, string[]>)[F.status]);
  function saveDir() { dirEdit = false; if (dirVal.trim() && dirVal.trim() !== F.dir) setFontDir(dirVal.trim()); }
  const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  /** **đậm** và `mã` → HTML (đã escape trước) */
  const fmt = (s: string) => esc(s).replace(/\*\*(.+?)\*\*/g, '<b>$1</b>').replace(/`(.+?)`/g, '<code>$1</code>');
  const fmtDate = (d: string) => { const m = d.match(/(\d{4})-(\d{2})-(\d{2})/); return m ? `${+m[3]}/${+m[2]}/${m[1]}` : d; };
  /** bản đang chạy có trong CHANGELOG không (đóng gói thiếu mục → báo) */
  const inLog = $derived(rels.some(r => r.v === ver));
</script>

<svelte:window onkeydown={onEsc} />
<div class="pane cp2 set2">
  <div class="set-top"><b>Cài đặt</b><button class="set-x" onclick={onClose} title="Đóng Cài đặt (Esc)" aria-label="Đóng Cài đặt"><svg viewBox="0 0 16 16"><path d="M4 4l8 8M12 4l-8 8"/></svg></button></div>
  <section class="card cp-set">
    <h3><Lin k="gear" />Chung</h3>
    <div class="rows">
      <div class="r">
        <div><b><Lin k="power" />Tự chạy cùng Windows</b><span>Mở máy là S.ynk chạy ẩn dưới khay (không mở cửa sổ) — phím chụp và theo dõi ổ sẵn sàng ngay.</span></div>
        <button class="tg" class:on={st.autostart} onclick={() => setAuto(!st.autostart)} aria-label="Tự chạy cùng Windows"></button>
      </div>
      <div class="r">
        <div><b><Lin k="command" />Phím tắt chụp / quay / hút màu</b><span>PrtSc, Win + Shift + S, Win + Shift + R, Win + Shift + C — đổi tổ hợp ở tab Chụp.</span></div>
        <button class="btn sm" onclick={onKeys}>Mở</button>
      </div>
      <div class="r">
        <div><b><Lin k="translate" />Dịch chữ trong ảnh sang</b><span>Mặc định cho nút Dịch ở lớp phủ chụp (vẫn đổi được ở menu ▾ cạnh nút).</span></div>
        <div class="seg">
          {#each [['vi', 'Tiếng Việt'], ['en', 'English']] as [l, n]}
            <button class:on={trTo === l} onclick={() => setTr(l)}>{n}</button>
          {/each}
        </div>
      </div>
    </div>
  </section>

  <section class="card cp-set" id="set-keys">
    <h3><Lin k="keyboard" />Hiện phím / chuột <em class="tag">mới</em></h3>
    <div class="rows">
      <div class="r">
        <div><b><Lin k="power" />Bật lớp phủ</b><span>Hiện phím tắt và chuột khi quay màn hình hướng dẫn. Vị trí, kiểu phím, màu, chuột… chỉnh ở tab Hiện phím.</span></div>
        <div class="acts"><button class="btn sm" onclick={onHienPhim}>Mở tab</button>
          <button class="tg" class:on={hp.enabled} onclick={() => hpOn(!hp.enabled)} aria-label="Bật lớp phủ"></button></div>
      </div>
    </div>
  </section>

  <section class="card cp-set">
    <h3><Lin k="dots" />Màn chấm sáng</h3>
    <div class="rows"><div class="r wv-r"><WaveSpeed inline /></div></div>
  </section>

  <section class="card cp-set">
    <h3><Lin k="image" />Ảnh &amp; video</h3>
    <div class="rows">
      <div class="r">
        <div><b><Lin k="folder" />Thư mục lưu {#if st.default_dir}<em class="tag">mặc định</em>{/if}</b>
          <span class="path" title={st.save_dir}>{st.save_dir}</span>
          <span>Nên để ở ổ C — lưu vào ổ USB thì lúc đang quay S.ynk giữ ổ, không tháo được. Ảnh cũ vẫn ở thư mục cũ.</span></div>
        <div class="acts">
          <button class="btn ghost sm" onclick={() => open('save')}>Mở</button>
          <button class="btn sm" onclick={pickDir} disabled={busy}>{busy ? 'Đang chọn…' : 'Đổi…'}</button>
          {#if !st.default_dir}<button class="lnk" onclick={resetDir}>Về mặc định</button>{/if}
        </div>
      </div>
      <div class="r">
        <div><b><Lin k="trash" />Tự xoá sau 30 ngày</b><span>Chỉ xoá ảnh / video do S.ynk đặt tên (S.ynk_….png, .mp4), không đụng file khác trong thư mục.</span></div>
        <button class="tg" class:on={st.prune} onclick={() => setPrune(!st.prune)} aria-label="Tự xoá sau 30 ngày"></button>
      </div>
    </div>
  </section>

  <section class="card cp-set fonts" id="set-fonts">
    <h3><Lin k="font" />Font đi theo ổ</h3>
    <div class="rows">
      <div class="r">
        <div><b><Lin k="font" />Font đã cài trong Windows</b><span>Xem toàn bộ họ font trong máy: tìm theo tên, xem đủ kiểu, mở thư mục, chép đường dẫn file.</span></div>
        <div class="acts"><button class="btn sm" onclick={onFonts}>Quản lý font</button></div>
      </div>
      <div class="r">
        <div><b><Lin k="power" />Tự nạp font khi cắm ổ</b><span>Font trong thư mục dưới đây dùng được ngay như đã cài — không cài vào Windows: rút ổ hay khởi động lại máy là hết. Trước khi tháo, S.ynk tự gỡ.</span></div>
        <button class="tg" class:on={F.on} onclick={() => setFontsOn(!F.on)} aria-label="Tự nạp font khi cắm ổ"></button>
      </div>
      <div class="r">
        <div><b><Lin k="folder" />Thư mục font trên ổ</b>
          {#if dirEdit}
            <span class="fdir-ed">{SS.drive ? SS.drive.letter + ':\\' : ''}<input bind:value={dirVal} onkeydown={e => { if (e.key === 'Enter') saveDir(); if (e.key === 'Escape') dirEdit = false; }} onblur={saveDir} spellcheck="false" /></span>
          {:else}<span class="path" title={fontDir()}>{fontDir()}</span>{/if}
          <span>Tính theo ổ, không theo chữ cái — máy nhà G:, máy công ty E: đều tìm đúng.</span></div>
        <div class="acts">
          <button class="btn ghost sm" onclick={openFontDir} disabled={!SS.drive}>Mở</button>
          <button class="btn sm" onclick={() => { dirVal = F.dir; dirEdit = true; setTimeout(() => (document.querySelector('.fdir-ed input') as HTMLInputElement)?.select(), 0); }}>Đổi…</button>
        </div>
      </div>
      <div class="r fst" class:ok={F.status === 'loaded'} class:bad={F.status === 'error'}>
        <div><b>{#if F.status === 'loading'}<i class="spin"></i>{:else}<i class="dot"></i>{/if}{fHead[0]}</b><span>{fHead[1]}</span></div>
        <div class="acts">
          {#if F.status === 'loaded'}<button class="btn ghost sm" onclick={() => unloadFonts()}>Gỡ hết</button>{/if}
          {#if F.on && SS.drive}<button class="btn sm" onclick={loadFonts} disabled={F.status === 'loading'}>Nạp lại</button>{/if}
        </div>
      </div>
      {#if F.fams.length}
        <div class="flist2">
          <div class="fl-h">
            <input class="fl-q" placeholder="Tìm font…" bind:value={fq} spellcheck="false" />
            <span>{fq ? `${fFams.length} / ${famCount()} họ` : `${famCount()} họ`}</span>
          </div>
          <div class="fl-g">
            {#each fShown as f (f.name)}
              <div class="fam" title="{f.name} — {f.styles.length} kiểu">
                <span class="aa" style="font-family:'{f.name}',var(--ui)">Aa</span>
                <span class="fn">{f.name}</span><span class="fs">{f.styles.length} kiểu</span>
              </div>
            {/each}
          </div>
          {#if !fq && fFams.length > 12}<button class="lnk more" onclick={() => (fAll = !fAll)}>{fAll ? 'Thu gọn' : `Xem cả ${famCount()} họ`}</button>{/if}
        </div>
      {/if}
      <div class="note-box ftip">Mở Illustrator / Photoshop / Premiere <b>sau</b> khi cắm ổ — Adobe chỉ đọc danh sách font lúc khởi động. App đang mở thì tắt đi mở lại để thấy font mới.</div>
    </div>
  </section>

  <section class="card cp-set backup" id="set-backup">
    <h3><Lin k="backup" />Sao lưu nhanh</h3>
    <div class="rows">
      <div class="r">
        <div><b><Lin k="power" />Tự sao lưu khi trượt tháo</b><span>Trước khi tháo, S.ynk chép phần mới / đã sửa sang nơi lưu rồi mới tháo. Đang sao lưu có nút Bỏ qua (tháo luôn) và Huỷ tháo.</span></div>
        <button class="tg" class:on={B.on} onclick={() => setBackupOn(!B.on)} aria-label="Tự sao lưu khi trượt tháo"></button>
      </div>
      <div class="r bk-src">
        <div><b><Lin k="folder" />Thư mục trên ổ ({B.sources.length} / {MAX_SRC})</b>
          {#each B.sources as s, i (s)}
            <span class="bk-row"><span class="path" title={srcPath(s)}>{srcPath(s)}</span>
              <button class="dt-close bk-x" onclick={() => removeSource(i)} disabled={bkBusy()} title="Bỏ thư mục này (không xoá gì)" aria-label="Bỏ"><Gi k="x" size={11} /></button></span>
          {:else}<span>Chưa chọn thư mục nào — chọn tối đa {MAX_SRC} thư mục quan trọng (dự án, tài liệu…).</span>{/each}
          <span>Tính theo ổ, không theo chữ cái.</span></div>
        <div class="acts"><button class="btn sm" onclick={addSource} disabled={!SS.drive || B.sources.length >= MAX_SRC || bkBusy()}>Thêm…</button></div>
      </div>
      <div class="r">
        <div><b><Lin k="backup" />Nơi lưu</b><span class="path" title={destOf()}>{destOf()}</span>
          <span>Bản soi gương: cùng cây thư mục, chỉ chép file mới / đã sửa. <b class="nb">Không xoá gì</b> ở nơi lưu — file xoá trên ổ vẫn còn ở đây.</span></div>
        <div class="acts">
          <button class="btn ghost sm" onclick={openDest}>Mở</button>
          <button class="btn sm" onclick={pickDest} disabled={bkBusy()}>Đổi…</button>
        </div>
      </div>
      <div class="r fst" class:ok={B.status === 'done' || (B.status === 'idle' && !!B.last)} class:bad={B.status === 'error'}>
        <div><b>{#if bkBusy()}<i class="spin"></i>{:else}<i class="dot"></i>{/if}{bkHead[0]}</b><span>{bkHead[1]}</span></div>
        <div class="acts">
          {#if bkBusy()}<button class="btn ghost sm" onclick={cancelBackup}>Dừng</button>
          {:else}<button class="btn sm" onclick={runBackup} disabled={!SS.drive || !B.sources.length}>Sao lưu ngay</button>{/if}
        </div>
      </div>
    </div>
  </section>

  <section class="card cp-set about">
    <div class="ab-head">
      <Logo />
      <div class="ab-t"><b>S.ynk</b><span>Tháo ổ an toàn · theo dõi máy · chụp &amp; quay màn hình · dọn dẹp</span></div>
      <div class="ab-v"><b>Phiên bản {ver}</b><span>build {builtTxt}</span></div>
    </div>
    <div class="rows">
      <div class="r">
        <i class="udot" class:ok={upd.st === 'latest'} class:warn={upd.st === 'newer'} class:bad={upd.st === 'err'}></i>
        <div><b>{updHead[0]}</b>{#if updHead[1]}<span>{updHead[1]}</span>{/if}</div>
        <div class="acts">
          <select class="usim" bind:value={updSim} title="Chỉ có ở bản web: chọn kết quả giả lập">
            <option value="norepo">giả lập: chưa đặt kho</option><option value="latest">giả lập: mới nhất</option>
            <option value="newer">giả lập: có bản mới</option><option value="err">giả lập: lỗi mạng</option>
          </select>
          {#if upd.st === 'newer'}<button class="btn pri sm" onclick={() => say('App sẽ mở trang GitHub Releases của bản mới')}>Mở trang tải</button>{/if}
          <button class="btn sm" onclick={checkUpd} disabled={upd.st === 'checking'}>Kiểm tra</button>
        </div>
      </div>
      <div class="r">
        <div><b><Lin k="cloud" />Tự kiểm tra khi mở S.ynk</b><span>Mỗi lần mở cửa sổ chính, hỏi GitHub (1 yêu cầu, không gửi thông tin máy).</span></div>
        <button class="tg" class:on={updAuto} onclick={() => { updAuto = !updAuto; localStorage.setItem('synk.updAuto', updAuto ? '1' : '0'); }} aria-label="Tự kiểm tra"></button>
      </div>
      <div class="r">
        <div><b><Lin k="folder" />Thư mục cài đặt</b><span class="path" title={st.exe_dir}>{st.exe_dir}</span></div>
        <button class="btn sm" onclick={() => open('exe')}>Mở</button>
      </div>
      <div class="r">
        <div><b><Lin k="log" />Nhật ký (log)</b><span>phim-tat.log · chup.log · dich.log — gửi kèm khi báo lỗi.</span></div>
        <button class="btn sm" onclick={() => open('log')}>Mở</button>
      </div>
    </div>
  </section>

  <section class="card cp-set news">
    <h3><Lin k="sparkle" />Có gì mới {#if !inLog}<em class="tag warn" title="CHANGELOG.md chưa có mục cho bản đang chạy">thiếu mục {ver}</em>{/if}</h3>
    {#each showAll ? rels : rels.slice(0, 2) as r (r.v)}
      <div class="rel" class:cur={r.v === ver}>
        <div class="rh"><b>{r.v}</b>{#if r.v === ver}<em class="tag">đang dùng</em>{/if}<span>{fmtDate(r.date)}</span></div>
        {#each r.groups as g}
          <div class="rg">{#if g.h}<small>{g.h}</small>{/if}
            <ul>{#each g.items as it}<li>{@html fmt(it)}</li>{/each}</ul>
          </div>
        {/each}
      </div>
    {/each}
    {#if rels.length > 2}<button class="lnk more" onclick={() => (showAll = !showAll)}>{showAll ? 'Thu gọn' : `Xem cả ${rels.length} phiên bản`}</button>{/if}
  </section>
  {#if toast}<div class="pill ok toast"><i></i>{toast}</div>{/if}
</div>

<style>
  .set-top{position:sticky;top:0;z-index:6;display:flex;align-items:center;justify-content:space-between;padding:6px 6px 6px 14px;border-radius:999px;background:color-mix(in srgb,var(--s2) 90%,transparent);backdrop-filter:blur(12px)}
  .set-top b{font-size:13px;font-weight:600;color:var(--t1)}
  .set-x{all:unset;cursor:pointer;width:28px;height:28px;border-radius:50%;display:grid;place-items:center;color:var(--t2);background:var(--s3);transition:background .12s,color .12s}
  .set-x:hover{background:#e5484d;color:#fff}
  .set-x svg{width:13px;height:13px;fill:none;stroke:currentColor;stroke-width:1.8;stroke-linecap:round}
  .udot{width:8px;height:8px;border-radius:4px;flex:none;background:var(--t3)}
  .udot.ok{background:var(--ok)} .udot.warn{background:var(--warn)} .udot.bad{background:var(--bad)}
  .usim{background:var(--s1);color:var(--t3);border:1px dashed var(--line2);border-radius:8px;font-size:10.5px;padding:3px 6px}
</style>
