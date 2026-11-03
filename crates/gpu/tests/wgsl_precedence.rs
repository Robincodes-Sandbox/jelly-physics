//! WGSL gives `^`, `|` and `&` no precedence against other binary operators: `i * K ^ s` must be written
//! `(i * K) ^ s`. naga accepts it anyway, the browser's compiler (Tint) does not, and the whole module then fails to
//! build in the viewer, which falls back to the CPU: ADR 0074's fire brush shipped that way once. This reads every
//! shader line by line and flags a bitwise operator sharing a level of parentheses with any other binary operator.
//! A line at a time, so an expression split over lines is not checked across the break.

use std::fs;
use std::path::Path;

/// The binary operators on a line that share a level with a bitwise one, mixed with something else.
fn mixed(code: &str) -> Vec<String> {
    let c: Vec<char> = code.chars().collect();
    // One set of operators per open level; a level ends at its closing bracket, a comma, `;`, `{`, `}` or `=`.
    let mut levels: Vec<Vec<&str>> = vec![Vec::new()];
    let mut bad = Vec::new();
    let mut operand = false;
    let mut i = 0;
    let close = |ops: Vec<&str>, bad: &mut Vec<String>| {
        let bits: Vec<&&str> = ops.iter().filter(|o| matches!(**o, "^" | "|" | "&")).collect();
        if let Some(b) = bits.first()
            && ops.iter().any(|o| o != *b)
        {
            bad.push(ops.join(" "));
        }
    };
    while i < c.len() {
        let ch = c[i];
        let next = c.get(i + 1).copied().unwrap_or(' ');
        if ch.is_alphanumeric() || ch == '_' || ch == '.' {
            // A type's angle brackets (vec2<f32>, bitcast<u32>, array<Gas>) are not comparisons: skip them.
            let start = i;
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_' || c[i] == '.') {
                // A float's exponent sign, 1e-3, belongs to the number.
                let exp = c[start].is_ascii_digit() && matches!(c[i], 'e' | 'E') && matches!(c.get(i + 1), Some('-' | '+'));
                i += if exp { 2 } else { 1 };
            }
            let word: String = c[start..i].iter().collect();
            let generic = ["vec", "mat", "array", "bitcast", "atomic", "ptr", "texture"].iter().any(|g| word.starts_with(g));
            if generic && c.get(i) == Some(&'<') {
                let mut depth = 0;
                while i < c.len() {
                    depth += match c[i] {
                        '<' => 1,
                        '>' => -1,
                        _ => 0,
                    };
                    i += 1;
                    if depth == 0 {
                        break;
                    }
                }
            }
            // After a keyword comes an operand, so a `*` or `&` there is unary.
            operand = !["return", "let", "var", "const", "if", "else", "for", "switch", "case"].contains(&word.as_str());
            continue;
        }
        let two: String = [ch, next].iter().collect();
        match ch {
            '(' | '[' => {
                levels.push(Vec::new());
                operand = false;
            }
            ')' | ']' => {
                close(levels.pop().unwrap_or_default(), &mut bad);
                if levels.is_empty() {
                    levels.push(Vec::new());
                }
                operand = true;
            }
            ',' | ';' | '{' | '}' => {
                close(std::mem::take(levels.last_mut().unwrap()), &mut bad);
                operand = false;
            }
            ' ' | '\t' => {}
            _ => {
                let op = ["&&", "||", "<<", ">>", "==", "!=", "<=", ">=", "->"].into_iter().find(|o| *o == two);
                let assign = next == '=' && op.is_none() && "+-*/%^|&<>!".contains(ch) || ch == '=' && next != '=';
                if assign {
                    close(std::mem::take(levels.last_mut().unwrap()), &mut bad);
                    i += if ch == '=' { 1 } else { 2 };
                    operand = false;
                    continue;
                }
                let op = op.or_else(|| ["*", "/", "%", "+", "-", "^", "|", "&", "<", ">"].into_iter().find(|o| o.starts_with(ch)));
                if let Some(o) = op {
                    // Unary minus, address-of and dereference follow an operator, not an operand.
                    if operand && o != "->" {
                        levels.last_mut().unwrap().push(o);
                    }
                    i += o.len();
                    operand = false;
                    continue;
                }
                operand = false;
            }
        }
        i += 1;
    }
    for l in levels {
        close(l, &mut bad);
    }
    bad
}

#[test]
fn no_shader_mixes_bitwise_with_other_operators() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/shaders");
    let mut entries: Vec<_> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    entries.sort();
    let (mut bad, mut lines) = (Vec::new(), 0);
    for path in entries.into_iter().filter(|p| p.extension().is_some_and(|e| e == "wgsl")) {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        for (n, line) in fs::read_to_string(&path).unwrap().lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            lines += 1;
            for m in mixed(code) {
                bad.push(format!("{name}:{}: `{m}` in `{}`", n + 1, code.trim()));
            }
        }
    }
    assert!(lines > 1000, "read only {lines} lines: is the scan reading the shaders?");
    assert!(bad.is_empty(), "bitwise operators mixed without parentheses (Tint rejects these):\n{}", bad.join("\n"));
}

#[test]
fn the_check_catches_a_mix() {
    assert!(!mixed("let s = pcg(i * 0x2c1b3c6du ^ bitcast<u32>(atomicLoad(&out[8])));").is_empty());
    assert!(!mixed("let a = x & 255u == 0u;").is_empty());
    assert!(!mixed("let a = x | y << 2u;").is_empty());
    assert!(mixed("let s = pcg((i * 0x2c1b3c6du) ^ bitcast<u32>(atomicLoad(&out[8])));").is_empty());
    assert!(mixed("let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;").is_empty());
    assert!(mixed("let alpha = select(w & 0xff000000u, min(u32(a * 255.0), 0xfdu) << 24u, see);").is_empty());
    assert!(mixed("if ((m & 1u) != 0u && -x > 0.0) { atomicAdd(&cells[CS * c + 8u], 1); }").is_empty());
    assert!(mixed("let a = x ^ y ^ z; v.x ^= 3u * k;").is_empty());
    assert!(mixed("let m = (k & 1u) + max(t, 1e-3) - 2.0;").is_empty());
    assert!(mixed("var<storage, read_write> gas: array<Gas>; fn f(p: ptr<function, u32>) -> u32 { return *p | 1u; }").is_empty());
}
