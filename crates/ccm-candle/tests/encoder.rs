//! Offline comparison with Transformers 5.27.1 float32 reference vectors.
#![cfg(feature = "runtime")]
use ccm_ai::{Batch, EmbedModel, Role};
use ccm_candle::Encoder;

#[test]
#[ignore = "requires the pinned model installation"]
fn checkpoint_parity() {
    let mut encoder = Encoder::open("embeddinggemma-2").unwrap();
    let mut inputs = vec!["task: code retrieval | query: parser.rs fn parse() {}".to_owned()];
    for n in ["parse", "parse_test", "render", "sort", "walk", "measure"] {
        inputs.push(format!("title: {n}.rs | text: fn {n}() {{}}"));
    }
    inputs.push(format!("title: long.rs | text:{}", " let".repeat(1030)));
    let texts: Vec<_> = inputs.iter().map(String::as_str).collect();
    let rows = encoder
        .embed(Batch {
            role: Role::Document,
            inputs: &texts,
            dimension: 768,
            limit: 8192,
        })
        .unwrap();
    let mut reference = Vec::new();
    for (i, input) in inputs.iter().enumerate() {
        let file = std::fs::read_to_string(format!("tests/reference/ref{i}")).unwrap();
        let (ids, vector) = file.split_once('\n').unwrap();
        let expected: Vec<u32> = ids.split_whitespace().map(|v| v.parse().unwrap()).collect();
        assert_eq!(encoder.ids(input).unwrap(), expected);
        reference.push(
            vector
                .split_whitespace()
                .map(|v| v.parse().unwrap())
                .collect::<Vec<f32>>(),
        );
        let score = dot(&rows[i], &reference[i]);
        println!("input {i}: {score}");
        assert!(score >= 0.999);
    }
    assert_eq!(top(&rows), top(&reference));
}
fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}
fn top(v: &[Vec<f32>]) -> Vec<usize> {
    let mut ids: Vec<_> = (1..7).collect();
    ids.sort_by(|&a, &b| dot(&v[0], &v[b]).total_cmp(&dot(&v[0], &v[a])));
    ids.truncate(5);
    ids
}
