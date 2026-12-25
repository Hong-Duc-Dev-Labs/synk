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
