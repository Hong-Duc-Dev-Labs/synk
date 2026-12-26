<script lang="ts">
  // 09/12 — ảnh thật Seiren V3 Chroma (ảnh hãng Razer) + lớp màu phủ lên lưới đèn theo hiệu ứng đang chọn
  // (blend "color": giữ độ sáng từng chấm đèn trong ảnh, chỉ thay màu). Tắt tiếng: cảm biến trên đỉnh đỏ.
  import img from '../assets/devices/seiren-v3-chroma.png';
  let { segs, muted = false, size = 220 }: { segs: string[]; muted?: boolean; size?: number } = $props();
  const off = $derived(segs.every(c => c === '#15171a'));
  const grad = $derived(`linear-gradient(90deg, ${segs.map((c, i) => `${c} ${((i + 0.5) / segs.length * 100).toFixed(1)}%`).join(', ')})`);
</script>

<div class="srx" style="width:{size}px;height:{size}px">
  <!-- 1.0.15: đèn tỏa sáng mờ SAU micro + hắt xuống chân đế (thay cho mảng màu vuông đè lên) -->
  <div class="aura" class:off style="background:{grad}"></div>
  <div class="floor" class:off style="background:{grad}"></div>
  <img src={img} alt="Seiren V3 Chroma" draggable="false" />
  <div class="tint" class:off style="background:{grad}"></div>
  {#if muted}<div class="mute"></div>{/if}
</div>

<style>
  .srx{position:relative;flex:none;user-select:none}
  .srx img{position:relative;width:100%;height:100%;display:block;pointer-events:none;filter:drop-shadow(0 18px 26px rgba(0,0,0,.55))}
  .aura{position:absolute;left:30%;top:6%;width:40%;height:40%;border-radius:50%;filter:blur(26px);opacity:.55;pointer-events:none;transition:opacity .3s}
  .floor{position:absolute;left:22%;bottom:4%;width:56%;height:9%;border-radius:50%;filter:blur(14px);opacity:.35;pointer-events:none}
  .aura.off,.floor.off{opacity:0}
  /* vùng lưới đèn trong ảnh 500×500: x 204–297, y 72–212, đỉnh vòm. Bo góc ghi theo % để trình duyệt không co hết thành góc vuông. */
  .tint{position:absolute;left:40.8%;top:14.4%;width:18.6%;height:28.2%;border-radius:50% 50% 10% 10% / 27% 27% 5% 5%;mix-blend-mode:color;pointer-events:none;transition:opacity .2s}
  .tint.off{background:#000 !important;mix-blend-mode:multiply;opacity:.85}
  .mute{position:absolute;left:44%;top:13.6%;width:12%;height:2.4%;border-radius:999px;background:#ff3b30;box-shadow:0 0 10px #ff3b30;pointer-events:none}
</style>
