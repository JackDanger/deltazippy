use criterion::{black_box, criterion_group, criterion_main, Criterion, Throughput};

fn bench_decode(c: &mut Criterion) {
    // 64 KiB of seeded pseudo-random bytes simulating interleaved sample data.
    let input: Vec<u8> = {
        let mut state: u64 = 42;
        (0..64 * 1024)
            .map(|_| {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                (state >> 33) as u8
            })
            .collect()
    };
    // Pre-encode so the decode bench has real delta-encoded data.
    let encoded_d1 = deltazippy::encode(&input, 1);
    let encoded_d4 = deltazippy::encode(&input, 4);

    let mut group = c.benchmark_group("decode");
    group.throughput(Throughput::Bytes(input.len() as u64));
    group.bench_function("delta_d1_64k", |b| {
        b.iter(|| deltazippy::decode(black_box(&encoded_d1), 1));
    });
    group.bench_function("delta_d4_64k", |b| {
        b.iter(|| deltazippy::decode(black_box(&encoded_d4), 4));
    });
    group.finish();
}

criterion_group!(benches, bench_decode);
criterion_main!(benches);
