// Giao kèo giữa vỏ nút trượt (CanvasSkin: cử chỉ, lò xo, trạng thái tháo) và phần vẽ của từng kiểu.

/** rest = chờ / trôi về · drag = đang kéo · seat = lao tới đích · insert = đang khớp · in = đã khớp · out = bật ra */
export type Mode = 'rest' | 'drag' | 'seat' | 'insert' | 'in' | 'out';

export type Frame = {
  W: number; H: number; dpr: number; now: number; dt: number; font: string;
  mode: Mode;
  /** quãng đã đi 0…1 và vận tốc (quãng / giây) */
  x: number; v: number;
  /** tiến trình khớp ở đích 0…1 */
  ins: number;
  text: string; textWas: string; textAge: number;
  /** hiện chấm đỏ "còn app giữ ổ" */
  dot: boolean;
  /** Windows bật giảm chuyển động */
  quick: boolean;
};

export type Painter = {
  /** quãng nút đi được, px */
  span(W: number, H: number): number;
  /** vẽ một khung; trả `true` nếu còn thứ phải động */
  paint(g: CanvasRenderingContext2D, f: Frame): boolean;
};
