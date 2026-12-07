pub fn omitted_marker(lines: usize, bytes: usize) -> String {
    format!(
        "\n[\u{2026} {} lines ({} bytes) omitted \u{2026}]\n",
        lines, bytes
    )
}

pub fn truncate_middle(s: &str, byte_limit: usize) -> String {
    let len = s.len();

    if len <= byte_limit {
        // the byte limit is recommended to be >= 128
        return s.into();
    }

    let mut head_ind = byte_limit / 4;
    let mut tail_ind = len - (byte_limit / 2);

    while !s.is_char_boundary(head_ind) {
        head_ind -= 1;
    }

    while !s.is_char_boundary(tail_ind) {
        tail_ind += 1;
    }

    let head = &s[..head_ind];
    let tail = &s[tail_ind..];

    let lines = s[head.len()..len - tail.len()].matches('\n').count();
    let marker = omitted_marker(lines, len - head.len() - tail.len());
    format!("{head}{marker}{tail}")
}

// TESTS
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_strings_are_unchanged() {
        assert_eq!(truncate_middle("hello", 100), "hello");
    }

    #[test]
    fn long_strings_keep_head_and_tail_within_budget() {
        let s: String = (0..2000).map(|i| format!("line {i}\n")).collect();
        let out = truncate_middle(&s, 1000);
        assert!(out.len() <= 1000, "len {}", out.len());
        assert!(out.starts_with("line 0\n"));
        assert!(out.ends_with("line 1999\n"));

        // The marker's numbers must account for exactly the bytes and lines removed.
        let (head, rest) = out.split_once("\n[\u{2026} ").unwrap();
        let (marker, tail) = rest.split_once(" \u{2026}]\n").unwrap();
        let lines: usize = marker.split(' ').next().unwrap().parse().unwrap();
        let bytes: usize = marker
            .split('(')
            .nth(1)
            .unwrap()
            .split(' ')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(head.len() + bytes + tail.len(), s.len());
        assert_eq!(
            lines,
            s[head.len()..s.len() - tail.len()].matches('\n').count()
        );
    }

    #[test]
    fn never_splits_a_character() {
        let s = "é".repeat(5000); // 2 bytes each
        let out = truncate_middle(&s, 501);
        assert!(out.len() <= 501);
        assert!(!out.contains('\u{FFFD}'));
    }
}
