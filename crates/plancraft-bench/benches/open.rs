//! `cargo bench -p plancraft-bench --bench open` : ouverture de la maison de référence par
//! `project.open` (S00.5/REQ-03, REQ-07), mesurée par criterion.

use criterion::{criterion_group, criterion_main, Criterion};
use plancraft_bench::{house, open_once, write_reference};

fn open(c: &mut Criterion) {
    let path = write_reference("maison-r1-cave", house);
    let reg = plancraft_render::command::registry();
    let mut g = c.benchmark_group("project.open");
    g.sample_size(10);
    g.bench_function("maison-r1-cave", |b| {
        b.iter_custom(|iters| (0..iters).map(|_| open_once(&reg, &path)).sum())
    });
    g.finish();
}

criterion_group!(benches, open);
criterion_main!(benches);
