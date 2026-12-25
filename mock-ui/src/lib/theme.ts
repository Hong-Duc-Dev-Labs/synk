// 07/12: CPU = màu nhấn của chủ đề (chanh / xanh lá), SSD = màu CPU cũ (người dùng chọn).
// 4 chủ đề màu (docs\ke-hoach-4-demo-mau.md) — người dùng giữ cả 4 (07/12), mặc định B (đổi 07/12), bỏ bản Gốc.
// Đổi bằng nút bảng màu trên thanh tiêu đề (ThemeMenu.svelte) hoặc ?theme=a|b|c|d.
// Đổi chủ đề = lưu localStorage (dùng chung cho cửa sổ chính + khay) rồi tải lại → mọi canvas/CSS đồng bộ.
import { C, CAT, CAT2, T, type Cat } from './lcd';

export type ThemeId = 'a' | 'b' | 'c' | 'd' | 'e' | 'f';
type Theme = { name: string; hint: string; sw: string[]; css?: Record<string, string>; C?: Partial<typeof C>; CAT?: Cat; CAT2?: Cat; T?: Partial<typeof T> };

export const THEMES: Record<ThemeId, Theme> = {
  a: {
    name: 'A · Lime Bento', hint: 'Than + xanh chanh, thẻ bo lớn, thẻ ổ tô nền chanh', sw: ['#1d1d1d', '#d4f76a', '#7fd6ff', '#ff9e6e'],
    css: { '--bg': '#0b0b0b', '--s1': '#141414', '--s2': '#1d1d1d', '--s3': '#272727', '--line': '#242424', '--line2': '#323232',
      '--t1': '#f4f4ef', '--t2': '#a6a6a0', '--t3': '#6c6c67', '--ok': '#d4f76a', '--acc': '#b99bff', '--dot-off': '#232323', '--lcd-bg': '#101010' },
    C: { ok: '#d4f76a', off: '#202020', acc: '#b99bff' },
    CAT: { cpu: '#d4f76a', gpu: '#b99bff', ram: '#ff9e6e', ssd: '#7fd6ff', net: '#ff8fc8' },
    CAT2: { cpu: '#eefbc4', gpu: '#e0d2ff', ram: '#ffd2bb', ssd: '#c4ecff', net: '#ffd0e7' },
    T: { lcdBg: '#101010', smallBg: '#141414', sep: '#262626', idle: '#3a3a3a', axis: '#6c6c67', grid: 'rgba(255,255,255,.07)', tipBg: 'rgba(30,30,30,.97)' },
  },
  b: {
    name: 'B · Lime + Violet', hint: 'Chanh + tím, ô đang chọn tô đặc, thanh gạch chéo', sw: ['#1e1e21', '#d7f36b', '#9b7bff', '#7fd1c7'],
    css: { '--bg': '#0d0d0f', '--s1': '#151517', '--s2': '#1e1e21', '--s3': '#29292d', '--line': '#26262a', '--line2': '#34343a',
      '--t1': '#f3f3f6', '--t2': '#a3a3ad', '--t3': '#6a6a74', '--ok': '#d7f36b', '--acc': '#9b7bff', '--dot-off': '#222226', '--lcd-bg': '#111113' },
    C: { ok: '#d7f36b', off: '#1f1f23', acc: '#9b7bff' },
    CAT: { cpu: '#d7f36b', gpu: '#f0a3ff', ram: '#7fd1c7', ssd: '#9b7bff', net: '#8ab4ff' },
    CAT2: { cpu: '#eef9c8', gpu: '#f8d4ff', ram: '#c3ece6', ssd: '#cfc0ff', net: '#cbdcff' },
    T: { lcdBg: '#111113', smallBg: '#151517', sep: '#27272c', idle: '#3b3b42', axis: '#6a6a74', grid: 'rgba(255,255,255,.07)', tipBg: 'rgba(32,32,36,.97)' },
  },
  c: {
    name: 'C · Prism Mono', hint: 'Đen tuyền, màu chỉ nằm trên đường đồ thị', sw: ['#0c0c0c', '#f2f2f2', '#0ea5e9', '#eab308'],
    css: { '--bg': '#000000', '--s1': '#050505', '--s2': '#0c0c0c', '--s3': '#181818', '--line': '#1a1a1a', '--line2': '#2a2a2a',
      '--t1': '#f2f2f2', '--t2': '#9a9a9a', '--t3': '#5c5c5c', '--ok': '#22c55e', '--acc': '#8b5cf6', '--dot-off': '#151515', '--lcd-bg': '#000000' },
    C: { ok: '#22c55e', off: '#141414', acc: '#8b5cf6' },
    CAT: { cpu: '#22c55e', gpu: '#8b5cf6', ram: '#eab308', ssd: '#0ea5e9', net: '#ec4899' },
    CAT2: { cpu: '#86efac', gpu: '#c4b5fd', ram: '#fde68a', ssd: '#7dd3fc', net: '#f9a8d4' },
    T: { lcdBg: '#000000', smallBg: '#050505', sep: '#1c1c1c', idle: '#333333', axis: '#5c5c5c', grid: 'rgba(255,255,255,.08)', cursor: 'rgba(255,255,255,.35)',
      tipBg: 'rgba(38,38,38,.98)', tipLine: 'transparent', tipText: '#f2f2f2', tipDim: '#9a9a9a', tipBars: true, fill: false, digit: '#ededed' },
  },
  d: {
    name: 'D · Sáng – tối', hint: 'Nền than, ô chỉ số thẻ kem chữ đen', sw: ['#1c1c1c', '#f2f2ec', '#c9f26b', '#a765f0'],
    css: { '--bg': '#0e0e0e', '--s1': '#151515', '--s2': '#1c1c1c', '--s3': '#262626', '--line': '#242424', '--line2': '#333333',
      '--t1': '#f4f4ef', '--t2': '#a6a6a0', '--t3': '#6c6c67', '--ok': '#c9f26b', '--acc': '#a765f0', '--dot-off': '#222222', '--lcd-bg': '#101010',
      '--card-l': '#f2f2ec', '--card-l2': '#e4e4dc', '--ink': '#141414', '--ink2': '#55554f', '--ink3': '#8a8a83' },
    C: { ok: '#c9f26b', off: '#1f1f1f', acc: '#a765f0' },
    CAT: { cpu: '#34b85a', gpu: '#a765f0', ram: '#5b6cff', ssd: '#1aa7e0', net: '#f0588e' },
    CAT2: { cpu: '#a5e3b6', gpu: '#d6b5fa', ram: '#b3bbff', ssd: '#8fd8f5', net: '#f8b0c9' },
    T: { lcdBg: '#101010', smallBg: '#151515', sep: '#262626', idle: '#3a3a3a', axis: '#6c6c67', grid: 'rgba(255,255,255,.07)', tipBg: 'rgba(30,30,30,.97)' },
  },
  e: {   // màu của Mạc Họa Kỳ Studio
    name: 'Studio · Tối', hint: 'Xám đen và xanh lá, giống Mạc Họa Kỳ Studio', sw: ['#1c1c1e', '#32c879', '#d984f7', '#64d5f0'],
    css: { '--bg': '#0d0d0e', '--s1': '#151517', '--s2': '#1c1c1e', '--s3': '#2b2b2e', '--line': '#29292c', '--line2': '#38383c',
      '--t1': '#f5f5f6', '--t2': '#9b9ba1', '--t3': '#77777d', '--ok': '#32c879', '--acc': '#d984f7', '--dot-off': '#242427', '--lcd-bg': '#111113' },
    C: { ok: '#32c879', off: '#242427', acc: '#d984f7' },
    CAT: { cpu: '#32c879', gpu: '#d984f7', ram: '#64d5f0', ssd: '#eb947f', net: '#b8ee8a' },
    CAT2: { cpu: '#b5efcd', gpu: '#f0ccfc', ram: '#c3eefa', ssd: '#f8d3ca', net: '#e2f9d0' },
    T: { lcdBg: '#111113', smallBg: '#151517', sep: '#29292c', idle: '#38383c', axis: '#77777d', grid: 'rgba(255,255,255,.07)', tipBg: '#2b2b2e' },
  },
  f: {   // màu của Mạc Họa Kỳ Studio
    name: 'Studio · Mạc Họa Kỳ', hint: 'Xanh rêu đậm, giống Mạc Họa Kỳ Studio', sw: ['#0c3735', '#32c879', '#b8ee8a', '#eb947f'],
    css: { '--bg': '#082b2a', '--s1': '#0a302f', '--s2': '#0c3735', '--s3': '#144946', '--line': '#164441', '--line2': '#1f5b57',
      '--t1': '#f1fbf5', '--t2': '#a3c4bd', '--t3': '#7ba39b', '--ok': '#32c879', '--acc': '#d984f7', '--dot-off': '#134441', '--lcd-bg': '#072625' },
    C: { ok: '#32c879', off: '#134441', acc: '#d984f7' },
    CAT: { cpu: '#32c879', gpu: '#d984f7', ram: '#64d5f0', ssd: '#eb947f', net: '#b8ee8a' },
    CAT2: { cpu: '#b5efcd', gpu: '#f0ccfc', ram: '#c3eefa', ssd: '#f8d3ca', net: '#e2f9d0' },
    T: { lcdBg: '#072625', smallBg: '#0a302f', sep: '#164441', idle: '#1f5b57', axis: '#7ba39b', grid: 'rgba(255,255,255,.07)', tipBg: '#144946' },
  },
};

const KEY = 'synk-theme';
export function currentTheme(): ThemeId {
  const q = new URLSearchParams(location.search).get('theme') as ThemeId | null;
  const v = q && q in THEMES ? q : (localStorage.getItem(KEY) as ThemeId | null);
  return v && v in THEMES ? v : 'b';   // mặc định B · Lime + Violet (người dùng chọn 07/12)
}

/** gọi 1 lần trước khi mount */
export function applyTheme() {
  const id = currentTheme(), th = THEMES[id];
  document.documentElement.dataset.theme = id;
  document.documentElement.classList.add('th', 'th-' + id);
  for (const [k, v] of Object.entries(th.css || {})) document.documentElement.style.setProperty(k, v);
  Object.assign(C, th.C || {}); Object.assign(CAT, th.CAT || {}); Object.assign(CAT2, th.CAT2 || {}); Object.assign(T, th.T || {});
  for (const [k, v] of Object.entries(CAT)) document.documentElement.style.setProperty('--c-' + k, v);   // màu mục cho CSS (tab Dọn dẹp…)
}

export async function setTheme(id: ThemeId) {
  localStorage.setItem(KEY, id);
  if ('__TAURI_INTERNALS__' in window) {   // báo cả khay / cửa sổ chính tải lại (listenTheme)
    const { emit } = await import('@tauri-apps/api/event');
    await emit('theme-changed', id);
    return;
  }
  const u = new URL(location.href); u.searchParams.delete('theme');
  location.replace(u.toString());
}
export async function listenTheme() {
  if (!('__TAURI_INTERNALS__' in window)) return;
  const { listen } = await import('@tauri-apps/api/event');
  await listen('theme-changed', () => location.reload());
}
