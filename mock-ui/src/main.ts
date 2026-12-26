import { SHOT } from './shot-shim';   // GĐ 2: ?shot=1 = ảnh chuẩn cố định (chỉ trình duyệt) — phải đứng đầu
import { mount } from 'svelte';
import './fonts/fonts.css';   // 08/12: Be Vietnam Pro + JetBrains Mono nhúng
import './app.css';
import './themes.css';
import './ui-standard.css';   // luật UI SCCTLM_Vector — nạp cuối
import { applyTheme, listenTheme } from './lib/theme';
import Main from './lib/Main.svelte';
import Tray from './lib/Tray.svelte';
import Cap from './lib/Cap.svelte';
import RecBar from './lib/RecBar.svelte';
import DevToast from './lib/DevToast.svelte';
import { start } from './lib/state.svelte';
import { startEject } from './lib/eject.svelte';

// cùng 1 bản build cho 3 cửa sổ: index.html (chính), ?w=tray (khay), ?w=cap (phủ màn hình khi chụp)
const w = new URLSearchParams(location.search).get('w');
applyTheme();   // 4 chủ đề màu — trước khi vẽ
listenTheme();
if (w === 'recbar' || w === 'recframe') {   // lúc đang quay: thanh nổi / viền vùng quay (trong suốt)
  document.body.classList.add('recbody');
  mount(RecBar, { target: document.getElementById('app')!, props: { frame: w === 'recframe' } });
} else if (w === 'bao') {   // thử thẻ thông báo cắm / rút (chỉ bản web)
  mount(DevToast, { target: document.getElementById('app')! });
} else if (w === 'cap') {
  document.body.classList.add('capbody');   // không chạy số liệu / quét app giữ ổ trong cửa sổ chụp
  mount(Cap, { target: document.getElementById('app')! });
} else {
  if (w === 'tray') {
    document.body.classList.add('tray');
    // plain browser: draw the tray at its real window size in the bottom right corner
    if (!SHOT && !('__TAURI_INTERNALS__' in window)) document.body.classList.add('mocktray');
  } else {   // 08/12: cửa sổ chính trong suốt, S.ynk tự bo góc 28 (= card 18 + khe 10, đồng tâm); phóng to → góc vuông
    document.body.classList.add('mainwin');
    if ('__TAURI_INTERNALS__' in window) import('@tauri-apps/api/window').then(async ({ getCurrentWindow }) => {
      const cw = getCurrentWindow();
      const upd = async () => document.documentElement.classList.toggle('maxed', await cw.isMaximized());
      upd(); cw.onResized(upd);
    });
  }
  start();
  startEject();
  mount(w === 'tray' ? Tray : Main, { target: document.getElementById('app')! });
  // 09/12: khay báo Rust đã dựng xong → bấm icon chỉ hiện khi đã có nội dung (không hiện khung trống)
  if (w === 'tray' && '__TAURI_INTERNALS__' in window)
    setTimeout(() => import('@tauri-apps/api/core').then(({ invoke }) => invoke('tray_ready')), 0);
}
// GĐ 2: chế độ ảnh chuẩn — tua đồng hồ giả rồi đóng băng (shot-shim.ts)
if (SHOT) {
  // GĐ 3: trạng thái lúc đóng băng → ghi vào .json ảnh chuẩn (khoá "state") để bản GPUI vẽ cùng số liệu / lịch sử biểu đồ
  (window as any).__shotState = async () => {
    const st = await import('./lib/state.svelte'), ej = await import('./lib/eject.svelte'), lc = await import('./lib/lcd');
    const S = st.S, E = ej.E;
    return {
      S: JSON.parse(JSON.stringify(S)), H: st.H, eng: st.D.eng.map(e => e.h), wave: st.WV.lv,
      shift: Math.max(0, Math.min(1, (performance.now() - lc.clock.lastTickAt) / lc.clock.stepMs)), stepMs: lc.clock.stepMs,
      E: { phase: E.phase, name: E.name, letter: E.letter, note: E.note, err: E.err, ejText: E.ejText, active: ej.active().length,
           steps: JSON.parse(JSON.stringify(E.steps)), blockers: JSON.parse(JSON.stringify(E.blockers)), scanned: E.scanned, denied: E.denied,
           stepsShow: E.stepsShow, selfOnDrive: E.selfOnDrive },
      // GĐ 4 Trang chủ: font / sao lưu / media Premiere / bento (dữ liệu các chip, dải và bố cục)
      home: await (async () => {
        const f = await import('./lib/fonts.svelte'), b = await import('./lib/backup.svelte'), m = await import('./lib/media.svelte'), bs = await import('./lib/bento-state.svelte');
        return {
          F: { count: f.F.count, status: f.F.status },
          B: { status: b.B.status, ready: b.ready(), busy: b.busy(), sources: b.B.sources.length, dest: b.B.dest, last: b.B.last ? b.ago(b.B.last.at) : null },
          M: { status: m.M.status, projects: m.M.projects.length, outFiles: m.outFiles().length, outProjects: m.outProjects().length, outBytes: m.fsz(m.outBytes()), justCollected: m.M.justCollected },
          bento: JSON.parse(JSON.stringify(bs.B.L)),
        };
      })(),
    };
  };
  (window as any).__shotRun();
}
