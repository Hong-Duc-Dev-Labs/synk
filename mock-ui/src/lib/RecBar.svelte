<script lang="ts">
  // Lúc đang quay: ?w=recbar = thẻ nhỏ ở góc màn, ?w=recframe = viền nét đứt quanh vùng quay.
  // Bình thường chỉ hiện đèn đỏ + đồng hồ + sóng âm + mic; rê chuột vào mới mở thêm Tiếng máy · Bỏ · Dừng.
  // Rust đặt cả 2 cửa sổ WDA_EXCLUDEFROMCAPTURE → không lọt vào video.
  import { onMount } from 'svelte';
  import { isTauri } from './state.svelte';
  import { levels } from './vu';

  let { frame = false }: { frame?: boolean } = $props();
  let since = $state(Date.now() - (isTauri ? 0 : 11000)), now = $state(Date.now()), busy = $state(false);
  let ro = $state({ audio: true, mic: true });
  let hover = $state(false), ask = $state(false), done = $state('');
  const N = 14;
  // sóng: mỗi cột là 1 lần đo, cột mới nhất bên phải
  let wave = $state(Array.from({ length: N }, () => ({ s: 0, m: 0 })));
  let lv = { sys: 0, mic: 0 };
  async function call<T>(cmd: string, args?: unknown): Promise<T> {
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<T>(cmd, args as any);
  }
  onMount(() => {
    if (frame) return;
    if (isTauri) call<{ since: number; audio: boolean; mic: boolean }>('rec_state').then(s => { if (s.since) since = s.since; ro = { audio: s.audio, mic: s.mic }; });
    const stopLv = isTauri ? levels((s, m) => (lv = { sys: s, mic: m }), false) : () => {};
    let k = 0;
    const t = setInterval(() => {
      now = Date.now(); k++;
      if (!isTauri) lv = { sys: 0.15 + 0.5 * Math.abs(Math.sin(k / 3.1)) * Math.random(), mic: Math.sin(k / 9) > -0.2 ? Math.random() * 0.95 : 0.05 };
      wave = [...wave.slice(1), { s: ro.audio ? lv.sys : 0, m: ro.mic ? lv.mic : 0 }];
    }, 90);
    return () => { clearInterval(t); stopLv(); };
  });
  const mmss = (ms: number) => { const s = Math.max(0, Math.floor(ms / 1000)); return `${String(Math.floor(s / 60)).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`; };
  async function toggle(k: 'audio' | 'mic') {
    ro = { ...ro, [k]: !ro[k] };
    if (isTauri) await call('rec_set_opts', { [k]: ro[k] });
  }
  async function stop(cancel: boolean) {
    if (busy) return;
    if (cancel && !ask) { ask = true; setTimeout(() => (ask = false), 3000); return; }
    busy = true;
    if (isTauri) await call(cancel ? 'rec_cancel' : 'rec_stop');
    else { done = cancel ? 'Đã bỏ video' : 'Đã lưu video'; setTimeout(() => { done = ''; busy = false; ask = false; since = Date.now(); }, 1600); }
  }
  const MIC = 'M12 3a3 3 0 0 0-3 3v6a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM6 11a6 6 0 0 0 12 0M12 17v4M9 21h6';
  const SPK = 'M4 9v6h4l5 4V5L8 9zM16.5 8.5a5 5 0 0 1 0 7';
</script>

{#snippet bar()}
  <div class="rb" class:open={hover} data-tauri-drag-region role="toolbar" aria-label="Đang quay màn hình" tabindex="-1"
    onpointerenter={() => (hover = true)} onpointerleave={() => (hover = false)} onfocusin={() => (hover = true)} onfocusout={() => (hover = false)}>
    {#if done}<b class="msg">{done}</b>
    {:else}
      <span class="dot" data-tauri-drag-region></span>
      <b class="tm" data-tauri-drag-region>{mmss(now - since)}</b>
      <span class="wv" title="Sóng âm đang thu: xanh = tiếng máy, hồng = micro" data-tauri-drag-region aria-hidden="true">
        {#each wave as w, i (i)}<i><s style="height:{Math.max(8, w.s * 100)}%" class:off={!ro.audio}></s><u style="height:{Math.max(8, w.m * 100)}%" class:off={!ro.mic}></u></i>{/each}
      </span>
      <button class="ic mic" class:off={!ro.mic} aria-pressed={ro.mic} onclick={() => toggle('mic')} title={ro.mic ? 'Đang thu micro — bấm để tắt' : 'Micro đang tắt — bấm để bật'} aria-label="Micro">
        <svg viewBox="0 0 24 24"><path d={MIC} />{#if !ro.mic}<path d="M4 4l16 16" />{/if}</svg></button>
      <span class="more">
        <button class="ic pc" class:off={!ro.audio} aria-pressed={ro.audio} onclick={() => toggle('audio')} title={ro.audio ? 'Đang thu tiếng máy — bấm để tắt' : 'Tiếng máy đang tắt — bấm để bật'} aria-label="Tiếng máy">
          <svg viewBox="0 0 24 24"><path d={SPK} />{#if !ro.audio}<path d="M4 4l16 16" />{/if}</svg></button>
        <button class="ic x" class:ask onclick={() => stop(true)} disabled={busy} title={ask ? 'Bấm lần nữa để bỏ video' : 'Bỏ video (không lưu)'} aria-label="Bỏ video">
          <svg viewBox="0 0 24 24"><path d="M5 7h14M10 7V5h4v2M7 7l1 13h8l1-13" /></svg></button>
      </span>
      <button class="ic stop" onclick={() => stop(false)} disabled={busy} title="Dừng và lưu (Win + Shift + R)" aria-label="Dừng và lưu"><i></i></button>
    {/if}
  </div>
{/snippet}

{#if frame}
  <div class="rf"></div>
{:else if isTauri}
  {@render bar()}
{:else}
  <div class="desk">
    <div class="corner">{@render bar()}</div>
    <p>Bản thử: thẻ quay nằm ở góc trên bên phải màn đang quay. Rê chuột vào thẻ để hiện thêm <b>Tiếng máy</b> và <b>Bỏ video</b>.<br />Sóng xanh là tiếng máy, sóng hồng là micro. Thẻ không lọt vào video.</p>
  </div>
{/if}

<style>
  .desk{position:fixed;inset:0;background:linear-gradient(135deg,#24304a,#3a2a44 60%,#1b2230);font-family:var(--ui)}
  .corner{position:absolute;top:12px;right:12px}
  .desk p{position:absolute;left:0;right:0;top:45%;margin:0;padding:0 24px;text-align:center;font-size:13px;line-height:1.7;color:#c9cbd6}
  .rb{position:static;inset:auto;display:flex;align-items:center;gap:7px;height:34px;padding:0 3px 0 11px;border-radius:999px;background:rgba(18,18,21,.94);border:1px solid rgba(255,255,255,.12);box-shadow:0 4px 14px rgba(0,0,0,.4);color:#fff;user-select:none;cursor:grab;font-family:var(--ui)}
  .msg{font-size:11px;font-weight:600;padding-right:9px}
  .dot{width:8px;height:8px;border-radius:50%;background:#ff4d4d;animation:recpulse 1.2s ease-in-out infinite;flex:none}
  @keyframes recpulse{50%{opacity:.35}}
  .tm{font:600 12px var(--mono);letter-spacing:.3px}
  .wv{display:flex;gap:1.5px;height:18px;width:47px;flex:none}
  .wv i{position:relative;flex:1;display:block}
  /* tiếng máy mọc từ giữa lên, micro mọc từ giữa xuống */
  .wv s,.wv u{position:absolute;left:0;right:0;border-radius:1px;text-decoration:none;max-height:50%;transition:height .09s linear}
  .wv s{bottom:50%;background:#4aa8ff} .wv u{top:50%;background:#ff6fb1}
  .wv .off{background:rgba(255,255,255,.18);height:8% !important}
  button{all:unset;cursor:pointer;box-sizing:border-box;flex:none;width:28px;height:28px;border-radius:50%;display:grid;place-items:center;background:rgba(255,255,255,.1)}
  button:hover{background:rgba(255,255,255,.2)}
  button:focus-visible{outline:2px solid #fff;outline-offset:1px}
  button svg{width:15px;height:15px;fill:none;stroke:currentColor;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}
  .mic:not(.off){color:#ff6fb1} .pc:not(.off){color:#4aa8ff}
  .ic.off{color:#8b8d97}
  .x.ask{background:#d92d20;color:#fff}
  .stop{background:#d92d20} .stop:hover{background:#ef4a3d}
  .stop i{width:9px;height:9px;border-radius:2px;background:#fff}
  /* phần phụ chỉ mở khi rê chuột / đang dùng phím */
  .more{display:flex;gap:4px;max-width:0;margin-left:-7px;overflow:hidden;opacity:0;transition:opacity .18s}
  .rb.open .more{max-width:64px;margin-left:0;opacity:1}
</style>
