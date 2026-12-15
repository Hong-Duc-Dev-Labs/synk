// GĐ 2: trang mẫu WIDGET CHUNG — markup + class y như các component Svelte (Dialog.svelte, Slider.svelte, ThemeMenu.svelte, TChip…),
// nạp đúng CSS của app. Mỗi nhóm nằm trong 1 khung đặt tuyệt đối → bản GPUI (examples/mau.rs --man widget) đặt cùng toạ độ,
// lệch chỗ nào khoanh được chỗ đó. Mở: /mau-widget.html?shot=1&dump=1&theme=b (chup.py chụp: mau-widget-<chủ đề>).
import { SHOT } from './shot-shim';
import './fonts/fonts.css';
import './app.css';
import './themes.css';
import './ui-standard.css';
import { applyTheme, THEMES, currentTheme } from './lib/theme';
import { mount, flushSync } from 'svelte';
import Vu from './lib/Vu.svelte';
import WaveSpeed from './lib/WaveSpeed.svelte';
import { setWave } from './lib/state.svelte';

applyTheme();
const app = document.getElementById('app')!;
app.style.cssText = 'position:relative;width:600px;height:820px;background:var(--bg)';

const CHECK = '<svg class="gi" width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M3 8.5l3.2 3L13 4.5"/></svg>';
const WARN = '<svg viewBox="0 0 24 24"><path d="M12 4l9 16H3z"/><path d="M12 10v4.5M12 17.4v.1"/></svg>';
const cur = currentTheme();
const menu = (Object.keys(THEMES) as (keyof typeof THEMES)[]).map(id =>
  `<button class="${id === cur ? 'on' : ''}"><span class="sw">${THEMES[id].sw.map(c => `<i style="background:${c}"></i>`).join('')}</span>` +
  `<span class="nm">${THEMES[id].name}</span>${id === cur ? `<span class="ck">${CHECK}</span>` : ''}</button>`).join('');

const box = (id: string, x: number, y: number, w: number, h: number, html: string, extra = '') =>
  `<div id="${id}" style="position:absolute;left:${x}px;top:${y}px;width:${w}px;height:${h}px;${extra}">${html}</div>`;
const row = 'display:flex;align-items:center;gap:10px';

app.innerHTML = [
  box('nut', 10, 10, 580, 30, `<button class="btn">Lưu &amp; đóng</button><button class="btn ghost">Bỏ qua</button>` +
    `<button class="btn pri">Đóng tất cả</button><button class="btn danger">Xoá</button><button class="btn" disabled>Tắt</button>` +
    `<button class="btn dlg-danger">Buộc tắt</button>`, row),
  box('nut-rong', 10, 50, 280, 32, `<button class="btn pri wide" style="width:100%">Áp dụng</button>`),
  box('seg', 300, 50, 290, 32, `<div class="seg"><button>0,5 s</button><button class="on">1 s</button><button>4 s</button></div>`, row),
  box('pill', 10, 95, 580, 24, `<span class="pill ok"><i></i>Đang ghi</span><span class="pill warn"><i></i>Chờ</span>` +
    `<span class="pill bad"><i></i>Lỗi</span><span class="pill idle"><i></i>Rảnh</span>` +
    `<span class="tchip ok"><i></i>62°C</span><span class="tchip warn"><i></i>84°C</span><span class="tchip na"><i></i>nhiệt —</span>`, row),
  box('cong-tac', 10, 130, 580, 24, `<button class="tg"></button><button class="tg on"></button><button class="tg on" disabled></button>` +
    `<div class="mbar" style="width:160px"><b style="width:62%;background:var(--ok)"></b><s style="left:80%"></s></div>` +
    `<div class="kb" style="width:120px;--c:var(--acc)"><i style="width:45%"></i></div>`, row),
  box('tha', 10, 170, 300, 58, `<div class="eject"><div class="fill"></div><div class="track-text">Trượt để tháo</div><div class="knob"><i></i></div></div>`),
  box('tha-xong', 320, 170, 270, 58, `<div class="eject done"><div class="fill"></div><div class="track-text">Đã tháo</div><div class="knob"><i></i></div></div>`),
  box('hop-thoai', 10, 240, 290, 220, `<div class="dlg-back"><div class="dlg"><div class="dlg-h"><b>Đóng 2 ứng dụng?</b></div>` +
    `<ul class="dlg-l"><li>Adobe Premiere Pro</li><li>Adobe Photoshop</li></ul><p class="dlg-b">File chưa lưu sẽ được hỏi lưu.</p>` +
    `<div class="dlg-a"><button class="btn ghost">Huỷ</button><button class="btn pri">Đồng ý</button></div></div></div>`),
  box('hop-thoai-nguy', 310, 240, 280, 160, `<div class="dlg-back"><div class="dlg danger"><div class="dlg-h"><span class="dlg-ic">${WARN}</span><b>Buộc tắt?</b></div>` +
    `<p class="dlg-b">Mất dữ liệu chưa lưu.</p><div class="dlg-a"><button class="btn ghost">Huỷ</button><button class="btn dlg-danger">Buộc tắt</button></div></div></div>`),
  box('menu', 330, 410, 260, 0, `<div class="thm-menu" style="top:0">${menu}</div>`, 'position:absolute'),
  box('vu', 10, 610, 290, 20, '', row + ';color:var(--t2)'),
  box('song', 568, 640, 22, 20, ''),
  box('song-inline', 10, 670, 280, 140, ''),
].join('');
// 08/12: thanh đo âm (Vu.svelte) + tốc độ sóng (WaveSpeed.svelte) — gắn đúng component, mức cố định
const vu = app.querySelector('#vu')!;
for (const p of [{ level: 0.3 }, { level: 0.7 }, { level: 1 }, { level: 0.9, off: true }, { level: 0.6, bars: 5 }]) mount(Vu, { target: vu, props: p });
setWave(3);
mount(WaveSpeed, { target: app.querySelector('#song')! });
mount(WaveSpeed, { target: app.querySelector('#song-inline')!, props: { inline: true } });
flushSync();
app.querySelector<HTMLButtonElement>('#song .wv-btn')!.click();   // mở bảng nổi
flushSync();
// hộp thoại có hiệu ứng hiện dần (dlgFade/dlgIn) — chế độ ảnh chuẩn dừng hiệu ứng ở khung đầu (trong suốt) → tắt ở trang mẫu
for (const b of app.querySelectorAll<HTMLElement>('.dlg-back,.dlg')) b.style.animation = 'none';

if (SHOT) document.fonts.ready.then(() => (window as any).__shotRun());
else document.title = 'SHOT_READY';
