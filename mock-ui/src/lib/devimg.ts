// 09/12 — ảnh thật các thiết bị (ảnh hãng; TP35 Pro trắng: ảnh người dùng gửi, đã tách nền). Dùng chung tab Thiết bị / trang chủ / khay.
import mx from '../assets/devices/mx-master-3.png';
import viper from '../assets/devices/viper-v3-pro.png';
import seiren from '../assets/devices/seiren-v3-chroma.png';
import tp35 from '../assets/devices/tp35-pro.png';
import t7s from '../assets/devices/t7-shield.png';
import t7 from '../assets/devices/t7.png';
import type { DevId } from './thietbi.svelte';
export const IMG: Record<DevId, string> = { mx, viper, seiren, tp35, t7s, t7 };
// 1.0.16 — ảnh đã cắt sát viền (chừa 3 %) cho thẻ nhỏ: trang chủ, danh sách tab Thiết bị, khay → đặt cùng chiều cao là đều nhau
import mxC from '../assets/devices/mx-master-3-card.png';
import viperC from '../assets/devices/viper-v3-pro-card.png';
import seirenC from '../assets/devices/seiren-v3-chroma-card.png';
import tp35C from '../assets/devices/tp35-pro-card.png';
export const CARD: Record<DevId, string> = { mx: mxC, viper: viperC, seiren: seirenC, tp35: tp35C, t7s, t7 };
// Bản nằm ngang (xoay 90° từ ảnh -card): khung thấp mà rộng thì ảnh to gấp đôi, gấp ba.
import mxW from '../assets/devices/mx-master-3-ngang.png';
import viperW from '../assets/devices/viper-v3-pro-ngang.png';
import tp35W from '../assets/devices/tp35-pro-ngang.png';
import t7sW from '../assets/devices/t7-shield-ngang.png';
import t7W from '../assets/devices/t7-ngang.png';
// Micro đứng trên chân, xoay ngang trông như bị đổ → luôn giữ dọc (được cho ô cao hơn).
/** rộng / cao của ảnh dọc — để khung ảnh ôm sát ảnh, khoảng cách tới chữ luôn đều */
export const RATIO: Record<DevId, number> = { mx: 507 / 733, viper: 203 / 384, seiren: 185 / 400, tp35: 474 / 865, t7s: 293 / 440, t7: 292 / 440 };
export const UPRIGHT: ReadonlySet<DevId> = new Set<DevId>(['seiren']);
export const WIDE: Record<DevId, string> = { mx: mxW, viper: viperW, seiren: seirenC, tp35: tp35W, t7s: t7sW, t7: t7W };
