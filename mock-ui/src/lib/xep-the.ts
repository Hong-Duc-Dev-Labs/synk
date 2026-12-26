import { RATIO, UPRIGHT } from './devimg';
import type { DevId } from './thietbi.svelte';

/** Thẻ thiết bị chọn cách xếp cho ảnh to nhất (ảnh bên trái chữ, hoặc trên chữ = class "tall")
 *  và đặt --picw bằng đúng bề rộng ảnh, để khoảng cách ảnh ↔ chữ thẻ nào cũng như nhau. */
export function xepThe(node: HTMLElement, id: DevId) {
  const GAP = 14, r = RATIO[id];
  const info = node.querySelector<HTMLElement>('.dinfo')!;
  /** bề rộng ảnh khi đặt vào khung w × h (nằm ngang nếu xoay được và to hơn) */
  const fit = (w: number, h: number) => {
    const doc = Math.max(0, Math.min(w, h * r)), ngang = UPRIGHT.has(id) ? 0 : Math.max(0, Math.min(w, h / r));
    return ngang > doc ? { w: ngang, area: ngang * ngang * r } : { w: doc, area: (doc * doc) / r };
  };
  const ro = new ResizeObserver(() => {
    const cs = getComputedStyle(node);
    const w = node.clientWidth - parseFloat(cs.paddingLeft) * 2, h = node.clientHeight - parseFloat(cs.paddingTop) * 2;
    const iw = info.offsetWidth;   // .dinfo luôn rộng đúng bằng nội dung (max-content)
    const ih = info.offsetHeight < h ? info.offsetHeight : 76;
    const row = fit(w - iw - GAP, h), col = fit(w, h - ih - GAP);
    const tall = col.area > row.area;
    node.classList.toggle('tall', tall);
    node.style.setProperty('--picw', `${Math.floor(row.w)}px`);
  });
  ro.observe(node);
  ro.observe(info);
  return { destroy: () => ro.disconnect() };
}
