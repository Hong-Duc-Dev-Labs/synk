// use:graph={() => opts} — biểu đồ nhỏ trong bảng chi tiết, vẽ lại khi có nhịp dữ liệu mới (redrawGraphs)
import { areaGraph } from './lcd';
type Opts = Parameters<typeof areaGraph>[1];
const all = new Set<() => void>();
export function graph(cv: HTMLCanvasElement, fn: () => Opts) {
  let f = fn; const draw = () => areaGraph(cv, f());
  all.add(draw); requestAnimationFrame(draw);
  return { update(n: () => Opts) { f = n; draw(); }, destroy() { all.delete(draw); } };
}
export const redrawGraphs = () => all.forEach(d => d());
