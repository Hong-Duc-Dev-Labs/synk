<script lang="ts">
  // 0.7.1: icon chuyển động cho tab CPU / GPU / RAM / SSD / Mạng — màu theo CAT (giống thẻ ở màn hình chính),
  // tốc độ chuyển động theo mức tải thật (load 0–100). Tab không chọn: mờ hơn, chậm hơn.
  import { CAT } from './lcd';
  // 08/12: dùng cả ở ô chỉ số trang chủ / khay — size (px), color (ghi đè màu, vd currentColor khi ô đang chọn có nền màu),
  // solid = luôn rõ (không mờ khi không chọn, không phát sáng)
  let { kind, load = 0, on = false, size = 16, color = '', solid = false }:
    { kind: 'cpu' | 'gpu' | 'ram' | 'ssd' | 'net'; load?: number; on?: boolean; size?: number; color?: string; solid?: boolean } = $props();
  // 0 % → 2,4 s một nhịp, 100 % → 0,45 s
  const spd = $derived((2.4 - Math.min(100, Math.max(0, load)) / 100 * 1.95) * (on ? 1 : 1.6));
</script>

<svg class="cico {kind}" class:on class:solid viewBox="0 0 20 20" style="--c:{color || CAT[kind]};--spd:{spd.toFixed(2)}s;width:{size}px;height:{size}px" aria-hidden="true">
  {#if kind === 'cpu'}
    <path class="pins" d="M7 2v2M10 2v2M13 2v2M7 16v2M10 16v2M13 16v2M2 7h2M2 10h2M2 13h2M16 7h2M16 10h2M16 13h2" />
    <rect class="body" x="4.5" y="4.5" width="11" height="11" rx="2.2" />
    <rect class="core" x="7.5" y="7.5" width="5" height="5" rx="1" />
  {:else if kind === 'gpu'}
    <rect class="body" x="1.5" y="5" width="17" height="10" rx="2" />
    <g class="fan"><circle cx="8" cy="10" r="3.2" class="ring" /><path d="M8 10l0-2.6M8 10l2.25 1.3M8 10l-2.25 1.3" /></g>
    <path class="led" d="M13.5 8.5h2.5M13.5 11.5h2.5" />
  {:else if kind === 'ram'}
    <rect class="body" x="1.5" y="5.5" width="17" height="9" rx="1.5" />
    <rect class="bar b1" x="4" y="8" width="2.2" height="4" />
    <rect class="bar b2" x="7.6" y="8" width="2.2" height="4" />
    <rect class="bar b3" x="11.2" y="8" width="2.2" height="4" />
    <rect class="bar b4" x="14.8" y="8" width="1.6" height="4" />
  {:else if kind === 'ssd'}
    <rect class="body" x="3" y="2.5" width="14" height="15" rx="2.4" />
    <path class="lines" d="M6.5 6.5h7M6.5 9h4.5" />
    <circle class="led" cx="13" cy="14" r="1.4" />
  {:else}
    <path class="arc a3" d="M2.5 8a10.6 10.6 0 0 1 15 0" />
    <path class="arc a2" d="M5.2 10.8a6.8 6.8 0 0 1 9.6 0" />
    <path class="arc a1" d="M7.9 13.6a3 3 0 0 1 4.2 0" />
    <circle class="dot" cx="10" cy="16.2" r="1.3" />
  {/if}
</svg>

<style>
  .cico{width:16px;height:16px;flex:none;fill:none;stroke:var(--c);stroke-width:1.5;stroke-linecap:round;stroke-linejoin:round;opacity:.55;transition:opacity .2s}
  .cico.on{opacity:1;filter:drop-shadow(0 0 4px color-mix(in srgb,var(--c) 45%,transparent))}
  .cico.solid{opacity:1;filter:none}
  /* CPU: lõi đập theo tải */
  .core{fill:var(--c);stroke:none;transform-origin:10px 10px;animation:pulse var(--spd) ease-in-out infinite}
  @keyframes pulse{0%,100%{transform:scale(.7);opacity:.45}50%{transform:scale(1);opacity:1}}
  /* GPU: quạt quay */
  .fan{transform-origin:8px 10px;animation:spin var(--spd) linear infinite}
  .ring{stroke-opacity:.5}
  @keyframes spin{to{transform:rotate(360deg)}}
  .gpu .led{animation:blink calc(var(--spd) * 1.3) steps(2) infinite}
  /* RAM: cột lên xuống so le */
  .bar{fill:var(--c);stroke:none;transform-box:fill-box;transform-origin:bottom;animation:eq var(--spd) ease-in-out infinite}
  .b2{animation-delay:calc(var(--spd) * -.25)} .b3{animation-delay:calc(var(--spd) * -.5)} .b4{animation-delay:calc(var(--spd) * -.75)}
  @keyframes eq{0%,100%{transform:scaleY(.35)}50%{transform:scaleY(1)}}
  /* SSD: đèn đọc/ghi nháy */
  .ssd .led{fill:var(--c);stroke:none;animation:blink calc(var(--spd) * .6) steps(2) infinite}
  .lines{stroke-opacity:.6}
  @keyframes blink{50%{opacity:.15}}
  /* Mạng: sóng lan ra */
  .dot{fill:var(--c);stroke:none}
  .arc{animation:wave var(--spd) ease-in-out infinite;opacity:.25}
  .a2{animation-delay:calc(var(--spd) * .18)} .a3{animation-delay:calc(var(--spd) * .36)}
  @keyframes wave{0%,100%{opacity:.2}35%{opacity:1}}
  @media (prefers-reduced-motion:reduce){.cico *{animation:none!important}}
</style>
