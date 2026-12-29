pub(crate) fn group_slot(digit: u8) -> Option<usize> {
    if (b'1'..=b'9').contains(&digit) {
        Some((digit - b'1') as usize)
    } else {
        None
    }
}


