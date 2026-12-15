//! Trạng thái app (Global GPUI): số liệu thật từ synk-core → TrayState của màn khay.
//! Chép cách đổi của bản Svelte: state.svelte.ts `ingest` (Metrics → S, H) và eject.svelte.ts `apply` (State → E).

use gpui_kit::{App, Global, SharedString};
use std::time::Instant;
use synk_core::{eject, metrics};
use synk_ui::screens::tray::{Hist, Phase, TrayState, View};

const N: usize = 60; // 60 điểm × 0,5 s = 30 s
const MB: f64 = 1024. * 1024.;

pub struct Model {
    pub st: TrayState,
    /// lúc nhận nhịp số liệu gần nhất (clock.lastTickAt) — cho độ trượt sóng giữa 2 nhịp
    pub last_tick: Instant,
    ram_total: u64,
    /// true = luồng của nhân P (nhân hiệu năng) theo chỉ số luồng
    p_thread: Vec<bool>,
    pub target: Option<char>,
    // ---- phần riêng cửa sổ chính (GĐ 4)
    pub info: Option<metrics::Static>,
    pub drives: Vec<synk_core::drives::Drive>,
    /// tốc độ / độ bận từng ổ USB (metrics.drive_stats)
    pub drive_stats: Vec<metrics::DriveStat>,
    pub ram_used: u64,
    pub net_u: f32,
    pub net_name: String,
    pub vram_used: Option<u64>,
    pub ej: eject::State,
    /// SMART của ổ đang theo dõi (từ metrics)
    pub smart: Option<synk_core::drive_stats::SmartInfo>,
    /// "Bị chặn · n app" hiện tới lúc này (eject.svelte.ts flashBlocked)
    pub blocked_until: Option<Instant>,
    blocked_seen: u32,
}
impl Global for Model {}

fn zeros() -> Vec<f32> {
    vec![0.; N]
}
fn push(a: &mut Vec<f32>, v: f32) {
    a.push(v);
    if a.len() > N {
        a.remove(0);
    }
}
fn avg(v: &[f32]) -> f32 {
    if v.is_empty() {
        0.
    } else {
        v.iter().sum::<f32>() / v.len() as f32
    }
}

impl Model {
    pub fn new(view: View, wave: usize) -> Self {
        let h = Hist {
            cpu_p: zeros(), cpu_e: zeros(), cpu_t: zeros(), gpu: zeros(), enc: zeros(), gpu_t: zeros(),
            ram: zeros(), ram_t: zeros(), ssd: zeros(), net: zeros(), net_u: zeros(),
        };
        Self {
            st: TrayState {
                cpu: 0., gpu: 0., ram: 0., busy: 0., net_d: 0., speed: 0., read: 0., dirty: 0.,
                cpu_t: None, gpu_t: None, ram_t: None, ssd_t: None, pch_t: None,
                hybrid: false,
                drive: None,
                view,
                h,
                phase: Phase::Live,
                e_name: "".into(),
                e_letter: None,
                note: "".into(),
                err: "".into(),
                ej_text: "Trượt để tháo".into(),
                active: 0,
                run_step: None,
                wave,
                shift: 0.,
                step_ms: metrics::TICK.as_millis() as f32,
            },
            last_tick: Instant::now(),
            ram_total: 0,
            p_thread: vec![],
            target: None,
            info: None,
            drives: vec![],
            drive_stats: vec![],
            ram_used: 0,
            net_u: 0.,
            net_name: String::new(),
            vram_used: None,
            ej: eject::ej_state(),
            smart: None,
            blocked_until: None,
            blocked_seen: u32::MAX,
        }
    }

    /// thông tin tĩnh (sys_info): tổng RAM + phân loại nhân P / E
    pub fn set_info(&mut self, info: &metrics::Static) {
        self.ram_total = info.ram_total;
        let max_eff = info.cores.iter().map(|c| c.eff).max().unwrap_or(0);
        self.st.hybrid = info.cores.iter().any(|c| c.eff != max_eff);
        let mut p = vec![true; info.threads];
        for c in &info.cores {
            for &t in &c.threads {
                if let Some(x) = p.get_mut(t) {
                    *x = c.eff == max_eff;
                }
            }
        }
        self.p_thread = p;
        self.info = Some(info.clone());
    }

    /// state.svelte.ts ingest(m)
    pub fn ingest(&mut self, m: &metrics::Metrics) {
        self.last_tick = Instant::now();
        let st = &mut self.st;
        let (mut p, mut e) = (vec![], vec![]);
        for (i, &u) in m.threads.iter().enumerate() {
            if self.p_thread.get(i).copied().unwrap_or(true) { p.push(u) } else { e.push(u) }
        }
        st.cpu = m.cpu;
        st.ram = if self.ram_total > 0 { (m.ram_used as f64 / self.ram_total as f64 * 100.) as f32 } else { 0. };
        st.gpu = m.gpu.as_ref().map(|g| g.util as f32).unwrap_or(0.);
        st.gpu_t = m.gpu.as_ref().and_then(|g| g.temp).map(|t| t as f32);
        st.cpu_t = m.cpu_temp;
        st.ssd_t = m.ssd_temp;
        self.smart = m.smart.clone();
        st.net_d = (m.net_down / 1e6) as f32;
        let net_u = (m.net_up / 1e6) as f32;
        self.net_u = net_u;
        self.net_name = m.net_name.clone();
        self.ram_used = m.ram_used;
        self.vram_used = m.gpu.as_ref().map(|g| g.vram_used);
        self.drives = m.drives.clone();
        self.drive_stats = m.drive_stats.clone();
        self.target = m.target;
        st.drive = m.drives.iter().find(|d| Some(d.letter) == m.target).map(|d| {
            // state.svelte.ts driveName: product || label || 'Ổ USB'
            let n = [&d.product, &d.label].into_iter().find(|s| !s.is_empty()).cloned().unwrap_or_else(|| "Ổ USB".into());
            (SharedString::from(n), SharedString::from(d.letter.to_string()))
        });
        st.speed = (m.write / MB) as f32;
        st.read = (m.read / MB) as f32;
        st.busy = m.busy.unwrap_or(0.) as f32;
        st.dirty = (m.dirty.unwrap_or(0.) / MB) as f32;

        let h = &mut st.h;
        push(&mut h.cpu_p, avg(&p));
        push(&mut h.cpu_e, avg(&e));
        push(&mut h.cpu_t, st.cpu_t.unwrap_or(0.));
        push(&mut h.gpu, st.gpu);
        push(&mut h.enc, m.gpu.as_ref().map(|g| g.enc as f32).unwrap_or(0.));
        push(&mut h.ram, st.ram);
        push(&mut h.ssd, st.speed);
        push(&mut h.net, st.net_d);
        push(&mut h.net_u, net_u);
        push(&mut h.gpu_t, st.gpu_t.unwrap_or(0.));
    }

    /// eject.svelte.ts apply(s) — phần khay đọc
    pub fn apply_eject(&mut self, s: &eject::State) {
        if self.blocked_seen != u32::MAX && s.blocked > self.blocked_seen {
            self.flash_blocked();
        }
        self.blocked_seen = s.blocked;
        self.ej = s.clone();
        let st = &mut self.st;
        st.phase = match s.phase {
            "ejecting" => Phase::Ejecting,
            "done" => Phase::Done,
            "reconnecting" => Phase::Reconnecting,
            _ => Phase::Live,
        };
        st.e_name = s.name.clone().into();
        st.e_letter = s.letter.map(|l| l.to_string().into());
        st.note = s.note.clone().into();
        if st.active != s.blockers.len() {
            let names: Vec<String> = s.blockers.iter().map(|b| format!("{} ({}, pid {}: {})", b.h.name, b.h.exe, b.h.pid, b.h.why)).collect();
            crate::sys::log(format!("app giu o: {} → {} {:?}", st.active, s.blockers.len(), names));
        }
        st.active = s.blockers.len();
        st.run_step = s.steps.iter().find(|x| x.st == "run").map(|x| x.t.clone().into());
        st.ej_text = match st.phase {
            Phase::Ejecting => "Đang tháo…",
            Phase::Done => "Đã ngắt · rút cáp",
            Phase::Reconnecting => "Đang kết nối…",
            Phase::Live if self.blocked_until.is_some_and(|t| t > Instant::now()) => return,
            Phase::Live if s.cleaning => "Đang dọn…",
            // 09/12: còn app / tiến trình giữ ổ → trượt = tự dọn rồi tháo (ej_clean_eject)
            Phase::Live if !s.blockers.is_empty() => "Trượt để dọn & tháo",
            Phase::Live => "Trượt để tháo",
        }
        .into();
    }

    /// Thả nút trượt khi còn app giữ ổ / Windows từ chối: chữ "Bị chặn · n app" 2,6 s.
    pub fn flash_blocked(&mut self) {
        let n = self.st.active;
        self.st.ej_text = if n > 0 { format!("Bị chặn · {n} app").into() } else { "Bị chặn".into() };
        self.blocked_until = Some(Instant::now() + std::time::Duration::from_millis(2600));
    }
    /// gọi mỗi khung: hết hạn chữ "Bị chặn" → về "Trượt để tháo"
    pub fn tick_blocked(&mut self) {
        if self.blocked_until.is_some_and(|t| t <= Instant::now()) {
            self.blocked_until = None;
            if self.st.phase == Phase::Live {
                self.st.ej_text = if self.st.active > 0 { "Trượt để dọn & tháo" } else { "Trượt để tháo" }.into();
            }
        }
    }
}

pub fn model(cx: &App) -> &Model {
    cx.global::<Model>()
}
