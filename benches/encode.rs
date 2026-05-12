use criterion::{black_box, criterion_group, criterion_main, Criterion, Throughput};

fn bench_encode(c: &mut Criterion) {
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

    let mut group = c.benchmark_group("encode");
    group.throughput(Throughput::Bytes(input.len() as u64));
    group.bench_function("delta_d1_64k", |b| {
        b.iter(|| deltazippy::encode(black_box(&input), 1));
    });
    group.bench_function("delta_d4_64k", |b| {
        b.iter(|| deltazippy::encode(black_box(&input), 4));
    });
    group.finish();
}

criterion_group!(benches, bench_encode);
criterion_main!(benches);
