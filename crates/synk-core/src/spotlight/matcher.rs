//! So khớp mờ (fuzzy) + xếp hạng cho Spotlight: bỏ dấu tiếng Việt, ưu tiên đầu chuỗi / biên từ,
//! rồi mới tới dãy con (subsequence). Thuần chuỗi, không phụ thuộc gì.

/// Bỏ dấu tiếng Việt + chữ thường để gõ "chup" vẫn khớp "Chụp".
pub fn fold(s: &str) -> Vec<char> {
    s.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'à' | 'á' | 'ạ' | 'ả' | 'ã' | 'â' | 'ầ' | 'ấ' | 'ậ' | 'ẩ' | 'ẫ' | 'ă' | 'ằ' | 'ắ' | 'ặ' | 'ẳ' | 'ẵ' => 'a',
            'è' | 'é' | 'ẹ' | 'ẻ' | 'ẽ' | 'ê' | 'ề' | 'ế' | 'ệ' | 'ể' | 'ễ' => 'e',
            'ì' | 'í' | 'ị' | 'ỉ' | 'ĩ' => 'i',
            'ò' | 'ó' | 'ọ' | 'ỏ' | 'õ' | 'ô' | 'ồ' | 'ố' | 'ộ' | 'ổ' | 'ỗ' | 'ơ' | 'ờ' | 'ớ' | 'ợ' | 'ở' | 'ỡ' => 'o',
            'ù' | 'ú' | 'ụ' | 'ủ' | 'ũ' | 'ư' | 'ừ' | 'ứ' | 'ự' | 'ử' | 'ữ' => 'u',
            'ỳ' | 'ý' | 'ỵ' | 'ỷ' | 'ỹ' => 'y',
            'đ' => 'd',
            c => c,
        })
        .collect()
}

fn is_sep(c: char) -> bool {
    c.is_whitespace() || matches!(c, '-' | '_' | '.' | '/' | '\\' | ':' | '(' | ')' | '·' | '…')
}

fn token_score(tok: &[char], text: &[char]) -> Option<i32> {
    if tok.is_empty() {
        return Some(0);
    }
    // khớp cả từ / đầu chuỗi
    if text.starts_with(tok) {
        return Some(400 - (text.len().saturating_sub(tok.len()) as i32).min(40));
    }
    if let Some(pos) = find_sub(text, tok) {
        let boundary = pos == 0 || is_sep(text[pos - 1]);
        let bonus = if boundary { 60 } else { 0 };
        return Some(220 + bonus - (pos as i32).min(60));
    }
    // dãy con: mọi ký tự của tok xuất hiện theo thứ tự
    let mut ti = 0usize;
    let mut last: Option<usize> = None;
    let mut score = 40i32;
    for (pi, &pc) in tok.iter().enumerate() {
        let mut found = None;
        let mut j = ti;
        while j < text.len() {
            if text[j] == pc {
                found = Some(j);
                break;
            }
            j += 1;
        }
        let j = found?;
        if pi == 0 {
            if j == 0 {
                score += 30;
            } else if is_sep(text[j - 1]) {
                score += 20;
            }
        }
        if let Some(l) = last {
            if j == l + 1 {
                score += 25;
            } else {
                score -= ((j - l - 1) as i32).min(15);
            }
        }
        last = Some(j);
        ti = j + 1;
    }
    score -= ((text.len() as i32 - tok.len() as i32) / 8).min(15);
    Some(score)
}

fn find_sub(hay: &[char], needle: &[char]) -> Option<usize> {
    if needle.is_empty() || needle.len() > hay.len() {
        return None;
    }
    (0..=hay.len() - needle.len()).find(|&i| &hay[i..i + needle.len()] == needle)
}

/// Điểm càng cao càng khớp. Nhiều từ trong mẫu: mọi từ phải khớp (cộng điểm).
pub fn score(pattern: &str, text: &str) -> Option<i32> {
    let p = fold(pattern.trim());
    if p.is_empty() {
        return Some(0);
    }
    let t = fold(text);
    if t.is_empty() {
        return None;
    }
    let toks: Vec<&[char]> = p.split(|c: &char| c.is_whitespace()).filter(|x| !x.is_empty()).collect();
    if toks.is_empty() {
        return Some(0);
    }
    let mut total = 0i32;
    for tok in &toks {
        total += token_score(tok, &t)?;
    }
    // thưởng khi cả cụm khớp liền
    if t.starts_with(&p) {
        total += 150;
    } else if find_sub(&t, &p).is_some() {
        total += 80;
    }
    if t == p {
        total += 200;
    }
    Some(total)
}

/// Chấm trên nhiều trường (tiêu đề nặng hơn phụ đề / từ khoá). Trả điểm tốt nhất.
pub fn score_fields(pattern: &str, title: &str, extras: &[&str]) -> Option<i32> {
    let mut best: Option<i32> = score(pattern, title);
    for (i, extra) in extras.iter().enumerate() {
        if let Some(s) = score(pattern, extra) {
            let weighted = s * 3 / 4 - (i as i32 + 1) * 5;
            best = Some(match best {
                Some(b) => b.max(weighted),
                None => weighted,
            });
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix_beats_substring_beats_subsequence() {
        let pre = score("chr", "Chrome").unwrap();
        let sub = score("rom", "Chrome").unwrap();
        let seq = score("crm", "Chrome").unwrap();
        assert!(pre > sub, "{pre} > {sub}");
        assert!(sub > seq, "{sub} > {seq}");
    }

    #[test]
    fn word_boundary_and_case_insensitive() {
        let boundary = score("pro", "Visual Studio Pro").unwrap();
        let inner = score("dio", "Visual Studio Pro").unwrap();
        assert!(boundary > inner);
        assert!(score("CHROME", "chrome").is_some());
    }

    #[test]
    fn vietnamese_diacritics_folded() {
        assert!(score("chup", "Chụp toàn màn hình").is_some());
        assert!(score("cai dat", "Cài đặt S.ynk").is_some());
        assert!(score("don dep", "Dọn dẹp ổ C").is_some());
    }

    #[test]
    fn multi_token_requires_all_tokens() {
        assert!(score("chup vung", "Chụp vùng / cửa sổ").is_some());
        assert!(score("chup quay", "Chụp toàn màn hình").is_none());
        assert!(score("xyz", "Chrome").is_none());
    }

    #[test]
    fn empty_pattern_matches_everything_equally() {
        assert_eq!(score("", "Chrome"), Some(0));
        assert_eq!(score("   ", "Chrome"), Some(0));
    }

    #[test]
    fn score_fields_prefers_title() {
        let t = score_fields("chrome", "Chrome", &["Browser · Start Menu"]).unwrap();
        let e = score_fields("browser", "Chrome", &["Browser · Start Menu"]).unwrap();
        assert!(t > 0 && e > 0);
        assert!(score_fields("nothing", "Chrome", &["Browser"]).is_none());
    }
}
