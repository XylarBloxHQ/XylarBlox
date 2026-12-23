pub fn take_complete_lines(buffer: &mut Vec<u8>) -> Option<String> {
    let end = buffer.iter().rposition(|&byte| byte == b'\n')? + 1;
    let remaining = buffer.split_off(end);
    Some(into_text(std::mem::replace(buffer, remaining)))
}

pub fn into_text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes)
        .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incomplete_lines_wait_for_the_next_chunk() {
        let mut bytes = b"first\nsecond\npar".to_vec();
        assert_eq!(
            take_complete_lines(&mut bytes).as_deref(),
            Some("first\nsecond\n")
        );
        assert_eq!(bytes, b"par");
        assert_eq!(take_complete_lines(&mut bytes), None);
        bytes.extend_from_slice(b"tial\n");
        assert_eq!(
            take_complete_lines(&mut bytes).as_deref(),
            Some("partial\n")
        );
        assert!(bytes.is_empty());
    }

    #[test]
    fn split_unicode_is_not_replaced() {
        let mut bytes = vec![b'a', 0xe2];
        assert_eq!(take_complete_lines(&mut bytes), None);
        bytes.extend_from_slice(&[0x82, 0xac, b'\n']);
        assert_eq!(take_complete_lines(&mut bytes).as_deref(), Some("a€\n"));
    }

    #[test]
    fn invalid_bytes_and_unterminated_output_are_preserved_lossily() {
        let mut bytes = b"ok\n\xff\nlast".to_vec();
        assert_eq!(take_complete_lines(&mut bytes).as_deref(), Some("ok\n�\n"));
        assert_eq!(into_text(bytes), "last");
        assert_eq!(take_complete_lines(&mut Vec::new()), None);
    }

    #[test]
    fn complete_utf8_reuses_the_original_allocation() {
        let mut bytes = b"first\nsecond\n".to_vec();
        let allocation = bytes.as_ptr();
        let output = take_complete_lines(&mut bytes).unwrap();
        assert_eq!(output.as_ptr(), allocation);
    }
}
