<script lang="ts">
  // Lúc đang quay: ?w=recbar = thanh nổi (đồng hồ · Dừng · Huỷ, kéo để dời), ?w=recframe = viền nét đứt quanh vùng quay.
  // Rust đặt cả 2 cửa sổ WDA_EXCLUDEFROMCAPTURE → không lọt vào video.
  import { onMount } from 'svelte';
  import { isTauri } from './state.svelte';
  import Vu from './Vu.svelte';
  import { levels } from './vu';

  let { frame = false }: { frame?: boolean } = $props();
  let since = $state(Date.now()), now = $state(Date.now()), busy = $state(false);
  let lv = $state({ sys: 0, mic: 0 }), ro = $state({ audio: true, mic: false });
  async function call<T>(cmd: string, args?: unknown): Promise<T> {
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<T>(cmd, args as any);
  }
  onMount(() => {
    if (frame) return;
    if (isTauri) call<{ since: number; audio: boolean; mic: boolean }>('rec_state').then(s => { if (s.since) since = s.since; ro = { audio: s.audio, mic: s.mic }; });
    const t = setInterval(() => (now = Date.now()), 250);
    const stopLv = levels((s, m) => (lv = { sys: s, mic: m }), false); // vòng quay tự cập nhật mức âm
    return () => { clearInterval(t); stopLv(); };
  });
  const mmss = (ms: number) => { const s = Math.max(0, Math.floor(ms / 1000)); return `${String(Math.floor(s / 60)).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`; };
  async function stop(cancel: boolean) {
    if (busy) return; busy = true;
    if (isTauri) await call(cancel ? 'rec_cancel' : 'rec_stop');
  }
</script>

{#if frame}
  <div class="rf"></div>
{:else}
  <div class="rb" data-tauri-drag-region>
    <span class="dot" data-tauri-drag-region></span>
    <b class="tm" data-tauri-drag-region>{mmss(now - since)}</b>
    {#if ro.audio}<span class="lv" title="Tiếng máy"><svg viewBox="0 0 24 24"><path d="M4 9v6h4l5 4V5L8 9z" /></svg><Vu level={lv.sys} bars={5} /></span>{/if}
    {#if ro.mic}<span class="lv" title="Micro"><svg viewBox="0 0 24 24"><path d="M12 3a3 3 0 0 0-3 3v6a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM6 11a6 6 0 0 0 12 0M12 17v4M9 21h6" /></svg><Vu level={lv.mic} bars={5} /></span>{/if}
    <span class="sp" data-tauri-drag-region></span>
    <button class="stop" onclick={() => stop(false)} disabled={busy} title="Dừng và lưu (Win + Shift + R)"><i></i>{busy ? 'Đang lưu…' : 'Dừng'}</button>
    <button class="x" onclick={() => stop(true)} disabled={busy} title="Huỷ — không lưu video" aria-label="Huỷ">
      <svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6L6 18" /></svg></button>
  </div>
{/if}
