<script lang="ts">
  // 09/12 — ảnh thật TP35 Pro bản trắng (ảnh người dùng gửi, đã tách nền: assets/devices/tp35-pro.png, 442×833).
  // Phủ lên: đèn RGB ở con chip người dùng chỉ (09/12) đổi màu theo luồng phát, 2 phím Vol+/Vol− cạnh trái bấm được
  // (= bấm phím trên máy → âm lượng Windows của TP35).
  import img from '../assets/devices/tp35-pro.png';
  let { color, blink = false, on = true, gain = 'high', onvol, size = 150 }:
    { color: string; blink?: boolean; on?: boolean; gain?: 'low' | 'high'; onvol: (d: number) => void; size?: number } = $props();
  let hot = $state('');
  const press = (k: '+' | '-') => { hot = ''; onvol(k === '+' ? 2 : -2); };
</script>

<div class="tpx" style="width:{size}px;height:{(size * 833) / 442}px" title={gain === 'high' ? 'Gain cao' : 'Gain thấp'}>
  <img src={img} alt="TP35 Pro" draggable="false" />
  {#if on}<span class="led" class:blink style="--c:{color}"></span>{/if}
  <button class="key up" class:hot={hot === '+'} aria-label="Vol+" title="Vol+ — tăng 1 nấc"
    onpointerdown={() => (hot = '+')} onpointerup={() => press('+')} onpointerleave={() => (hot = '')} onkeydown={e => e.key === 'Enter' && onvol(2)}></button>
  <button class="key dn" class:hot={hot === '-'} aria-label="Vol−" title="Vol− — giảm 1 nấc"
    onpointerdown={() => (hot = '-')} onpointerup={() => press('-')} onpointerleave={() => (hot = '')} onkeydown={e => e.key === 'Enter' && onvol(-2)}></button>
</div>

<style>
  .tpx{position:relative;flex:none;user-select:none}
  .tpx img{width:100%;height:100%;display:block;pointer-events:none;filter:drop-shadow(0 18px 26px rgba(0,0,0,.55))}
  .led{position:absolute;left:51.8%;top:25.7%;width:7%;aspect-ratio:1;transform:translate(-50%,-50%);border-radius:50%;
    background:radial-gradient(circle,#fff 0 18%,var(--c) 38%,transparent 72%);box-shadow:0 0 14px 6px color-mix(in srgb,var(--c) 70%,transparent),0 0 36px 14px color-mix(in srgb,var(--c) 30%,transparent);pointer-events:none}
  .blink{animation:bl 1.6s ease-in-out infinite}
  @keyframes bl{0%,100%{opacity:1}50%{opacity:.08}}
  .key{all:unset;cursor:pointer;position:absolute;left:0;width:8%;border-radius:4px;transition:background .1s,transform .08s}
  .key.up{top:21.6%;height:18%} .key.dn{top:41.4%;height:16.8%}
  .key:hover{background:rgba(255,255,255,.18)} .key.hot{background:rgba(255,255,255,.35);transform:translateX(2px)}
  .key:focus-visible{outline:2px solid var(--ok)}
</style>
