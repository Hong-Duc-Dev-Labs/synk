// 1.0.25 — màn "Quản lý font": font đã cài trong Windows (chỉ xem: tìm, xem kiểu, mở thư mục, chép đường dẫn).
// Bản thật: GPUI synk/src/fontmay.rs + lõi synk-core fontmay.rs (sổ đăng ký HKLM/HKCU, đọc tên trong file font).
// Trình duyệt: dữ liệu giả lập — danh sách font có sẵn của Windows 11 + vài font hay dùng của designer.
// Khác lib/fonts.svelte.ts ("Font đi theo ổ" — font trên USB nạp tạm): màn này không nạp / gỡ font.

export type FFile = { path: string; name: string; bytes: u64; sys: boolean };
export type FFam = { name: string; styles: string[]; files: FFile[]; sys: boolean; user: boolean };
type S = { status: 'idle' | 'scanning' | 'done'; fams: FFam[]; faces: number; files: number; bytes: number; at: number; skipped: number };
type u64 = number;

const MB = 2 ** 20;
const SYS = 'C:\\Windows\\Fonts\\';
const ME = 'C:\\Users\\bạn\\AppData\\Local\\Microsoft\\Windows\\Fonts\\';
const ST = ['Regular', 'Bold', 'Italic', 'Bold Italic'];
const ST3 = ['Regular', 'Bold', 'Italic'];

const f = (name: string, path: string, styles: string[], mb: number, sys: boolean): FFam => ({
  name, styles, sys, user: !sys,
  files: [{ path, name: path.slice(path.lastIndexOf('\\') + 1), bytes: Math.round(mb * MB), sys }],
});
const sys = (name: string, file: string, styles: string[], mb: number) => f(name, SYS + file, styles, mb, true);
const me = (name: string, file: string, styles: string[], mb: number) => f(name, ME + file, styles, mb, false);

const FAMS: FFam[] = [
  sys('Arial', 'arial.ttf', ST, 1.1),
  sys('Arial Black', 'ariblk.ttf', ['Regular'], 0.1),
  sys('Bahnschrift', 'bahnschrift.ttf', ['Regular', 'SemiBold', 'Bold', 'Light', 'SemiLight'], 0.5),
  sys('Calibri', 'calibri.ttf', ST, 1.6),
  sys('Cambria', 'cambria.ttc', ['Regular', 'Bold', 'Italic', 'Bold Italic', 'Cambria Math'], 3.4),
  sys('Candara', 'candara.ttf', ST, 0.9),
  sys('Consolas', 'consola.ttf', ST, 0.9),
  sys('Constantia', 'constan.ttf', ST, 0.8),
  sys('Corbel', 'corbel.ttf', ST, 0.9),
  sys('Courier New', 'cour.ttf', ST, 1.2),
  sys('Georgia', 'georgia.ttf', ST, 1.4),
  sys('Impact', 'impact.ttf', ['Regular'], 0.2),
  sys('Leelawadee UI', 'LeelaUIb.ttf', ST, 1.1),
  sys('Malgun Gothic', 'malgun.ttf', ST, 7.4),
  sys('Microsoft YaHei', 'msyh.ttc', ST, 19.6),
  sys('MS Gothic', 'msgothic.ttc', ST, 8.9),
  sys('Nirmala UI', 'Nirmala.ttf', ST, 1.7),
  sys('Segoe UI', 'segoeui.ttf', ['Regular', 'Bold', 'Italic', 'Bold Italic', 'Light', 'Semibold', 'Semilight', 'Black'], 8.5),
  sys('Segoe UI Variable', 'SegUIVar.ttf', ['Display', 'Text', 'Small'], 2.9),
  sys('Sitka Text', 'Sitka.ttc', ['Regular', 'Bold', 'Italic', 'Bold Italic', 'Semibold'], 3.2),
  sys('Sylfaen', 'sylfaen.ttf', ['Regular'], 0.3),
  sys('Tahoma', 'tahoma.ttf', ST, 1.0),
  sys('Times New Roman', 'times.ttf', ST, 1.5),
  sys('Trebuchet MS', 'trebuc.ttf', ST, 0.9),
  sys('Verdana', 'verdana.ttf', ST, 1.1),
  sys('Wingdings', 'wingding.ttf', ['Regular'], 0.2),
  me('Roboto', 'Roboto-Regular.ttf', ['Regular', 'Medium', 'Bold', 'Light', 'Black'], 1.2),
  me('Inter', 'Inter-Regular.ttf', ['Regular', 'Medium', 'SemiBold', 'Bold', 'Italic'], 1.8),
  me('Montserrat', 'Montserrat.ttf', ['Regular', 'Light', 'Medium', 'SemiBold', 'Bold', 'Black'], 2.1),
  me('Be Vietnam Pro', 'BeVietnamPro-Regular.ttf', ['Regular', 'Light', 'Medium', 'SemiBold', 'Bold', 'ExtraBold', 'Black'], 2.4),
  me('SVN-Gilroy', 'SVN-Gilroy.otf', ['Regular', 'Light', 'Medium', 'SemiBold', 'Bold', 'Heavy'], 1.7),
  me('Oswald', 'Oswald.ttf', ['Regular', 'Light', 'Medium', 'SemiBold', 'Bold'], 0.7),
  me('Playfair Display', 'PlayfairDisplay.ttf', ['Regular', 'Medium', 'SemiBold', 'Bold', 'Black', 'Italic'], 1.3),
  me('Lexend', 'Lexend.ttf', ['Regular', 'Light', 'Medium', 'SemiBold', 'Bold'], 1.5),
  me('JetBrains Mono', 'JetBrainsMono-Regular.ttf', ['Regular', 'Medium', 'Bold', 'Italic', 'ExtraBold'], 1.1),
  me('Anton', 'Anton.ttf', ['Regular'], 0.2),
  me('Bebas Neue', 'BebasNeue.ttf', ['Regular'], 0.1),
  me('Space Grotesk', 'SpaceGrotesk.ttf', ['Regular', 'Light', 'Medium', 'Bold'], 0.6),
  me('DM Serif Display', 'DMSerifDisplay.ttf', ['Regular', 'Italic'], 0.4),
  me('UTM Avo', 'UTMAvo.ttf', ['Regular', 'Bold', 'Italic', 'Bold Italic'], 1.6),
  me('Josefin Sans', 'JosefinSans.ttf', ['Regular', 'Light', 'SemiBold', 'Bold'], 0.9),
  me('Fraunces', 'Fraunces.ttf', ['Regular', 'SemiBold', 'Bold', 'Black', 'Italic'], 1.4),
];

const totals = (fams: FFam[]) => ({
  fams,
  faces: fams.reduce((a, x) => a + x.styles.length, 0),
  files: fams.reduce((a, x) => a + x.files.length, 0),
  bytes: fams.reduce((a, x) => a + x.files.reduce((b, y) => b + y.bytes, 0), 0),
});

export const FM = $state<S>({ status: 'idle', ...totals([]), at: 0, skipped: 0 });

/** quét danh sách font (bản trình duyệt: giả lập 700 ms). `force` = nút Quét lại. */
export function scan(force = false) {
  if (FM.status === 'scanning' || (!force && FM.status === 'done')) return;
  FM.status = 'scanning';
  setTimeout(() => {
    Object.assign(FM, { status: 'done', ...totals(FAMS), at: Date.now(), skipped: 2 });
  }, force ? 450 : 700);
}

export function fsz(b: number): string {
  if (b >= 1e9) return (b / 1e9).toFixed(1).replace('.', ',') + ' GB';
  if (b >= 1e6) return (b / 1e6).toFixed(1).replace('.', ',') + ' MB';
  return Math.max(1, Math.round(b / 1e3)) + ' KB';
}

scan();
