//! Volume Mixer thật của Windows cho Trang chủ: loa mặc định + mỗi app đang mở luồng tiếng (WASAPI session).
//! Luồng nền chỉ chạy khi giao diện đang hỏi (như [`super::audio::monitor`]); giao diện chỉ đọc bản chụp.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::{Interface, GUID, PWSTR};
use windows::Win32::Foundation::S_OK;
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CoTaskMemFree, CLSCTX_ALL};

/// Số cột của dải mức tiếng ở đầu ô Mixer.
pub const BARS: usize = 24;
const TICK: Duration = Duration::from_millis(70);
const RELIST: Duration = Duration::from_millis(1500);
/// Quá lâu không ai hỏi thì luồng nền nghỉ.
const IDLE: Duration = Duration::from_secs(3);
const HOLD: Duration = Duration::from_millis(500);

/// Một app trong bộ trộn. Nhiều luồng của cùng một exe gộp làm một.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MixApp {
    /// tên exe viết thường, hoặc [`SYSTEM`]
    pub key: String,
    pub name: String,
    pub vol: f32,
    pub muted: bool,
    pub peak: f32,
}

/// Khoá của "Âm thanh hệ thống".
pub const SYSTEM: &str = "*system*";

#[derive(Clone, Debug, Default)]
pub struct Mix {
    /// id loa mặc định; rỗng = máy không có loa
    pub out_id: String,
    pub vol: f32,
    pub muted: bool,
    pub apps: Vec<MixApp>,
    /// mức tiếng ra loa gần đây, cũ → mới (0…1)
    pub levels: Vec<f32>,
}

struct Mon {
    mix: Mix,
    asked: Instant,
    running: bool,
    /// vừa đổi bằng tay: giữ số đang hiện, đừng đọc đè số cũ
    held: Option<Instant>,
}

static MON: Mutex<Option<Mon>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Mon) -> R) -> R {
    let mut g = MON.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(|| Mon { mix: Mix { levels: vec![0.; BARS], ..Mix::default() }, asked: Instant::now(), running: false, held: None }))
}

/// Bản chụp mới nhất; gọi mỗi khung hình được.
pub fn monitor() -> Mix {
    with(|m| {
        m.asked = Instant::now();
        if !m.running {
            m.running = true;
            std::thread::spawn(run);
        }
        m.mix.clone()
    })
}

/// Lệnh từ giao diện. `None` = loa mặc định, còn lại là [`MixApp::key`].
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Vol(Option<String>, f32),
    Mute(Option<String>, bool),
}

impl Cmd {
    fn target(&self) -> (&Option<String>, bool) {
        match self {
            Cmd::Vol(k, _) => (k, true),
            Cmd::Mute(k, _) => (k, false),
        }
    }
}

/// Đổi âm lượng / tắt tiếng. Trả về ngay: bản chụp đổi trước, một luồng riêng gửi cho Windows theo đúng thứ tự.
pub fn send(c: Cmd) {
    static TX: Mutex<Option<std::sync::mpsc::Sender<Cmd>>> = Mutex::new(None);
    with(|m| {
        m.held = Some(Instant::now());
        show(&mut m.mix, &c);
    });
    let mut g = TX.lock().unwrap_or_else(|e| e.into_inner());
    let tx = g.get_or_insert_with(|| {
        let (tx, rx) = std::sync::mpsc::channel::<Cmd>();
        std::thread::spawn(move || {
            while let Ok(first) = rx.recv() {
                for c in latest(std::iter::once(first).chain(rx.try_iter())) {
                    apply(&c);
                }
            }
        });
        tx
    });
    let _ = tx.send(c);
}

/// Kéo núm sinh hàng chục lệnh mỗi giây: chỉ giữ lệnh cuối của từng nơi.
fn latest(cmds: impl Iterator<Item = Cmd>) -> Vec<Cmd> {
    let mut out: Vec<Cmd> = Vec::new();
    for c in cmds {
        out.retain(|o| o.target() != c.target());
        out.push(c);
    }
    out
}

/// Kéo khỏi 0 thì tự bật tiếng, như thanh âm lượng của Windows.
fn show(m: &mut Mix, c: &Cmd) {
    let (vol, muted) = match c.target().0 {
        None => (&mut m.vol, &mut m.muted),
        Some(k) => match m.apps.iter_mut().find(|a| a.key == *k) {
            Some(a) => (&mut a.vol, &mut a.muted),
            None => return,
        },
    };
    match c {
        Cmd::Vol(_, v) => {
            *vol = v.clamp(0., 1.);
            *muted &= *v <= 0.;
        }
        Cmd::Mute(_, on) => *muted = *on,
    }
}

fn apply(c: &Cmd) {
    let Ok(o) = Out::open() else { return };
    let none = GUID::zeroed();
    unsafe {
        match c {
            Cmd::Vol(None, v) => {
                let _ = o.vol.SetMasterVolumeLevelScalar(v.clamp(0., 1.), &none);
                if *v > 0. {
                    let _ = o.vol.SetMute(false, &none);
                }
            }
            Cmd::Mute(None, on) => {
                let _ = o.vol.SetMute(*on, &none);
            }
            Cmd::Vol(Some(k), _) | Cmd::Mute(Some(k), _) => {
                for s in o.sessions(&mut HashMap::new()).iter().filter(|s| s.key == *k) {
                    match c {
                        Cmd::Vol(_, v) => {
                            let _ = s.vol.SetMasterVolume(v.clamp(0., 1.), &none);
                            if *v > 0. {
                                let _ = s.vol.SetMute(false, &none);
                            }
                        }
                        Cmd::Mute(_, on) => {
                            let _ = s.vol.SetMute(*on, &none);
                        }
                    }
                }
            }
        }
    }
}

struct Session {
    key: String,
    name: String,
    vol: ISimpleAudioVolume,
    meter: Option<IAudioMeterInformation>,
}

struct Out {
    id: String,
    dev: IMMDevice,
    vol: IAudioEndpointVolume,
    meter: IAudioMeterInformation,
}

impl Out {
    fn open() -> windows::core::Result<Self> {
        unsafe {
            let dev = super::audio::enumerator()?.GetDefaultAudioEndpoint(eRender, eConsole)?;
            Ok(Self { id: take(dev.GetId()?), vol: dev.Activate(CLSCTX_ALL, None)?, meter: dev.Activate(CLSCTX_ALL, None)?, dev })
        }
    }

    /// `names`: exe → tên hiển thị, giữ giữa các lần đọc vì phải mở file exe.
    fn sessions(&self, names: &mut HashMap<String, String>) -> Vec<Session> {
        let mut out = Vec::new();
        let list = unsafe { self.dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).and_then(|m| m.GetSessionEnumerator()) };
        let Ok(list) = list else { return out };
        let n = unsafe { list.GetCount() }.unwrap_or(0);
        for i in 0..n {
            let Ok(c) = (unsafe { list.GetSession(i) }).and_then(|c| c.cast::<IAudioSessionControl2>()) else { continue };
            if unsafe { c.GetState() }.is_ok_and(|s| s == AudioSessionStateExpired) {
                continue;
            }
            let Ok(vol) = c.cast::<ISimpleAudioVolume>() else { continue };
            let (key, name) = if unsafe { c.IsSystemSoundsSession() } == S_OK {
                (SYSTEM.to_string(), "Âm thanh hệ thống".to_string())
            } else {
                let Some(exe) = unsafe { c.GetProcessId() }.ok().and_then(exe_of) else { continue };
                let file = exe.rsplit('\\').next().unwrap_or(&exe).to_lowercase();
                let name = names
                    .entry(file.clone())
                    .or_insert_with(|| {
                        let p = std::path::Path::new(&exe);
                        crate::util::ver_str(p, "FileDescription").filter(|d| d.len() > 2).unwrap_or_else(|| p.file_stem().unwrap_or_default().to_string_lossy().into_owned())
                    })
                    .clone();
                (file, name)
            };
            out.push(Session { key, name, vol, meter: c.cast().ok() });
        }
        out
    }
}

fn take(p: PWSTR) -> String {
    unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

fn exe_of(pid: u32) -> Option<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(h);
        r.ok().map(|_| String::from_utf16_lossy(&b[..n as usize]))
    }
}

/// Gộp các luồng cùng app: tiếng lấy mức to nhất, chỉ coi là tắt khi mọi luồng đều tắt. Hệ thống đứng đầu, còn lại theo tên.
fn merge(items: impl IntoIterator<Item = MixApp>) -> Vec<MixApp> {
    let mut out: Vec<MixApp> = Vec::new();
    for a in items {
        match out.iter_mut().find(|o| o.key == a.key) {
            Some(o) => {
                o.vol = o.vol.max(a.vol);
                o.peak = o.peak.max(a.peak);
                o.muted &= a.muted;
            }
            None => out.push(a),
        }
    }
    out.sort_by_cached_key(|a| (a.key != SYSTEM, a.name.to_lowercase()));
    out
}

/// Lên nhanh, xuống từ từ như đồng hồ VU.
fn ease(old: f32, new: f32) -> f32 {
    if new > old { new } else { old * 0.7 + new * 0.3 }
}

fn run() {
    let mut names = HashMap::new();
    let mut open: Option<(Out, Vec<Session>)> = None;
    let mut listed: Option<Instant> = None;
    loop {
        let stop = with(|m| {
            let idle = m.asked.elapsed() > IDLE;
            m.running = !idle;
            idle
        });
        if stop {
            return;
        }
        if listed.is_none_or(|t| t.elapsed() > RELIST) {
            listed = Some(Instant::now());
            // mở lại từ đầu: người dùng có thể vừa đổi loa mặc định hoặc mở app mới
            open = Out::open().ok().map(|o| {
                let s = o.sessions(&mut names);
                (o, s)
            });
        }
        let now = open.as_ref().map(|(o, list)| unsafe {
            let level = o.meter.GetPeakValue().unwrap_or(0.);
            let apps = merge(list.iter().map(|s| MixApp {
                key: s.key.clone(),
                name: s.name.clone(),
                vol: s.vol.GetMasterVolume().unwrap_or(1.),
                muted: s.vol.GetMute().is_ok_and(|m| m.as_bool()),
                peak: s.meter.as_ref().and_then(|m| m.GetPeakValue().ok()).unwrap_or(0.),
            }));
            (o.id.clone(), o.vol.GetMasterVolumeLevelScalar().unwrap_or(0.), o.vol.GetMute().is_ok_and(|m| m.as_bool()), level, apps)
        });
        with(|m| {
            let x = &mut m.mix;
            let Some((id, vol, muted, level, mut apps)) = now else {
                *x = Mix { levels: vec![0.; BARS], ..Mix::default() };
                return;
            };
            let held = m.held.is_some_and(|t| t.elapsed() < HOLD);
            for a in &mut apps {
                let Some(old) = x.apps.iter().find(|o| o.key == a.key) else { continue };
                a.peak = ease(old.peak, a.peak);
                if held {
                    (a.vol, a.muted) = (old.vol, old.muted);
                }
            }
            let (vol, muted) = if held && x.out_id == id { (x.vol, x.muted) } else { (vol, muted) };
            x.levels.remove(0);
            x.levels.push(if muted { 0. } else { level });
            (x.out_id, x.vol, x.muted, x.apps) = (id, vol, muted, apps);
        });
        std::thread::sleep(TICK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(key: &str, name: &str, vol: f32, muted: bool, peak: f32) -> MixApp {
        MixApp { key: key.into(), name: name.into(), vol, muted, peak }
    }

    #[test]
    fn sessions_of_one_exe_become_one_row() {
        let v = merge([app("chrome.exe", "Chrome", 0.4, true, 0.1), app(SYSTEM, "Hệ thống", 1., false, 0.), app("chrome.exe", "Chrome", 0.8, false, 0.5), app("a.exe", "app", 1., true, 0.)]);
        assert_eq!(v.iter().map(|a| a.key.as_str()).collect::<Vec<_>>(), [SYSTEM, "a.exe", "chrome.exe"]);
        assert_eq!((v[2].vol, v[2].muted, v[2].peak), (0.8, false, 0.5));
        assert!(v[1].muted);
    }

    #[test]
    fn dragging_keeps_only_the_last_value_per_target() {
        let a = || Some("a.exe".to_string());
        let v = latest([Cmd::Vol(None, 0.1), Cmd::Vol(a(), 0.2), Cmd::Vol(None, 0.3), Cmd::Mute(None, true)].into_iter());
        assert_eq!(v, [Cmd::Vol(a(), 0.2), Cmd::Vol(None, 0.3), Cmd::Mute(None, true)]);
    }

    #[test]
    fn raising_the_volume_unmutes() {
        let mut m = Mix { muted: true, apps: vec![app("a.exe", "A", 0.5, true, 0.)], ..Mix::default() };
        show(&mut m, &Cmd::Vol(Some("a.exe".into()), 0.8));
        assert_eq!((m.apps[0].vol, m.apps[0].muted, m.muted), (0.8, false, true));
        show(&mut m, &Cmd::Vol(None, 0.));
        assert!(m.muted);
        show(&mut m, &Cmd::Vol(Some("gone.exe".into()), 1.));
    }

    #[test]
    fn meter_jumps_up_and_falls_slowly() {
        assert_eq!(ease(0.2, 0.9), 0.9);
        assert!(ease(0.9, 0.) > 0.5);
    }

    #[test]
    #[ignore = "cần máy có âm thanh"]
    fn thu_mixer() {
        monitor();
        std::thread::sleep(Duration::from_millis(900));
        let m = monitor();
        println!("loa {} vol {:.2} mute {} {:?}", m.out_id, m.vol, m.muted, m.levels);
        m.apps.iter().for_each(|a| println!("{a:?}"));
    }
}
