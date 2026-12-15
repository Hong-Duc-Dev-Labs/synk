<script lang="ts">
  /* 1.0.10 — tab Premiere cho bản web (bản app: chuyenpr.rs, lõi PrDown). Web chỉ minh hoạ: chọn file → thẻ file mẫu. */
  type T = '2022' | '2026';
  type Rl = 'off' | 'auto' | 'dir';
  let file = $state<null | { name: string; dir: string; rel: string; from: T }>(null);
  let over = $state(false);
  let target = $state<T>('2022');
  let rl = $state<Rl>('auto');
  let done = $state(false);
  let running = $state(false);

  function demo(name = 'Vlog Ha Noi dem.prproj') {
    file = { name, dir: 'G:\\DỰ ÁN MHK\\Vlog Ha Noi', rel: 'Premiere Pro 2026 (26.0)', from: '2026' };
    target = '2022'; done = false;
  }
  function drop(e: DragEvent) {
    e.preventDefault(); over = false;
    const f = e.dataTransfer?.files?.[0];
    demo(f?.name.endsWith('.prproj') ? f.name : undefined);
  }
  function convert() {
    running = true; done = false;
    setTimeout(() => { running = false; done = true; }, 900);
  }
  const outName = $derived(file ? file.name.replace(/\.prproj$/i, `_Pr${target}.prproj`) : '');
</script>

<div class="body pr-body">
  {#if !file}
    <section class="pc">
      <div class="ph">
        <i class="prb">Pr</i>
        <div><b>Chuyển project Premiere</b><em>Mở file Pr 2026 / 2025 trên Pr 2022 và ngược lại · lõi PrDown</em></div>
      </div>
      <div class="drop" class:over role="region" aria-label="Thả file .prproj"
        ondragover={(e) => { e.preventDefault(); over = true; }} ondragleave={() => (over = false)} ondrop={drop}>
        <span class="up"><svg viewBox="0 0 24 24"><path d="M12 15V4M7.5 8.5 12 4l4.5 4.5M5 14v4.5A1.5 1.5 0 0 0 6.5 20h11a1.5 1.5 0 0 0 1.5-1.5V14"/></svg></span>
        <b>Kéo file .prproj vào đây</b>
        <small>hoặc</small>
        <button class="pri" onclick={() => demo()}>Chọn file…</button>
        <small>Thả vào bất kỳ đâu trong cửa sổ S.ynk cũng được · file gốc không bị sửa</small>
      </div>
      <div class="feat">
        <div><b>Pr 2026 / 2025 → Pr 2022</b><span>Hạ phiên bản + sửa các thẻ Pr 2022 không đọc được — đã thử bằng Premiere 22.2 thật.</span></div>
        <div><b>Pr 2022 → Pr 2026</b><span>Chép ra file mới, sửa đường dẫn media; Pr 2026 tự nâng cấp khi mở.</span></div>
        <div><b>Media không offline</b><span>Tự tìm media cùng tên cạnh .prproj hoặc trong thư mục bạn chọn.</span></div>
      </div>
    </section>
  {:else}
    <section class="pc">
      <div class="ph">
        <i class="prb">Pr</i>
        <div class="grow"><b class="ell">{file.name}</b><em class="mono">{file.dir}</em></div>
        <span class="pill ok"><i></i>{file.rel}</span>
        <button onclick={() => demo()}>Chọn file khác…</button>
        <button class="ghost" onclick={() => (file = null)}>Đóng</button>
      </div>
      <small>Lưu bằng {file.rel} · cấu trúc dự án đọc được đầy đủ</small>
    </section>
    <div class="row">
      <section class="pc grow">
        <h4>Chuyển sang</h4>
        <div class="seg">
          <button class:on={target === '2022'} onclick={() => (target = '2022')}>Pr 2022</button>
          <button class:on={target === '2026'} disabled={file.from === '2026'} onclick={() => (target = '2026')}>Pr 2026</button>
        </div>
        <small>Hạ số phiên bản, bỏ các thẻ Pr 2022 không hiểu, giữ nguyên timeline + hiệu ứng.</small>
        <hr />
        <h4>Đường dẫn media</h4>
        <div class="seg">
          <button class:on={rl === 'off'} onclick={() => (rl = 'off')}>Giữ nguyên</button>
          <button class:on={rl === 'auto'} onclick={() => (rl = 'auto')}>Tìm cạnh file</button>
          <button class:on={rl === 'dir'} onclick={() => (rl = 'dir')}>Tìm trong thư mục…</button>
        </div>
        <small>{rl === 'off' ? 'Không đổi đường dẫn nào — mở bằng máy có media ở đúng chỗ cũ.' : rl === 'auto' ? 'Media không còn ở chỗ cũ → tìm file cùng tên trong thư mục chứa .prproj.' : 'Chọn thư mục đang chứa media — S.ynk tìm theo tên file, kể cả thư mục con.'}</small>
        <div class="kv"><span>Media</span><b class="mono">42 file · 40 đúng chỗ · 2 tìm lại được</b></div>
      </section>
      <section class="pc save">
        <h4>Lưu file mới</h4>
        <div class="kv"><span>Thư mục</span><b>Cạnh file gốc</b></div>
        <div class="kv col"><span>Tên file</span><b class="mono">{outName}</b></div>
        <small>Không bao giờ ghi đè: trùng tên thì thêm _2, _3…</small>
        <span class="grow"></span>
        <button class="pri wide" disabled={running} onclick={convert}>{running ? 'Đang chuyển…' : `Chuyển sang Premiere Pro ${target}`}</button>
      </section>
    </div>
    {#if done}
      <section class="pc okc">
        <div class="ph"><span class="chk">✓</span><div class="grow"><b>Đã ghi file mới</b><em class="mono">{outName}</em></div><button>Mở thư mục</button></div>
        <small class="mono">Tự kiểm tra: mở lại được · 0 lỗi · bản web chỉ minh hoạ</small>
      </section>
    {/if}
  {/if}
</div>

<style>
  .pr-body{grid-template-columns:minmax(0,1fr) !important;align-content:start;gap:14px}
  .pc{display:flex;flex-direction:column;gap:14px;padding:16px;border-radius:18px;background:var(--s2);border:1px solid var(--line)}
  .ph{display:flex;align-items:center;gap:12px}
  .ph div{display:flex;flex-direction:column;min-width:0}
  .ph b{font-size:15px;font-weight:600;color:var(--t1)}
  .ph em{font-style:normal;font-size:10px;color:var(--t3)}
  .grow{flex:1;min-width:0}
  .ell{overflow:hidden;white-space:nowrap;text-overflow:ellipsis}
  .mono{font-family:var(--mono, ui-monospace, monospace)}
  .prb{width:38px;height:38px;flex:none;border-radius:10px;display:grid;place-items:center;font-style:normal;font-weight:700;font-size:15px;color:#c9a2ff;background:#2a1a4a;border:1px solid #6b46c1}
  .drop{display:flex;flex-direction:column;align-items:center;gap:10px;padding:34px 12px;border-radius:14px;background:var(--s1);border:1px solid var(--line2);text-align:center}
  .drop.over{border-color:var(--ok);background:color-mix(in srgb,var(--ok) 6%,var(--s1))}
  .drop b{font-size:13px;color:var(--t1)}
  .up{width:46px;height:46px;border-radius:12px;display:grid;place-items:center;background:var(--s3)}
  .up svg{width:22px;height:22px;stroke:var(--t2);fill:none;stroke-width:1.7;stroke-linecap:round;stroke-linejoin:round}
  small{font-size:11px;color:var(--t3);line-height:1.45}
  .feat{display:flex;gap:8px}
  .feat div{flex:1;min-width:0;display:flex;flex-direction:column;gap:3px;padding:12px;border-radius:12px;background:var(--s1);border:1px solid var(--line)}
  .feat b{font-size:11px;color:var(--t1)} .feat span{font-size:10px;line-height:14.5px;color:var(--t3)}
  @container win (max-width:760px){ .feat{flex-direction:column} .row{flex-direction:column} .save{width:auto !important} }
  .row{display:flex;gap:14px}
  .save{width:330px;flex:none}
  h4{margin:0;font-size:12px;font-weight:600;color:var(--t2)}
  hr{border:0;height:1px;background:var(--line);margin:0}
  button{all:unset;cursor:pointer;box-sizing:border-box;height:28px;padding:0 12px;border-radius:999px;font-size:12px;font-weight:600;color:var(--t1);background:var(--s3);display:inline-flex;align-items:center;justify-content:center;white-space:nowrap}
  button:hover{filter:brightness(1.15)}
  button.ghost{background:transparent;color:var(--t2)}
  button.pri{background:var(--ok);color:#111}
  button.wide{width:100%;height:36px}
  button:disabled{opacity:.4;cursor:default}
  .seg{display:inline-flex;align-self:flex-start;gap:2px;padding:3px;border-radius:999px;background:var(--s1)}
  .seg button{height:22px;padding:0 11px;font-size:11px;background:transparent;color:var(--t3)}
  .seg button.on{background:var(--s3);color:var(--t1)}
  .kv{display:flex;align-items:center;gap:8px;font-size:11px;color:var(--t2)} .kv b{font-weight:500;color:var(--t1)}
  .kv.col{flex-direction:column;align-items:flex-start;gap:2px}
  .okc{border-color:color-mix(in srgb,var(--ok) 35%,transparent)}
  .chk{width:38px;height:38px;flex:none;border-radius:10px;display:grid;place-items:center;color:var(--ok);background:color-mix(in srgb,var(--ok) 12%,transparent);font-weight:700}
</style>
