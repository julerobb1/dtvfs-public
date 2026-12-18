use crate::error::{Error, Result};

/// Parse a byte count: `512`, `64K`, `1.5M`, `2GiB`, `0x1000`.
///
/// Suffixes are binary (`K`/`KiB`/`KB` = 1024).
pub fn parse_byte_size(input: &str) -> Result<u64> {
    let s = input.trim();
    if s.is_empty() {
        return Err(Error::InvalidSize("empty size".into()));
    }
    if let Some(hex) = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
    {
        return u64::from_str_radix(hex.replace('_', "").as_str(), 16)
            .map_err(|_| Error::InvalidSize(s.into()));
    }

    let (num, suffix) = split_num_suffix(s);
    let suffix = suffix.to_ascii_lowercase();
    let factor: u64 = match suffix.as_str() {
        "" | "b" | "B" => 1,
        "k" | "kb" | "kib" => 1024,
        "m" | "mb" | "mib" => 1024 * 1024,
        "g" | "gb" | "gib" => 1024 * 1024 * 1024,
        "t" | "tb" | "tib" => 1024u64 * 1024 * 1024 * 1024,
        _ => return Err(Error::InvalidSize(format!("unknown size suffix in {s:?}"))),
    };

    if num.contains('.') {
        let v: f64 = num
            .parse()
            .map_err(|_| Error::InvalidSize(s.into()))?;
        if !v.is_finite() || v < 0.0 {
            return Err(Error::InvalidSize(s.into()));
        }
        Ok((v * factor as f64) as u64)
    } else {
        let v: u64 = num
            .replace('_', "")
            .parse()
            .map_err(|_| Error::InvalidSize(s.into()))?;
        v.checked_mul(factor)
            .ok_or_else(|| Error::InvalidSize(format!("size overflow: {s}")))
    }
}

fn split_num_suffix(s: &str) -> (&str, &str) {
    let bytes = s.as_bytes();
    let mut i = 0;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }
    while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'_' || bytes[i] == b'.') {
        i += 1;
    }
    if i == 0 {
        return (s, "");
    }
    (&s[..i], s[i..].trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_and_suffixed() {
        assert_eq!(parse_byte_size("512").unwrap(), 512);
        assert_eq!(parse_byte_size("1K").unwrap(), 1024);
        assert_eq!(parse_byte_size("64KiB").unwrap(), 64 * 1024);
        assert_eq!(parse_byte_size("2M").unwrap(), 2 * 1024 * 1024);
        assert_eq!(parse_byte_size("1.5K").unwrap(), 1536);
        assert_eq!(parse_byte_size("0x1000").unwrap(), 4096);
        assert!(parse_byte_size("").is_err());
        assert!(parse_byte_size("nope").is_err());
    }
}
