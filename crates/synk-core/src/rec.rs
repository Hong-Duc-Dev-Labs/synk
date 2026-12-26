//! Quay màn hình (port từ rec.rs của 0.9.0, bỏ phần Tauri): Windows.Graphics.Capture → staging → Media Foundation
//! Sink Writer (H.264 + AAC) + WASAPI loopback / micro. Một luồng làm hết. Giao diện (thanh quay, viền vùng) do vỏ GPUI lo:
//! gọi [`start`] / [`stop`] / [`cancel`], hỏi [`state`]; hết quay thì `on_end` được gọi (đường dẫn file, None = bỏ).
//! Ảnh nhỏ cho lịch sử: <thư mục lưu>\.thumbs\<tên>.mp4.raw = u32 rộng, u32 cao, u32 thời lượng ms, rồi BGRA.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use serde::Serialize;
use windows::core::{Interface, HSTRING, PCWSTR};
use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Foundation::{HMODULE, POINT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

static ON: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);
/// thời điểm bắt đầu (ms từ 1970), 0 = không quay
static SINCE: AtomicU64 = AtomicU64::new(0);
static OPTS: Mutex<Opts> = Mutex::new(Opts { fps: 30, audio: true, mic: false });
static LV_SYS: AtomicU32 = AtomicU32::new(0);
static LV_MIC: AtomicU32 = AtomicU32::new(0);
static METER_ON: AtomicBool = AtomicBool::new(false);
static METER_AT: AtomicU64 = AtomicU64::new(0);
static MIC_ERR: Mutex<String> = Mutex::new(String::new());
static LAST_ERR: Mutex<String> = Mutex::new(String::new());
/// bấm Huỷ → xoá file
static CANCEL: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy)]
struct Opts {
    fps: u32,
    audio: bool,
    mic: bool,
}

#[derive(Serialize, Clone)]
pub struct RecState {
    pub on: bool,
    pub since: u64,
    pub fps: u32,
    pub audio: bool,
    pub mic: bool,
    pub mic_err: String,
    pub err: String,
}

pub fn state() -> RecState {
    let o = *OPTS.lock().unwrap();
    RecState { on: ON.load(Ordering::SeqCst), since: SINCE.load(Ordering::SeqCst), fps: o.fps, audio: o.audio, mic: o.mic, mic_err: MIC_ERR.lock().unwrap().clone(), err: LAST_ERR.lock().unwrap().clone() }
}

/// đổi cài đặt; tiếng máy / micro áp dụng ngay cả giữa lượt quay, số khung hình thì từ lượt sau
pub fn set_opts(fps: Option<u32>, audio: Option<bool>, mic: Option<bool>) -> RecState {
    {
        let mut o = OPTS.lock().unwrap();
        if let Some(f) = fps {
            o.fps = if f >= 50 { 60 } else { 30 };
        }
        if let Some(a) = audio {
            o.audio = a;
        }
        if let Some(m) = mic {
            o.mic = m;
            if !m {
                MIC_ERR.lock().unwrap().clear();
            }
        }
    }
    state()
}

pub fn is_on() -> bool {
    ON.load(Ordering::SeqCst)
}

pub fn stop() {
    STOP.store(true, Ordering::SeqCst);
}

/// Lượt quay gần nhất kết thúc vì người dùng bỏ video.
static DROPPED: AtomicBool = AtomicBool::new(false);
pub fn dropped() -> bool {
    DROPPED.load(Ordering::SeqCst)
}

static LAST_FILE: Mutex<Option<PathBuf>> = Mutex::new(None);
static CURRENT: Mutex<Option<PathBuf>> = Mutex::new(None);
/// The video being written right now, not yet playable.
pub fn recording() -> Option<PathBuf> {
    CURRENT.lock().unwrap().clone()
}
/// The video kept by the latest run; set before [`is_on`] turns false.
pub fn last_file() -> Option<PathBuf> {
    LAST_FILE.lock().unwrap().clone()
}

/// Bỏ video: dừng và đưa file vừa quay vào Thùng rác
pub fn cancel() {
    CANCEL.store(true, Ordering::SeqCst);
    STOP.store(true, Ordering::SeqCst);
}

/// Bắt đầu quay. `region` = vùng (x, y, rộng, cao — px vật lý, toạ độ màn hình ảo), None = cả màn có con trỏ.
/// `on_end(Some(file))` khi quay xong và file hợp lệ; `on_end(None)` khi huỷ / lỗi (lỗi ở `state().err`).
pub fn start(region: Option<[i32; 4]>, on_end: impl FnOnce(Option<PathBuf>) + Send + 'static) {
    if ON.swap(true, Ordering::SeqCst) {
        return;
    }
    STOP.store(false, Ordering::SeqCst);
    CANCEL.store(false, Ordering::SeqCst);
    LAST_ERR.lock().unwrap().clear();
    let opts = *OPTS.lock().unwrap();
    std::thread::Builder::new()
        .name("synk-rec".into())
        .spawn(move || {
            let file = new_file();
            *CURRENT.lock().unwrap() = Some(file.clone());
            SINCE.store(now_ms(), Ordering::SeqCst);
            let r = unsafe { record(&file, opts, region) };
            SINCE.store(0, Ordering::SeqCst);
            let cancelled = CANCEL.swap(false, Ordering::SeqCst);
            let keep = match r {
                Ok(ms) if !cancelled && ms > 300 => true,
                Ok(_) if cancelled => false,
                Ok(_) => {
                    *LAST_ERR.lock().unwrap() = "video quá ngắn".into();
                    false
                }
                Err(e) => {
                    *LAST_ERR.lock().unwrap() = e;
                    false
                }
            };
            DROPPED.store(cancelled, Ordering::SeqCst);
            if !keep {
                // người dùng bỏ → Thùng rác (lỡ tay còn lấy lại được); quay lỗi / quá ngắn → xoá
                if !cancelled || crate::cleanup::cl_recycle(file.display().to_string()).is_err() {
                    let _ = std::fs::remove_file(&file);
                }
                let _ = std::fs::remove_file(thumb_of(&file));
            }
            *CURRENT.lock().unwrap() = None;
            *LAST_FILE.lock().unwrap() = keep.then(|| file.clone());
            // tắt cờ sau cùng: giao diện thấy hết quay là đọc được ngay kết quả đúng (lưu / bỏ / lỗi)
            ON.store(false, Ordering::SeqCst);
            on_end(keep.then_some(file));
        })
        .ok();
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn new_file() -> PathBuf {
    let d = crate::settings::save_dir();
    let _ = std::fs::create_dir_all(&d);
    let base = format!("S.ynk_{}", crate::cleanup::chrono_now().replace(':', "-").replace(' ', "_"));
    let mut p = d.join(format!("{base}.mp4"));
    let mut i = 2;
    while p.exists() {
        p = d.join(format!("{base}_{i}.mp4"));
        i += 1;
    }
    p
}

pub fn thumb_of(file: &std::path::Path) -> PathBuf {
    let n = file.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    crate::settings::save_dir().join(".thumbs").join(format!("{n}.raw"))
}

fn e2s(what: &str, e: windows::core::Error) -> String {
    format!("{what}: {} (0x{:08X})", e.message(), e.code().0 as u32)
}

/* ------------------------------ âm thanh: loa (loopback) + micro ------------------------------ */
/* 0.7.1: mỗi nguồn đọc gói WASAPI → stereo f32 ở tần số đầu ra (nội suy tuyến tính nếu khác) → hàng đợi riêng.
   Bộ trộn chạy theo đồng hồ thật: mỗi nhịp lấy đủ số mẫu cần, nguồn thiếu (im lặng / chưa có gói) = 0,
   nguồn dư quá 0,4 s (lệch đồng hồ) thì bỏ phần cũ → tiếng luôn khớp hình. */

struct Src {
    client: IAudioClient,
    cap: IAudioCaptureClient,
    ch: usize,
    float: bool,
    bits: u16,
    rate: u32,
    q: std::collections::VecDeque<f32>,
    step: f64,
    t: f64,
    prev: [f32; 2],
    mic: bool,
}

unsafe fn open_src(mic: bool) -> Result<Src, String> {
    let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e2s("MMDeviceEnumerator", e))?;
    let dev = en
        .GetDefaultAudioEndpoint(if mic { eCapture } else { eRender }, eConsole)
        .map_err(|e| e2s(if mic { "không thấy micro" } else { "loa mặc định" }, e))?;
    let client: IAudioClient = dev.Activate(CLSCTX_ALL, None).map_err(|e| e2s("IAudioClient", e))?;
    let fmt = client.GetMixFormat().map_err(|e| e2s("GetMixFormat", e))?;
    let wf = *fmt;
    let mut float = wf.wFormatTag as u32 == 3; // WAVE_FORMAT_IEEE_FLOAT
    if wf.wFormatTag == 0xFFFE {
        let ext = *(fmt as *const WAVEFORMATEXTENSIBLE);
        let sub = ext.SubFormat; // trường của struct packed: chép ra trước khi so sánh
        float = sub == windows::Win32::Media::Multimedia::KSDATAFORMAT_SUBTYPE_IEEE_FLOAT;
    }
    let flags = if mic { 0 } else { AUDCLNT_STREAMFLAGS_LOOPBACK };
    let r = client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 10_000_000, 0, fmt, None);
    CoTaskMemFree(Some(fmt as *const _));
    r.map_err(|e| e2s(if mic { "mở micro (kiểm tra Cài đặt › Quyền riêng tư › Micro)" } else { "khởi tạo loopback" }, e))?;
    let cap: IAudioCaptureClient = client.GetService().map_err(|e| e2s("IAudioCaptureClient", e))?;
    Ok(Src { client, cap, ch: (wf.nChannels as usize).max(1), float, bits: wf.wBitsPerSample, rate: wf.nSamplesPerSec, q: Default::default(), step: 1.0, t: 0.0, prev: [0.0; 2], mic })
}

impl Src {
    fn set_out(&mut self, out_rate: u32) {
        self.step = self.rate as f64 / out_rate as f64;
    }
    fn put(&mut self, fr: [f32; 2]) {
        if (self.step - 1.0).abs() < 1e-9 {
            self.q.push_back(fr[0]);
            self.q.push_back(fr[1]);
            return;
        }
        while self.t <= 1.0 {
            let k = self.t as f32;
            self.q.push_back(self.prev[0] + (fr[0] - self.prev[0]) * k);
            self.q.push_back(self.prev[1] + (fr[1] - self.prev[1]) * k);
            self.t += self.step;
        }
        self.t -= 1.0;
        self.prev = fr;
    }
    /// đọc hết gói đang có vào hàng đợi; trả về đỉnh âm (0..1) của đợt này
    unsafe fn drain(&mut self) -> f32 {
        let mut peak = 0f32;
        while let Ok(n) = self.cap.GetNextPacketSize() {
            if n == 0 {
                break;
            }
            let mut data = std::ptr::null_mut();
            let mut frames = 0u32;
            let mut flags = 0u32;
            if self.cap.GetBuffer(&mut data, &mut frames, &mut flags, None, None).is_err() {
                break;
            }
            let silent = flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0;
            for f in 0..frames as usize {
                let mut fr = [0f32; 2];
                if !silent {
                    for (c, v) in fr.iter_mut().enumerate() {
                        let i = f * self.ch + c.min(self.ch - 1);
                        *v = if self.float {
                            *(data as *const f32).add(i)
                        } else if self.bits == 16 {
                            *(data as *const i16).add(i) as f32 / 32768.0
                        } else if self.bits == 32 {
                            *(data as *const i32).add(i) as f32 / 2_147_483_648.0
                        } else {
                            0.0
                        };
                    }
                }
                peak = peak.max(fr[0].abs()).max(fr[1].abs());
                self.put(fr);
            }
            let _ = self.cap.ReleaseBuffer(frames);
        }
        let lv = if self.mic { &LV_MIC } else { &LV_SYS };
        lv.fetch_max(peak.min(1.0).to_bits(), Ordering::Relaxed); // f32 dương: so bit = so giá trị
        peak
    }
}

/// mức âm đỉnh kể từ lần hỏi trước [tiếng máy, micro] (0..1). Gọi định kỳ khi đang hiện thanh đo.
pub fn levels() -> [f32; 2] {
    METER_AT.store(now_ms(), Ordering::SeqCst);
    [f32::from_bits(LV_SYS.swap(0, Ordering::Relaxed)), f32::from_bits(LV_MIC.swap(0, Ordering::Relaxed))]
}

/// bật/tắt luồng đo âm (bảng "Bắt đầu" của lớp phủ). Đang quay thì vòng quay tự cập nhật mức âm.
pub fn meter(on: bool) -> RecState {
    METER_AT.store(now_ms(), Ordering::SeqCst);
    if on && !METER_ON.swap(true, Ordering::SeqCst) {
        std::thread::Builder::new()
            .name("synk-meter".into())
            .spawn(|| unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let mut sys: Option<Src> = None;
                let mut mic: Option<Src> = None;
                let mut tried = (false, false);
                while METER_ON.load(Ordering::SeqCst) && !ON.load(Ordering::SeqCst) && now_ms().saturating_sub(METER_AT.load(Ordering::SeqCst)) < 3000 {
                    let o = *OPTS.lock().unwrap();
                    // mở / đóng theo công tắc hiện tại (micro chỉ mở khi bật — đèn micro của Windows không sáng oan)
                    if o.audio != tried.0 {
                        tried.0 = o.audio;
                        sys = if o.audio { open_src(false).ok() } else { None };
                        if let Some(s) = &sys {
                            let _ = s.client.Start();
                        }
                    }
                    if o.mic != tried.1 {
                        tried.1 = o.mic;
                        mic = None;
                        if o.mic {
                            match open_src(true) {
                                Ok(m) => {
                                    let _ = m.client.Start();
                                    MIC_ERR.lock().unwrap().clear();
                                    mic = Some(m);
                                }
                                Err(e) => *MIC_ERR.lock().unwrap() = e,
                            }
                        }
                    }
                    for s in [&mut sys, &mut mic].into_iter().flatten() {
                        s.drain();
                        s.q.clear();
                    }
                    std::thread::sleep(Duration::from_millis(30));
                }
                for s in [&sys, &mic].into_iter().flatten() {
                    let _ = s.client.Stop();
                }
                METER_ON.store(false, Ordering::SeqCst);
            })
            .ok();
    } else if !on {
        METER_ON.store(false, Ordering::SeqCst);
    }
    state()
}

/* ------------------------------ Media Foundation ------------------------------ */

unsafe fn media_type() -> Result<IMFMediaType, String> {
    MFCreateMediaType().map_err(|e| e2s("MFCreateMediaType", e))
}
fn pack(a: u32, b: u32) -> u64 {
    ((a as u64) << 32) | b as u64
}

unsafe fn writer(file: &std::path::Path, w: u32, h: u32, fps: u32, audio_rate: Option<u32>) -> Result<(IMFSinkWriter, u32, Option<u32>), String> {
    let mut attr: Option<IMFAttributes> = None;
    MFCreateAttributes(&mut attr, 2).map_err(|e| e2s("MFCreateAttributes", e))?;
    let attr = attr.ok_or("MFCreateAttributes")?;
    let _ = attr.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1);
    let _ = attr.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1);
    let path = HSTRING::from(file.as_os_str());
    let sw = MFCreateSinkWriterFromURL(PCWSTR(path.as_ptr()), None, &attr).map_err(|e| e2s("tạo file MP4", e))?;

    // video: H.264, bitrate ~0,08 bit/điểm ảnh/khung (4K30 ≈ 20 Mbps), tối đa 40 Mbps
    let br = ((w as u64 * h as u64 * fps as u64) / 12).clamp(2_000_000, 40_000_000) as u32;
    let out = media_type()?;
    out.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(|e| e2s("type", e))?;
    out.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264).map_err(|e| e2s("type", e))?;
    out.SetUINT32(&MF_MT_AVG_BITRATE, br).map_err(|e| e2s("type", e))?;
    out.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32).map_err(|e| e2s("type", e))?;
    out.SetUINT64(&MF_MT_FRAME_SIZE, pack(w, h)).map_err(|e| e2s("type", e))?;
    out.SetUINT64(&MF_MT_FRAME_RATE, pack(fps, 1)).map_err(|e| e2s("type", e))?;
    out.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack(1, 1)).map_err(|e| e2s("type", e))?;
    out.SetUINT32(&MF_MT_MPEG2_PROFILE, 100).map_err(|e| e2s("type", e))?; // High
    let vs = sw.AddStream(&out).map_err(|e| e2s("luồng H.264", e))?;

    let inp = media_type()?;
    inp.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(|e| e2s("type", e))?;
    inp.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).map_err(|e| e2s("type", e))?;
    inp.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32).map_err(|e| e2s("type", e))?;
    inp.SetUINT64(&MF_MT_FRAME_SIZE, pack(w, h)).map_err(|e| e2s("type", e))?;
    inp.SetUINT64(&MF_MT_FRAME_RATE, pack(fps, 1)).map_err(|e| e2s("type", e))?;
    inp.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack(1, 1)).map_err(|e| e2s("type", e))?;
    inp.SetUINT32(&MF_MT_DEFAULT_STRIDE, w * 4).map_err(|e| e2s("type", e))?; // từ trên xuống
    sw.SetInputMediaType(vs, &inp, None).map_err(|e| e2s("bộ mã hoá H.264 không nhận khung RGB32", e))?;

    let mut aus = None;
    if let Some(rate) = audio_rate {
        let a = (|| -> Result<u32, String> {
            let o = media_type()?;
            o.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio).map_err(|e| e2s("type", e))?;
            o.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_AAC).map_err(|e| e2s("type", e))?;
            o.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, rate).map_err(|e| e2s("type", e))?;
            o.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2).map_err(|e| e2s("type", e))?;
            o.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16).map_err(|e| e2s("type", e))?;
            o.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 24_000).map_err(|e| e2s("type", e))?; // 192 kbps
            let s = sw.AddStream(&o).map_err(|e| e2s("luồng AAC", e))?;
            let i = media_type()?;
            i.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio).map_err(|e| e2s("type", e))?;
            i.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM).map_err(|e| e2s("type", e))?;
            i.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, rate).map_err(|e| e2s("type", e))?;
            i.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2).map_err(|e| e2s("type", e))?;
            i.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16).map_err(|e| e2s("type", e))?;
            i.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4).map_err(|e| e2s("type", e))?;
            i.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, rate * 4).map_err(|e| e2s("type", e))?;
            i.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1).map_err(|e| e2s("type", e))?;
            sw.SetInputMediaType(s, &i, None).map_err(|e| e2s("bộ mã hoá AAC", e))?;
            Ok(s)
        })();
        aus = a.ok(); // AAC lỗi → vẫn quay hình, không tiếng
    }
    sw.BeginWriting().map_err(|e| e2s("BeginWriting", e))?;
    Ok((sw, vs, aus))
}

unsafe fn sample(bytes: &[u8], time: i64, dur: i64) -> Result<IMFSample, String> {
    let buf = MFCreateMemoryBuffer(bytes.len() as u32).map_err(|e| e2s("MFCreateMemoryBuffer", e))?;
    let mut p = std::ptr::null_mut();
    buf.Lock(&mut p, None, None).map_err(|e| e2s("Lock", e))?;
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
    let _ = buf.Unlock();
    buf.SetCurrentLength(bytes.len() as u32).map_err(|e| e2s("SetCurrentLength", e))?;
    let s = MFCreateSample().map_err(|e| e2s("MFCreateSample", e))?;
    s.AddBuffer(&buf).map_err(|e| e2s("AddBuffer", e))?;
    s.SetSampleTime(time).map_err(|e| e2s("SetSampleTime", e))?;
    s.SetSampleDuration(dur).map_err(|e| e2s("SetSampleDuration", e))?;
    Ok(s)
}

/* ------------------------------ lượt quay ------------------------------ */

/// Bật / tắt nguồn giữa lượt quay theo công tắc trên thẻ quay. Nguồn tắt thì đóng hẳn (đèn micro của Windows tắt theo).
/// `lag` khung im lặng được đệm trước để nguồn mới khớp nhịp với các nguồn đang trễ sẵn.
unsafe fn sync_srcs(srcs: &mut Vec<Src>, seen: &mut (bool, bool), out_rate: u32, lag: u64) {
    let o = *OPTS.lock().unwrap();
    for (mic, want, had) in [(false, o.audio, &mut seen.0), (true, o.mic, &mut seen.1)] {
        if want == *had {
            continue;
        }
        *had = want;
        if let Some(i) = srcs.iter().position(|s| s.mic == mic) {
            let _ = srcs.remove(i).client.Stop();
        }
        if !want {
            continue;
        }
        let asked = Instant::now();
        match open_src(mic) {
            Ok(mut s) => {
                s.set_out(out_rate);
                let _ = s.client.Start();
                // mở nguồn có thể mất vài trăm ms (mic Bluetooth): đệm cả phần đó để tiếng không chạy sớm
                let pad = lag + (asked.elapsed().as_secs_f64() * out_rate as f64) as u64;
                s.q.extend(std::iter::repeat_n(0.0, pad as usize * 2));
                if mic {
                    MIC_ERR.lock().unwrap().clear();
                }
                srcs.push(s);
            }
            Err(e) if mic => *MIC_ERR.lock().unwrap() = e,
            Err(_) => {}
        }
    }
}

/// đọc mọi nguồn rồi ghi đủ mẫu tới `target` (khung âm thanh tính từ đầu). `last`: ghi cả phần lẻ.
#[allow(clippy::too_many_arguments)]
unsafe fn mix_write(sw: &IMFSinkWriter, stream: u32, srcs: &mut [Src], pcm: &mut Vec<i16>, written: &mut u64, target: u64, rate: u32, cap: usize, last: bool) {
    // phần sắp ghi không tính là dư: vòng quay vừa đứng một nhịp thì tiếng đang chờ vẫn được giữ
    let pending = target.saturating_sub(*written) as usize * 2;
    for s in srcs.iter_mut() {
        s.drain();
        while s.q.len() > cap + pending {
            s.q.pop_front();
            s.q.pop_front();
        }
    }
    if target <= *written || (!last && target - *written < rate as u64 / 50) {
        return;
    }
    let n = (target - *written) as usize;
    pcm.clear();
    for _ in 0..n {
        let (mut l, mut r) = (0f32, 0f32);
        for s in srcs.iter_mut() {
            if s.q.len() >= 2 {
                l += s.q.pop_front().unwrap_or(0.0);
                r += s.q.pop_front().unwrap_or(0.0);
            }
        }
        pcm.push((l.clamp(-1.0, 1.0) * 32767.0) as i16);
        pcm.push((r.clamp(-1.0, 1.0) * 32767.0) as i16);
    }
    let bytes = std::slice::from_raw_parts(pcm.as_ptr() as *const u8, pcm.len() * 2);
    let t = (*written as i64 * 10_000_000) / rate as i64;
    let d = (n as i64 * 10_000_000) / rate as i64;
    if let Ok(smp) = sample(bytes, t, d) {
        let _ = sw.WriteSample(stream, &smp);
    }
    *written += n as u64;
}

/// trả về thời lượng (ms)
unsafe fn record(file: &std::path::Path, opts: Opts, region: Option<[i32; 4]>) -> Result<u64, String> {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(|e| e2s("MFStartup", e))?;
    let r = record_inner(file, opts, region);
    let _ = MFShutdown();
    r
}

unsafe fn record_inner(file: &std::path::Path, opts: Opts, region: Option<[i32; 4]>) -> Result<u64, String> {
    // D3D11 + thiết bị WinRT cho Windows.Graphics.Capture
    let mut dev: Option<ID3D11Device> = None;
    let mut ctx: Option<ID3D11DeviceContext> = None;
    D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx))
        .map_err(|e| e2s("D3D11", e))?;
    let (dev, ctx) = (dev.ok_or("D3D11")?, ctx.ok_or("D3D11")?);
    let dxgi: IDXGIDevice = dev.cast().map_err(|e| e2s("IDXGIDevice", e))?;
    let rt: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dxgi).map_err(|e| e2s("WinRT D3D", e))?.cast().map_err(|e| e2s("IDirect3DDevice", e))?;

    // màn hình chứa tâm vùng quay (không có vùng: màn đang có chuột)
    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    if let Some(r) = region {
        pt = POINT { x: r[0] + r[2] / 2, y: r[1] + r[3] / 2 };
    }
    let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTOPRIMARY);
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = GetMonitorInfoW(mon, &mut mi);
    let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>().map_err(|e| e2s("Graphics Capture không có (cần Windows 10 1903+)", e))?;
    let item: GraphicsCaptureItem = interop.CreateForMonitor(mon).map_err(|e| e2s("CreateForMonitor", e))?;
    let size = item.Size().map_err(|e| e2s("Size", e))?;
    let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&rt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, size).map_err(|e| e2s("FramePool", e))?;
    let session = pool.CreateCaptureSession(&item).map_err(|e| e2s("CaptureSession", e))?;
    let _ = session.SetIsCursorCaptureEnabled(true);
    session.StartCapture().map_err(|e| e2s("StartCapture", e))?;

    // vùng cắt trong màn (vùng tràn sang màn khác thì cắt theo mép màn này); H.264 cần cạnh chẵn
    let (mw, mh) = (size.Width, size.Height);
    let (ox, oy, cw, ch) = match region {
        Some(r) => {
            let (l, t) = (mi.rcMonitor.left, mi.rcMonitor.top);
            let (x0, y0) = ((r[0] - l).clamp(0, mw), (r[1] - t).clamp(0, mh));
            let (x1, y1) = ((r[0] + r[2] - l).clamp(0, mw), (r[1] + r[3] - t).clamp(0, mh));
            (x0, y0, x1 - x0, y1 - y0)
        }
        None => (0, 0, mw, mh),
    };
    if cw < 32 || ch < 32 {
        return Err("vùng quay quá nhỏ (cần ít nhất 32 × 32 px)".into());
    }
    let (sw_, sh_) = (cw as u32 & !1, ch as u32 & !1);
    let (ox, oy) = (ox as u32, oy as u32);
    let tex_desc = |usage: D3D11_USAGE, cpu: u32, bind: u32| D3D11_TEXTURE2D_DESC {
        Width: sw_,
        Height: sh_,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: usage,
        BindFlags: bind,
        CPUAccessFlags: cpu,
        MiscFlags: 0,
    };
    let mut staging: Option<ID3D11Texture2D> = None;
    dev.CreateTexture2D(&tex_desc(D3D11_USAGE_STAGING, D3D11_CPU_ACCESS_READ.0 as u32, 0), None, Some(&mut staging)).map_err(|e| e2s("staging", e))?;
    let staging = staging.ok_or("staging")?;

    METER_ON.store(false, Ordering::SeqCst); // nhả luồng đo của lớp phủ
    let mut srcs: Vec<Src> = vec![];
    if opts.audio {
        if let Ok(a) = open_src(false) {
            srcs.push(a);
        }
    }
    if opts.mic {
        match open_src(true) {
            Ok(m) => {
                MIC_ERR.lock().unwrap().clear();
                srcs.push(m);
            }
            Err(e) => *MIC_ERR.lock().unwrap() = e,
        }
    }
    // tần số đầu ra: theo loa (AAC chỉ nhận 44,1 / 48 kHz), không thì 48 kHz
    let out_rate = srcs.first().map(|s| s.rate).filter(|r| *r == 44_100 || *r == 48_000).unwrap_or(48_000);
    // luôn có rãnh tiếng (im lặng khi tắt cả hai) để bật được tiếng máy / micro giữa chừng
    let (sw, vs, aus) = writer(file, sw_, sh_, opts.fps, Some(out_rate))?;
    let mut seen = (opts.audio, opts.mic);
    if aus.is_none() {
        srcs.clear();
    }
    for s in srcs.iter_mut() {
        s.set_out(out_rate);
        let _ = s.client.Start();
    }
    let a_lag = out_rate as u64 * 12 / 100; // trễ 120 ms để gói của mọi nguồn kịp tới
    let a_cap = out_rate as usize * 2 * 4 / 10; // dư quá 0,4 s → bỏ phần cũ

    let fps = opts.fps as u64;
    let dur = 10_000_000 / fps as i64;
    let row = sw_ as usize * 4;
    let mut frame = vec![0u8; row * sh_ as usize];
    let mut have = false;
    let mut thumb: Option<(u32, u32, Vec<u8>)> = None;
    let mut last_idx: i64 = -1;
    let mut pcm: Vec<i16> = Vec::with_capacity(48_000 * 2);
    let mut a_written: u64 = 0;
    let t0 = Instant::now();
    let mut err: Option<String> = None;

    while !STOP.load(Ordering::SeqCst) {
        // lấy khung mới nhất (WGC chỉ ra khung khi màn hình đổi — không có thì lặp lại khung cũ)
        let mut newest = None;
        while let Ok(f) = pool.TryGetNextFrame() {
            newest = Some(f);
        }
        if let Some(f) = newest {
            if let Ok(surf) = f.Surface() {
                if let Ok(acc) = surf.cast::<IDirect3DDxgiInterfaceAccess>() {
                    if let Ok(src) = acc.GetInterface::<ID3D11Texture2D>() {
                        let bx = D3D11_BOX { left: ox, top: oy, front: 0, right: ox + sw_, bottom: oy + sh_, back: 1 };
                        ctx.CopySubresourceRegion(&staging, 0, 0, 0, 0, &src, 0, Some(&bx));
                        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
                        if ctx.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut m)).is_ok() {
                            for y in 0..sh_ as usize {
                                let s = std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), row);
                                frame[y * row..(y + 1) * row].copy_from_slice(s);
                            }
                            ctx.Unmap(&staging, 0);
                            have = true;
                            if thumb.is_none() {
                                thumb = Some(make_thumb(&frame, sw_, sh_));
                            }
                        }
                    }
                }
            }
            let _ = f.Close();
        }

        if aus.is_some() {
            sync_srcs(&mut srcs, &mut seen, out_rate, a_lag);
        }
        let el = t0.elapsed();
        // âm thanh: trộn các nguồn theo đồng hồ thật (thiếu = im lặng, dư = bỏ phần cũ)
        if let Some(s) = aus {
            let target = (el.as_secs_f64() * out_rate as f64) as u64;
            mix_write(&sw, s, &mut srcs, &mut pcm, &mut a_written, target.saturating_sub(a_lag), out_rate, a_cap, false);
        }

        // video: khung theo đồng hồ thật
        let idx = (el.as_nanos() as u64 * fps / 1_000_000_000) as i64;
        if have && idx > last_idx {
            let smp = sample(&frame, idx * dur, dur)?;
            if let Err(e) = sw.WriteSample(vs, &smp) {
                err = Some(e2s("ghi khung hình", e));
                break;
            }
            last_idx = idx;
        }
        let next = Duration::from_nanos(((last_idx + 1) as u64) * 1_000_000_000 / fps);
        let now = t0.elapsed();
        if next > now {
            std::thread::sleep((next - now).min(Duration::from_millis(10)));
        }
    }

    let ms = t0.elapsed().as_millis() as u64;
    if let Some(s) = aus {
        let target = (t0.elapsed().as_secs_f64() * out_rate as f64) as u64;
        mix_write(&sw, s, &mut srcs, &mut pcm, &mut a_written, target, out_rate, a_cap, true);
    }
    for s in &srcs {
        let _ = s.client.Stop();
    }
    let _ = session.Close();
    let _ = pool.Close();
    if last_idx < 0 {
        let _ = sw.Finalize();
        return Err(err.unwrap_or_else(|| "không nhận được khung hình nào".into()));
    }
    sw.Finalize().map_err(|e| e2s("đóng file MP4", e))?;
    if let Some((w, h, px)) = thumb {
        let p = thumb_of(file);
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let mut b = Vec::with_capacity(12 + px.len());
        b.extend_from_slice(&w.to_le_bytes());
        b.extend_from_slice(&h.to_le_bytes());
        b.extend_from_slice(&(ms as u32).to_le_bytes());
        b.extend_from_slice(&px);
        let _ = std::fs::write(p, b);
    }
    match err {
        Some(e) => Err(e),
        None => Ok(ms),
    }
}

/// ảnh nhỏ rộng 320 px (lấy mẫu gần nhất), BGRA
fn make_thumb(px: &[u8], w: u32, h: u32) -> (u32, u32, Vec<u8>) {
    let tw = 320.min(w);
    let th = ((h as u64 * tw as u64) / w as u64).max(1) as u32;
    let mut out = Vec::with_capacity((tw * th * 4) as usize);
    for y in 0..th {
        let sy = (y as u64 * h as u64 / th as u64) as usize;
        for x in 0..tw {
            let sx = (x as u64 * w as u64 / tw as u64) as usize;
            let i = (sy * w as usize + sx) * 4;
            out.extend_from_slice(&[px[i], px[i + 1], px[i + 2], 255]);
        }
    }
    (tw, th, out)
}
