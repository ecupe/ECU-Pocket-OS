//! Regular expression tester (Rust `regex` syntax: linear-time, no
//! backtracking, so hostile patterns cannot hang ECU).

use serde::Serialize;

/// One capture group of a match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Group {
    pub index: usize,
    pub name: Option<String>,
    /// `None` when the group did not participate in the match.
    pub text: Option<String>,
}

/// One match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Match {
    /// Byte offsets into the input.
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub text: String,
    pub groups: Vec<Group>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    pub case_insensitive: bool,
    pub multi_line: bool,
    /// Stop after this many matches (0 = unlimited).
    pub limit: usize,
}

/// Compile `pattern` and return every match in `text`.
pub fn test(pattern: &str, text: &str, opts: Options) -> Result<Vec<Match>, String> {
    let re = regex::RegexBuilder::new(pattern)
        .case_insensitive(opts.case_insensitive)
        .multi_line(opts.multi_line)
        .size_limit(10 * 1024 * 1024)
        .build()
        .map_err(|e| e.to_string())?;
    let names: Vec<Option<String>> = re.capture_names().map(|n| n.map(str::to_owned)).collect();
    let mut out = Vec::new();
    // Count lines incrementally: rescanning from the start for every match
    // would be quadratic on large inputs.
    let (mut line, mut scanned) = (1usize, 0usize);
    for caps in re.captures_iter(text) {
        let m = caps.get(0).expect("group 0 always matches");
        let groups = (1..caps.len())
            .map(|i| Group {
                index: i,
                name: names.get(i).cloned().flatten(),
                text: caps.get(i).map(|g| g.as_str().to_owned()),
            })
            .collect();
        out.push(Match {
            start: m.start(),
            end: m.end(),
            line: {
                line += text[scanned..m.start()].matches('\n').count();
                scanned = m.start();
                line
            },
            text: m.as_str().to_owned(),
            groups,
        });
        if opts.limit > 0 && out.len() >= opts.limit {
            break;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_with_named_groups() {
        let m = test(
            r"(?P<user>\w+)@(?P<host>[\w.]+)",
            "a mateo@ecu.local b\nroot@pve",
            Options::default(),
        )
        .unwrap();
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].text, "mateo@ecu.local");
        assert_eq!(m[0].groups[0].name.as_deref(), Some("user"));
        assert_eq!(m[1].groups[1].text.as_deref(), Some("pve"));
        assert_eq!((m[0].line, m[1].line), (1, 2));
    }

    #[test]
    fn options_and_limits() {
        let ci = Options {
            case_insensitive: true,
            ..Default::default()
        };
        assert_eq!(test("ecu", "ECU ecu Ecu", ci).unwrap().len(), 3);
        let limited = Options {
            limit: 2,
            ..Default::default()
        };
        assert_eq!(test("a", "aaaa", limited).unwrap().len(), 2);
        let ml = Options {
            multi_line: true,
            ..Default::default()
        };
        assert_eq!(test("^x", "x\nx", ml).unwrap().len(), 2);
        assert_eq!(test("^x", "x\nx", Options::default()).unwrap().len(), 1);
    }

    #[test]
    fn optional_group_and_bad_pattern() {
        let m = test("a(b)?", "a", Options::default()).unwrap();
        assert_eq!(m[0].groups[0].text, None);
        assert!(test("(unclosed", "x", Options::default()).is_err());
    }
}
