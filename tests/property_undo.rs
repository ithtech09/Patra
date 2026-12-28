use patra_core_buffer::TextBuffer;

#[test]
fn property_insert_delete_undo_identity() {
    let initial = "fn main() { println!("Patra"); }";
    let mut buf = TextBuffer::new(initial);
    let _ = buf.insert(10, " // comment");
    let _ = buf.delete(0, 2);
    assert!(buf.undo());
    assert!(buf.undo());
    assert_eq!(buf.as_str(), initial);
}
