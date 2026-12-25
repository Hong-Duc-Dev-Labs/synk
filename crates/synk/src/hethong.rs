//! Tab Hệ thống: Phần cứng · Lịch sử tài nguyên · Kết nối & cổng · Tiến trình & quy tắc · Khởi động & dịch vụ.
//! Dữ liệu chỉ đo khi tab đang mở (tick gọi từ vòng vẽ cửa sổ chính): phần cứng 2 s/lần, kết nối 2,5 s,
//! tiến trình 1,5 s; lịch sử đọc từ bộ nhớ đệm của luồng nền (ghi mẫu 10 s/lần, file ghi 60 s/lần).

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use synk_core::{hardware, history, netconn, procrules, startup};
use synk_ui::icons::{icon, lin};
use synk_ui::theme::{alpha, theme, FONT_MONO};
use synk_ui::widgets::controls::{Btn, Pill, Seg, Tone, Toggle};
use synk_ui::widgets::dialog::{self, Dialog};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Hw,
    Hist,
    Conn,
    Proc,
    Boot,
}

#[derive(Clone)]
pub enum Confirm {
    CloseTcp(netconn::Conn),
    KillPid(u32, String),
    /// đặt kiểu khởi động của dịch vụ thành Tắt (tên, tên hiển thị)
    SvcOff(String, String),
    /// dừng dịch vụ đang chạy
    SvcStop(String, String),
}

pub struct ProcEdit {
    pub pid: u32,
    pub name: String,
    pub pri: usize,
    pub eco: bool,
    pub save: bool,
}

pub struct SysUi {
    pub tab: Tab,
    pub hw: Option<hardware::Hardware>,
    pub hw_busy: bool,
    pub hw_at: Option<Instant>,
    pub hist_range: u64,
    pub hist_samples: Vec<history::Sample>,
    pub hist_loaded: u64,
    pub hist_at: Option<Instant>,
    pub hist_sel: Option<usize>,
    pub conns: Vec<netconn::Conn>,
    pub conn_busy: bool,
    pub conn_at: Option<Instant>,
    pub conn_err: String,
    pub conn_q: String,
    pub conn_focus: Option<FocusHandle>,
    pub conn_confirm: Option<Confirm>,
    pub procs: Vec<procrules::ProcRow>,
    pub proc_busy: bool,
    pub proc_at: Option<Instant>,
    pub proc_err: String,
    pub proc_edit: Option<ProcEdit>,
    pub boot: Vec<startup::Su>,
    pub tasks: Vec<startup::TaskItem>,
    pub svcs: Vec<startup::ServiceItem>,
    pub boot_busy: bool,
    pub boot_at: Option<Instant>,
    pub boot_err: String,
    pub msg: String,
    pub msg_until: Option<Instant>,
}
impl Global for SysUi {}

impl Default for SysUi {
    fn default() -> Self {
        Self {
            tab: Tab::Hw,
            hw: None,
            hw_busy: false,
            hw_at: None,
            hist_range: 3600,
            hist_samples: vec![],
            hist_loaded: 0,
            hist_at: None,
            hist_sel: None,
            conns: vec![],
            conn_busy: false,
            conn_at: None,
            conn_err: String::new(),
            conn_q: String::new(),
            conn_focus: None,
            conn_confirm: None,
            procs: vec![],
            proc_busy: false,
            proc_at: None,
            proc_err: String::new(),
            proc_edit: None,
            boot: vec![],
            tasks: vec![],
            svcs: vec![],
            boot_busy: false,
            boot_at: None,
            boot_err: String::new(),
            msg: String::new(),
            msg_until: None,
        }
    }
}

pub fn init(cx: &mut App) {
    let f = cx.focus_handle();
    let s = cx.default_global::<SysUi>();
    if s.conn_focus.is_none() {
        s.conn_focus = Some(f);
    }
}

/// Mở tab Hệ thống (dữ liệu tự nạp trong `tick`).
pub fn ensure(_cx: &mut App) {}

fn redraw(cx: &mut App) {
    crate::chinh::redraw(cx);
}

fn say(cx: &mut App, m: impl Into<String>) {
    let s = cx.global_mut::<SysUi>();
    s.msg = m.into();
    s.msg_until = Some(Instant::now() + Duration::from_millis(4000));
    redraw(cx);
}

fn bg<T: Send + 'static>(cx: &mut App, work: impl FnOnce() -> T + Send + 'static, done: impl FnOnce(&mut App, T) + 'static) {
    let t = cx.background_spawn(async move { work() });
    cx.spawn(async move |cx| {
        let r = t.await;
        cx.update(|cx| {
            done(cx, r);
            redraw(cx);
        });
    })
    .detach();
}

/// Gọi mỗi nhịp vẽ (250 ms) khi tab Hệ thống đang mở: tự làm mới dữ liệu đang xem.
pub fn tick(cx: &mut App) {
    let now = Instant::now();
    if cx.global::<SysUi>().msg_until.is_some_and(|t| t <= now) {
        let s = cx.global_mut::<SysUi>();
        s.msg.clear();
        s.msg_until = None;
    }
    let tab = cx.global::<SysUi>().tab;
    let stale = |at: Option<Instant>, d: Duration| at.is_none_or(|t| t.elapsed() >= d);
    match tab {
        Tab::Hw => {
            let (busy, need) = {
                let s = cx.global::<SysUi>();
                (s.hw_busy, stale(s.hw_at, Duration::from_secs(2)))
            };
            if !busy && need {
                cx.global_mut::<SysUi>().hw_busy = true;
                bg(cx, hardware::snapshot, |cx, hw| {
                    let s = cx.global_mut::<SysUi>();
                    s.hw = Some(hw);
                    s.hw_busy = false;
                    s.hw_at = Some(Instant::now());
                });
            }
        }
        Tab::Hist => {
            let (need, range) = {
                let s = cx.global::<SysUi>();
                (s.hist_loaded != s.hist_range || stale(s.hist_at, Duration::from_secs(5)), s.hist_range)
            };
            if need {
                let data = history::range(range);
                let s = cx.global_mut::<SysUi>();
                s.hist_samples = data;
                s.hist_loaded = range;
                s.hist_at = Some(Instant::now());
                if s.hist_sel.is_some_and(|i| i >= s.hist_samples.len()) {
                    s.hist_sel = None;
                }
            }
        }
        Tab::Conn => {
            let (busy, need) = {
                let s = cx.global::<SysUi>();
                (s.conn_busy, stale(s.conn_at, Duration::from_millis(2500)))
            };
            if !busy && need {
                cx.global_mut::<SysUi>().conn_busy = true;
                bg(cx, netconn::list, |cx, r| {
                    let s = cx.global_mut::<SysUi>();
                    s.conn_busy = false;
                    s.conn_at = Some(Instant::now());
                    match r {
                        Ok(v) => {
                            s.conns = v;
                            s.conn_err.clear();
                        }
                        Err(e) => s.conn_err = e,
                    }
                });
            }
        }
        Tab::Proc => {
            let (busy, need) = {
                let s = cx.global::<SysUi>();
                (s.proc_busy, stale(s.proc_at, Duration::from_millis(1500)))
            };
            if !busy && need {
                cx.global_mut::<SysUi>().proc_busy = true;
                bg(cx, procrules::snapshot, |cx, v| {
                    let s = cx.global_mut::<SysUi>();
                    s.procs = v;
                    s.proc_busy = false;
                    s.proc_at = Some(Instant::now());
                    s.proc_err.clear();
                });
            }
        }
        Tab::Boot => {
            let (busy, need) = {
                let s = cx.global::<SysUi>();
                (s.boot_busy, stale(s.boot_at, Duration::from_secs(30)))
            };
            if !busy && need {
                cx.global_mut::<SysUi>().boot_busy = true;
                bg(
                    cx,
                    || {
                        let su = startup::su_list();
                        let tasks = startup::list_tasks();
                        let svcs = startup::list_services();
                        (su, tasks, svcs)
                    },
                    |cx, (su, tasks, svcs)| {
                        let s = cx.global_mut::<SysUi>();
                        s.boot = su;
                        s.boot_busy = false;
                        s.boot_at = Some(Instant::now());
                        let mut err = Vec::new();
                        match tasks {
                            Ok(t) => {
                                s.tasks = t;
                            }
                            Err(e) => err.push(e),
                        }
                        match svcs {
                            Ok(v) => {
                                s.svcs = v;
                            }
                            Err(e) => err.push(e),
                        }
                        s.boot_err = err.join(" · ");
                    },
                );
            }
        }
    }
}

/* ============================== tiện ích giao diện ============================== */

fn fmt_bytes(b: u64) -> String {
    let f = b as f64;
    // 1024 như Windows và các tab khác
    const K: f64 = 1024.;
    if b == 0 {
        "0 MB".into()
    } else if f >= K * K * K * K {
        format!("{:.2} TB", f / (K * K * K * K)).replace('.', ",")
    } else if f >= K * K * K {
        format!("{:.1} GB", f / (K * K * K)).replace('.', ",")
    } else if f >= K * K {
        format!("{:.0} MB", f / (K * K))
    } else {
        format!("{:.0} KB", (f / K).max(1.))
    }
}

fn fnm(n: u64) -> String {
    // số có dấu chấm nghìn
    let s = n.to_string();
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push('.');
        }
        o.push(c);
    }
    o
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn fmt_local(ts: u64) -> String {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let t = unsafe { GetLocalTime() };
    let local_now = days_from_civil(t.wYear as i64, t.wMonth as i64, t.wDay as i64) * 86400 + t.wHour as i64 * 3600 + t.wMinute as i64 * 60 + t.wSecond as i64;
    let utc_now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let off = local_now - utc_now;
    let s = ts as i64 + off;
    let (dd, rem) = (s.div_euclid(86400), s.rem_euclid(86400));
    let z = dd + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if mo <= 2 { 1 } else { 0 };
    format!("{d:02}/{mo:02}/{y} {:02}:{:02}:{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

fn fmt_uptime(s: u64) -> String {
    let d = s / 86400;
    let h = s % 86400 / 3600;
    let m = s % 3600 / 60;
    if d > 0 { format!("{d} ngày {h} giờ {m} phút") } else if h > 0 { format!("{h} giờ {m} phút") } else { format!("{m} phút") }
}

fn card(cx: &App, title: &str, ico: &str) -> Div {
    let p = &theme(cx).css;
    div()
        .flex()
        .flex_col()
        .px(px(16.))
        .py(px(14.))
        .rounded(px(18.))
        .bg(p.s2)
        .border_1()
        .border_color(p.line)
        .child(div().flex().items_center().gap(px(8.)).pb(px(8.)).child(lin(ico, 15., p.t2)).child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t2).child(title.to_string())))
}

fn kv(cx: &App, k: &str, v: impl Into<SharedString>) -> Div {
    let p = &theme(cx).css;
    let v: SharedString = v.into();
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .py(px(3.))
        .child(div().flex_none().text_size(px(10.5)).text_color(p.t3).child(k.to_string()))
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .font_family(FONT_MONO)
                .text_size(px(11.))
                .text_color(p.t1)
                .child(v),
        )
}

fn subhead(cx: &App, t: &str) -> Div {
    let p = &theme(cx).css;
    div().mt(px(8.)).pt(px(8.)).border_t_1().border_color(p.line).text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(p.t2).child(t.to_string())
}

fn set_start(cx: &mut App, name: String, k: usize) {
    let key = ["auto", "manual", "disabled"][k.min(2)];
    let name_d = name.clone();
    cx.global_mut::<SysUi>().boot_at = None;
    bg(cx, move || (startup::service_set_start(&name, key), startup::list_services()), move |cx, (r, list)| {
        if let Ok(l) = list {
            cx.global_mut::<SysUi>().svcs = l;
        }
        match r {
            Ok(()) => say(cx, format!("{name_d}: kiểu khởi động {}", ["tự động", "thủ công", "tắt"][k.min(2)])),
            Err(e) => say(cx, e),
        }
    });
}

fn set_run(cx: &mut App, name: String, v: bool) {
    cx.global_mut::<SysUi>().boot_at = None;
    bg(cx, move || (if v { startup::service_start(&name) } else { startup::service_stop(&name) }, name.clone(), startup::list_services()), move |cx, (r, name, list)| {
        if let Ok(l) = list {
            cx.global_mut::<SysUi>().svcs = l;
        }
        match r {
            Ok(()) => say(cx, format!("{name}: {}", if v { "đã chạy" } else { "đã dừng" })),
            Err(e) => say(cx, e),
        }
    });
}

/// Câu báo đang hiện (chinh.rs vẽ nổi trên cửa sổ, cuộn tới đâu cũng thấy).
pub fn toast(cx: &App) -> Option<String> {
    cx.try_global::<SysUi>().map(|s| s.msg.clone()).filter(|m| !m.is_empty())
}

/// Hộp hỏi trước khi ngắt kết nối, kết thúc tiến trình, tắt / dừng dịch vụ.
pub fn dialog(window: &Window, cx: &mut App) -> Option<Div> {
    let c = cx.try_global::<SysUi>()?.conn_confirm.clone()?;
    let w = (f32::from(window.viewport_size().width) - 32.).min(400.);
    let svc = "Phần mềm dùng dịch vụ này (driver, bản quyền, đồng bộ, chống virus…) có thể ngừng chạy. Bật lại được ở chính dòng này.";
    let d = match &c {
        Confirm::CloseTcp(k) => Dialog::new("Ngắt kết nối này?").list([format!("{}:{} → {}:{}", k.local_addr, k.local_port, k.remote_addr, k.remote_port)]).body(format!("Của {} (pid {}). App thường tự nối lại.", if k.process.is_empty() { "tiến trình không rõ" } else { &k.process }, k.pid)).ok("Ngắt"),
        Confirm::KillPid(pid, name) => Dialog::new(format!("Kết thúc {name}?")).body(format!("Pid {pid}. Việc đang làm dừng ngay, phần chưa lưu của app sẽ mất.")).ok("Kết thúc"),
        Confirm::SvcOff(_, d) => Dialog::new(format!("Không cho {d} khởi động nữa?")).body(svc).ok("Tắt"),
        Confirm::SvcStop(_, d) => Dialog::new(format!("Dừng {d}?")).body(svc).ok("Dừng"),
    };
    let d = d.danger(true).width(w).on_pick(move |id, _, cx| {
        cx.global_mut::<SysUi>().conn_confirm = None;
        if id == "ok" {
            cx.global_mut::<SysUi>().conn_at = None;
            match c.clone() {
                Confirm::SvcOff(name, _) => set_start(cx, name, 2),
                Confirm::SvcStop(name, _) => set_run(cx, name, false),
                Confirm::CloseTcp(k) => bg(cx, move || netconn::close_tcp(&k), |cx, r| say(cx, r.map_or_else(|e| e, |_| "Đã ngắt kết nối TCP".into()))),
                Confirm::KillPid(pid, name) => bg(cx, move || netconn::kill_process(pid), move |cx, r| say(cx, r.map_or_else(|e| e, |_| format!("Đã kết thúc {name} (pid {pid})")))),
            }
        }
        redraw(cx);
    });
    Some(div().absolute().inset_0().child(dialog::backdrop().child(d)))
}

fn ask(cx: &mut App, c: Confirm) {
    cx.global_mut::<SysUi>().conn_confirm = Some(c);
    redraw(cx);
}

fn state_vi(s: &str) -> &str {
    match s {
        "running" => "đang chạy",
        "stopped" => "đã dừng",
        "starting" | "continuing" => "đang khởi động",
        "stopping" | "pausing" => "đang dừng",
        "paused" => "tạm dừng",
        x => x,
    }
}

fn msg_el(cx: &App, text: &str) -> Div {
    let p = &theme(cx).css;
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(12.))
        .py(px(8.))
        .rounded(px(12.))
        .bg(alpha(p.warn, 0.12))
        .border_1()
        .border_color(alpha(p.warn, 0.35))
        .text_size(px(11.))
        .text_color(p.t1)
        .child(text.to_string())
}

/* ============================== pane ============================== */

pub fn pane(cx: &App) -> Div {
    let s = cx.global::<SysUi>();
    let p = &theme(cx).css;
    let tab = s.tab;
    let tabs = ["Phần cứng", "Lịch sử", "Kết nối & cổng", "Tiến trình", "Khởi động"];
    let idx = match tab {
        Tab::Hw => 0,
        Tab::Hist => 1,
        Tab::Conn => 2,
        Tab::Proc => 3,
        Tab::Boot => 4,
    };
    let root = div()
        .w_full()
        .max_w(px(820.))
        .mx_auto()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(lin("gauge", 16., p.t2))
                .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child("Hệ thống"))
                .child(
                    Seg::new("sys-tab", tabs, idx).on_pick(|i, _, cx| {
                        let t = match i {
                            0 => Tab::Hw,
                            1 => Tab::Hist,
                            2 => Tab::Conn,
                            3 => Tab::Proc,
                            _ => Tab::Boot,
                        };
                        cx.global_mut::<SysUi>().tab = t;
                        redraw(cx);
                    }),
                ),
        );
    let body = match tab {
        Tab::Hw => hw_pane(cx),
        Tab::Hist => hist_pane(cx),
        Tab::Conn => conn_pane(cx),
        Tab::Proc => proc_pane(cx),
        Tab::Boot => boot_pane(cx),
    };
    root.child(body)
}

/* ============================== Phần cứng ============================== */

fn hw_pane(cx: &App) -> Div {
    let p = &theme(cx).css;
    let s = cx.global::<SysUi>();
    let Some(hw) = &s.hw else {
        return card(cx, "Phần cứng", "chip").child(div().py(px(10.)).text_size(px(11.)).text_color(p.t3).child("Đang đọc thông số phần cứng…"));
    };
    let th = theme(cx);
    let c = hw.cpu.clone();
    let cpu_bars = {
        let mut row = div().flex().items_end().gap(px(2.)).h(px(46.)).mt(px(6.));
        for v in c.per_thread.iter().take(96) {
            let h = (v.clamp(0., 100.) / 100. * 44.).max(2.);
            let col = if *v > 85. { p.bad } else if *v > 60. { p.warn } else { th.cat.cpu };
            row = row.child(div().flex_1().min_w(px(1.)).h(px(h)).rounded(px(1.)).bg(col));
        }
        row
    };
    let pe = if c.e_cores > 0 { format!("{} P + {} E", c.p_cores, c.e_cores) } else { format!("{} nhân", c.physical_cores) };
    let cpu_card = card(cx, "CPU", "chip")
        .child(kv(cx, "Tên", c.name.clone()))
        .child(kv(cx, "Nhân / luồng", format!("{pe} · {} luồng", c.logical_cores)))
        .child(kv(cx, "Xung cơ bản / hiện tại", format!("{} MHz / {} MHz{}", c.base_mhz, c.current_mhz, if c.current_mhz > 0 && c.base_mhz > 0 { format!(" ({:.0}%)", c.current_mhz as f32 / c.base_mhz as f32 * 100.) } else { String::new() })))
        .child(kv(cx, "Nhiệt độ", match c.temp_c {
            Some(t) => format!("{t:.1}°C · {}", c.temp_source),
            None => "— (không có cảm biến / Thermal Zone)".into(),
        }))
        .child(kv(cx, "Công suất", "— (Windows không có API/bộ đếm chuẩn không cần driver)".to_string()))
        .child(kv(cx, "Cache L1 / L2 / L3", format!("{} KB / {} KB / {}", fnm(c.l1_kb), fnm(c.l2_kb), if c.l3_kb >= 1024 { format!("{:.1} MB", c.l3_kb as f32 / 1024.).replace('.', ",") } else { format!("{} KB", c.l3_kb) })))
        .child(kv(cx, "Ảo hoá", c.virtualization.clone()))
        .child(kv(cx, "Tiến trình / luồng / handle", format!("{} / {} / {}", fnm(c.processes as u64), fnm(c.threads as u64), fnm(c.handles as u64))))
        .child(kv(cx, "Thời gian chạy", fmt_uptime(c.uptime_s)))
        .child(subhead(cx, &format!("% từng luồng ({} luồng)", c.per_thread.len())))
        .child(cpu_bars);

    let r = hw.ram.clone();
    let mut ram_card = card(cx, "RAM", "layers")
        .child(kv(cx, "Đã dùng / khả dụng", format!("{} / {} · tổng {}", fmt_bytes(r.used), fmt_bytes(r.available), fmt_bytes(r.total))))
        .child(kv(cx, "Đã cam kết / giới hạn", format!("{} / {}", fmt_bytes(r.committed), fmt_bytes(r.commit_limit))))
        .child(kv(cx, "Cache hệ thống", fmt_bytes(r.cached)))
        .child(kv(cx, "Pool paged / nonpaged", format!("{} / {}", fmt_bytes(r.paged_pool), fmt_bytes(r.nonpaged_pool))))
        .child(kv(cx, "Nén bộ nhớ", r.compressed.map(fmt_bytes).unwrap_or_else(|| "— (không có bộ đếm ổn định)".into())))
        .child(kv(cx, "Tốc độ / khe / dạng", format!("{} MHz · {}/{} khe · {}", r.speed_mhz, r.slots_used, r.slots_total, if r.form_factor.is_empty() { "—" } else { r.form_factor.as_str() })));
    if !r.dimms.is_empty() {
        ram_card = ram_card.child(subhead(cx, "Từng thanh RAM (SMBIOS)"));
        for d in &r.dimms {
            ram_card = ram_card.child(kv(
                cx,
                &format!("{} {}", d.locator, if d.form_factor.is_empty() { "" } else { d.form_factor.as_str() }),
                format!(
                    "{} MB · {} MHz{} · {}{}",
                    fnm(d.capacity_mb),
                    if d.configured_mhz > 0 { d.configured_mhz } else { d.speed_mhz },
                    if d.memory_type.is_empty() { String::new() } else { format!(" {}", d.memory_type) },
                    if d.manufacturer.is_empty() { "—" } else { d.manufacturer.as_str() },
                    if d.part.is_empty() { String::new() } else { format!(" · {}", d.part) }
                ),
            ));
        }
    }

    let mut disks: Vec<Div> = Vec::new();
    for d in &hw.disks {
        let mut c = card(cx, &format!("Ổ đĩa {} · {}", d.letters, if d.model.is_empty() { "—" } else { d.model.as_str() }), "stack")
            .child(kv(cx, "Kiểu / giao tiếp", format!("{} · {}", d.kind, d.bus)))
            .child(kv(cx, "Dung lượng", fmt_bytes(d.capacity)))
            .child(kv(cx, "Hãng / firmware", format!("{} · {}", if d.vendor.is_empty() { "—" } else { d.vendor.as_str() }, if d.firmware.is_empty() { "—" } else { d.firmware.as_str() })))
            .child(kv(cx, "Serial", if d.serial.is_empty() { "—".into() } else { d.serial.clone() }))
            .child(kv(cx, "Hoạt động / tốc độ / phản hồi", match (d.busy_pct, d.read_mbs, d.write_mbs, d.resp_ms) {
                (b, rr, ww, ms) => format!(
                    "{} · đọc {} MB/s · ghi {} MB/s · {} ms",
                    b.map(|v| format!("{v:.0}%")).unwrap_or_else(|| "—".into()),
                    rr.map(|v| format!("{v:.1}")).unwrap_or_else(|| "—".into()),
                    ww.map(|v| format!("{v:.1}")).unwrap_or_else(|| "—".into()),
                    ms.map(|v| format!("{v:.2}")).unwrap_or_else(|| "—".into())
                ),
            }));
        if let Some(sm) = &d.smart {
            c = c.child(kv(
                cx,
                "SMART",
                format!(
                    "{}{}{}{}",
                    sm.temp_c.map(|t| format!("{t}°C · ")).unwrap_or_default(),
                    sm.wear_pct.map(|w| format!("hao mòn {w}% · ")).unwrap_or_default(),
                    sm.power_on_hours.map(|h| format!("{} giờ · ", fnm(h))).unwrap_or_default(),
                    if sm.source.is_empty() { "đã đọc".to_string() } else { format!("nguồn {}", sm.source) }
                ),
            ));
            if let Some(b) = sm.written_bytes {
                c = c.child(kv(cx, "Đã ghi / đọc", format!("{} / {}", fmt_bytes(b), fmt_bytes(sm.read_bytes.unwrap_or(0)))));
            }
        } else if !d.smart_note.is_empty() {
            c = c.child(kv(cx, "SMART", d.smart_note.clone()));
        }
        if !d.smart_attrs.is_empty() {
            c = c.child(subhead(cx, &format!("Thuộc tính SMART ({})", d.smart_attrs.len())));
            for a in d.smart_attrs.iter().take(30) {
                c = c.child(kv(cx, &format!("{:03} · {}", a.id, a.name), format!("giá trị {} · tốt nhất {} · thô {}", a.value, a.worst, a.raw)));
            }
        }
        disks.push(c);
    }
    if disks.is_empty() {
        disks.push(card(cx, "Ổ đĩa", "stack").child(div().text_size(px(11.)).text_color(p.t3).child("Không thấy ổ đĩa cố định.")));
    }

    let mut gpus: Vec<Div> = Vec::new();
    for g in &hw.gpus {
        let mut c = card(cx, &format!("GPU · {}", g.name), "sparkle")
            .child(kv(cx, "Hãng", g.vendor.clone()))
            .child(kv(cx, "Driver", if g.driver_version.is_empty() { "—".into() } else { format!("{} · {}", g.driver_version, g.driver_date) }))
            .child(kv(cx, "VRAM riêng", format!("{}{}{}", fmt_bytes(g.vram_used.unwrap_or(0)), " / ", fmt_bytes(g.vram_total))))
            .child(kv(cx, "VRAM chia sẻ", format!("{} / {}", fmt_bytes(g.shared_used.unwrap_or(0)), fmt_bytes(g.shared_total))))
            .child(kv(cx, "Nhiệt / công suất / xung / quạt", format!(
                "{} / {} / {} / {}",
                g.temp_c.map(|t| format!("{t:.0}°C")).unwrap_or_else(|| "—".into()),
                g.power_w.map(|w| format!("{w:.0} W")).unwrap_or_else(|| "—".into()),
                g.clock_mhz.map(|m| format!("{m} MHz")).unwrap_or_else(|| "—".into()),
                g.fan.map(|f| format!("{f}%")).unwrap_or_else(|| "—".into())
            )));
        if !g.engines.is_empty() {
            c = c.child(subhead(cx, "Sử dụng theo engine"));
            for e in &g.engines {
                let frac = (e.util / 100.).clamp(0., 1.);
                c = c.child(
                    kv(cx, &e.name, format!("{:.0}%", e.util)).child(div().h(px(3.)).w_full().rounded(px(2.)).bg(p.s3).child(div().h_full().w(px(frac * 700.)).rounded(px(2.)).bg(th.cat.gpu))),
                );
            }
        }
        if !g.note.is_empty() {
            c = c.child(div().mt(px(4.)).text_size(px(10.)).text_color(p.t3).child(g.note.clone()));
        }
        gpus.push(c);
    }
    if gpus.is_empty() {
        gpus.push(card(cx, "GPU", "sparkle").child(div().text_size(px(11.)).text_color(p.t3).child("Không thấy GPU (DXGI/NVML không trả về card).")));
    }

    let mut net_card = card(cx, "Mạng", "cloud");
    if hw.nets.is_empty() {
        net_card = net_card.child(div().text_size(px(11.)).text_color(p.t3).child("Không thấy card mạng."));
    }
    for n in &hw.nets {
        net_card = net_card
            .child(subhead(cx, &format!("{} · {}", n.name, if n.up { "đang kết nối" } else { "ngắt" })))
            .child(kv(cx, "Mô tả", n.description.clone()))
            .child(kv(cx, "MAC / tốc độ link", format!("{} · {} Mbps", if n.mac.is_empty() { "—" } else { n.mac.as_str() }, n.speed_mbps)))
            .child(kv(cx, "IPv4", if n.ipv4.is_empty() { "—".into() } else { n.ipv4.join(", ") }))
            .child(kv(cx, "IPv6", if n.ipv6.is_empty() { "—".into() } else { n.ipv6.join(", ") }))
            .child(kv(cx, "Gửi / nhận thời gian thực", format!("↑ {:.2} Mb/s · ↓ {:.2} Mb/s", n.tx_mbps, n.rx_mbps)));
    }

    let notes = if hw.notes.is_empty() {
        card(cx, "Ghi chú", "info").child(div().text_size(px(10.5)).text_color(p.t3).child("Mọi thông số đọc trực tiếp từ Windows, không cần driver nhân."))
    } else {
        let mut c = card(cx, "Ghi chú (phần không lấy được)", "info");
        for n in &hw.notes {
            c = c.child(div().flex().gap(px(6.)).py(px(2.)).text_size(px(10.5)).text_color(p.t3).child("•").child(div().flex_1().child(n.clone())));
        }
        c
    };

    let mut out = div().flex().flex_col().gap(px(10.));
    out = out.child(cpu_card).child(ram_card);
    for d in disks {
        out = out.child(d);
    }
    for g in gpus {
        out = out.child(g);
    }
    out.child(net_card).child(notes)
}

/* ============================== Lịch sử ============================== */

fn pick_indices(n: usize, max: usize) -> Vec<usize> {
    if n == 0 {
        return vec![];
    }
    if n <= max {
        return (0..n).collect();
    }
    (0..max).map(|i| i * (n - 1) / (max - 1).max(1)).collect()
}

static HIST_RECT: std::sync::Mutex<(f32, f32, f32, f32)> = std::sync::Mutex::new((0., 0., 0., 0.));

fn hist_pane(cx: &App) -> Div {
    use synk_ui::lcd::chart::{R, Series};
    let p = &theme(cx).css;
    let th = theme(cx);
    let s = cx.global::<SysUi>();
    let range = s.hist_range;
    let samples = &s.hist_samples;
    let ranges: [(u64, &str); 4] = [(3600, "1 giờ"), (86400, "24 giờ"), (604800, "7 ngày"), (2592000, "30 ngày")];
    let ridx = ranges.iter().position(|(v, _)| *v == range).unwrap_or(0);
    let head = card(cx, "Lịch sử tài nguyên (30 ngày)", "pulse")
        .child(
            div().flex().items_center().gap(px(10.)).child(Seg::new("hist-range", ranges.iter().map(|(_, l)| *l), ridx).on_pick(|i, _, cx| {
                let v = [3600u64, 86400, 604800, 2592000][i.min(3)];
                let s = cx.global_mut::<SysUi>();
                s.hist_range = v;
                s.hist_sel = None;
                s.hist_at = None;
                redraw(cx);
            })),
        );
    if samples.is_empty() {
        return head.child(div().py(px(10.)).text_size(px(11.)).text_color(p.t3).child("Chưa có mẫu trong khoảng này. S.ynk ghi mẫu mỗi 10 giây khi chạy nền — quay lại sau ít giây."));
    }
    let picks = pick_indices(samples.len(), 160);
    let pick: Vec<&history::Sample> = picks.iter().map(|&i| &samples[i]).collect();
    let total_mb = crate::model::model(cx).info.as_ref().map(|i| (i.ram_total / 1_048_576).max(1) as f32).unwrap_or(1.);
    let cpu: Vec<f32> = pick.iter().map(|x| x.cpu).collect();
    let ram_pct: Vec<f32> = pick.iter().map(|x| x.ram as f32 / total_mb * 100.).collect();
    let disk: Vec<f32> = pick.iter().map(|x| x.disk).collect();
    let nd: Vec<f32> = pick.iter().map(|x| x.net_down).collect();

    let picks1 = picks.clone();
    let picks2 = picks.clone();
    let chart1 = {
        let cpu = cpu.clone();
        let ram = ram_pct.clone();
        let picks = picks1;
        let max = 100f32;
        let c_cpu = th.cat.cpu;
        let c_ram = th.cat.ram;
        div()
            .id("hist-c1")
            .relative()
            .h(px(150.))
            .w_full()
            .mt(px(8.))
            .rounded(px(10.))
            .bg(p.s1)
            .on_mouse_down(MouseButton::Left, move |e, _, cx| {
                let (x, _, w, _) = *HIST_RECT.lock().unwrap();
                if w > 0. {
                    let frac = ((f32::from(e.position.x) - x) / w).clamp(0., 1.);
                    let s = cx.global_mut::<SysUi>();
                    let n = s.hist_samples.len();
                    if n > 0 {
                        let k = (frac * (picks.len().saturating_sub(1)) as f32).round() as usize;
                        let idx = picks[k.min(picks.len() - 1)];
                        s.hist_sel = Some(idx);
                        redraw(cx);
                    }
                }
            })
            .child(
                canvas(
                    |b, _, _| {
                        *HIST_RECT.lock().unwrap() = (f32::from(b.origin.x), f32::from(b.origin.y), f32::from(b.size.width), f32::from(b.size.height));
                    },
                    move |_, _, window, cx| {
                        let rect = R { x: 10., y: 10., w: 0., h: 0. };
                        let _ = rect;
                        let b = *HIST_RECT.lock().unwrap();
                        let r = R { x: b.0 + 10., y: b.1 + 10., w: (b.2 - 46.).max(10.), h: (b.3 - 24.).max(10.) };
                        let ch = synk_ui::lcd::chart::Chart::new(0, vec![
                            Series::new(cpu.clone(), max, c_cpu, "%").label("CPU").warn_at(0.8),
                            Series::new(ram.clone(), max, c_ram, "%").label("RAM").no_fill(),
                        ]);
                        synk_ui::lcd::chart::smooth_chart(window, cx, r, &ch.opts(false));
                    },
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
    };
    let chart2 = {
        let disk = disk.clone();
        let nd = nd.clone();
        let picks = picks2;
        let c_disk = th.cat.ssd;
        let c_net = th.cat.net;
        let max1 = disk.iter().cloned().fold(1f32, f32::max).max(2.) * 1.2;
        let max2 = nd.iter().cloned().fold(1f32, f32::max).max(2.) * 1.2;
        div()
            .id("hist-c2")
            .relative()
            .h(px(120.))
            .w_full()
            .mt(px(8.))
            .rounded(px(10.))
            .bg(p.s1)
            .on_mouse_down(MouseButton::Left, move |e, _, cx| {
                let (x, _, w, _) = *HIST_RECT.lock().unwrap();
                if w > 0. {
                    let frac = ((f32::from(e.position.x) - x) / w).clamp(0., 1.);
                    let s = cx.global_mut::<SysUi>();
                    let n = s.hist_samples.len();
                    if n > 0 {
                        let k = (frac * (picks.len().saturating_sub(1)) as f32).round() as usize;
                        s.hist_sel = Some(picks[k.min(picks.len() - 1)]);
                        redraw(cx);
                    }
                }
            })
            .child(
                canvas(
                    |_, _, _| {},
                    move |b, _, window, cx| {
                        let r = R { x: f32::from(b.origin.x) + 10., y: f32::from(b.origin.y) + 10., w: (f32::from(b.size.width) - 46.).max(10.), h: (f32::from(b.size.height) - 24.).max(10.) };
                        let ch = synk_ui::lcd::chart::Chart::new(0, vec![
                            Series::new(disk.clone(), max1, c_disk, "MB/s").label("ổ đĩa MB/s"),
                            Series::new(nd.clone(), max2, c_net, "Mb/s").label("mạng ↓ Mb/s").no_fill(),
                        ]);
                        synk_ui::lcd::chart::smooth_chart(window, cx, r, &ch.opts(false));
                    },
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
    };
    let legend = div()
        .flex()
        .items_center()
        .gap(px(12.))
        .text_size(px(10.))
        .text_color(p.t3)
        .child("Chọn khoảng rồi bấm vào biểu đồ để xem tiến trình nặng nhất lúc đó");

    let picker = match s.hist_sel {
        Some(i) if i < samples.len() => {
            let sm = &samples[i];
            let mut c = card(cx, &format!("Tại {}", fmt_local(sm.t)), "clock")
                .child(kv(cx, "CPU / RAM", format!("{:.0}% · {} MB", sm.cpu, fnm(sm.ram as u64))))
                .child(kv(cx, "Ổ đĩa", format!("{:.1} MB/s{}", sm.disk, sm.disk_busy.map(|b| format!(" · bận {b:.0}%")).unwrap_or_default())))
                .child(kv(cx, "Mạng", format!("↓ {:.2} Mb/s · ↑ {:.2} Mb/s", sm.net_down, sm.net_up)))
                .child(kv(cx, "GPU / nhiệt", format!(
                    "{} · CPU {} · SSD {}",
                    sm.gpu.map(|g| format!("{g:.0}%")).unwrap_or_else(|| "—".into()),
                    sm.cpu_temp.map(|t| format!("{t:.0}°C")).unwrap_or_else(|| "—".into()),
                    sm.gpu_temp.map(|t| format!("{t:.0}°C")).unwrap_or_else(|| "—".into())
                )));
            if sm.top.is_empty() {
                c = c.child(subhead(cx, "Tiến trình nặng nhất")).child(div().text_size(px(10.5)).text_color(p.t3).child("Mẫu này không có dữ liệu tiến trình."));
            } else {
                c = c.child(subhead(cx, "Tiến trình nặng nhất lúc đó"));
                for (k, tp) in sm.top.iter().enumerate() {
                    c = c.child(kv(cx, &format!("{}. {}", k + 1, tp.name), format!("{:.1}% CPU · {} MB", tp.cpu, fnm(tp.ram as u64))));
                }
            }
            c
        }
        _ => div(),
    };

    head.child(legend).child(chart1).child(chart2).child(picker)
}


/* ============================== Kết nối & cổng ============================== */

fn conn_pane(cx: &App) -> Div {
    let p = &theme(cx).css;
    let s = cx.global::<SysUi>();
    let focus = s.conn_focus.clone();
    let q = s.conn_q.clone();
    let err = s.conn_err.clone();
    let list = netconn::search(&s.conns, &q);
    let total = s.conns.len();
    let head = card(cx, "Kết nối TCP/UDP & cổng đang nghe", "cloud");
    let mut root = div().flex().flex_col().gap(px(10.));
    if let Some(f) = focus {
        let q_on = !q.is_empty();
        let f2 = f.clone();
        let search = div()
            .id("conn-q")
            .flex()
            .items_center()
            .gap(px(7.))
            .h(px(28.))
            .px(px(10.))
            .rounded(px(999.))
            .bg(p.s1)
            .border_1()
            .border_color(p.line)
            .cursor_text()
            .track_focus(&f2)
            .child(icon("cb-search", 13., p.t3))
            .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_size(px(11.)).text_color(if q_on { p.t1 } else { p.t3 }).child(if q_on { q.clone() } else { "Tìm theo số cổng hoặc tên tiến trình…".to_string() }))
            .when(q_on, |d| {
                d.child(
                    div()
                        .id("conn-qclear")
                        .size(px(18.))
                        .rounded(px(9.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(|d| d.bg(p.s3))
                        .child(icon("close-sm", 10., p.t2))
                        .on_click(|_, _, cx| {
                            cx.global_mut::<SysUi>().conn_q.clear();
                            redraw(cx);
                        }),
                )
            })
            .on_click({
                let f = f.clone();
                move |_, window, cx| {
                    window.focus(&f, cx);
                    redraw(cx);
                }
            })
            .on_key_down(move |e, _, cx| {
                let k = &e.keystroke;
                let g = cx.global_mut::<SysUi>();
                match k.key.as_str() {
                    "escape" => g.conn_q.clear(),
                    "backspace" => {
                        g.conn_q.pop();
                    }
                    _ => {
                        if !k.modifiers.control && !k.modifiers.platform && !k.modifiers.alt {
                            if let Some(c) = &k.key_char {
                                if !c.is_empty() && !c.chars().any(char::is_control) {
                                    g.conn_q.push_str(c);
                                }
                            }
                        }
                    }
                }
                redraw(cx);
            });
        root = root.child(card(cx, "Tìm kết nối", "filter").child(search));
    }
    if !err.is_empty() {
        root = root.child(msg_el(cx, &err));
    }
    let shown = list.len().min(100);
    let mut listel = div().flex().flex_col();
    if list.is_empty() {
        listel = listel.child(div().py(px(8.)).text_size(px(11.)).text_color(p.t3).child(if total == 0 { "Đang đọc bảng kết nối…" } else { "Không có kết nối khớp." }));
    }
    for (i, c) in list.iter().take(shown).enumerate() {
        let c1 = c.clone();
        let c2 = c.clone();
        let local = format!("{}:{}", c.local_addr, c.local_port);
        let remote = if c.remote_addr.is_empty() { "—".to_string() } else { format!("{}:{}", c.remote_addr, c.remote_port) };
        let tone = if c.listening { Tone::Ok } else if c.state == "ESTABLISHED" { Tone::Idle } else { Tone::Warn };
        let row = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .py(px(5.))
            .px(px(4.))
            .rounded(px(8.))
            .when(i % 2 == 1, |d| d.bg(alpha(p.s3, 0.35)))
            .child(div().w(px(38.)).flex_none().text_size(px(10.)).font_family(FONT_MONO).font_weight(FontWeight::SEMIBOLD).text_color(p.t2).child(c.proto))
            .child(Pill::new(tone, c.state).small(true))
            .child(div().w(px(180.)).min_w_0().flex_none().overflow_hidden().whitespace_nowrap().text_ellipsis().font_family(FONT_MONO).text_size(px(10.5)).text_color(p.t1).child(local))
            .child(div().text_size(px(10.)).text_color(p.t3).child("→"))
            .child(div().w(px(170.)).min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().font_family(FONT_MONO).text_size(px(10.5)).text_color(p.t2).child(remote))
            .child(div().flex_1().min_w(px(60.)).overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(10.5)).text_color(p.t2).child(format!("{} ({})", if c.process.is_empty() { "—" } else { c.process.as_str() }, c.pid)))
            .when(c.can_close, |d| {
                d.child(Btn::new(("conn-x", i), "Ngắt").ghost().on_click(move |_, _, cx| {
                    cx.global_mut::<SysUi>().conn_confirm = Some(Confirm::CloseTcp(c1.clone()));
                    redraw(cx);
                }))
            })
            .when(c.pid > 0 && c.pid != 4 && !synk_core::closeapp::protected(&c.process), |d| {
                d.child(Btn::new(("conn-k", i), "Tắt").ghost().fg(p.bad).on_click(move |_, _, cx| {
                    cx.global_mut::<SysUi>().conn_confirm = Some(Confirm::KillPid(c2.pid, if c2.process.is_empty() { format!("pid {}", c2.pid) } else { c2.process.clone() }));
                    redraw(cx);
                }))
            });
        listel = listel.child(row);
    }
    let summary = if total == 0 {
        "Đang đọc…".to_string()
    } else {
        format!("{} / {} kết nối · hiện {} · bấm Ngắt chỉ với TCP IPv4; cổng đang nghe thì tắt tiến trình", list.len(), total, shown)
    };
    let body = root.child(head.child(div().pb(px(4.)).text_size(px(10.)).text_color(p.t3).child(summary)).child(listel));
    body
}

/* ============================== Tiến trình & quy tắc ============================== */

fn proc_pane(cx: &App) -> Div {
    let p = &theme(cx).css;
    let s = cx.global::<SysUi>();
    let mut root = div().flex().flex_col().gap(px(10.));
    if !s.proc_err.is_empty() {
        root = root.child(msg_el(cx, &s.proc_err));
    }
    if let Some(ed) = &s.proc_edit {
        let name = ed.name.clone();
        let pid = ed.pid;
        let pri = ed.pri;
        let eco = ed.eco;
        let save = ed.save;
        let labels = ["Thấp", "Dưới BT", "Bình thường", "Trên BT", "Cao"];
        let editor = card(cx, &format!("Đặt cho {} (pid {pid})", if name.is_empty() { "tiến trình" } else { name.as_str() }), "gear")
            .child(div().py(px(6.)).flex().flex_col().gap(px(8.))
                .child(div().flex().items_center().gap(px(10.)).child(div().text_size(px(10.5)).text_color(p.t3).child("Độ ưu tiên")).child(Seg::new("pe-pri", labels, pri).on_pick(|i, _, cx| {
                    if let Some(ed) = cx.global_mut::<SysUi>().proc_edit.as_mut() {
                        ed.pri = i;
                    }
                    redraw(cx);
                })))
                .child(div().flex().items_center().gap(px(10.)).child(div().flex_1().text_size(px(10.5)).text_color(p.t3).child("Chế độ tiết kiệm năng lượng (EcoQoS / efficiency mode — Win 11 22H2+)")).child(Toggle::new("pe-eco", eco).on_toggle(|v, _, cx| {
                    if let Some(ed) = cx.global_mut::<SysUi>().proc_edit.as_mut() {
                        ed.eco = v;
                    }
                    redraw(cx);
                })))
                .child(div().flex().items_center().gap(px(10.)).child(div().flex_1().text_size(px(10.5)).text_color(p.t3).child("Lưu thành quy tắc theo tên exe — tự áp dụng mỗi khi tiến trình khởi động")).child(Toggle::new("pe-save", save).on_toggle(|v, _, cx| {
                    if let Some(ed) = cx.global_mut::<SysUi>().proc_edit.as_mut() {
                        ed.save = v;
                    }
                    redraw(cx);
                })))
                .child(div().flex().items_center().gap(px(8.)).pt(px(4.))
                    .child(Btn::new("pe-apply", "Áp dụng").pri().on_click(move |_, _, cx| {
                        let ed = cx.global_mut::<SysUi>().proc_edit.take();
                        let Some(ed) = ed else { return };
                        let key = procrules::PRIORITIES[ed.pri.min(procrules::PRIORITIES.len() - 1)].0;
                        let (pid, name, eco, save) = (ed.pid, ed.name.clone(), ed.eco, ed.save);
                        let name_w = name.clone();
                        cx.global_mut::<SysUi>().proc_at = None;
                        bg(
                            cx,
                            move || {
                                let r = procrules::apply(pid, key, Some(eco));
                                if save && !name_w.is_empty() {
                                    let _ = procrules::set_rule(&name_w, key, Some(eco));
                                }
                                (r, procrules::snapshot())
                            },
                            move |cx, (r, rows)| {
                                let s = cx.global_mut::<SysUi>();
                                s.procs = rows;
                                s.proc_at = Some(Instant::now());
                                match r {
                                    Ok(()) => {
                                        s.msg = format!("Đã đặt {} · {} · EcoQoS {}", if name.is_empty() { "tiến trình" } else { name.as_str() }, procrules::prio_label(key), if eco { "bật" } else { "tắt" });
                                        s.msg_until = Some(Instant::now() + Duration::from_millis(3500));
                                    }
                                    Err(e) => {
                                        s.msg = e;
                                        s.msg_until = Some(Instant::now() + Duration::from_millis(5000));
                                    }
                                }
                            },
                        );
                        redraw(cx);
                    }))
                    .child(Btn::new("pe-cancel", "Huỷ").on_click(|_, _, cx| {
                        cx.global_mut::<SysUi>().proc_edit = None;
                        redraw(cx);
                    })),
                ));
        root = root.child(editor);
    }
    let card_el = card(cx, "Tiến trình", "pulse");
    let head = div().pb(px(4.)).flex().items_center().gap(px(10.))
        .child(div().flex_1().text_size(px(10.)).text_color(p.t3).child(format!("{} tiến trình · sắp theo CPU · cập nhật 1,5 s khi mở trang", s.procs.len())))
        .child(Btn::new("proc-refresh", "Làm mới").ghost().on_click(|_, _, cx| {
            cx.global_mut::<SysUi>().proc_at = None;
            redraw(cx);
        }));
    let mut rows = div().flex().flex_col().py(px(4.));
    for (i, r) in s.procs.iter().take(80).enumerate() {
        let (pid, name, pri, eco, cpu, ram) = (r.pid, r.name.clone(), r.priority.clone(), r.eco, r.cpu, r.ram);
        let name2 = name.clone();
        let edit_pri = procrules::PRIORITIES.iter().position(|(k, _)| *k == pri).unwrap_or(2);
        rows = rows.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .py(px(4.))
                .px(px(4.))
                .rounded(px(8.))
                .when(i % 2 == 1, |d| d.bg(alpha(p.s3, 0.35)))
                .child(div().w(px(54.)).flex_none().font_family(FONT_MONO).text_size(px(10.)).text_color(p.t3).child(format!("{pid}")))
                .child(div().w(px(200.)).min_w_0().flex_none().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).child(name))
                .child(div().w(px(64.)).flex_none().font_family(FONT_MONO).text_size(px(10.5)).text_color(p.t2).child(format!("{cpu:.1}%")))
                .child(div().w(px(78.)).flex_none().font_family(FONT_MONO).text_size(px(10.5)).text_color(p.t2).child(format!("{} MB", fnm(ram as u64))))
                .child(Pill::new(if pri == "high" { Tone::Warn } else { Tone::Idle }, procrules::prio_label(&pri)).small(true))
                .when(eco, |d| d.child(Pill::new(Tone::Ok, "tiết kiệm").small(true)))
                .child(div().flex_1())
                .child(Btn::new(("proc-set", i), "Đặt…").on_click(move |_, _, cx| {
                    cx.global_mut::<SysUi>().proc_edit = Some(ProcEdit { pid, name: name2.clone(), pri: edit_pri, eco, save: false });
                    redraw(cx);
                })),
        );
    }
    if s.procs.is_empty() {
        rows = rows.child(div().py(px(8.)).text_size(px(11.)).text_color(p.t3).child("Đang đọc danh sách tiến trình…"));
    }
    root.child(card_el.child(head).child(rows))
}

/* ============================== Khởi động & dịch vụ ============================== */

fn boot_pane(cx: &App) -> Div {
    let p = &theme(cx).css;
    let s = cx.global::<SysUi>();
    let mut root = div().flex().flex_col().gap(px(10.));
    if !s.boot_err.is_empty() {
        root = root.child(msg_el(cx, &s.boot_err));
    }
    let head = div().flex().items_center().gap(px(10.))
        .child(div().flex_1().text_size(px(10.)).text_color(p.t3).child("Chương trình khởi động, tác vụ định kỳ (ngoài Microsoft) và dịch vụ ngoài Windows. Thao tác hệ thống có thể cần quyền admin."))
        .child(Btn::new("boot-refresh", "Làm mới").ghost().on_click(|_, _, cx| {
            cx.global_mut::<SysUi>().boot_at = None;
            redraw(cx);
        }));
    root = root.child(head);

    // chương trình khởi động (registry Run + thư mục Startup)
    let mut c1 = card(cx, &format!("Chương trình khởi động ({})", s.boot.len()), "power");
    if s.boot.is_empty() {
        c1 = c1.child(div().text_size(px(10.5)).text_color(p.t3).child("Không có mục khởi động nào."));
    }
    for (i, su) in s.boot.iter().take(80).enumerate() {
        let (id, name, admin, on) = (su.id.clone(), su.name.clone(), su.admin, su.on);
        let name2 = name.clone();
        c1 = c1.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .py(px(4.))
                .child(div().flex_1().min_w_0().flex().flex_col()
                    .child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).overflow_hidden().whitespace_nowrap().text_ellipsis().child(name))
                    .child(div().font_family(FONT_MONO).text_size(px(9.5)).text_color(p.t3).overflow_hidden().whitespace_nowrap().text_ellipsis().child(format!("{} · {}{}", su.publisher, if su.cmd.is_empty() { "—" } else { su.cmd.as_str() }, if admin { " · admin" } else { "" }))))
                .child(Toggle::new(("boot-su", i), on).on_toggle(move |v, _, cx| {
                    let (id, name, admin) = (id.clone(), name2.clone(), admin);
                    cx.global_mut::<SysUi>().boot_at = None;
                    bg(cx, move || (startup::su_set(id, v, admin), startup::su_list()), move |cx, (r, list)| {
                        cx.global_mut::<SysUi>().boot = list;
                        match r {
                            Ok(()) => say(cx, format!("{name}: {} khi khởi động máy", if v { "bật" } else { "tắt" })),
                            Err(e) => say(cx, e),
                        }
                    });
                })),
        );
    }
    root = root.child(c1);

    // tác vụ định kỳ
    let mut c2 = card(cx, &format!("Tác vụ định kỳ ngoài Microsoft ({})", s.tasks.len()), "clock");
    if s.tasks.is_empty() {
        c2 = c2.child(div().text_size(px(10.5)).text_color(p.t3).child("Không có tác vụ ngoài Microsoft (hoặc chưa đọc được)."));
    }
    for (i, t) in s.tasks.iter().take(100).enumerate() {
        let (path, name, folder, on, state) = (t.path.clone(), t.name.clone(), t.folder.clone(), t.on, t.state.clone());
        let path2 = path.clone();
        c2 = c2.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .py(px(4.))
                .child(div().flex_1().min_w_0().flex().flex_col()
                    .child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).overflow_hidden().whitespace_nowrap().text_ellipsis().child(name))
                    .child(div().font_family(FONT_MONO).text_size(px(9.5)).text_color(p.t3).overflow_hidden().whitespace_nowrap().text_ellipsis().child(format!("{folder} · {state}"))))
                .child(Toggle::new(("boot-task", i), on).on_toggle(move |v, _, cx| {
                    let path = path2.clone();
                    let path_w = path.clone();
                    cx.global_mut::<SysUi>().boot_at = None;
                    bg(cx, move || (startup::set_task(&path_w, v), startup::list_tasks()), move |cx, (r, list)| {
                        if let Ok(l) = list {
                            cx.global_mut::<SysUi>().tasks = l;
                        }
                        match r {
                            Ok(()) => say(cx, format!("Tác vụ {} đã {}", path, if v { "bật" } else { "tắt" })),
                            Err(e) => say(cx, e),
                        }
                    });
                })),
        );
    }
    root = root.child(c2);

    // dịch vụ
    let mut c3 = card(cx, &format!("Dịch vụ ngoài Windows ({})", s.svcs.len()), "gear");
    if s.svcs.is_empty() {
        c3 = c3.child(div().text_size(px(10.5)).text_color(p.t3).child("Không thấy dịch vụ ngoài Microsoft (hoặc chưa đọc được)."));
    }
    let start_labels = ["Tự động", "Thủ công", "Tắt"];
    for (i, sv) in s.svcs.iter().take(80).enumerate() {
        let (name, display, state, start, pid, driver) = (sv.name.clone(), sv.display.clone(), sv.state.clone(), sv.start.clone(), sv.pid, sv.driver);
        let running = state == "running";
        // driver (gồm loại Boot / System): chỉ xem. Đổi nhầm là Windows có thể không khởi động được
        let ro = driver || !matches!(start.as_str(), "auto" | "manual" | "disabled");
        let start_vi = match start.as_str() {
            "boot" => "Boot",
            "system" => "System",
            "auto" => "Tự động",
            "manual" => "Thủ công",
            "disabled" => "Tắt",
            _ => "Không rõ",
        };
        let sidx = match start.as_str() {
            "auto" => 0,
            "disabled" => 2,
            _ => 1,
        };
        let name_s = name.clone();
        let name_k = name.clone();
        let (disp_s, disp_k) = (display.clone(), display.clone());
        c3 = c3.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .py(px(4.))
                .child(div().flex_1().min_w_0().flex().flex_col()
                    .child(div().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.t1).overflow_hidden().whitespace_nowrap().text_ellipsis().child(display))
                    .child(div().font_family(FONT_MONO).text_size(px(9.5)).text_color(p.t3).overflow_hidden().whitespace_nowrap().text_ellipsis().child(format!("{name} · {}{} · {}{}", state_vi(&state), if running && pid > 0 { format!(" pid {pid}") } else { String::new() }, if driver { "driver · " } else { "" }, sv.binary))))
                .when(ro, |d| d.child(Pill::new(if running { Tone::Ok } else { Tone::Idle }, format!("{start_vi} · chỉ xem")).small(true)))
                .when(!ro, |d| {
                    d.child(Seg::new(("svc-start", i), start_labels, sidx).on_pick(move |k, _, cx| {
                        if k == sidx {
                            return;
                        }
                        if k == 2 {
                            ask(cx, Confirm::SvcOff(name_s.clone(), disp_s.clone()));
                        } else {
                            set_start(cx, name_s.clone(), k);
                        }
                    }))
                    .child(Toggle::new(("svc-run", i), running).on_toggle(move |v, _, cx| {
                        if v {
                            set_run(cx, name_k.clone(), true);
                        } else {
                            ask(cx, Confirm::SvcStop(name_k.clone(), disp_k.clone()));
                        }
                    }))
                }),
        );
    }
    root.child(c3)
}
