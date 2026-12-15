use super::*;

const TOTAL: &str = "fn total(values: &[u64]) -> u64 {
    let mut sum = 0;
    for value in values {
        if *value > 10 {
            sum += value * 2;
        } else {
            sum += value;
        }
    }
    sum
}
";

const DESCRIBE: &str = "fn describe(name: &str, count: usize) -> String {
    let label = name.to_uppercase();
    let total = count.saturating_mul(2);
    let plural = if count == 1 { \"\" } else { \"s\" };
    format!(\"{label}: {total} item{plural}\")
}
";

const PATHS: [&str; 4] = ["a.rs", "b.rs", "c.rs", "d.rs"];

/// Marks a line as code unless it is blank or a `//` comment.
fn flags(text: &str) -> Vec<bool> {
    let count = prepare::physical_line_count(text.as_bytes());
    text.split('\n')
        .take(count)
        .map(|line| {
            let line = line.trim();
            !line.is_empty() && !line.starts_with("//")
        })
        .collect()
}

/// Runs `find_clones` over `texts` with code flags from `flags`.
fn run(texts: &[String], options: &Options) -> Result<Report, Error> {
    let flags: Vec<Vec<bool>> = texts.iter().map(|text| flags(text)).collect();
    let sources: Vec<Source<'_>> = texts
        .iter()
        .zip(&flags)
        .enumerate()
        .map(|(index, (text, code))| Source {
            path: PATHS[index],
            text: text.as_bytes(),
            code,
        })
        .collect();
    find_clones(&sources, options)
}

fn clones(texts: &[String]) -> Report {
    run(texts, &Options::default()).unwrap()
}

fn ranges(class: &CloneClass) -> Vec<(usize, Range<usize>)> {
    class
        .occurrences
        .iter()
        .map(|occurrence| (occurrence.source, occurrence.lines.clone()))
        .collect()
}

#[test]
fn identical_function_in_two_files_is_found_once() {
    let a = format!("use std::io;\n\n{TOTAL}");
    let b = format!("const LIMIT: u32 = 1;\nconst OTHER: u32 = 2;\n\n\n{TOTAL}\nfn main() {{}}\n");
    let report = clones(&[a, b]);
    assert_eq!(report.classes.len(), 1);
    assert_eq!(report.classes[0].lines, 11);
    assert_eq!(ranges(&report.classes[0]), [(0, 2..13), (1, 4..15)]);
    assert_eq!(report.duplicated, [11, 11]);
    assert_eq!(report.code_lines, 12 + 14);
    assert!(!report.truncated);
}

#[test]
fn whitespace_and_indentation_differences_still_match() {
    let b = TOTAL
        .replace("    ", "\t")
        .replace(" = ", "  =   ")
        .replace(" {", "\t {");
    let report = clones(&[TOTAL.to_string(), format!("  \n{b}")]);
    assert_eq!(report.classes.len(), 1);
    assert_eq!(ranges(&report.classes[0]), [(0, 0..11), (1, 1..12)]);
}

#[test]
fn comments_and_blank_lines_do_not_break_a_clone() {
    let mut b = String::from("// header\n");
    for (index, line) in TOTAL.lines().enumerate() {
        b.push_str(line);
        b.push('\n');
        if index == 3 || index == 6 {
            b.push_str("        // explain the branch\n\n");
        }
    }
    let report = clones(&[TOTAL.to_string(), b]);
    assert_eq!(report.classes.len(), 1);
    assert_eq!(report.classes[0].lines, 11);
    assert_eq!(ranges(&report.classes[0]), [(0, 0..11), (1, 1..16)]);
    assert_eq!(report.duplicated, [11, 11]);
}

#[test]
fn brace_only_windows_are_ignored() {
    let braces = "}\n".repeat(20);
    let report = clones(&[braces.clone(), braces]);
    assert!(report.classes.is_empty());
    assert_eq!(report.windows, 0);
    assert_eq!(report.duplicated, [0, 0]);
    assert_eq!(report.code_lines, 40);
}

#[test]
fn window_just_below_min_chars_is_ignored() {
    // Six lines of ten characters each make 60; the limit 61 rejects them.
    let text = "abcdefghij\n".repeat(6);
    let texts = [text.clone(), text];
    let strict = Options {
        min_chars: 61,
        ..Options::default()
    };
    assert!(run(&texts, &strict).unwrap().classes.is_empty());
    assert_eq!(clones(&texts).classes.len(), 1);
}

#[test]
fn region_repeated_three_times_forms_one_class() {
    let texts = [
        format!("mod a;\n{TOTAL}"),
        format!("mod b;\n\n{TOTAL}"),
        format!("{TOTAL}mod c;\n"),
    ];
    let report = clones(&texts);
    assert_eq!(report.classes.len(), 1);
    assert_eq!(
        ranges(&report.classes[0]),
        [(0, 1..12), (1, 2..13), (2, 0..11)]
    );
}

#[test]
fn self_overlap_gives_disjoint_occurrences() {
    let text = "let value = compute(alpha, beta, gamma);\n".repeat(20);
    let report = clones(&[text]);
    assert!(!report.classes.is_empty());
    for class in &report.classes {
        assert!(class.occurrences.len() >= 2);
        for pair in class.occurrences.windows(2) {
            if pair[0].source == pair[1].source {
                assert!(pair[0].lines.end <= pair[1].lines.start, "{class:?}");
            }
        }
    }
    assert_eq!(report.duplicated, [20]);
}

#[test]
fn too_many_windows_is_a_limit_error() {
    let options = Options {
        max_windows: 1,
        ..Options::default()
    };
    let error = run(&[TOTAL.to_string(), TOTAL.to_string()], &options).unwrap_err();
    assert_eq!(error.code, "clone-limit");
}

#[test]
fn mismatched_code_flags_are_an_input_error() {
    let source = Source {
        path: "a.rs",
        text: b"one\ntwo\n",
        code: &[true],
    };
    let error = find_clones(&[source], &Options::default()).unwrap_err();
    assert_eq!(error.code, "clone-input");
    assert!(error.message.contains("a.rs"));
}

#[test]
fn classes_are_ordered_and_reports_repeat() {
    let texts = [
        format!("{TOTAL}\n{DESCRIBE}"),
        format!("{DESCRIBE}\n{TOTAL}"),
    ];
    let first = clones(&texts);
    assert_eq!(first, clones(&texts));
    let lines: Vec<usize> = first.classes.iter().map(|class| class.lines).collect();
    assert_eq!(lines, [11, 6]);
    assert_eq!(ranges(&first.classes[0]), [(0, 0..11), (1, 7..18)]);
    assert_eq!(ranges(&first.classes[1]), [(0, 12..18), (1, 0..6)]);
}

#[test]
fn caps_set_truncated() {
    let texts = [
        format!("{TOTAL}\n{DESCRIBE}"),
        format!("{DESCRIBE}\n{TOTAL}"),
        format!("// c\n{TOTAL}"),
    ];
    let few_classes = Options {
        max_classes: 1,
        ..Options::default()
    };
    let report = run(&texts, &few_classes).unwrap();
    assert_eq!(report.classes.len(), 1);
    assert!(report.truncated);
    let small_groups = Options {
        max_group: 2,
        ..Options::default()
    };
    let report = run(&texts, &small_groups).unwrap();
    assert!(report.truncated);
    assert!(
        report
            .classes
            .iter()
            .all(|class| class.occurrences.len() == 2)
    );
}

#[test]
fn empty_input_gives_empty_report() {
    let report = find_clones(&[], &Options::default()).unwrap();
    assert!(report.classes.is_empty());
    assert_eq!(report.code_lines, 0);
    assert!(!report.truncated);
}
