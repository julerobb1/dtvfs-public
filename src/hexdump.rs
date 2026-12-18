/// Classic 16-byte hex + ASCII dump, offsets shown as 8 hex digits.
pub fn hexdump(data: &[u8], base_offset: u64) -> String {
    hexdump_width(data, base_offset, 16)
}

pub fn hexdump_width(data: &[u8], base_offset: u64, width: usize) -> String {
    let width = width.max(1);
    if data.is_empty() {
        return String::new();
    }

    let mut out = String::new();
    for (row, chunk) in data.chunks(width).enumerate() {
        let offset = base_offset + (row * width) as u64;
        out.push_str(&format!("{offset:08x}  "));

        for i in 0..width {
            if i == width / 2 {
                out.push(' ');
            }
            if let Some(b) = chunk.get(i) {
                out.push_str(&format!("{b:02x} "));
            } else {
                out.push_str("   ");
            }
        }
        out.push_str(" |");
        for &b in chunk {
            out.push(ascii_dot(b));
        }
        out.push_str("|\n");
    }
    out
}

fn ascii_dot(b: u8) -> char {
    if (0x20..0x7f).contains(&b) {
        b as char
    } else {
        '.'
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dumps_xfsb_header() {
        let dump = hexdump(b"XFSB", 0);
        assert!(dump.contains("00000000"));
        assert!(dump.contains("58 46 53 42"));
        assert!(dump.contains("|XFSB|"));
    }
}
