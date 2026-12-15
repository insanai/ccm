//! Retrieval invariants use an ordered deterministic provider with no model files.
use ccm_ai::{Batch, EmbedModel, Error, Role, validate};
use ccm_semantic::{Options, Results, Search, Source};
use std::{fs, path::Path};

struct Fake(&'static str);

impl EmbedModel for Fake {
    fn space(&self) -> &str {
        self.0
    }
    fn tokens(&self, text: &str) -> Result<usize, Error> {
        Ok(text.chars().count() + 2)
    }
    fn embed(&mut self, b: Batch<'_>) -> Result<Vec<Vec<f32>>, Error> {
        Ok(b.inputs
            .iter()
            .map(|s| {
                assert!(self.tokens(s).unwrap() <= b.limit);
                let mut v = vec![0.; b.dimension];
                v[usize::from(s.contains("different"))] = 1.;
                v
            })
            .collect())
    }
}

fn run(model: &mut Fake, dir: &Path, targets: &[&str]) -> Results {
    let mut search = Search::new(
        model,
        Options {
            dimension: 256,
            tokens: 56,
            asymmetric: false,
            cache: Some(dir.into()),
        },
    )
    .unwrap();
    let text = "文".repeat(50);
    let range = 0..text.len();
    search
        .add(Source {
            path: "input",
            data: text.as_bytes(),
            right: false,
            edits: Some(std::slice::from_ref(&range)),
            counterpart: Some("renamed"),
        })
        .unwrap();
    for &path in targets {
        search
            .add(Source {
                path,
                data: b"document",
                right: true,
                edits: None,
                counterpart: None,
            })
            .unwrap();
    }
    search.finish()
}

#[test]
fn ordered_batch_and_validation() {
    let inputs = ["different", "same", "different"];
    let rows = Fake("a")
        .embed(Batch {
            role: Role::Document,
            inputs: &inputs,
            dimension: 256,
            limit: 64,
        })
        .unwrap();
    validate(&rows, 3, 256).unwrap();
    assert_eq!(rows[0], rows[2]);
    assert_ne!(rows[0], rows[1]);
    assert!(validate(&rows, 1, 256).is_err());
    assert!(validate(&rows, 3, 768).is_err());
    for invalid in [f32::NAN, f32::INFINITY, 0., 2.] {
        assert!(validate(&[vec![invalid]], 1, 1).is_err());
    }
}

#[test]
fn cache_preserves_order_and_isolates_membership() {
    let dir = std::env::temp_dir().join(format!("ccm-vectors-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let paths = [
        "renamed",
        "input",
        "different",
        "f",
        "e",
        "a",
        "d",
        "c",
        "b",
    ];
    let mut model = Fake("first");
    let cold = run(&mut model, &dir, &paths);
    assert!(cold.queries > 1);
    assert_eq!(cold.hits, 0);
    assert_eq!(
        cold.matches
            .iter()
            .map(|m| m.target.path.as_str())
            .collect::<Vec<_>>(),
        ["a", "b", "c", "d", "e"]
    );
    let warm = run(&mut model, &dir, &paths);
    assert_eq!(warm.queries + warm.documents, warm.hits);
    assert_eq!(warm.matches, cold.matches);
    let changed = run(&mut model, &dir, &["new", "b"]);
    assert_eq!(changed.matches.len(), 2);
    assert_eq!(changed.hits, changed.queries + 1);
    assert_eq!(run(&mut Fake("second"), &dir, &paths).hits, 0);
    for path in fs::read_dir(&dir).unwrap() {
        fs::write(path.unwrap().path(), b"broken").unwrap();
    }
    let repaired = run(&mut model, &dir, &paths);
    assert_eq!(repaired.hits, 0);
    assert_eq!(cold.matches, repaired.matches);
    fs::remove_dir_all(dir).unwrap();
}
