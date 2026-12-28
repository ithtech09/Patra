use criterion::{black_box, criterion_group, criterion_main, Criterion};
use patra_core_buffer::TextBuffer;

fn bench_typing_latency(c: &mut Criterion) {
    c.bench_function("insert_single_char_under_5ms", |b| {
        b.iter(|| {
            let mut buf = TextBuffer::new("fn main() {}
".repeat(100));
            let _ = buf.insert(black_box(12), black_box("a"));
        });
    });
}

criterion_group!(benches, bench_typing_latency);
criterion_main!(benches);
