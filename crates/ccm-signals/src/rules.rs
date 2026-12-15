//! The table of rules, in stable report order.

use crate::{Rule, Severity};

/// Returns every rule in a stable order; a [`crate::Finding`] refers to one by index.
pub fn rules() -> &'static [Rule] {
    &RULES
}

/// Returns the index of the rule named `id`, if there is one.
pub(crate) fn index_of(id: &str) -> Option<usize> {
    RULES.iter().position(|rule| rule.id == id)
}

/// Builds one table entry; a short form that keeps the table readable.
const fn rule(
    id: &'static str,
    severity: Severity,
    cwe: Option<u32>,
    title: &'static str,
    hint: &'static str,
) -> Rule {
    Rule {
        id,
        title,
        cwe,
        severity,
        hint,
    }
}

use Severity::{High, Info, Low, Medium};

const RULES: [Rule; 54] = [
    // C family.
    rule(
        "c-gets",
        High,
        Some(242),
        "gets reads a line with no bound on its length.",
        "Use fgets with the buffer size, or getline.",
    ),
    rule(
        "c-strcpy",
        Medium,
        Some(120),
        "strcpy copies a string without checking the destination size.",
        "Use a bounded copy such as strlcpy or snprintf, and check for truncation.",
    ),
    rule(
        "c-strcat",
        Medium,
        Some(120),
        "strcat appends a string without checking the destination size.",
        "Use strlcat or snprintf with the full buffer size, and check for truncation.",
    ),
    rule(
        "c-sprintf",
        Medium,
        Some(120),
        "sprintf formats into a buffer without a size limit.",
        "Use snprintf with the buffer size and check its return value.",
    ),
    rule(
        "c-vsprintf",
        Medium,
        Some(120),
        "vsprintf formats into a buffer without a size limit.",
        "Use vsnprintf with the buffer size and check its return value.",
    ),
    rule(
        "c-system",
        Medium,
        Some(78),
        "system runs a command through the shell.",
        "Use posix_spawn or execve with an argument vector; never pass untrusted text.",
    ),
    rule(
        "c-popen",
        Medium,
        Some(78),
        "popen runs a command through the shell.",
        "Use posix_spawn with pipes and an argument vector; never pass untrusted text.",
    ),
    rule(
        "c-mktemp",
        Medium,
        Some(377),
        "mktemp returns a temporary name that another process can claim first.",
        "Use mkstemp, which creates and opens the file in one step.",
    ),
    rule(
        "c-tmpnam",
        Medium,
        Some(377),
        "tmpnam returns a temporary name that another process can claim first.",
        "Use mkstemp or tmpfile, which create the file in one step.",
    ),
    rule(
        "c-alloca",
        Low,
        Some(770),
        "alloca allocates on the stack and cannot report failure.",
        "Bound the size, or allocate with malloc and check the result.",
    ),
    // Python.
    rule(
        "py-eval",
        High,
        Some(95),
        "eval runs a string as Python code.",
        "Parse data with ast.literal_eval or json.loads; never evaluate untrusted text.",
    ),
    rule(
        "py-exec",
        High,
        Some(95),
        "exec runs a string as Python code.",
        "Replace generated code with explicit dispatch; never execute untrusted text.",
    ),
    rule(
        "py-pickle",
        High,
        Some(502),
        "pickle can run arbitrary code while it loads data.",
        "Load untrusted data with json or another data-only format.",
    ),
    rule(
        "py-marshal",
        High,
        Some(502),
        "marshal loads data with no safety guarantees.",
        "Load untrusted data with json or another data-only format.",
    ),
    rule(
        "py-shelve",
        High,
        Some(502),
        "shelve stores values with pickle, so opening a file can run code.",
        "Open only shelve files we wrote ourselves, or store the data as JSON.",
    ),
    rule(
        "py-yaml-load",
        Medium,
        Some(502),
        "yaml.load can build arbitrary Python objects.",
        "Use yaml.safe_load; we cannot see the Loader argument reliably, so check it by hand.",
    ),
    rule(
        "py-os-system",
        Medium,
        Some(78),
        "os.system runs a command through the shell.",
        "Use subprocess.run with an argument list and shell=False.",
    ),
    rule(
        "py-os-popen",
        Medium,
        Some(78),
        "os.popen runs a command through the shell.",
        "Use subprocess.run with an argument list and shell=False.",
    ),
    rule(
        "py-shell-true",
        Medium,
        Some(78),
        "shell=True passes the command through the shell.",
        "Pass an argument list and keep shell=False; quote with shlex.quote if a shell is needed.",
    ),
    rule(
        "py-mktemp",
        Medium,
        Some(377),
        "tempfile.mktemp returns a name that another process can claim first.",
        "Use tempfile.mkstemp or tempfile.NamedTemporaryFile.",
    ),
    rule(
        "py-weak-hash",
        Low,
        Some(328),
        "MD5 and SHA-1 are broken for security purposes.",
        "Use hashlib.sha256 or better; pass usedforsecurity=False for a non-security hash.",
    ),
    rule(
        "py-verify-false",
        Medium,
        Some(295),
        "verify=False turns off TLS certificate checks.",
        "Keep verification on; pass the path of a CA bundle to verify instead.",
    ),
    // JavaScript and TypeScript.
    rule(
        "js-eval",
        High,
        Some(95),
        "eval runs a string as JavaScript code.",
        "Parse data with JSON.parse; never evaluate untrusted text.",
    ),
    rule(
        "js-new-function",
        High,
        Some(95),
        "new Function compiles a string into code.",
        "Replace generated code with explicit functions or a lookup table.",
    ),
    rule(
        "js-inner-html",
        Medium,
        Some(79),
        "Assigning innerHTML or outerHTML parses the value as markup.",
        "Assign textContent, or sanitize the markup with a vetted library first.",
    ),
    rule(
        "js-document-write",
        Medium,
        Some(79),
        "document.write inserts raw markup into the page.",
        "Build nodes with createElement and textContent instead.",
    ),
    rule(
        "js-dangerous-html",
        Medium,
        Some(79),
        "dangerouslySetInnerHTML inserts raw markup into the page.",
        "Render the text as React children, or sanitize the markup first.",
    ),
    rule(
        "js-child-process-exec",
        Medium,
        Some(78),
        "child_process exec runs a command through the shell.",
        "Use execFile or spawn with an argument array and no shell.",
    ),
    rule(
        "js-weak-hash",
        Low,
        Some(328),
        "createHash with MD5 or SHA-1 uses a broken hash.",
        "Use sha256 or better for anything security related.",
    ),
    rule(
        "js-tls-unverified",
        Medium,
        Some(295),
        "rejectUnauthorized: false turns off TLS certificate checks.",
        "Keep verification on; supply a private CA with the ca option instead.",
    ),
    // Rust.
    rule(
        "rust-unsafe",
        Info,
        None,
        "An unsafe block or item opts out of compiler checks.",
        "Needs a SAFETY review: a // SAFETY: comment should prove each invariant.",
    ),
    rule(
        "rust-transmute",
        Low,
        Some(843),
        "mem::transmute reinterprets bits with no type check.",
        "Use from_bits, from_ne_bytes, a pointer cast or a safe conversion trait instead.",
    ),
    // Go.
    rule(
        "go-shell-command",
        Medium,
        Some(78),
        "exec.Command starts a shell, which then parses the command text.",
        "Run the program directly with separate arguments instead of sh -c.",
    ),
    rule(
        "go-weak-hash",
        Low,
        Some(328),
        "crypto/md5 and crypto/sha1 are broken for security purposes.",
        "Use crypto/sha256 or better.",
    ),
    rule(
        "go-tls-insecure",
        Medium,
        Some(295),
        "InsecureSkipVerify: true turns off TLS certificate checks.",
        "Remove it; add a private CA to RootCAs instead.",
    ),
    rule(
        "go-unsafe-pointer",
        Info,
        None,
        "unsafe.Pointer bypasses Go type safety.",
        "Needs a review against the pointer rules in the unsafe package documentation.",
    ),
    // Java and Kotlin.
    rule(
        "jvm-runtime-exec",
        Medium,
        Some(78),
        "Runtime.exec starts a process from a command string.",
        "Use ProcessBuilder with a list of arguments, and validate each argument.",
    ),
    rule(
        "jvm-object-input-stream",
        Medium,
        Some(502),
        "ObjectInputStream can run code while it deserializes objects.",
        "Avoid Java serialization for untrusted data, or set an ObjectInputFilter allow list.",
    ),
    rule(
        "jvm-weak-hash",
        Low,
        Some(328),
        "MessageDigest with MD5 or SHA-1 uses a broken hash.",
        "Use SHA-256 or better for anything security related.",
    ),
    // PHP.
    rule(
        "php-eval",
        High,
        Some(95),
        "eval runs a string as PHP code.",
        "Replace generated code with explicit logic; never evaluate untrusted text.",
    ),
    rule(
        "php-command",
        Medium,
        Some(78),
        "A process function runs a command through the shell.",
        "Avoid the shell; if it is needed, quote every argument with escapeshellarg.",
    ),
    rule(
        "php-unserialize",
        Medium,
        Some(502),
        "unserialize can build arbitrary objects from untrusted text.",
        "Use json_decode, or pass ['allowed_classes' => false].",
    ),
    rule(
        "php-weak-hash",
        Low,
        Some(328),
        "md5 and sha1 are broken for security purposes.",
        "Use password_hash for passwords and hash('sha256', ...) for integrity.",
    ),
    // Ruby.
    rule(
        "rb-eval",
        High,
        Some(95),
        "eval runs a string as Ruby code.",
        "Replace generated code with explicit dispatch, such as public_send on an allow list.",
    ),
    rule(
        "rb-system",
        Medium,
        Some(78),
        "system with a single string runs the command through the shell.",
        "Pass the program and each argument as separate strings.",
    ),
    rule(
        "rb-marshal-load",
        High,
        Some(502),
        "Marshal.load can build arbitrary objects.",
        "Load untrusted data with JSON instead.",
    ),
    rule(
        "rb-yaml-load",
        Medium,
        Some(502),
        "YAML.load can build arbitrary objects in older Psych versions.",
        "Use YAML.safe_load with an explicit permitted_classes list.",
    ),
    // Shell.
    rule(
        "sh-pipe-to-shell",
        Medium,
        Some(494),
        "A downloaded script is piped straight into a shell.",
        "Download to a file, verify its checksum or signature, then run it.",
    ),
    // SQL text in general-purpose languages.
    rule(
        "sql-string-building",
        Medium,
        Some(89),
        "SQL text appears to be built from strings.",
        "Use a parameterized query or prepared statement with bound values.",
    ),
    // Secrets in any file.
    rule(
        "secret-private-key",
        High,
        Some(798),
        "A private key block appears in the text.",
        "Remove the key, rotate it, and load keys from a secret store at run time.",
    ),
    rule(
        "secret-aws-key",
        High,
        Some(798),
        "An AWS access key id appears in the text.",
        "Deactivate the key in IAM, remove it, and use a role or the environment instead.",
    ),
    rule(
        "secret-github-token",
        High,
        Some(798),
        "A GitHub token appears in the text.",
        "Revoke the token on GitHub, remove it, and read it from a secret store.",
    ),
    rule(
        "secret-slack-token",
        High,
        Some(798),
        "A Slack token appears in the text.",
        "Revoke the token in Slack, remove it, and read it from a secret store.",
    ),
    rule(
        "secret-credential",
        Medium,
        Some(798),
        "A credential-like name is assigned a literal value.",
        "Move the value to the environment or a secret store, and rotate it if it was real.",
    ),
];
