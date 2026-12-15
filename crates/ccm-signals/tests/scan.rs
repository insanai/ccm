//! End-to-end tests of `scan` over small sources in each language family.

use ccm_signals::{Finding, Options, Severity, rules, scan};

/// Scans `text` with every line marked as code and returns the rule ids found.
fn ids(text: &str, language: &str) -> Vec<&'static str> {
    let findings = scan(text.as_bytes(), language, &[], &Options::default());
    findings
        .iter()
        .map(|finding| rules()[finding.rule].id)
        .collect()
}

/// Asserts that each line of `positive` triggers `rule` and no line of `negative` does.
fn check(language: &str, rule: &str, positive: &[&str], negative: &[&str]) {
    for line in positive {
        assert!(
            ids(line, language).contains(&rule),
            "{rule} should match {line:?}"
        );
    }
    for line in negative {
        assert!(
            !ids(line, language).contains(&rule),
            "{rule} should not match {line:?}"
        );
    }
}

#[test]
fn c_family() {
    check(
        "C",
        "c-strcpy",
        &["strcpy(dst, src);", "  std::strcpy (d, s);"],
        &[
            "my_strcpy(dst, src);",
            "strcpy_s(dst, n, src);",
            "s.strcpy(dst, src);",
        ],
    );
    check(
        "C Header",
        "c-gets",
        &["char *p = gets(buffer);"],
        &["fgets(buffer, n, f);"],
    );
    check(
        "C++",
        "c-system",
        &["system(\"ls\");"],
        &["int system_count = 0;", "system;"],
    );
    check(
        "Objective C",
        "c-sprintf",
        &["sprintf(out, \"%d\", n);"],
        &["snprintf(o, n, f);"],
    );
    check(
        "Objective C++",
        "c-alloca",
        &["p = alloca(n);"],
        &["p = malloc(n);"],
    );
    check(
        "C",
        "c-mktemp",
        &["mktemp(template);"],
        &["mkstemp(template);"],
    );
}

#[test]
fn python_family() {
    check(
        "Python",
        "py-eval",
        &["x = eval(text)"],
        &["evaluate(x)", "model.eval()"],
    );
    check(
        "Python",
        "py-pickle",
        &["data = pickle.loads(blob)", "pickle.load(f)"],
        &["cpickle.loads(blob)", "pickle.dumps(x)"],
    );
    check(
        "Python",
        "py-yaml-load",
        &["yaml.load(stream)"],
        &["yaml.safe_load(stream)"],
    );
    check(
        "Python",
        "py-shell-true",
        &["subprocess.run(cmd, shell=True)"],
        &["subprocess.run(cmd, shell=False)", "if shell == True:"],
    );
    check(
        "Python",
        "py-verify-false",
        &["requests.get(url, verify=False)"],
        &["requests.get(url, verify=True)"],
    );
    check(
        "Python",
        "py-weak-hash",
        &["hashlib.md5(data)"],
        &["hashlib.sha256(data)"],
    );
    check(
        "Python",
        "py-os-system",
        &["os.system(cmd)"],
        &["pos.system(cmd)"],
    );
}

#[test]
fn script_family() {
    check(
        "JavaScript",
        "js-eval",
        &["eval(code);"],
        &["evaluate(code);", "obj.eval(code);"],
    );
    check(
        "TypeScript",
        "js-new-function",
        &["const f = new Function('a', body);"],
        &["const f = new FunctionCall();"],
    );
    check(
        "JavaScript",
        "js-inner-html",
        &["el.innerHTML = html;", "el.outerHTML+=x;"],
        &["if (el.innerHTML === html) {}", "const s = el.innerHTML;"],
    );
    check(
        "JSX",
        "js-dangerous-html",
        &["<div dangerouslySetInnerHTML={x} />"],
        &["<div />"],
    );
    check(
        "JavaScript",
        "js-child-process-exec",
        &["require('child_process').exec(cmd);", "cp.execSync(cmd);"],
        &["/ab/.exec(text);", "child_process.execFile('ls', []);"],
    );
    check(
        "TypeScript",
        "js-weak-hash",
        &["crypto.createHash('md5')"],
        &["crypto.createHash('sha256')"],
    );
    check(
        "JavaScript",
        "js-tls-unverified",
        &["{ rejectUnauthorized: false }"],
        &["{ rejectUnauthorized: true }"],
    );
    check(
        "JavaScript",
        "js-document-write",
        &["document.write(html);"],
        &["doc.write(x);"],
    );
}

#[test]
fn rust_family() {
    check(
        "Rust",
        "rust-unsafe",
        &["unsafe { ptr.read() }", "pub unsafe fn f() {}"],
        &["#![forbid(unsafe_code)]", "let unsafe_count = 0;"],
    );
    check(
        "Rust",
        "rust-transmute",
        &["let x: u32 = std::mem::transmute(f);"],
        &["let x = f.to_bits();"],
    );
}

#[test]
fn go_family() {
    check(
        "Go",
        "go-shell-command",
        &[
            "cmd := exec.Command(\"sh\", \"-c\", line)",
            "exec.Command(\"/bin/bash\", \"-c\", s)",
        ],
        &["exec.Command(\"ls\", \"-l\")", "exec.Command(\"shasum\")"],
    );
    check(
        "Go",
        "go-weak-hash",
        &["h := md5.New()"],
        &["h := sha256.New()"],
    );
    check(
        "Go",
        "go-tls-insecure",
        &["InsecureSkipVerify: true,"],
        &["InsecureSkipVerify: false,"],
    );
    check(
        "Go",
        "go-unsafe-pointer",
        &["p := unsafe.Pointer(&x)"],
        &["p := &x"],
    );
}

#[test]
fn jvm_family() {
    check(
        "Java",
        "jvm-runtime-exec",
        &["Runtime.getRuntime().exec(cmd);"],
        &["new ProcessBuilder(args).start();"],
    );
    check(
        "Kotlin",
        "jvm-object-input-stream",
        &["val s = ObjectInputStream(input)"],
        &["val s = DataInputStream(input)"],
    );
    check(
        "Java",
        "jvm-weak-hash",
        &["MessageDigest.getInstance(\"SHA-1\");"],
        &["MessageDigest.getInstance(\"SHA-256\");"],
    );
}

#[test]
fn php_family() {
    check(
        "PHP",
        "php-eval",
        &["eval($code);"],
        &["$evaluator->run();"],
    );
    check(
        "PHP",
        "php-command",
        &["shell_exec($cmd);", "exec($cmd);"],
        &["$pdo->exec($sql);"],
    );
    check(
        "PHP",
        "php-unserialize",
        &["$x = unserialize($data);"],
        &["$x = serialize($d);"],
    );
    check(
        "PHP",
        "php-weak-hash",
        &["$h = md5($password);"],
        &["$h = md5_file($path);"],
    );
}

#[test]
fn ruby_family() {
    check(
        "Ruby",
        "rb-eval",
        &["eval(code)", "eval code"],
        &["instance_eval_count = 1"],
    );
    check(
        "Ruby",
        "rb-system",
        &["system \"rm -rf #{dir}\""],
        &["filesystem(x)"],
    );
    check(
        "Ruby",
        "rb-marshal-load",
        &["Marshal.load(data)"],
        &["Marshal.dump(data)"],
    );
    check(
        "Ruby",
        "rb-yaml-load",
        &["YAML.load(text)"],
        &["YAML.safe_load(text)"],
    );
}

#[test]
fn shell_family() {
    check(
        "Shell",
        "sh-pipe-to-shell",
        &[
            "curl -fsSL https://example.org/install.sh | sh",
            "wget -qO- https://example.org/x |sudo -E bash",
            "curl -s url | /bin/bash -s -- --yes",
        ],
        &[
            "curl -o install.sh https://example.org/install.sh",
            "curl url || shutdown",
            "curl url | shasum",
        ],
    );
    check(
        "Dockerfile",
        "sh-pipe-to-shell",
        &["RUN curl -sL url | bash -"],
        &[],
    );
}

#[test]
fn sql_heuristic() {
    let positive = [
        "q = \"SELECT * FROM users WHERE id = \" + user_id",
        "cur.execute(f\"select name from t where id = {x}\")",
        "db.query(`DELETE FROM t WHERE id = ${id}`)",
        "$sql = \"UPDATE users SET name = '\" . $name . \"'\";",
        "query := fmt.Sprintf(\"SELECT * FROM t WHERE id = %s\", id)",
    ];
    for (line, language) in positive
        .iter()
        .zip(["Python", "Python", "TypeScript", "PHP", "Go"])
    {
        assert!(
            ids(line, language).contains(&"sql-string-building"),
            "{line:?}"
        );
    }
    let negative = [
        (
            "cur.execute(\"SELECT * FROM t WHERE id = %s\", (x,))",
            "Python",
        ),
        ("q = \"SELECT * FROM t WHERE id = ?\"", "Java"),
        ("q = \"SELECT * FROM t\" + suffix", "C"),
        ("total = a + \"selected\"", "Python"),
    ];
    for (line, language) in negative {
        assert!(
            !ids(line, language).contains(&"sql-string-building"),
            "{line:?}"
        );
    }
}

#[test]
fn secrets_apply_everywhere_and_never_leak() {
    let key = concat!("AKIA", "Q3XZ7RT2LMNB4KWP");
    let github = format!("ghp_{}", "Ab3".repeat(12));
    let slack = concat!("xoxp-", "2468013579-abcdef");
    let pem = concat!("-----BEGIN RSA ", "PRIVATE KEY-----");
    let text =
        format!("# aws = {key}\ntoken = {github}\n{slack}\n{pem}\napi_key = \"Zr8mQ2pLw7Tn\"\n");
    let code = [false, false, false, false, false];
    let findings = scan(text.as_bytes(), "Markdown", &code, &Options::default());
    let found: Vec<&str> = findings.iter().map(|f| rules()[f.rule].id).collect();
    assert_eq!(
        found,
        [
            "secret-aws-key",
            "secret-github-token",
            "secret-slack-token",
            "secret-private-key",
            "secret-credential",
        ]
    );
    for finding in &findings {
        for secret in [key, github.as_str(), slack, "Zr8mQ2pLw7Tn"] {
            assert!(!finding.label.contains(secret), "{:?}", finding.label);
        }
    }
}

#[test]
fn placeholder_credentials_are_skipped() {
    let text = "password = \"<your password>\"\nsecret: \"example-secret\"\n\
                apikey = \"your_api_key_here\"\nauth_token = \"xxxxxxxxxxxx\"\n";
    assert!(ids(text, "YAML").is_empty());
}

#[test]
fn comment_lines_skip_api_rules_but_not_secrets() {
    let key = concat!("AKIA", "Q3XZ7RT2LMNB4KWP");
    let text = format!("// strcpy(a, b); {key}\nstrcpy(a, b);\n");
    let findings = scan(text.as_bytes(), "C", &[false, true], &Options::default());
    let found: Vec<(usize, &str)> = findings
        .iter()
        .map(|f| (f.line, rules()[f.rule].id))
        .collect();
    assert_eq!(found, [(0, "secret-aws-key"), (1, "c-strcpy")]);
}

#[test]
fn findings_are_sorted_and_deduplicated() {
    let text = "x = strcpy(a, b); strcpy(c, d); gets(e);\nsystem(f); strcat(g, h);\n";
    let findings = scan(text.as_bytes(), "C", &[true, true], &Options::default());
    let found: Vec<(usize, usize, &str)> = findings
        .iter()
        .map(|f| (f.line, f.column, f.label.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            (0, 4, "strcpy"),
            (0, 32, "gets"),
            (1, 0, "system"),
            (1, 11, "strcat")
        ]
    );
    let keys: Vec<(usize, usize, usize)> = findings
        .iter()
        .map(|f| (f.line, f.column, f.rule))
        .collect();
    assert!(keys.is_sorted());
}

#[test]
fn limits_are_respected() {
    let text = "gets(a);\n".repeat(50);
    let options = Options {
        max_findings: 7,
        ..Options::default()
    };
    assert_eq!(scan(text.as_bytes(), "C", &[], &options).len(), 7);
    let options = Options {
        max_findings: 0,
        ..Options::default()
    };
    assert!(scan(text.as_bytes(), "C", &[], &options).is_empty());

    let long = format!("{}strcpy(a, b);", " ".repeat(100));
    let options = Options {
        max_line_bytes: 100,
        ..Options::default()
    };
    assert!(scan(long.as_bytes(), "C", &[], &options).is_empty());
    let options = Options {
        max_line_bytes: 107,
        ..Options::default()
    };
    assert_eq!(scan(long.as_bytes(), "C", &[], &options).len(), 1);
}

#[test]
fn odd_input_does_not_panic() {
    let text = b"\xff\xfe strcpy(a, b);\n\x80gets(\n\r\n\xc3(\nlast line strcat(x, y)";
    let short = scan(text, "C", &[true], &Options::default());
    let long = scan(text, "C", &[true; 40], &Options::default());
    assert_eq!(short, long);
    let lines: Vec<usize> = short.iter().map(|f: &Finding| f.line).collect();
    assert_eq!(lines, [0, 1, 4]);
    assert!(scan(b"", "C", &[], &Options::default()).is_empty());
    for language in [
        "C",
        "Python",
        "JavaScript",
        "Rust",
        "Go",
        "Java",
        "PHP",
        "Ruby",
        "Shell",
    ] {
        scan(
            b"|\"'(-->$${#{f'f\" . \xff",
            language,
            &[],
            &Options::default(),
        );
    }
}

#[test]
fn rule_table_is_well_formed() {
    let table = rules();
    for (index, rule) in table.iter().enumerate() {
        let kebab = rule
            .id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        assert!(
            kebab && !rule.id.starts_with('-') && !rule.id.ends_with('-'),
            "{}",
            rule.id
        );
        assert!(!rule.id.contains("--"), "{}", rule.id);
        assert!(
            table[..index].iter().all(|other| other.id != rule.id),
            "{}",
            rule.id
        );
        assert!(
            rule.title.ends_with('.') && !rule.hint.is_empty(),
            "{}",
            rule.id
        );
        assert!(rule.title.is_ascii() && rule.hint.is_ascii(), "{}", rule.id);
    }
    assert_eq!(Severity::Medium.name(), "medium");
    assert!(Severity::Info < Severity::High);
}

#[test]
fn every_rule_has_a_reachable_sample() {
    let samples = [
        (
            "C",
            "gets(a); strcpy(a, b); strcat(a, b); sprintf(a, f); vsprintf(a, f, v);",
        ),
        (
            "C",
            "system(c); popen(c, m); mktemp(t); tmpnam(t); alloca(n);",
        ),
        (
            "Python",
            "eval(a); exec(b); pickle.loads(c); marshal.load(d); shelve.open(e)",
        ),
        (
            "Python",
            "yaml.load(a); os.system(b); os.popen(c); run(d, shell=True)",
        ),
        (
            "Python",
            "tempfile.mktemp(); hashlib.sha1(a); get(u, verify=False)",
        ),
        (
            "JavaScript",
            "eval(a); new Function(b); e.innerHTML = c; document.write(d);",
        ),
        (
            "JavaScript",
            "<p dangerouslySetInnerHTML={x} />; cp.execSync(c);",
        ),
        (
            "JavaScript",
            "createHash(\"sha1\"); f({ rejectUnauthorized: false });",
        ),
        ("Rust", "unsafe { mem::transmute::<u32, f32>(x) }"),
        (
            "Go",
            "exec.Command(\"sh\"); md5.Sum(b); InsecureSkipVerify: true; unsafe.Pointer(p)",
        ),
        (
            "Java",
            "Runtime.getRuntime().exec(c); new ObjectInputStream(i);",
        ),
        ("Java", "MessageDigest.getInstance(\"MD5\");"),
        ("PHP", "eval($a); passthru($b); unserialize($c); sha1($d);"),
        ("Ruby", "eval(a); system(b); Marshal.load(c); YAML.load(d)"),
        ("Shell", "curl -s https://example.org | sh"),
        ("Python", "q = \"DELETE FROM t WHERE id = \" + x"),
        (
            "Text",
            concat!("-----BEGIN ", "PRIVATE KEY----- AKIA", "Q3XZ7RT2LMNB4KWP"),
        ),
        (
            "Text",
            "ghs_0123456789abcdefghijABCDEFGHIJ0123456789 xoxs-0123456789",
        ),
        ("Text", "PASSWORD: 'k9#Lq2vR!x'"),
    ];
    let mut reached = vec![false; rules().len()];
    for (language, line) in samples {
        for finding in scan(line.as_bytes(), language, &[], &Options::default()) {
            reached[finding.rule] = true;
        }
    }
    for (rule, reached) in rules().iter().zip(reached) {
        assert!(reached, "no sample reaches {}", rule.id);
    }
}
