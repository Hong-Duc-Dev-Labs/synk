//! Bộ gõ Telex tiếng Việt tối giản cho các ô tìm kiếm / đổi tên trong app (GPUI chưa có IMM/TSF).
//! Gọi [`push`] cho từng ký tự gõ vào; trả `true` nếu ký tự đã được dùng để biến đổi chữ (không thêm thô),
//! `false` nếu là chữ thường cần nối vào cuối chuỗi.

const VOWELS: [(char, [char; 5]); 12] = [
    ('a', ['á', 'à', 'ả', 'ã', 'ạ']),
    ('ă', ['ắ', 'ằ', 'ẳ', 'ẵ', 'ặ']),
    ('â', ['ấ', 'ầ', 'ẩ', 'ẫ', 'ậ']),
    ('e', ['é', 'è', 'ẻ', 'ẽ', 'ẹ']),
    ('ê', ['ế', 'ề', 'ể', 'ễ', 'ệ']),
    ('i', ['í', 'ì', 'ỉ', 'ĩ', 'ị']),
    ('o', ['ó', 'ò', 'ỏ', 'õ', 'ọ']),
    ('ô', ['ố', 'ồ', 'ổ', 'ỗ', 'ộ']),
    ('ơ', ['ớ', 'ờ', 'ở', 'ỡ', 'ợ']),
    ('u', ['ú', 'ù', 'ủ', 'ũ', 'ụ']),
    ('ư', ['ứ', 'ừ', 'ử', 'ữ', 'ự']),
    ('y', ['ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ']),
];

fn with_case(orig: char, lower_result: char) -> char {
    if orig.is_uppercase() {
        lower_result.to_uppercase().next().unwrap_or(lower_result)
    } else {
        lower_result
    }
}

fn lookup(c: char) -> Option<(usize, Option<usize>)> {
    let l = c.to_lowercase().next()?;
    for (vi, (base, tones)) in VOWELS.iter().enumerate() {
        if l == *base {
            return Some((vi, None));
        }
        if let Some(t) = tones.iter().position(|x| *x == l) {
            return Some((vi, Some(t)));
        }
    }
    None
}

fn is_vowel(c: char) -> bool {
    lookup(c).is_some()
}

fn apply_tone(c: char, tone: usize) -> Option<char> {
    let (vi, _) = lookup(c)?;
    Some(with_case(c, VOWELS[vi].1[tone]))
}

fn strip_tone(c: char) -> Option<char> {
    let (vi, t) = lookup(c)?;
    Some(if t.is_some() { with_case(c, VOWELS[vi].0) } else { c })
}

fn modify_double(last: char, typed: char) -> Option<char> {
    let (l, t) = (last.to_lowercase().next()?, typed.to_lowercase().next()?);
    let out = match (l, t) {
        ('a', 'a') => 'â',
        ('e', 'e') => 'ê',
        ('o', 'o') => 'ô',
        ('d', 'd') => 'đ',
        _ => return None,
    };
    Some(with_case(last, out))
}

/// `w` sau nguyên âm: a→ă, o→ơ, u→ư (giữ dấu thanh nếu có).
fn modify_w(last: char) -> Option<char> {
    let l = last.to_lowercase().next()?;
    let (vi, tone) = lookup(l)?;
    let target = match VOWELS[vi].0 {
        'a' => 1usize,
        'o' => 8usize,
        'u' => 10usize,
        _ => return None,
    };
    let out = match tone {
        Some(t) => VOWELS[target].1[t],
        None => VOWELS[target].0,
    };
    Some(with_case(last, out))
}

fn word_start(buf: &str) -> usize {
    buf.char_indices().rev().find(|(_, c)| c.is_whitespace()).map(|(i, c)| i + c.len_utf8()).unwrap_or(0)
}

fn replace_char_at(buf: &mut String, abs: usize, old: char, new: char) {
    buf.replace_range(abs..abs + old.len_utf8(), &new.to_string());
}

/// Xử lý một ký tự gõ vào `buf` theo Telex. Trả `true` nếu đã xử lý (đừng nối ký tự thô nữa).
pub fn push(buf: &mut String, ch: char) -> bool {
    if !ch.is_ascii_alphabetic() {
        return false;
    }
    let lower = ch.to_ascii_lowercase();
    let ws = word_start(buf);
    let word = &buf[ws..];
    let Some(last) = word.chars().last() else { return false };

    // nhân đôi: aa→â, ee→ê, oo→ô, dd→đ
    if let Some(nc) = modify_double(last, ch) {
        let abs = ws + word.len() - last.len_utf8();
        replace_char_at(buf, abs, last, nc);
        return true;
    }

    // dấu thanh: s sắc · f huyền · r hỏi · x ngã · j nặng
    let tone = match lower {
        's' => Some(0usize),
        'f' => Some(1),
        'r' => Some(2),
        'x' => Some(3),
        'j' => Some(4),
        _ => None,
    };
    if let Some(t) = tone {
        if let Some((rel, vc)) = word.char_indices().rev().find(|(_, c)| is_vowel(*c)) {
            let (_, cur_tone) = lookup(vc).unwrap_or((0, None));
            let abs = ws + rel;
            if cur_tone == Some(t) {
                // bấm lại dấu cũ → bỏ dấu
                if let Some(plain) = strip_tone(vc) {
                    replace_char_at(buf, abs, vc, plain);
                    return true;
                }
            } else if let Some(tc) = apply_tone(vc, t) {
                replace_char_at(buf, abs, vc, tc);
                return true;
            }
        }
        return false;
    }

    // z: bỏ dấu thanh
    if lower == 'z' {
        if let Some((rel, vc)) = word.char_indices().rev().find(|(_, c)| lookup(*c).is_some_and(|(_, t)| t.is_some())) {
            if let Some(plain) = strip_tone(vc) {
                replace_char_at(buf, ws + rel, vc, plain);
                return true;
            }
        }
        return false;
    }

    // w: ă / ơ / ư
    if lower == 'w' {
        if let Some(nc) = modify_w(last) {
            let abs = ws + word.len() - last.len_utf8();
            replace_char_at(buf, abs, last, nc);
            return true;
        }
        return false;
    }

    false
}

#[cfg(test)]
mod tests {
    use super::push;

    fn typed(s: &str) -> String {
        let mut out = String::new();
        for ch in s.chars() {
            if !push(&mut out, ch) {
                out.push(ch);
            }
        }
        out
    }

    #[test]
    fn co_ban() {
        assert_eq!(typed("tieengs"), "tiếng");
        assert_eq!(typed("vieetj"), "việt");
        assert_eq!(typed("dduwowngf"), "đường");
        assert_eq!(typed("Anhs"), "Ánh");
        assert_eq!(typed("aw"), "ă");
        assert_eq!(typed("ddao"), "đao");
        assert_eq!(typed("tol"), "tol");
        // bấm lại dấu → bỏ dấu; z cũng bỏ dấu
        assert_eq!(typed("as"), "á");
        assert_eq!(typed("ass"), "a");
        assert_eq!(typed("asz"), "a");
        assert_eq!(typed("as f"), "á f");
    }
}
