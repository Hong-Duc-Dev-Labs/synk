<script lang="ts">
  // 0.9 Kiểm tra media trước khi về — bảng chi tiết (mở từ dải cảnh báo trên card ổ hoặc hộp thoại lúc trượt tháo).
  import { S } from './state.svelte';
  import { M, outFiles, outBytes, outProjects, pickedFiles, fsz, fileName, folderOf, scanMedia, collectMedia, mainProjects, onlyMissing } from './media.svelte';
  import Gi from './Gi.svelte';
  let { onDone }: { onDone?: () => void } = $props();

  const L = $derived(S.drive?.letter ?? '?');
  const free = $derived(S.drive?.free ?? 0);
  const picked = $derived(pickedFiles());
  const pickedBytes = $derived(picked.reduce((a, f) => a + f.size, 0));
  const tooBig = $derived(free > 0 && pickedBytes > free * 0.95);
  const time = (t: number) => new Date(t).toLocaleTimeString('vi-VN', { hour: '2-digit', minute: '2-digit' });
  const ago = (t: number) => { const h = (Date.now() - t) / 3600e3; return h < 1 ? 'vừa sửa' : h < 24 ? `sửa ${Math.round(h)} giờ trước` : `sửa ${Math.round(h / 24)} ngày trước`; };
  const close = () => (M.open = false);
  async function go() { if (await collectMedia()) onDone?.(); }
  function key(e: KeyboardEvent) { if (M.open && e.key === 'Escape' && M.status !== 'collecting') { e.stopPropagation(); close(); } }
</script>

<svelte:window onkeydown={key} />

{#if M.open}
<div class="mc-back" onclick={e => { if (e.target === e.currentTarget && M.status !== 'collecting') close(); }} role="none">
  <div class="mc" role="dialog" aria-modal="true" aria-labelledby="mc-t">
    <div class="mc-h">
      <span class="mc-pr">Pr</span>
      <div class="mc-ht"><b id="mc-t">Kiểm tra media trước khi về</b>
        <span>Dự án Premiere sửa trong 14 ngày trên {L}: {#if M.at}· đã xem {M.scanned} dự án lúc {time(M.at)}{/if}</span></div>
      <button class="btn ghost sm" onclick={scanMedia} disabled={M.status === 'scanning' || M.status === 'collecting'}>{M.status === 'scanning' ? 'Đang quét…' : 'Quét lại'}</button>
      <button class="dt-close" onclick={close} disabled={M.status === 'collecting'} title="Đóng" aria-label="Đóng"><Gi k="x" size={13} /></button>
    </div>

    {#if M.status === 'scanning' && !M.projects.length}
      <div class="mc-empty"><i class="spin"></i>Đang đọc các dự án Premiere trên ổ…</div>
    {:else if !outFiles().length && !M.justCollected}
      <div class="mc-empty ok"><i class="dot"></i>Không dự án Premiere sửa gần đây nào dùng file nằm ngoài ổ trên máy này — về máy kia mở là đủ.</div>
      {#if onlyMissing().length}<div class="mc-more mc-om" title={onlyMissing().map(p => p.path).join('\n')}>{onlyMissing().length} dự án chỉ thiếu file không có trên máy này
        (thường là dự án làm ở máy kia) — S.ynk không gom được.</div>{/if}
    {:else}
      <div class="mc-sum">
        {#if outFiles().length}
          <div><b>{outFiles().length} file ngoài ổ</b><span>{fsz(outBytes())} · {outProjects().length} dự án</span></div>
        {:else}
          <div><b class="okc">Đã gom đủ</b><span>{M.justCollected} file đã chép vào ổ</span></div>
        {/if}
        <div><b>{fsz(free)}</b><span>trống trên {L}:</span></div>
      </div>

      <div class="mc-list">
        {#each mainProjects() as p (p.path)}
          {@const out = p.files.filter(f => f.state === 'out').length}
          {@const miss = p.files.filter(f => f.state === 'missing')}
          <section class="mc-p">
            <div class="mc-ph"><b title={p.path}>{p.name}</b><span>{ago(p.modified)} · {out ? `${out} / ${p.total} file ngoài ổ` : `${p.total} file`}</span></div>
            <div class="mc-pp" title={p.path}>{folderOf(p.path)}</div>
            {#each [...p.files.filter(f => f.state !== 'missing'), ...miss.slice(0, 3)] as f (f.path)}
              <label class="mc-f" class:dim={f.state !== 'out'} title={f.state === 'missing' ? 'File gốc không còn trên máy này — S.ynk không gom được, Premiere sẽ báo thiếu' : f.path}>
                {#if f.state === 'out'}<input type="checkbox" bind:checked={f.pick} disabled={M.status === 'collecting'} />{:else}<span class="mc-cb"></span>{/if}
                <span class="mc-fn">{fileName(f.path)}</span>
                <span class="mc-fd">{folderOf(f.path)}</span>
                <span class="mc-fs">{f.state === 'missing' ? '—' : fsz(f.size)}</span>
                <span class="mc-st {f.state}">{f.state === 'out' ? 'ngoài ổ' : f.state === 'missing' ? 'mất file' : 'đã gom'}</span>
              </label>
            {/each}
            {#if miss.length > 3}<div class="mc-more">+ {miss.length - 3} file mất khác (không có trên máy này)</div>{/if}
          </section>
        {/each}
        {#if onlyMissing().length}
          <div class="mc-more mc-om" title={onlyMissing().map(p => p.path).join('\n')}>{onlyMissing().length} dự án khác chỉ thiếu file không có trên máy này
            (thường là dự án làm ở máy kia) — S.ynk không gom được, bỏ qua.</div>
        {/if}
      </div>

      {#if M.justCollected}
        <div class="note-box mc-tip"><b>Ở máy kia:</b> mở dự án → Premiere báo <i>Media Offline</i> → bấm <b>Locate</b> → chọn 1 file trong thư mục
          <code>_media-ngoai</code> cạnh dự án → các file còn lại Premiere tự nhận.</div>
      {/if}

      {#if M.status === 'collecting'}
        <div class="mc-prog">
          <div class="mc-bar"><i style="width:{M.prog.totalBytes ? (M.prog.bytes / M.prog.totalBytes) * 100 : 0}%"></i></div>
          <span>Đang chép {Math.min(M.prog.done + 1, M.prog.total)} / {M.prog.total} · {M.prog.cur} · {fsz(M.prog.bytes)} / {fsz(M.prog.totalBytes)}</span>
        </div>
      {:else if outFiles().length}
        <div class="mc-foot">
          <span>Chép vào thư mục <code>_media-ngoai</code> cạnh mỗi dự án · bản gốc giữ nguyên{#if tooBig} · <b class="badc">không đủ chỗ trống</b>{/if}</span>
          <button class="btn pri" onclick={go} disabled={!picked.length || tooBig}>Gom {picked.length} file vào {L}: · {fsz(pickedBytes)}</button>
        </div>
      {/if}
    {/if}
  </div>
</div>
{/if}
