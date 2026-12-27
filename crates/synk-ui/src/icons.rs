//! Icon nhúng (assets/icons, tách từ ảnh chuẩn bởi tools/chuan-ui/tach-icon.py) + nguồn asset cho GPUI.

use gpui_kit::{svg, AssetSource, IntoElement, ParentElement, Pixels, Rgba, SharedString, Styled};
use std::borrow::Cow;

#[path = "icons_gen.rs"]
mod gen;
#[path = "icons_lin.rs"]
mod lin_gen;

/// Icon chép tay từ Svelte (không tách được từ ảnh chuẩn) — Gi.svelte.
static EXTRA: &[(&str, &[u8])] = &[
    ("synk/refresh.svg", include_bytes!("../assets/icons/refresh.svg")),
    ("synk/tab-dev.svg", include_bytes!("../assets/icons/tab-dev.svg")),
    ("synk/tab-keys.svg", include_bytes!("../assets/icons/tab-keys.svg")),
    ("synk/cp-scan.svg", include_bytes!("../assets/icons/cp-scan.svg")),
    ("synk/cp-shot.svg", include_bytes!("../assets/icons/cp-shot.svg")),
    ("synk/cp-screen.svg", include_bytes!("../assets/icons/cp-screen.svg")),
    ("synk/cp-timer.svg", include_bytes!("../assets/icons/cp-timer.svg")),
    ("synk/cp-cam.svg", include_bytes!("../assets/icons/cp-cam.svg")),
    ("synk/cp-pipette.svg", include_bytes!("../assets/icons/cp-pipette.svg")),
    ("synk/cp-open.svg", include_bytes!("../assets/icons/cp-open.svg")),
    ("synk/cp-trash.svg", include_bytes!("../assets/icons/cp-trash.svg")),
    ("synk/cp-copy.svg", include_bytes!("../assets/icons/cp-copy.svg")),
    ("synk/cp-check.svg", include_bytes!("../assets/icons/cp-check.svg")),
    ("synk/cp-speaker.svg", include_bytes!("../assets/icons/cp-speaker.svg")),
    ("synk/cp-mic.svg", include_bytes!("../assets/icons/cp-mic.svg")),
    ("synk/cp-image.svg", include_bytes!("../assets/icons/cp-image.svg")),
    ("synk/cp-play.svg", include_bytes!("../assets/icons/cp-play.svg")),
    // 1.0.7: tab Premiere (chuyển .prproj — lõi PrDown)
    ("synk/tab-pr.svg", include_bytes!("../assets/icons/tab-pr.svg")),
    // tab Hệ thống (phần cứng, lịch sử, kết nối, tiến trình, khởi động)
    ("synk/tab-sys.svg", include_bytes!("../assets/icons/lin/gauge.svg")),
    ("synk/cp-folder.svg", include_bytes!("../assets/icons/cp-folder.svg")),
    // 1.0.25: caret mở rộng dòng trong danh sách font
    ("synk/cb-caret.svg", include_bytes!("../assets/icons/cb-caret.svg")),
    ("synk/cp-upload.svg", include_bytes!("../assets/icons/cp-upload.svg")),
    // 1.0.7: 3 nút nhanh thẻ ổ (Main.svelte .qa) + nút nhanh thiết bị (DevQuick / EqPick)
    ("synk/qa-vung.svg", include_bytes!("../assets/icons/qa-vung.svg")),
    ("synk/qa-full.svg", include_bytes!("../assets/icons/qa-full.svg")),
    ("synk/qa-rec.svg", include_bytes!("../assets/icons/qa-rec.svg")),
    ("synk/dq-mic.svg", include_bytes!("../assets/icons/dq-mic.svg")),
    ("synk/dq-mic-off.svg", include_bytes!("../assets/icons/dq-mic-off.svg")),
    ("synk/dq-eq.svg", include_bytes!("../assets/icons/dq-eq.svg")),
    ("synk/dq-caret.svg", include_bytes!("../assets/icons/dq-caret.svg")),
    // 1.0.12: thanh công cụ lớp phủ chụp (Cap.svelte .cb2)
    ("synk/cb-arrow.svg", include_bytes!("../assets/icons/cb-arrow.svg")),
    ("synk/nav-ui.svg", include_bytes!("../assets/icons/nav-ui.svg")),
    ("synk/nav-gen.svg", include_bytes!("../assets/icons/nav-gen.svg")),
    ("synk/nav-font.svg", include_bytes!("../assets/icons/nav-font.svg")),
    ("synk/nav-backup.svg", include_bytes!("../assets/icons/nav-backup.svg")),
    ("synk/nav-eco.svg", include_bytes!("../assets/icons/nav-eco.svg")),
    ("synk/nav-explore.svg", include_bytes!("../assets/icons/nav-explore.svg")),
    ("synk/nav-keys.svg", include_bytes!("../assets/icons/nav-keys.svg")),
    ("synk/nav-about.svg", include_bytes!("../assets/icons/nav-about.svg")),
    ("synk/nav-give.svg", include_bytes!("../assets/icons/nav-give.svg")),
    ("synk/tb-reload.svg", include_bytes!("../assets/icons/tb-reload.svg")),
    ("synk/tb-update.svg", include_bytes!("../assets/icons/tb-update.svg")),
    ("synk/hold-right.svg", include_bytes!("../assets/icons/hold-right.svg")),
    ("synk/cb-text.svg", include_bytes!("../assets/icons/cb-text.svg")),
    ("synk/cb-ar-curve.svg", include_bytes!("../assets/icons/cb-ar-curve.svg")),
    ("synk/cb-ar-both.svg", include_bytes!("../assets/icons/cb-ar-both.svg")),
    ("synk/cb-ar-elbow.svg", include_bytes!("../assets/icons/cb-ar-elbow.svg")),
    ("synk/cb-copy.svg", include_bytes!("../assets/icons/cb-copy.svg")),
    ("synk/cb-save.svg", include_bytes!("../assets/icons/cb-save.svg")),
    ("synk/cb-nib0.svg", include_bytes!("../assets/icons/cb-nib0.svg")),
    ("synk/cb-nib1.svg", include_bytes!("../assets/icons/cb-nib1.svg")),
    ("synk/cb-nib2.svg", include_bytes!("../assets/icons/cb-nib2.svg")),
    ("synk/cb-rect.svg", include_bytes!("../assets/icons/cb-rect.svg")),
    ("synk/cb-ellipse.svg", include_bytes!("../assets/icons/cb-ellipse.svg")),
    ("synk/cb-pen.svg", include_bytes!("../assets/icons/cb-pen.svg")),
    ("synk/cb-marker.svg", include_bytes!("../assets/icons/cb-marker.svg")),
    ("synk/cb-num.svg", include_bytes!("../assets/icons/cb-num.svg")),
    ("synk/cb-blur.svg", include_bytes!("../assets/icons/cb-blur.svg")),
    ("synk/cb-ocr.svg", include_bytes!("../assets/icons/cb-ocr.svg")),
    ("synk/cb-tr.svg", include_bytes!("../assets/icons/cb-tr.svg")),
    ("synk/cb-undo.svg", include_bytes!("../assets/icons/cb-undo.svg")),
    ("synk/cb-redo.svg", include_bytes!("../assets/icons/cb-redo.svg")),
    ("synk/cb-caret.svg", include_bytes!("../assets/icons/cb-caret.svg")),
    ("synk/cb-search.svg", include_bytes!("../assets/icons/cb-search.svg")),
    ("synk/cb-check.svg", include_bytes!("../assets/icons/cb-check.svg")),
    ("synk/cb-resel.svg", include_bytes!("../assets/icons/cb-resel.svg")),
    ("synk/cb-del.svg", include_bytes!("../assets/icons/cb-del.svg")),
    ("synk/cb-ok.svg", include_bytes!("../assets/icons/cb-ok.svg")),
    // 1.0.9: khay phóng to / đóng + hàng tiện ích dưới thiết bị (Trang chủ)
    ("synk/fly-max.svg", include_bytes!("../assets/icons/fly-max.svg")),
    ("synk/fly-x.svg", include_bytes!("../assets/icons/fly-x.svg")),
    ("synk/ht-boost.svg", include_bytes!("../assets/icons/ht-boost.svg")),
    ("synk/ht-keys.svg", include_bytes!("../assets/icons/ht-keys.svg")),
    ("synk/ht-cap.svg", include_bytes!("../assets/icons/ht-cap.svg")),
    // 1.0.18: trang chủ · Âm thanh
    ("synk/au-head.svg", include_bytes!("../assets/icons/au-head.svg")),
    ("synk/au-spk.svg", include_bytes!("../assets/icons/au-spk.svg")),
    ("synk/au-hdmi.svg", include_bytes!("../assets/icons/au-hdmi.svg")),
    // tab Dung lượng (DiskIcon.svelte)
    ("synk/dl-folder.svg", include_bytes!("../assets/icons/dl-folder.svg")),
    ("synk/dl-open.svg", include_bytes!("../assets/icons/dl-open.svg")),
    ("synk/dl-file.svg", include_bytes!("../assets/icons/dl-file.svg")),
    ("synk/dl-disk.svg", include_bytes!("../assets/icons/dl-disk.svg")),
    ("synk/dl-left.svg", include_bytes!("../assets/icons/dl-left.svg")),
    ("synk/dl-right.svg", include_bytes!("../assets/icons/dl-right.svg")),
    ("synk/dl-up.svg", include_bytes!("../assets/icons/dl-up.svg")),
    ("synk/dl-next.svg", include_bytes!("../assets/icons/dl-next.svg")),
    ("synk/dl-down.svg", include_bytes!("../assets/icons/dl-down.svg")),
    ("synk/dl-trash.svg", include_bytes!("../assets/icons/dl-trash.svg")),
    ("synk/dl-x.svg", include_bytes!("../assets/icons/dl-x.svg")),
    ("synk/dl-plus.svg", include_bytes!("../assets/icons/dl-plus.svg")),
    ("synk/dl-minus.svg", include_bytes!("../assets/icons/dl-minus.svg")),
    ("synk/dl-refresh.svg", include_bytes!("../assets/icons/dl-refresh.svg")),
    ("synk/dl-map.svg", include_bytes!("../assets/icons/dl-map.svg")),
    ("synk/dl-list.svg", include_bytes!("../assets/icons/dl-list.svg")),
    ("synk/dl-report.svg", include_bytes!("../assets/icons/dl-report.svg")),
    ("synk/dl-panel.svg", include_bytes!("../assets/icons/dl-panel.svg")),
    ("synk/dl-copy.svg", include_bytes!("../assets/icons/dl-copy.svg")),
    ("synk/dl-enter.svg", include_bytes!("../assets/icons/dl-enter.svg")),
    ("synk/dl-search.svg", include_bytes!("../assets/icons/dl-search.svg")),
    ("synk/dl-filter.svg", include_bytes!("../assets/icons/dl-filter.svg")),
    ("synk/dl-home.svg", include_bytes!("../assets/icons/dl-home.svg")),
    ("synk/dl-download.svg", include_bytes!("../assets/icons/dl-download.svg")),
    ("synk/dl-info.svg", include_bytes!("../assets/icons/dl-info.svg")),
    ("synk/dl-layers.svg", include_bytes!("../assets/icons/dl-layers.svg")),
    ("synk/dl-diag.svg", include_bytes!("../assets/icons/dl-diag.svg")),
    ("synk/dl-solid.svg", include_bytes!("../assets/icons/dl-solid.svg")),
    ("synk/tab-disk.svg", include_bytes!("../assets/icons/tab-disk.svg")),
    ("synk/au-bt.svg", include_bytes!("../assets/icons/au-bt.svg")),
    ("synk/au-digital.svg", include_bytes!("../assets/icons/au-digital.svg")),
    ("synk/au-mic.svg", include_bytes!("../assets/icons/au-mic.svg")),
    ("synk/au-mute.svg", include_bytes!("../assets/icons/au-mute.svg")),
    ("synk/au-vol.svg", include_bytes!("../assets/icons/au-vol.svg")),
];

/// Nguồn asset: icon S.ynk ("synk/…"), còn lại chuyển cho bộ icon của gpui-kit.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui_kit::Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, b)) = gen::FILES.iter().chain(EXTRA).chain(lin_gen::FILES).find(|(p, _)| *p == path) {
            return Ok(Some(Cow::Borrowed(b)));
        }
        gpui_kit::assets::Assets.load(path)
    }
    fn list(&self, path: &str) -> gpui_kit::Result<Vec<SharedString>> {
        let mut v: Vec<SharedString> = gen::FILES.iter().chain(EXTRA).chain(lin_gen::FILES).filter(|(p, _)| p.starts_with(path)).map(|(p, _)| (*p).into()).collect();
        v.extend(gpui_kit::assets::Assets.list(path)?);
        Ok(v)
    }
}

/// Icon nét mảnh tối giản (Lin.svelte, 09/12): `lin("mouse", 14., color)` — tên xem assets/icons/lin.
pub fn lin(name: &str, size: f32, color: Rgba) -> impl IntoElement {
    svg().path(SharedString::from(format!("synk/lin/{name}.svg"))).size(Pixels::from(size)).flex_none().text_color(color)
}

/// Icon 1 màu: `icon("gear", 15., color)`.
pub fn icon(name: &str, size: f32, color: Rgba) -> impl IntoElement {
    svg().path(SharedString::from(format!("synk/{name}.svg"))).size(Pixels::from(size)).flex_none().text_color(color)
}

/// Icon nhiều lớp màu chồng nhau: `layered("logo", 30., 30., &[("c0", acc), ("c1", dim)])`.
pub fn layered(name: &str, w: f32, h: f32, layers: &[(&str, Rgba)]) -> impl IntoElement {
    let mut d = gpui_kit::div().relative().w(Pixels::from(w)).h(Pixels::from(h)).flex_none();
    for (l, c) in layers {
        d = d.child(
            svg()
                .path(SharedString::from(format!("synk/{name}.{l}.svg")))
                .absolute()
                .top_0()
                .left_0()
                .w(Pixels::from(w))
                .h(Pixels::from(h))
                .text_color(*c),
        );
    }
    d
}
