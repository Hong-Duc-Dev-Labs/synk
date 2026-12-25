// Hệ sinh thái, cộng đồng, bài học, nhóm làm app: cùng một danh sách với Mạc Họa Kỳ Studio.
import mhk from '../assets/eco/mhk.svg';
import sc from '../assets/eco/scctlm.svg';
import font from '../assets/eco/scctlm-font.png';
import synk from '../assets/eco/synk.svg';
import magic from '../assets/eco/magic-down.png';
import sonder from '../assets/eco/sonder.png';
import aMhk from '../assets/eco/team-mhk.jpg';
import aDuc from '../assets/eco/team-duc.jpg';
import qMhk from '../assets/eco/ung-ho-tpbank.png';
import qDuc from '../assets/eco/ung-ho-techcombank.png';
import lessons from './video.json';
const gh = (r: string) => `https://github.com/${r}/releases/latest`;
export const ECO: { n: string; t: string; i: string; tag?: string; by: string; u?: string; me?: boolean }[] = [
  { n: 'S.ynk', t: 'Tháo ổ an toàn, theo dõi máy', i: synk, by: 'Mạc Họa Kỳ, Hồng Đức', me: true },
  { n: 'Mạc Họa Kỳ Studio', t: 'Logo, chữ thành 3D và hiệu ứng', i: mhk, by: 'Mạc Họa Kỳ' },
  { n: 'SCCTLM Vector', t: 'Plugin Illustrator: lưới, artboard, xuất file', i: sc, tag: 'Ai', by: 'SCCTLM', u: gh('SCCTLM-Labs/SCCTLM_Vector') },
  { n: 'SCCTLM Foto', t: 'Plugin Photoshop: hậu kỳ ảnh nhanh', i: sc, tag: 'Ps', by: 'SCCTLM', u: gh('SCCTLM-Labs/SCCTLM_Foto') },
  { n: 'SCCTLM Font', t: 'Plugin Illustrator: làm font tiếng Việt', i: font, tag: 'Ai', by: 'SCCTLM', u: gh('SCCTLM-Labs/SCCTLM_Font') },
  { n: 'MagicDown', t: 'Tải file và video tốc độ cao', i: magic, by: 'Hồng Đức', u: gh('Hong-Duc-Dev-Labs/magic-down') },
  { n: 'Sonder', t: 'Nghe nhạc lossless trên máy', i: sonder, by: 'Hồng Đức', u: gh('Hong-Duc-Dev-Labs/sonder') },
];
export const LINK = { fb: 'https://www.facebook.com/groups/sangchoichutoilammau', ch: 'https://www.youtube.com/@scctlm', pl: 'https://www.youtube.com/playlist?list=PLbVYhTfm4LRryXdgIl3Hzzyuk0nvcPTWe', bug: 'https://github.com/Hong-Duc-Dev-Labs/synk/issues' };
export const VIDEO = lessons as { id: string; t: string; n: string; g: string[] }[];
export const TOPICS = [['', 'Tất cả'], ['ty', 'Typography'], ['ps', 'Photoshop'], ['ai', 'Illustrator'], ['pl', 'Plugin']];
export const TEAM = [
  { n: 'Mạc Họa Kỳ', r: 'Ý tưởng, thiết kế UI/UX, thử nghiệm', a: aMhk, u: 'https://www.facebook.com/machoaky.design/', qr: qMhk, own: 'TRAN THI THUONG', bank: 'TPBank', no: '9897.6386.789' },
  { n: 'Hồng Đức Dev', r: 'Lập trình, phát hành và bảo trì', a: aDuc, u: 'https://github.com/hongducdev', qr: qDuc, own: 'NGUYEN HONG DUC', bank: 'Techcombank', no: '3886.0510.2002' },
];
export const SCCTLM_LOGO = sc;
export const openWeb = (u: string) => window.open(u, '_blank', 'noopener');
/** bỏ dấu để tìm: "chu" thấy "chữ" */
export const plain = (s: string) => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/đ/gi, 'd').toLowerCase();
