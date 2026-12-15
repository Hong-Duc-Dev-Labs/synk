// Bộ ghi WebHID cho web TP35 (peq.szwalkplay.com) — chỉ GHI LẠI gói web gửi/nhận, không gửi gì thêm.
// Cách dùng: dán vào Console (F12) của trang, trước hoặc sau khi Connect; bấm lần lượt từng chức năng;
// xong gõ __tp35.save() → tải về tp35-log.json. (Hoặc Claude chèn bằng javascript_tool rồi đọc __tp35.log.)
// Mỗi dòng: t (ms), dir (out = web → DAC, in = DAC → web, feat-out / feat-in), id (report ID), hex, label (nút vừa bấm).
(() => {
  if (window.__tp35) return 'đã cài';
  const S = (window.__tp35 = { log: [], label: '', t0: performance.now() });
  const hex = (buf) =>
    Array.from(new Uint8Array(buf instanceof DataView ? buf.buffer.slice(buf.byteOffset, buf.byteOffset + buf.byteLength) : buf))
      .map((b) => b.toString(16).padStart(2, '0'))
      .join(' ');
  const push = (dir, id, data) =>
    S.log.push({ t: Math.round(performance.now() - S.t0), dir, id, hex: hex(data), label: S.label });

  // Nhãn = chữ của phần tử người dùng vừa bấm/kéo (để biết gói nào ứng với chức năng nào).
  const mark = (e) => {
    const el = e.target.closest('button,[role=button],label,li,.el-slider,.el-radio,.el-select,div');
    const txt = (el?.innerText || el?.getAttribute?.('aria-label') || '').trim().replace(/\s+/g, ' ').slice(0, 60);
    S.label = `${e.type}:${txt}`;
  };
  ['pointerdown', 'change', 'input', 'keydown'].forEach((ev) => document.addEventListener(ev, mark, true));

  const P = HIDDevice.prototype;
  const wrap = (name, dir) => {
    const orig = P[name];
    P[name] = function (id, data) {
      push(dir, id, data);
      return orig.apply(this, arguments);
    };
  };
  wrap('sendReport', 'out');
  wrap('sendFeatureReport', 'feat-out');
  const origRecv = P.receiveFeatureReport;
  P.receiveFeatureReport = async function (id) {
    const v = await origRecv.apply(this, arguments);
    push('feat-in', id, v);
    return v;
  };
  // Gói DAC gửi lên: bắt cả addEventListener('inputreport') lẫn oninputreport.
  const origAdd = P.addEventListener;
  P.addEventListener = function (type, fn, opt) {
    if (type === 'inputreport' && !this.__tp35in) {
      this.__tp35in = true;
      origAdd.call(this, 'inputreport', (e) => push('in', e.reportId, e.data), true);
    }
    return origAdd.apply(this, arguments);
  };
  const desc = Object.getOwnPropertyDescriptor(P, 'oninputreport');
  if (desc?.set) {
    Object.defineProperty(P, 'oninputreport', {
      configurable: true,
      get: desc.get,
      set(fn) {
        desc.set.call(this, (e) => {
          push('in', e.reportId, e.data);
          return fn && fn(e);
        });
      },
    });
  }
  // Thiết bị đã kết nối TRƯỚC khi dán bộ ghi: nghe thẳng gói DAC gửi lên (chỉ nghe, không gửi gì).
  navigator.hid.getDevices().then((ds) =>
    ds.forEach((d) => {
      if (d.__tp35in) return;
      d.__tp35in = true;
      origAdd.call(d, 'inputreport', (e) => push('in', e.reportId, e.data), true);
    })
  );
  // Lưu nhật ký ra file JSON (thư mục Tải xuống) để Claude đọc.
  S.save = () => {
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([JSON.stringify(S.log, null, 1)], { type: 'application/json' }));
    a.download = 'tp35-log.json';
    a.click();
    return S.log.length + ' gói đã lưu';
  };
  // Bảng nhỏ góc dưới phải: đếm gói + nút Lưu / Xoá
  const ui = () => {
    if (document.getElementById('__tp35ui')) return;
    const d = document.createElement('div');
    d.id = '__tp35ui';
    d.style.cssText = 'position:fixed;right:12px;bottom:12px;z-index:2147483647;background:#111;color:#fff;font:13px Segoe UI,sans-serif;padding:10px 12px;border-radius:12px;border:1px solid #5cfb78;display:flex;gap:8px;align-items:center;box-shadow:0 4px 20px #000a';
    const t = document.createElement('span');
    const mk = (txt, fn) => { const b = document.createElement('button'); b.textContent = txt; b.style.cssText = 'background:#5cfb78;color:#111;border:0;border-radius:8px;padding:5px 10px;cursor:pointer;font:600 12px Segoe UI'; b.onclick = fn; return b; };
    d.append(t, mk('Lưu file', () => { t.textContent = S.save(); }), mk('Xoá', () => { S.log.length = 0; }));
    document.documentElement.append(d);
    setInterval(() => { t.textContent = 'S.ynk ghi: ' + S.log.length + ' gói'; }, 500);
  };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', ui); else ui();
  return 'đã cài bộ ghi WebHID';
})();
