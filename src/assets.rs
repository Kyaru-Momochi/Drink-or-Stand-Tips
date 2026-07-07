pub fn app_icon_ico() -> &'static [u8] {
    include_bytes!("../assets/app.ico")
}

pub fn select_icon_image(ico: &[u8], desired_size: u8) -> Option<&[u8]> {
    if ico.len() < 6 || ico[0..4] != [0, 0, 1, 0] {
        return None;
    }

    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let entries_end = 6usize.checked_add(count.checked_mul(16)?)?;
    if ico.len() < entries_end {
        return None;
    }

    let mut best: Option<(u16, &[u8])> = None;
    for index in 0..count {
        let entry = 6 + index * 16;
        let size = if ico[entry] == 0 {
            256
        } else {
            ico[entry] as u16
        };
        let bytes_len = u32::from_le_bytes([
            ico[entry + 8],
            ico[entry + 9],
            ico[entry + 10],
            ico[entry + 11],
        ]) as usize;
        let offset = u32::from_le_bytes([
            ico[entry + 12],
            ico[entry + 13],
            ico[entry + 14],
            ico[entry + 15],
        ]) as usize;
        let end = offset.checked_add(bytes_len)?;
        if end > ico.len() {
            return None;
        }

        let score = size.abs_diff(desired_size as u16);
        if best
            .map(|(best_score, _)| score < best_score)
            .unwrap_or(true)
        {
            best = Some((score, &ico[offset..end]));
        }
    }

    best.map(|(_, image)| image)
}
