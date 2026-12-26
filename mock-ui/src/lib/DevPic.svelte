<script lang="ts">
  // Ảnh thiết bị luôn to nhất có thể: ảnh gốc đều dọc, nên khung rộng hơn cao thì dùng bản nằm ngang.
  import { CARD, WIDE, UPRIGHT } from './devimg';
  import type { DevId } from './thietbi.svelte';
  let { id }: { id: DevId } = $props();
  let w = $state(0), h = $state(0);
</script>
<span bind:clientWidth={w} bind:clientHeight={h}><img src={w > h && !UPRIGHT.has(id) ? WIDE[id] : CARD[id]} alt="" draggable="false" /></span>
<style>
  span{position:absolute;inset:0;display:block;pointer-events:none;transition:transform .25s}
  img{position:absolute;inset:0;width:100%;height:100%;object-fit:contain}
</style>
