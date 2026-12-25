<script lang="ts">
  // Nút nhanh của ổ T7 ở khay + Trang chủ: Theo dõi / Nối lại. Tháo thì chỉ có nút trượt.
  import { E } from './eject.svelte';
  import { tracked, isOff, track, ssdReconnect, type SsdId } from './ssd.svelte';
  let { id, big = false }: { id: SsdId; big?: boolean } = $props();
</script>
{#if isOff(id)}<button class="b on" class:big onclick={ssdReconnect} title="Bật lại cổng USB, không cần rút cáp">Nối lại</button>
{:else if tracked(id) && E.phase !== 'live'}<button class="b" class:big disabled>Đang chạy</button>
{:else if !tracked(id)}<button class="b" class:big disabled={E.phase !== 'live'} onclick={() => track(id)} title="Nút trượt tháo, màn chấm và khay chuyển sang ổ này">Theo dõi</button>{/if}
<style>
  .b{all:unset;cursor:pointer;height:22px;padding:0 10px;border-radius:999px;background:var(--s3);color:var(--t1);font-size:10px;font-weight:600;white-space:nowrap}
  .b:hover{background:var(--line2)} .b:disabled{opacity:.5;cursor:default} .b:focus-visible{outline:2px solid var(--ok)}
  .b.on{background:#32c879;color:#06140c} .b.big{height:26px;font-size:11px;background:var(--s2)} .b.big.on{background:#32c879}
</style>
