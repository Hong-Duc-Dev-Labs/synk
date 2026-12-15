//! Walkplay TP35 Pro. Payloads exclude the HID report ID and padding.
use FilterType::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FilterType {
    LowShelf = 1,
    Peak = 2,
    HighShelf = 3,
    LowPass = 4,
    HighPass = 5,
}
impl FilterType {
    pub fn from_str_code(code: &str) -> Option<Self> {
        Some(match code {
            "PK" => Peak,
            "LS" => LowShelf,
            "HS" => HighShelf,
            "LP" => LowPass,
            "HP" => HighPass,
            _ => return None,
        })
    }
}
#[derive(Debug, Clone, Copy)]
pub struct EqBand {
    pub freq: u16,
    pub gain: f32,
    pub q: f32,
    pub kind: FilterType,
}
const FS: f64 = 96_000.;
const Q30: f64 = 1_073_741_824.;
impl EqBand {
    fn bounded(self) -> Self {
        Self {
            freq: self.freq.clamp(1, 24000),
            gain: if self.gain.is_nan() {
                0.
            } else {
                self.gain.clamp(-24., 24.)
            },
            q: if self.q.is_nan() {
                0.75
            } else {
                self.q.clamp(0.05, 20.)
            },
            ..self
        }
    }
    // Preserve decimal control values (e.g. Q=0.6) before Q8.8 metadata rounding.
    fn coefficients(self) -> [f64; 6] {
        let Self {
            freq,
            gain,
            q,
            kind,
        } = self.bounded();
        let q = (q as f64 * 1e6).round() / 1e6;
        let a = 10f64.powf(gain as f64 / 40.);
        let w0 = std::f64::consts::TAU * freq as f64 / FS;
        let (cw, al) = (w0.cos(), w0.sin() / (2. * q));
        let sa = 2. * a.sqrt() * al;
        match kind {
            LowShelf => [
                a * (a + 1. - (a - 1.) * cw + sa),
                2. * a * (a - 1. - (a + 1.) * cw),
                a * (a + 1. - (a - 1.) * cw - sa),
                a + 1. + (a - 1.) * cw + sa,
                -2. * (a - 1. + (a + 1.) * cw),
                a + 1. + (a - 1.) * cw - sa,
            ],
            HighShelf => [
                a * (a + 1. + (a - 1.) * cw + sa),
                -2. * a * (a - 1. + (a + 1.) * cw),
                a * (a + 1. + (a - 1.) * cw - sa),
                a + 1. - (a - 1.) * cw + sa,
                2. * (a - 1. - (a + 1.) * cw),
                a + 1. - (a - 1.) * cw - sa,
            ],
            LowPass => [
                (1. - cw) / 2.,
                1. - cw,
                (1. - cw) / 2.,
                1. + al,
                -2. * cw,
                1. - al,
            ],
            HighPass => [
                (1. + cw) / 2.,
                -(1. + cw),
                (1. + cw) / 2.,
                1. + al,
                -2. * cw,
                1. - al,
            ],
            Peak => [
                1. + al * a,
                -2. * cw,
                1. - al * a,
                1. + al / a,
                -2. * cw,
                1. - al / a,
            ],
        }
    }
    pub fn response_db(self, f: f32) -> f32 {
        let c = self.coefficients();
        let w = std::f64::consts::TAU * f as f64 / FS;
        let (c1, c2, s1, s2) = (w.cos(), (2. * w).cos(), w.sin(), (2. * w).sin());
        let (nr, ni) = (c[0] + c[1] * c1 + c[2] * c2, -(c[1] * s1 + c[2] * s2));
        let (dr, di) = (c[3] + c[4] * c1 + c[5] * c2, -(c[4] * s1 + c[5] * s2));
        (10. * ((nr * nr + ni * ni) / (dr * dr + di * di)).log10()) as f32
    }
}

fn java_round(x: f64) -> i64 {
    (x + 0.5).floor() as i64
}
fn fixed(v: f32) -> [u8; 2] {
    (java_round(v as f64 * 256.) as i16).to_le_bytes()
}
fn quantize(b: EqBand) -> [i64; 5] {
    let [x, y, z, a, u, v] = b.coefficients();
    [x, y, z, -u, -v].map(|n| java_round(n / a * Q30))
}
pub fn compute_biquad_q30(band: EqBand) -> [u8; 20] {
    let mut bytes = [0; 20];
    for (out, n) in bytes.chunks_exact_mut(4).zip(quantize(band)) {
        out.copy_from_slice(&(n as i32).to_le_bytes());
    }
    bytes
}
pub(super) fn fits_q30(b: EqBand) -> bool {
    quantize(b).iter().all(|&n| i32::try_from(n).is_ok())
}
pub fn band_packet(index: u8, band: EqBand, preset_id: u8) -> [u8; 36] {
    let b = band.bounded();
    let mut p = [0; 36];
    p[..7].copy_from_slice(&[1, 9, 24, 0, index, 0, 0]);
    p[7..27].copy_from_slice(&compute_biquad_q30(b));
    p[27..29].copy_from_slice(&b.freq.to_le_bytes());
    p[29..31].copy_from_slice(&fixed(b.q));
    p[31..33].copy_from_slice(&fixed(b.gain));
    p[33] = b.kind as u8;
    p[35] = preset_id;
    p
}
pub const fn commit_packet(slot: u8) -> [u8; 7] {
    [1, 10, 4, slot, 0, 255, 255]
}
pub fn save_flash_packet(slot: u8) -> [u8; 4] {
    [1, 1, 1, slot]
}
pub fn reset_eq_packet() -> [u8; 4] {
    [1, 5, 1, 4]
}
pub fn preamp_packet(db: f32) -> [u8; 5] {
    let [lo, hi] = fixed(db.clamp(-12., 12.));
    [1, 3, 2, lo, hi]
}
pub fn flat_bands() -> [EqBand; 10] {
    preset_bands(1).unwrap()
}

// Legacy WebHID presets (Hz, dB, Q). All ten filters are peaking.
pub fn preset_bands(id: u8) -> Option<[EqBand; 10]> {
    let params = match id {
        1 => [
            (31, 0.0, 0.75),
            (62, 0.0, 0.75),
            (125, 0.0, 0.75),
            (250, 0.0, 0.75),
            (500, 0.0, 0.75),
            (1000, 0.0, 0.75),
            (2000, 0.0, 0.75),
            (4000, 0.0, 0.75),
            (8000, 0.0, 0.75),
            (16000, 0.0, 0.75),
        ],
        2 => [
            (20, 2.5, 0.5),
            (50, 1.0, 0.75),
            (125, 0.0, 0.75),
            (250, 0.0, 0.75),
            (500, 0.0, 0.75),
            (1000, 0.0, 0.75),
            (2000, 0.0, 0.75),
            (4000, 0.0, 0.6),
            (7000, -2.0, 1.5),
            (16000, 0.0, 0.75),
        ],
        3 => [
            (50, 1.0, 0.75),
            (62, 0.0, 0.75),
            (125, 0.0, 0.75),
            (300, 2.0, 0.75),
            (500, 0.0, 0.75),
            (1000, 0.0, 0.75),
            (2000, 0.0, 0.75),
            (4000, 0.0, 0.6),
            (7000, -2.0, 1.5),
            (16000, 0.0, 0.75),
        ],
        4 => [
            (20, 2.0, 0.5),
            (50, 1.0, 0.5),
            (125, 0.0, 0.75),
            (250, 0.0, 0.75),
            (500, 0.0, 0.75),
            (1000, 0.0, 0.75),
            (2000, 0.0, 0.75),
            (4000, 0.0, 0.6),
            (7000, -2.0, 1.0),
            (16000, 0.0, 0.75),
        ],
        5 => [
            (20, 2.0, 0.5),
            (50, 1.0, 0.75),
            (100, 1.0, 0.75),
            (250, 0.0, 0.7),
            (500, 0.0, 0.75),
            (1000, 0.0, 0.75),
            (2000, 0.0, 0.75),
            (4000, 0.0, 0.75),
            (7000, -2.0, 1.0),
            (16000, 0.0, 0.75),
        ],
        6 => [
            (20, 2.0, 0.75),
            (50, 3.5, 0.75),
            (100, 3.0, 0.75),
            (250, 3.0, 0.75),
            (500, 0.0, 0.75),
            (1000, 0.0, 0.75),
            (2000, 0.0, 0.75),
            (4000, 0.0, 0.75),
            (8000, 0.0, 0.75),
            (12000, -2.0, 1.0),
        ],
        7 => [
            (50, 2.5, 0.5),
            (125, 0.0, 0.75),
            (250, 0.0, 0.6),
            (500, 0.0, 0.75),
            (1000, 0.0, 0.75),
            (2000, 0.0, 0.75),
            (4000, 0.0, 1.2),
            (7000, -1.0, 0.75),
            (11000, 0.0, 0.75),
            (16000, 0.0, 0.75),
        ],
        8 => [
            (20, 2.0, 0.5),
            (125, 0.0, 0.75),
            (250, 0.0, 0.75),
            (500, 0.0, 0.75),
            (1000, 0.0, 0.75),
            (2000, 0.0, 0.75),
            (4000, -1.0, 1.0),
            (7000, -2.0, 0.5),
            (11000, 0.0, 0.75),
            (16000, 0.0, 0.75),
        ],
        _ => return None,
    };
    Some(params.map(|(freq, gain, q)| EqBand {
        freq,
        gain,
        q,
        kind: Peak,
    }))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }
    #[test]
    fn captures() {
        let mut expected = include_str!("tp35_capture.hex").lines();
        for id in 1..=8 {
            for (i, b) in preset_bands(id).unwrap().into_iter().enumerate() {
                assert!(fits_q30(b));
                assert_eq!(
                    hex(&band_packet(i as u8, b, id)),
                    expected.next().unwrap(),
                    "preset {id}, band {i}"
                );
            }
        }
        assert_eq!(expected.next(), None);
    }
    #[test]
    fn java_peaks() {
        for (freq, q, gain, expected) in [
            (50, 0.75, 3.5, "9e790e40bf833a80792fb73f417cc57fe9563ac0"),
            (500, 1.0, -4.25, "e43f7e3faad3af82e31be33d562c507d39a49ec2"),
            (2000, 0.75, 0.0, "000000400b06418bb4dec035f5f9be744c213fca"),
            (4000, 2.0, 6.0, "873cca42d7e8c689a67d9a3729173976d3459bc5"),
            (8000, 0.5, -12.0, "f4021128d33682c8c36a02182dc97d374992ecff"),
            (16000, 0.75, 1.5, "a44d2d4424a128d61370810fdc5ed729484251ec"),
            (
                20000,
                0.75,
                -0.5,
                "f7b0923eec6f13ecc05e680e1490ec1349f004f3",
            ),
        ] {
            assert_eq!(
                hex(&compute_biquad_q30(EqBand {
                    freq,
                    q,
                    gain,
                    kind: Peak
                })),
                expected
            );
        }
    }
    #[test]
    fn commands() {
        assert_eq!(commit_packet(0), [1, 10, 4, 0, 0, 255, 255]);
        assert_eq!(save_flash_packet(0), [1, 1, 1, 0]);
        assert_eq!(reset_eq_packet(), [1, 5, 1, 4]);
        assert_eq!(preamp_packet(-3.5), [1, 3, 2, 128, 252]);
        assert_eq!(preamp_packet(-30.), preamp_packet(-12.));
    }
    #[test]
    fn shelf_cut() {
        let b = EqBand {
            freq: 8000,
            gain: -6.,
            q: 0.75,
            kind: HighShelf,
        };
        assert!(fits_q30(b));
        assert!(b.response_db(16000.) < -5.);
        assert!(!fits_q30(EqBand {
            gain: 12.,
            freq: 100,
            ..b
        }));
    }

    #[test]
    fn filters_and_bounds() {
        let mut b = flat_bands()[5];
        for (code, id) in [("LS", 1), ("PK", 2), ("HS", 3), ("LP", 4), ("HP", 5)] {
            b.kind = FilterType::from_str_code(code).unwrap();
            assert_eq!(band_packet(0, b, 0)[33], id);
            assert!(fits_q30(b));
        }
        assert!(b.response_db(100.) < -35.);
        b.kind = LowPass;
        assert!(b.response_db(10000.) < -35.);
        let extreme = EqBand {
            freq: u16::MAX,
            gain: -40.,
            q: 42.,
            kind: Peak,
        };
        let limit = EqBand {
            freq: 24000,
            gain: -24.,
            q: 20.,
            kind: Peak,
        };
        assert_eq!(band_packet(2, extreme, 3), band_packet(2, limit, 3));
        assert_eq!(fixed(-0.5 / 256.), [0, 0]);
    }
}
