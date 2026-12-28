use patra_core_buffer::TextBuffer;

#[test]
fn smoke_fuzz_buffer_no_panic() {
    let mut buf = TextBuffer::new("Patra Aksara Jawa");
    for i in 0..10_000usize {
        let pos = i % (buf.len_bytes() + 1);
        let _ = buf.insert(pos, "x");
        if i % 3 == 0 {
            let _ = buf.delete(0, 1);
        }
    }
    assert!(!buf.is_empty());
}
