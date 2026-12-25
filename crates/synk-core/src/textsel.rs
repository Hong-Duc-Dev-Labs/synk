//! Bôi đen chữ trên ảnh chụp: tìm từ dưới con trỏ, chọn một khoảng từ theo thứ tự đọc, ghép lại thành chữ để chép.
//! Toạ độ do nơi gọi quyết định (chuẩn hoá 0..1 hoặc px), miễn cùng một hệ với điểm chuột.

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    /// phần ngăn với từ kế tiếp trong cùng dòng ("" với chữ Trung / Nhật)
    pub sep: String,
    pub line: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Từ nằm dưới điểm (nới thêm 1/4 chiều cao chữ để khe giữa hai từ vẫn trúng).
pub fn hit(words: &[Word], x: f32, y: f32) -> Option<usize> {
    let i = nearest(words, x, y)?;
    let w = &words[i];
    let p = w.h * 0.25;
    (x >= w.x - p && x <= w.x + w.w + p && y >= w.y - p && y <= w.y + w.h + p).then_some(i)
}

/// Từ gần điểm nhất: ưu tiên khoảng cách dọc (đúng dòng) rồi mới tới khoảng cách ngang.
pub fn nearest(words: &[Word], x: f32, y: f32) -> Option<usize> {
    let gap = |v: f32, a: f32, len: f32| (a - v).max(v - a - len).max(0.);
    (0..words.len()).min_by(|&a, &b| {
        let k = |i: usize| (gap(y, words[i].y, words[i].h), gap(x, words[i].x, words[i].w));
        let (a, b) = (k(a), k(b));
        a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
    })
}

/// Cả dòng chứa từ `i`.
pub fn line_range(words: &[Word], i: usize) -> (usize, usize) {
    let l = words[i].line;
    let a = words[..i].iter().rposition(|w| w.line != l).map_or(0, |p| p + 1);
    let b = words[i..].iter().position(|w| w.line != l).map_or(words.len(), |p| i + p) - 1;
    (a, b)
}

/// Chữ trong khoảng đã chọn, giữ xuống dòng như trong ảnh.
pub fn text(words: &[Word], (a, b): (usize, usize)) -> String {
    let mut out = String::new();
    for i in a..=b.min(words.len().saturating_sub(1)) {
        let Some(w) = words.get(i) else { break };
        out.push_str(&w.text);
        if i < b {
            match words.get(i + 1) {
                Some(n) if n.line == w.line => out.push_str(&w.sep),
                Some(_) => out.push('\n'),
                None => {}
            }
        }
    }
    out
}

/// Dải tô cho khoảng đã chọn: mỗi dòng một hình chữ nhật (x, y, w, h).
pub fn bands(words: &[Word], (a, b): (usize, usize)) -> Vec<(f32, f32, f32, f32)> {
    let mut out: Vec<(usize, f32, f32, f32, f32)> = Vec::new();
    for w in words.iter().take(b + 1).skip(a) {
        let (x1, y1) = (w.x + w.w, w.y + w.h);
        match out.last_mut() {
            Some(o) if o.0 == w.line => {
                (o.1, o.2, o.3, o.4) = (o.1.min(w.x), o.2.min(w.y), o.3.max(x1), o.4.max(y1));
            }
            _ => out.push((w.line, w.x, w.y, x1, y1)),
        }
    }
    out.into_iter().map(|(_, x0, y0, x1, y1)| (x0, y0, x1 - x0, y1 - y0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(text: &str, line: usize, x: f32) -> Word {
        Word { text: text.into(), sep: " ".into(), line, x, y: line as f32 * 30., w: 40., h: 20. }
    }
    fn sample() -> Vec<Word> {
        vec![w("Rồi,", 0, 0.), w("bây", 0, 50.), w("giờ", 0, 100.), w("đến", 1, 0.), w("là", 1, 50.)]
    }

    #[test]
    fn hit_needs_a_word_but_nearest_follows_the_line() {
        let ws = sample();
        assert_eq!(hit(&ws, 60., 10.), Some(1));
        assert_eq!(hit(&ws, 300., 10.), None);
        assert_eq!(nearest(&ws, 300., 10.), Some(2)); // kéo quá cuối dòng vẫn ở dòng đó
        assert_eq!(nearest(&ws, 300., 500.), Some(4));
        assert_eq!(nearest(&[], 1., 1.), None);
    }

    #[test]
    fn selection_keeps_spaces_and_line_breaks() {
        let ws = sample();
        assert_eq!(text(&ws, (1, 3)), "bây giờ\nđến");
        assert_eq!(text(&ws, (0, 0)), "Rồi,");
        assert_eq!(text(&[], (0, 0)), "");
        let mut cjk = vec![w("漢", 0, 0.), w("字", 0, 50.)];
        cjk[0].sep.clear();
        assert_eq!(text(&cjk, (0, 1)), "漢字");
    }

    #[test]
    fn line_and_bands_cover_whole_lines() {
        let ws = sample();
        assert_eq!(line_range(&ws, 1), (0, 2));
        assert_eq!(line_range(&ws, 4), (3, 4));
        assert_eq!(bands(&ws, (1, 3)), vec![(50., 0., 90., 20.), (0., 30., 40., 20.)]);
    }
}
