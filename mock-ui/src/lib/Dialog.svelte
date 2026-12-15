<script lang="ts">
  // Hộp thoại chung (0.8.5) — một chỗ cho mọi câu hỏi xác nhận; mount 1 lần trong Main.
  import { DLG } from './dlg.svelte';
  let okBtn = $state<HTMLButtonElement | null>(null), noBtn = $state<HTMLButtonElement | null>(null);
  // thao tác nguy hiểm: Enter rơi vào Huỷ (không lỡ tay buộc tắt / xoá)
  $effect(() => { if (DLG.cur) (DLG.cur.danger && noBtn ? noBtn : okBtn)?.focus(); });
  /** Esc / bấm nền: hộp 1 nút = đã hiểu, còn lại = huỷ */
  const dismiss = () => DLG.cur?.done(DLG.cur.cancel === null ? 'ok' : 'cancel');
  function key(e: KeyboardEvent) {
    if (!DLG.cur) return;
    if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); dismiss(); }
  }
</script>

<svelte:window onkeydowncapture={key} />

{#if DLG.cur}
  {@const d = DLG.cur}
  <div class="dlg-back" onclick={e => { if (e.target === e.currentTarget) dismiss(); }} role="none">
    <div class="dlg" class:danger={d.danger} role="alertdialog" aria-modal="true" aria-labelledby="dlg-t">
      <div class="dlg-h">
        {#if d.danger}<span class="dlg-ic" aria-hidden="true"><svg viewBox="0 0 24 24"><path d="M12 4l9 16H3z"/><path d="M12 10v4.5M12 17.4v.1"/></svg></span>{/if}
        <b id="dlg-t">{d.title}</b>
      </div>
      {#if d.list?.length}<ul class="dlg-l">{#each d.list as it}<li>{it}</li>{/each}</ul>{/if}
      {#if d.body}<p class="dlg-b">{d.body}</p>{/if}
      <div class="dlg-a">
        {#if d.cancel !== null}<button class="btn ghost" bind:this={noBtn} onclick={() => d.done('cancel')}>{d.cancel ?? 'Huỷ'}</button>{/if}
        {#if d.alt}<button class="btn" onclick={() => d.done('alt')}>{d.alt}</button>{/if}
        <button class="btn" class:pri={!d.danger} class:dlg-danger={d.danger} bind:this={okBtn} onclick={() => d.done('ok')}>{d.ok ?? 'Đồng ý'}</button>
      </div>
    </div>
  </div>
{/if}
