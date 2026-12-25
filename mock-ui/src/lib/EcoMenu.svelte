<script lang="ts">
  import EcoList from './EcoList.svelte';
  let open = $state(false), root = $state<HTMLElement>();
</script>
<svelte:window onpointerdown={e => { if (open && !root?.contains(e.target as Node)) open = false; }} onkeydown={e => { if (open && e.key === 'Escape') { e.stopPropagation(); open = false; } }} />
<div class="eco" bind:this={root}>
  <button class="wbtn" class:on={open} aria-expanded={open} onclick={() => (open = !open)} title="Hệ sinh thái SCCTLM" aria-label="Hệ sinh thái"><svg viewBox="0 0 24 24"><rect x="3.5" y="3.5" width="7" height="7" rx="2" /><rect x="13.5" y="3.5" width="7" height="7" rx="2" /><rect x="3.5" y="13.5" width="7" height="7" rx="2" /><path d="M17 13.500v7M13.500 17h7" /></svg></button>
  {#if open}<div class="pop"><h4>Hệ sinh thái SCCTLM</h4><EcoList /></div>{/if}
</div>
<style>
  .eco{position:relative} .wbtn{background:var(--s2);border-radius:50%!important} .wbtn svg{width:15px;height:15px;fill:none;stroke:#32c879!important;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round} .wbtn.on{background:var(--s3)}
  .pop{position:absolute;right:0;top:40px;z-index:60;width:376px;max-height:620px;overflow-y:auto;padding:14px;border-radius:18px;background:var(--s2);border:1px solid var(--line2);box-shadow:0 24px 60px rgba(0,0,0,.6)} h4{margin:0 6px 6px;font-size:13px;font-weight:600;color:var(--t1)}
</style>
