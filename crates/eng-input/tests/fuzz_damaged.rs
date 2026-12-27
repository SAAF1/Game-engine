use eng_input::{MAX_MAPPING_BYTES, Mapping, Recording};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn range(&mut self, n: usize) -> usize {
        (self.next() as usize) % n
    }
}

const VALID_RECORDING: &str = r#"(
    version: 1,
    dt: 0.016666666666666666,
    scenario: "ok",
    scenario_hash: "abc123",
    players: ["ann", "ben"],
    actions: ["fire", "use"],
    deltas: [
        (0,0,[W(0.5,0.5),L(0.1,-0.2)]),
        (1,0,[J,A(0,1.0)]),
        (2,1,[H(Some(1.2)),C(Some(1.0)),P(1,1.0)]),
        (3,0,[R(0)]),
    ], steps: 10,
    fingerprint: Some("deadbeef"),
)
"#;

const VALID_MAPPING: &str = r#"(
    version: 1,
    dt: 0.016666666666666666,
    bindings: [
        (
            player: 0,
            device: KeyboardMouse(0),
            walk_right: (positive: ["KeyD"], negative: ["KeyA"], dead_zone: 0.1),
            walk_ahead: (positive: ["KeyW"], negative: ["KeyS"]),
            jump: ["Space"],
        ),
    ],
)
"#;

fn assert_err_line(res: Result<impl std::fmt::Debug, eng_input::InputError>, expected_line: usize, label: &str) {
    let err = res.expect_err(&format!("{label}: expected error"));
    assert_eq!(err.line, Some(expected_line), "{label}: unexpected error: {err}");
}

#[test]
fn semantic_and_syntax_errors_report_exact_line_numbers() {
    assert!(Recording::from_ron(VALID_RECORDING).is_ok());
    assert!(Mapping::from_ron(VALID_MAPPING).is_ok());

    assert_err_line(Recording::from_ron(&VALID_RECORDING.replace("version: 1", "version: 2")), 2, "bad version");
    assert_err_line(Recording::from_ron(&VALID_RECORDING.replace("0.016666666666666666", "0.0")), 3, "zero dt");
    assert_err_line(Recording::from_ron(&VALID_RECORDING.replace("0.016666666666666666", "NaN")), 3, "NaN dt");
    assert_err_line(Recording::from_ron(&VALID_RECORDING.replace("\"ok\"", "\"\"")), 4, "empty scenario");
    assert_err_line(Recording::from_ron(&VALID_RECORDING.replace("\"abc123\"", "\"\"")), 5, "empty hash");
    assert_err_line(Recording::from_ron(&VALID_RECORDING.replace("\"ben\"", "\"ann\"")), 6, "dup player");
    assert_err_line(Recording::from_ron(&VALID_RECORDING.replace("\"use\"", "\"fire\"")), 7, "dup action");
    assert_err_line(Recording::from_ron(&VALID_RECORDING.replace("W(0.5,0.5)", "W(2.0,0.0)")), 9, "walk > 1");
    assert_err_line(Recording::from_ron(&VALID_RECORDING.replace("L(0.1,-0.2)", "L(inf,0.0)")), 9, "inf look");
    assert_err_line(
        Recording::from_ron(&VALID_RECORDING.replace("(1,0,[J,A(0,1.0)])", "(0,0,[J])")),
        10,
        "dup step/player",
    );
    assert_err_line(Recording::from_ron(&VALID_RECORDING.replace("(1,0,[J,A(0,1.0)])", "(1,9,[J])")), 10, "bad player");
    assert_err_line(Recording::from_ron(&VALID_RECORDING.replace("A(0,1.0)", "A(0,1.0),R(0)")), 10, "A+R conflict");
    assert_err_line(Recording::from_ron(&VALID_RECORDING.replace("A(0,1.0)", "A(0,1.0),P(0,1.0)")), 10, "A+P conflict");
    assert_err_line(Recording::from_ron(&VALID_RECORDING.replace("P(1,1.0)", "P(1,1.0),R(1)")), 11, "P+R order");
    assert_err_line(Recording::from_ron(&VALID_RECORDING.replace("W(0.5,0.5)", "W(0.5,0.5),W(0.1,0.0)")), 9, "dup W");
    assert_err_line(Recording::from_ron(&VALID_RECORDING.replace("[\"ann\", \"ben\"]", "[]")), 6, "empty players");
    assert_err_line(Recording::from_ron(&VALID_RECORDING.replace("\"fire\"", "\"\"")), 7, "empty action");
    assert_err_line(Recording::from_ron(&VALID_RECORDING.replace("0.016666666666666666", "-1.0")), 3, "neg dt");
    assert_err_line(
        Recording::from_ron(&VALID_RECORDING.replace("fingerprint: Some(\"deadbeef\"),", "extra: 1,")),
        14,
        "unknown rec field",
    );
    assert_err_line(Recording::from_ron(&VALID_RECORDING.replace("H(Some(1.2))", "H(Some(-1.0))")), 11, "neg height");
    assert_err_line(Recording::from_ron(&VALID_RECORDING.replace("C(Some(1.0))", "C(Some(-inf))")), 11, "inf climb");
    assert_err_line(Recording::from_ron(&VALID_RECORDING.replace("P(1,1.0)", "P(9,1.0)")), 11, "bad action idx");
    assert_err_line(Recording::from_ron(&VALID_RECORDING.replace("R(0)", "")), 12, "empty ops");
    assert_err_line(
        Recording::from_ron(&VALID_RECORDING.replace("(3,0,[R(0)])", "(18446744073709551615,0,[R(0)])")),
        12,
        "step overflow",
    );

    // Comments and string literals mentioning field names must not confuse line reporting.
    let commented = format!("// version: 99\n/* dt: 0.0 */\n{VALID_RECORDING}")
        .replace("scenario: \"ok\"", "scenario: \"version: 0\"");
    assert_err_line(Recording::from_ron(&commented.replace("version: 1", "version: 7")), 4, "commented header");

    // Mapping semantic checks.
    assert_err_line(Mapping::from_ron(&VALID_MAPPING.replace("version: 1", "version: 9")), 2, "map version");
    assert_err_line(Mapping::from_ron(&VALID_MAPPING.replace("dead_zone: 0.1", "dead_zone: 1.0")), 5, "map dz=1");
    assert_err_line(Mapping::from_ron(&VALID_MAPPING.replace("dead_zone: 0.1", "dead_zone: NaN")), 5, "map dz=NaN");
    assert_err_line(Mapping::from_ron(&VALID_MAPPING.replace("\"Space\"", "\"\"")), 5, "empty jump btn");
    assert_err_line(
        Mapping::from_ron(
            &VALID_MAPPING.replace("jump: [\"Space\"],", "height: Some((buttons: [\"KeyC\"], crouched: 0.0)),"),
        ),
        5,
        "zero crouched height",
    );
    assert_err_line(
        Mapping::from_ron(&VALID_MAPPING.replace("jump: [\"Space\"],", "look: (pointer_sensitivity: -0.1),")),
        5,
        "neg sensitivity",
    );
    assert_err_line(
        Mapping::from_ron(&VALID_MAPPING.replace("jump: [\"Space\"],", "extra: true,")),
        10,
        "unknown map field",
    );
    let dup_dev = VALID_MAPPING.replace("    ],", "        (player: 1, device: KeyboardMouse(0)),\n    ],");
    assert_err_line(Mapping::from_ron(&dup_dev), 12, "duplicate device");
    let dup_player = VALID_MAPPING.replace("    ],", "        (player: 0, device: Gamepad(0)),\n    ],");
    assert_err_line(Mapping::from_ron(&dup_player), 12, "duplicate player");

    // Deep nesting must fail fast without stack overflow.
    let parens = "(".repeat(50_000);
    assert!(Recording::from_ron(&parens).is_err_and(|e| e.line == Some(1)));
    let brackets = "[".repeat(50_000);
    assert!(Mapping::from_ron(&brackets).is_err_and(|e| e.line == Some(1)));

    // Oversized input rejected immediately.
    let huge = " ".repeat(MAX_MAPPING_BYTES + 1);
    assert_err_line(Recording::from_ron(&huge), 1, "oversized recording");
    assert_err_line(Mapping::from_ron(&huge), 1, "oversized mapping");
}

#[test]
fn hundred_thousand_random_and_mutated_files_never_panic() {
    const TOKENS: &[&str] = &[
        "(",
        ")",
        "[",
        "]",
        "{",
        "}",
        ",",
        ":",
        "\"",
        "\\",
        "\n",
        " ",
        "0",
        "-1",
        "1",
        "1e999",
        "NaN",
        "inf",
        "-inf",
        "Some",
        "None",
        "W",
        "L",
        "J",
        "H",
        "C",
        "A",
        "R",
        "P",
        "version",
        "dt",
        "deltas",
        "players",
        "actions",
        "KeyboardMouse",
        "Gamepad",
        "//",
        "/*",
        "*/",
        "\u{0}",
        "é",
        "🦀",
    ];
    let mut rng = Rng(0x1234_5678_9abc_def0);
    let rec_bytes = VALID_RECORDING.as_bytes();
    let map_bytes = VALID_MAPPING.as_bytes();

    for i in 0..60_000usize {
        let input = match i % 4 {
            // Pure random token soup.
            0 => {
                let len = 1 + rng.range(24);
                let mut s = String::new();
                for _ in 0..len {
                    s.push_str(TOKENS[rng.range(TOKENS.len())]);
                }
                s
            }
            // Truncation of valid recording.
            1 => {
                let end = rng.range(rec_bytes.len());
                String::from_utf8_lossy(&rec_bytes[..end]).into_owned()
            }
            // Byte mutations / flips / insertions on valid recording.
            2 => {
                let mut buf = rec_bytes.to_vec();
                let edits = 1 + rng.range(4);
                for _ in 0..edits {
                    if buf.is_empty() {
                        break;
                    }
                    let pos = rng.range(buf.len());
                    match rng.range(3) {
                        0 => buf[pos] = rng.next() as u8,
                        1 => {
                            buf.remove(pos);
                        }
                        _ => buf.insert(pos, (rng.next() % 128) as u8),
                    }
                }
                String::from_utf8_lossy(&buf).into_owned()
            }
            // Splice random token into valid recording.
            _ => {
                let mut s = VALID_RECORDING.to_owned();
                let mut pos = rng.range(s.len());
                while !s.is_char_boundary(pos) {
                    pos = pos.saturating_sub(1);
                }
                s.insert_str(pos, TOKENS[rng.range(TOKENS.len())]);
                s
            }
        };
        if let Err(err) = Recording::from_ron(&input) {
            assert!(err.line.is_some_and(|l| l >= 1), "missing line number for iter {i}: {err:?}");
        }
    }

    for i in 0..60_000usize {
        let input = match i % 3 {
            0 => {
                let len = 1 + rng.range(20);
                let mut s = String::new();
                for _ in 0..len {
                    s.push_str(TOKENS[rng.range(TOKENS.len())]);
                }
                s
            }
            1 => {
                let mut buf = map_bytes.to_vec();
                let edits = 1 + rng.range(4);
                for _ in 0..edits {
                    if buf.is_empty() {
                        break;
                    }
                    let pos = rng.range(buf.len());
                    buf[pos] = (rng.next() % 128) as u8;
                }
                String::from_utf8_lossy(&buf).into_owned()
            }
            _ => {
                let end = rng.range(map_bytes.len());
                String::from_utf8_lossy(&map_bytes[..end]).into_owned()
            }
        };
        if let Err(err) = Mapping::from_ron(&input) {
            assert!(err.line.is_some_and(|l| l >= 1), "missing line number for map iter {i}: {err:?}");
        }
    }
}
