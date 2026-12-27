//! Thiết bị âm thanh của Windows (loa/tai nghe = render, mic = capture): tên, âm lượng, tắt tiếng.
//! Dùng cho phần điều khiển cơ bản (Seiren V3 Chroma, TP35 Pro, phụ kiện bất kỳ) — không cần giao thức hãng.

use serde::Serialize;
use windows::core::{Interface, GUID, PWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::*;

#[derive(Debug, Clone, Serialize)]
pub struct Endpoint {
    /// ID endpoint của Windows (dùng để đặt âm lượng sau này).
    pub id: String,
    /// "Headphones (TP35 Pro)", "Microphone (Razer Seiren V3 Chroma)"…
    pub name: String,
    /// true = mic (capture), false = loa/tai nghe (render).
    pub capture: bool,
    /// 0.0–1.0
    pub volume: f32,
    pub muted: bool,
}

fn take_pwstr(p: PWSTR) -> String {
    let s = unsafe { p.to_string().unwrap_or_default() };
    unsafe { CoTaskMemFree(Some(p.0 as *const _)) };
    s
}

pub(super) fn enumerator() -> windows::core::Result<IMMDeviceEnumerator> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
    }
}

/// Mọi endpoint đang hoạt động.
pub fn list() -> Vec<Endpoint> {
    try_list().unwrap_or_default()
}

/// Như [`list`], nhưng phân biệt "Windows không trả lời" (None) với "không có thiết bị nào".
fn try_list() -> Option<Vec<Endpoint>> {
    let mut out = Vec::new();
    let en = enumerator().ok()?;
    unsafe {
        let col = en.EnumAudioEndpoints(eAll, DEVICE_STATE_ACTIVE).ok()?;
        let n = col.GetCount().ok()?;
        for i in 0..n {
            let dev = col.Item(i).ok()?;
            let id = dev.GetId().map(take_pwstr).unwrap_or_default();
            let name = dev
                .OpenPropertyStore(STGM_READ)
                .and_then(|ps| ps.GetValue(&PKEY_Device_FriendlyName))
                .and_then(|v| PropVariantToStringAlloc(&v))
                .map(take_pwstr)
                .unwrap_or_default();
            let capture = dev
                .cast::<IMMEndpoint>()
                .and_then(|e| e.GetDataFlow())
                .map(|f| f == eCapture)
                .unwrap_or(false);
            let (volume, muted) = match dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                Ok(v) => (v.GetMasterVolumeLevelScalar().unwrap_or(0.0), v.GetMute().map(|m| m.as_bool()).unwrap_or(false)),
                Err(_) => (0.0, false),
            };
            out.push(Endpoint { id, name, capture, volume, muted });
        }
    }
    Some(out)
}

fn volume_of(id: &str) -> windows::core::Result<IAudioEndpointVolume> {
    let en = enumerator()?;
    let w = crate::util::wide(id);
    unsafe { en.GetDevice(windows::core::PCWSTR(w.as_ptr()))?.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) }
}

/// Đặt âm lượng 0.0–1.0 cho endpoint.
pub fn set_volume(id: &str, v: f32) -> windows::core::Result<()> {
    let ev = volume_of(id)?;
    unsafe { ev.SetMasterVolumeLevelScalar(v.clamp(0.0, 1.0), &GUID::zeroed()) }
}

pub fn set_mute(id: &str, on: bool) -> windows::core::Result<()> {
    let ev = volume_of(id)?;
    unsafe { ev.SetMute(on, &GUID::zeroed()) }
}

// ---------------------------------------------------------------- 1.0.18: trang chủ · Âm thanh

/// Một nguồn âm thanh cho trang chủ: như `Endpoint` + đang là mặc định + mức tiếng lúc này (0…1).
#[derive(Debug, Clone, Default)]
pub struct AuDev {
    pub id: String,
    pub name: String,
    pub capture: bool,
    pub volume: f32,
    pub muted: bool,
    pub def: bool,
    pub peak: f32,
}

fn default_id(en: &IMMDeviceEnumerator, flow: EDataFlow) -> String {
    unsafe { en.GetDefaultAudioEndpoint(flow, eConsole).and_then(|d| d.GetId()).map(take_pwstr).unwrap_or_default() }
}

/// Đặt `id` làm thiết bị mặc định (cả 3 vai: console · multimedia · communications) như bấm trong Cài đặt Windows.
/// Windows không công bố API này — dùng IPolicyConfig (giao diện nội bộ mà Cài đặt âm thanh / EarTrumpet / SoundSwitch cùng dùng).
pub fn set_default(id: &str) -> Result<(), String> {
    use windows::core::IUnknown;
    const CLSID_POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    const IID_POLICY: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let unk: IUnknown = CoCreateInstance(&CLSID_POLICY, None, CLSCTX_ALL).map_err(|e| format!("không mở được bộ đổi thiết bị mặc định: {}", e.message()))?;
        let mut p: *mut std::ffi::c_void = std::ptr::null_mut();
        unk.query(&IID_POLICY, &mut p).ok().map_err(|e| format!("Windows này không cho đổi thiết bị mặc định: {}", e.message()))?;
        // vtable: 3 IUnknown + GetMixFormat, GetDeviceFormat, ResetDeviceFormat, SetDeviceFormat, GetProcessingPeriod,
        // SetProcessingPeriod, GetShareMode, SetShareMode, GetPropertyValue, SetPropertyValue → SetDefaultEndpoint ở chỗ 13
        type SetDef = unsafe extern "system" fn(*mut std::ffi::c_void, windows::core::PCWSTR, ERole) -> windows::core::HRESULT;
        type Release = unsafe extern "system" fn(*mut std::ffi::c_void) -> u32;
        let vt = *(p as *const *const usize);
        let f: SetDef = std::mem::transmute(*vt.add(13));
        let w = crate::util::wide(id);
        let mut r = Ok(());
        for role in [eConsole, eMultimedia, eCommunications] {
            if let Err(e) = f(p, windows::core::PCWSTR(w.as_ptr()), role).ok() {
                r = Err(format!("đổi thiết bị mặc định lỗi: {}", e.message()));
            }
        }
        let rel: Release = std::mem::transmute(*vt.add(2));
        rel(p);
        r
    }
}

/// ID loa / tai nghe TP35 khi nó vừa được cắm vào. `seen` = nhịp trước có TP35 không
/// (None = nhịp đầu: đã cắm sẵn thì không tự đổi, tôn trọng lựa chọn đang có).
fn tp35_arrived(seen: &mut Option<bool>, eps: &[Endpoint]) -> Option<String> {
    let id = eps.iter().find(|e| !e.capture && e.name.contains("TP35")).map(|e| e.id.clone());
    let before = seen.replace(id.is_some());
    id.filter(|_| before == Some(false))
}

/// Trạng thái theo dõi TP35 giữa các nhịp.
#[derive(Default)]
pub struct Tp35Watch {
    seen: Option<bool>,
    ticks: u32,
    fails: u8,
}

/// Số nhịp đầu chỉ ghi nhận: lúc máy mới bật, tai nghe đã cắm sẵn có thể hiện ra muộn.
const WARMUP: u32 = 5;

/// Gọi định kỳ từ luồng theo dõi thiết bị: cắm TP35 vào thì chuyển âm thanh mặc định sang nó.
pub fn follow_tp35(w: &mut Tp35Watch) {
    let Some(eps) = try_list() else { return };
    w.ticks = w.ticks.saturating_add(1);
    let before = w.seen;
    let Some(id) = tp35_arrived(&mut w.seen, &eps) else { return };
    if w.ticks <= WARMUP {
        return;
    }
    match set_default(&id) {
        Ok(()) => w.fails = 0,
        // chưa đổi được thì thử lại ở nhịp sau, tối đa 3 lần
        Err(e) => {
            eprintln!("tp35: {e}");
            w.fails += 1;
            if w.fails < 3 {
                w.seen = before;
            } else {
                w.fails = 0;
            }
        }
    }
}

struct Mon {
    list: Vec<AuDev>,
    /// lần cuối giao diện hỏi — quá 3 s không ai hỏi thì luồng theo dõi ngủ
    asked: std::time::Instant,
    running: bool,
    /// đổi gì đó (âm lượng / mặc định) → đọc lại danh sách ngay
    dirty: bool,
}

static MON: std::sync::Mutex<Option<Mon>> = std::sync::Mutex::new(None);

/// Danh sách nguồn âm thanh + mức tiếng sống (luồng nền: mức tiếng 10 lần/giây, danh sách mỗi 2 s).
/// Gọi mỗi khung hình được — chỉ đọc bản chụp; luồng chỉ chạy khi có người hỏi trong 3 s gần nhất.
pub fn monitor() -> Vec<AuDev> {
    let mut g = MON.lock().unwrap_or_else(|e| e.into_inner());
    let m = g.get_or_insert_with(|| Mon { list: vec![], asked: std::time::Instant::now(), running: false, dirty: true });
    m.asked = std::time::Instant::now();
    if !m.running {
        m.running = true;
        std::thread::spawn(mon_loop);
    }
    m.list.clone()
}

/// Đổi xong (âm lượng / tắt tiếng / mặc định): sửa ngay bản chụp cho giao diện khỏi giật về số cũ, rồi đọc lại.
pub fn monitor_patch(id: &str, f: impl Fn(&mut AuDev)) {
    let mut g = MON.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(m) = g.as_mut() {
        for d in m.list.iter_mut().filter(|d| d.id == id) {
            f(d);
        }
        m.dirty = true;
    }
}

fn mon_loop() {
    use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mut meters: Vec<(String, Option<IAudioMeterInformation>)> = vec![];
    let mut last_list = std::time::Instant::now() - std::time::Duration::from_secs(10);
    loop {
        let (idle, dirty) = {
            let g = MON.lock().unwrap_or_else(|e| e.into_inner());
            g.as_ref().map(|m| (m.asked.elapsed() > std::time::Duration::from_secs(3), m.dirty)).unwrap_or((true, false))
        };
        if idle {
            let mut g = MON.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(m) = g.as_mut() {
                m.running = false;
            }
            return;
        }
        if dirty || last_list.elapsed() > std::time::Duration::from_secs(2) {
            last_list = std::time::Instant::now();
            let Ok(en) = enumerator() else { return };
            let (dr, dc) = (default_id(&en, eRender), default_id(&en, eCapture));
            let eps = list();
            meters = eps
                .iter()
                .map(|e| {
                    let w = crate::util::wide(&e.id);
                    let m = unsafe { en.GetDevice(windows::core::PCWSTR(w.as_ptr())).and_then(|d| d.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None)).ok() };
                    (e.id.clone(), m)
                })
                .collect();
            let mut g = MON.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(m) = g.as_mut() {
                let old = std::mem::take(&mut m.list);
                m.list = eps
                    .into_iter()
                    .map(|e| {
                        let def = &e.id == if e.capture { &dc } else { &dr };
                        let peak = old.iter().find(|o| o.id == e.id).map(|o| o.peak).unwrap_or(0.);
                        AuDev { def, peak, id: e.id, name: e.name, capture: e.capture, volume: e.volume, muted: e.muted }
                    })
                    .collect();
                m.dirty = false;
            }
        }
        let peaks: Vec<(String, f32)> = meters.iter().map(|(id, m)| (id.clone(), m.as_ref().and_then(|m| unsafe { m.GetPeakValue().ok() }).unwrap_or(0.))).collect();
        {
            let mut g = MON.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(m) = g.as_mut() {
                for d in m.list.iter_mut() {
                    if let Some((_, p)) = peaks.iter().find(|(id, _)| *id == d.id) {
                        // lên nhanh, xuống từ từ (như đồng hồ VU)
                        d.peak = if *p > d.peak { *p } else { d.peak * 0.75 + p * 0.25 };
                    }
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests_tp35 {
    use super::*;

    fn ep(name: &str, capture: bool) -> Endpoint {
        Endpoint { id: name.into(), name: name.into(), capture, volume: 1.0, muted: false }
    }

    #[test]
    fn switches_only_on_plug() {
        let none = [ep("Speakers (Realtek)", false)];
        let mic_only = [ep("Microphone (TP35 Pro)", true)];
        let with = [ep("Speakers (Realtek)", false), ep("Headphones (TP35 Pro)", false)];
        let mut seen = None;
        assert_eq!(tp35_arrived(&mut seen, &with), None); // already plugged at start
        assert_eq!(tp35_arrived(&mut seen, &with), None);
        assert_eq!(tp35_arrived(&mut seen, &none), None); // unplugged
        assert_eq!(tp35_arrived(&mut seen, &mic_only), None);
        assert_eq!(tp35_arrived(&mut seen, &with).as_deref(), Some("Headphones (TP35 Pro)"));
        assert_eq!(tp35_arrived(&mut seen, &with), None); // user may switch away afterwards
    }
}

#[cfg(test)]
mod tests_mon {
    #[test]
    #[ignore = "cần máy có âm thanh"]
    fn thu_monitor() {
        let _ = super::monitor();
        std::thread::sleep(std::time::Duration::from_millis(1500));
        for d in super::monitor() {
            println!("{} {} vol {:.0} mute {} def {} peak {:.2}", if d.capture { "MIC" } else { "OUT" }, d.name, d.volume * 100., d.muted, d.def, d.peak);
        }
    }
}
