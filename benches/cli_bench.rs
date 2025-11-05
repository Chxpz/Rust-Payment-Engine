use criterion::{black_box, criterion_group, criterion_main, Criterion};

fn bench_cli_sample_input(c: &mut Criterion) {
    let bin = assert_cmd::cargo::cargo_bin!("payment_engine");
    c.bench_function("cli_sample_input", |b| {
        b.iter(|| {
            let output = std::process::Command::new(&bin)
                .arg("examples/sample_input.csv")
                .output()
                .expect("run payment_engine");
            assert!(output.status.success());
            black_box(output.stdout);
        });
    });
}

criterion_group!(benches, bench_cli_sample_input);
criterion_main!(benches);


