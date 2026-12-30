pub fn unhex_limited(data: &str, limit: usize) -> Option<Vec<u8>> {
    if data.len() % 2 != 0 || data.len() > limit {
        return None;
    }
    data.as_bytes()
        .chunks_exact(2)
        .map(|p| {
            Some((char::from(p[0]).to_digit(16)? as u8) * 16 + char::from(p[1]).to_digit(16)? as u8)
        })
        .collect()
}
