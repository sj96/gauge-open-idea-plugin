use super::*;

fn spec(text: &str) -> Document {
    Document::parse(FileKind::Spec, text, Options::default(), &NoFiles)
}

fn concept(text: &str) -> Document {
    Document::parse(FileKind::Concept, text, Options::default(), &NoFiles)
}

fn messages(doc: &Document) -> Vec<(usize, Severity, &str)> {
    doc.issues.iter().map(|i| (i.line, i.severity, i.message.as_str())).collect()
}

fn errors(doc: &Document) -> Vec<&str> {
    doc.issues.iter().filter(|i| i.severity == Severity::Error).map(|i| i.message.as_str()).collect()
}

const LOGIN: &str = r#"# Login
tags: smoke, auth

* Open the application

## Valid user
tags: happy
* Login as "admin" with password "secret"
* See the dashboard

## Locked user
* Login as "locked" with password "secret"
* See error "Account locked"
___
* Close the application
"#;

#[test]
fn reads_a_specification() {
    let doc = spec(LOGIN);
    assert!(doc.issues.is_empty(), "{:?}", doc.issues);
    let s = &doc.spec;
    assert_eq!(s.heading.as_ref().unwrap().text, "Login");
    assert_eq!(s.tags.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["smoke", "auth"]);
    assert_eq!(&LOGIN[s.tags[1].span.clone()], "auth");
    assert_eq!(s.contexts.len(), 1);
    assert_eq!(s.contexts[0].value(), "Open the application");
    assert_eq!(s.scenarios.len(), 2);
    let first = &s.scenarios[0];
    assert_eq!(first.heading.text, "Valid user");
    assert_eq!((first.heading.line, first.end_line), (5, 9));
    assert_eq!(first.tags[0].name, "happy");
    assert_eq!(first.steps[0].value(), "Login as {} with password {}");
    assert_eq!(first.steps[0].role, StepRole::Scenario);
    assert_eq!(&LOGIN[first.steps[0].span.clone()], r#"Login as "admin" with password "secret""#);
    assert_eq!(&LOGIN[first.steps[0].marker..first.steps[0].marker + 1], "*");
    let second = &s.scenarios[1];
    assert_eq!((second.heading.line, second.end_line), (10, 14));
    assert_eq!(s.teardown_line, Some(13));
    assert_eq!(s.teardown.len(), 1);
    assert_eq!(s.teardown[0].role, StepRole::TearDown);
    assert_eq!(doc.steps().len(), 6);
    assert_eq!(doc.scenario_at(8).unwrap().heading.text, "Valid user");
    assert_eq!(doc.step_at(12).unwrap().value(), "See error {}");
    assert_eq!(doc.token_at(1).unwrap().1, Role::Tags);
    assert_eq!(doc.token_at(2).unwrap().1, Role::Blank);
    assert_eq!(doc.token_at(13).unwrap().1, Role::TearDown);
}

#[test]
fn underlined_headings() {
    let text = "Search\n======\n\nBy name\n-------\n* Search for \"gauge\"\n";
    let doc = spec(text);
    assert!(doc.issues.is_empty(), "{:?}", doc.issues);
    let heading = doc.spec.heading.as_ref().unwrap();
    assert_eq!((heading.text.as_str(), heading.line, heading.end_line), ("Search", 0, 1));
    assert_eq!(&text[heading.span.clone()], "Search");
    assert_eq!(doc.spec.scenarios[0].heading.text, "By name");
    assert_eq!(doc.tokens[0].underline, Some(1));
    assert_eq!(doc.roles[0], Role::SpecHeading);
    // An underline that follows nothing is a comment…
    let doc = spec("# A\n## B\n* step\n=====\n");
    assert!(doc.issues.is_empty());
    assert_eq!(doc.token_at(3).unwrap().1, Role::Comment);
    // …and one that follows a blank line turns that blank line into an empty heading, as in Gauge.
    let doc = spec("# A\n\n---\n## B\n* step\n");
    assert_eq!(
        errors(&doc),
        ["Scenario heading should have at least one character", "Scenario should have at least one step"]
    );
}

#[test]
fn heading_levels() {
    // `###` and deeper are comments; `##` alone is an empty scenario heading.
    let doc = spec("# A\n### not a heading\n## B\n* s\n##\n");
    assert_eq!(doc.spec.scenarios.len(), 2);
    assert_eq!(
        errors(&doc),
        ["Scenario heading should have at least one character", "Scenario should have at least one step"]
    );
    let doc = spec("# A\n# B\n## S\n* s\n");
    assert_eq!(messages(&doc), [(1, Severity::Error, "Multiple spec headings found in same file")]);
    let doc = spec("## S\n* s\n# A\n");
    assert_eq!(
        errors(&doc),
        ["Scenario should be defined after the spec heading", "Spec should have at least one scenario"]
    );
    let doc = spec("# A\n## S\n* s\n## s\n* t\n");
    assert_eq!(errors(&doc), ["Duplicate scenario definition 'S' found in the same specification"]);
    // The steps of the rejected scenario go to the one before it.
    assert_eq!(doc.spec.scenarios[0].steps.len(), 2);
}

#[test]
fn spec_validation_reports_the_first_problem() {
    assert_eq!(errors(&spec("")), ["Spec does not have any elements"]);
    assert_eq!(errors(&spec("just text\n")), ["Spec heading not found"]);
    assert_eq!(errors(&spec("#\n")), ["Spec heading should have at least one character"]);
    assert_eq!(errors(&spec("# A\n")), ["Spec should have at least one scenario"]);
    assert_eq!(errors(&spec("# A\n## S\n")), ["Scenario should have at least one step"]);
    assert_eq!(errors(&spec("# A\n|h|\n## S\n* s\n")), ["Data table should have at least 1 data row"]);
    // Steps before the heading are dropped without a word.
    let doc = spec("* early\n# A\n## S\n* s\n");
    assert!(doc.issues.is_empty());
    assert_eq!(doc.steps().len(), 1);
}

#[test]
fn data_tables_and_dynamic_parameters() {
    let text = "# Users\n\n   |name |role |\n   |-----|-----|\n   |ann  |admin|\n   |bob  |<name>|\n\n\
                * Create <name> as <role>\n\n## Check\n* Find <name> and <missing>\n";
    let doc = spec(text);
    let table = doc.spec.table.as_ref().unwrap();
    assert_eq!(table.header_names().collect::<Vec<_>>(), ["name", "role"]);
    assert_eq!((table.line, table.separator, table.rows.len(), table.end_line()), (2, Some(3), 2, 5));
    assert_eq!(&text[table.headers[1].span.clone()], "role");
    assert_eq!(table.rows[1].cells[1].value, "<name>");
    assert_eq!(doc.roles[2], Role::TableHeader(0));
    assert_eq!(doc.roles[3], Role::TableSeparator(0));
    assert_eq!(doc.roles[4], Role::TableRow(0));
    assert_eq!(messages(&doc), [(10, Severity::Error, "Dynamic parameter <missing> could not be resolved")]);
    let issue = &doc.issues[0];
    assert_eq!(&text[issue.span.clone().unwrap()], "<missing>");
    assert_eq!(doc.dynamic_names(10).unwrap(), ["name", "role"]);
    assert_eq!(doc.dynamic_names(1).unwrap(), Vec::<String>::new());
}

#[test]
fn scenario_data_table() {
    let text = "# A\n## S\n\n|id|\n|--|\n|1|\n\n* Use <id>\n\n## T\n* Use <id>\n";
    let doc = spec(text);
    assert_eq!(doc.spec.scenarios[0].table.as_ref().unwrap().rows.len(), 1);
    assert!(doc.spec.table.is_none());
    // The table of one scenario is not in scope in the next.
    assert_eq!(messages(&doc), [(10, Severity::Error, "Dynamic parameter <id> could not be resolved")]);
    // A second table is ignored with a warning and its rows become comments.
    let doc = spec("# A\n|a|\n|1|\n\n|b|\n|2|\n## S\n* Use <a>\n");
    assert_eq!(messages(&doc), [(4, Severity::Warning, "Multiple data table present, ignoring table")]);
    assert_eq!(doc.token_at(4).unwrap().1, Role::Comment);
    assert_eq!(doc.token_at(5).unwrap().1, Role::Comment);
}

#[test]
fn inline_tables() {
    let text = "# A\n## S\n* Add users\n\n   |name|age|\n   |----|---|\n   |ann |30 |\n   |<x> |<file:f.txt>|\n\ncomment\n|a|\n* Next\n";
    let doc = spec(text);
    let step = &doc.spec.scenarios[0].steps[0];
    // A blank line between a step and its table changes nothing; the table adds a parameter.
    assert_eq!(step.value(), "Add users {}");
    assert_eq!((step.line, step.end_line), (2, 7));
    let table = step.table.as_ref().unwrap();
    assert_eq!((table.rows.len(), table.separator), (2, Some(5)));
    assert_eq!(step.arity(), 1);
    // After a comment the scenario has no step in scope: the next table is its data table.
    assert_eq!(doc.spec.scenarios[0].table.as_ref().unwrap().line, 10);
    assert_eq!(
        messages(&doc),
        [(7, Severity::Warning, "Dynamic param <x> could not be resolved, Treating it as static param")]
    );
    assert_eq!(doc.step_at(6).unwrap().value(), "Add users {}");
    assert_eq!(doc.tables().len(), 2);
}

#[test]
fn table_cells() {
    let text = "# A\n| a \\| b | c|  |\n|x|\n";
    let doc = spec(text);
    let header = &doc.tokens[1];
    assert_eq!(header.cells.iter().map(|c| c.value.as_str()).collect::<Vec<_>>(), ["a | b", "c", ""]);
    assert_eq!(&text[header.cells[0].span.clone()], "a \\| b");
    assert_eq!(&text[header.cells[0].raw.clone()], " a \\| b ");
    assert!(header.cells[2].span.is_empty());
    assert!(errors(&doc).contains(&"Table header should not be blank"));
    let doc = spec("# A\n|a|a|\n|1|2|\n## S\n* s\n");
    assert_eq!(errors(&doc), ["Table header cannot have repeated column values"]);
    // Only the first row of dashes separates; later ones are data.
    let doc = spec("# A\n|a|\n|-|\n|--|\n## S\n* s\n");
    assert_eq!(doc.spec.table.as_ref().unwrap().rows.len(), 1);
    assert!(doc.issues.is_empty());
}

#[test]
fn tags() {
    let text = "# A\ntags: one,\n  two, three\n## S\nTags : x\n* s\n";
    let doc = spec(text);
    assert!(doc.issues.is_empty(), "{:?}", doc.issues);
    assert_eq!(doc.spec.tags.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["one", "two", "three"]);
    assert_eq!(&text[doc.spec.tags[2].span.clone()], "three");
    assert_eq!(doc.spec.scenarios[0].tags[0].name, "x");
    let doc = spec("# A\ntags: one\n\ntags: two\n## S\n* s\n");
    assert_eq!(messages(&doc), [(3, Severity::Error, "Tags can be defined only once per specification")]);
    let doc = spec("# A\n## S\ntags: one\n* s\ntags: two\n");
    assert_eq!(errors(&doc), ["Tags can be defined only once per scenario"]);
    // Two tag lines in a row are one definition.
    let doc = spec("# A\ntags: one\ntags: two\n## S\n* s\n");
    assert!(doc.issues.is_empty());
    assert_eq!(doc.spec.tags.len(), 2);
}

#[test]
fn external_data_table() {
    struct Files;
    impl Resolver for Files {
        fn csv_headers(&self, path: &str) -> Resolved<Vec<String>> {
            match path {
                "users.csv" => Resolved::Known(vec!["name".into()]),
                _ => Resolved::Missing(format!("open {path}: no such file or directory")),
            }
        }
        fn file(&self, path: &str) -> Resolved<()> {
            if path == "a.txt" { Resolved::Known(()) } else { Resolved::Missing("missing".into()) }
        }
    }
    let parse = |text: &str| Document::parse(FileKind::Spec, text, Options::default(), &Files);
    let text = "# A\nTable : users.csv\n## S\n* Use <name>, <file:a.txt>, <file:b.txt> and <table:users.csv>\n";
    let doc = parse(text);
    let file = doc.spec.data_file.as_ref().unwrap();
    assert_eq!((file.path.as_str(), &text[file.span.clone()]), ("users.csv", "users.csv"));
    assert_eq!(messages(&doc), [(3, Severity::Error, "Dynamic parameter <file:b.txt> could not be resolved: missing")]);
    assert_eq!(doc.dynamic_names(3).unwrap(), ["name"]);
    let doc = parse("# A\ntable: nope.csv\n## S\n* Use <name>\n");
    assert_eq!(
        errors(&doc),
        [
            "Could not resolve table. open nope.csv: no such file or directory",
            "Dynamic parameter <name> could not be resolved"
        ]
    );
    let doc = parse("# A\ntable:\n## S\n* s\n");
    assert_eq!(errors(&doc), ["Table location not specified"]);
    let doc = parse("table: users.csv\n# A\n## S\n* s\n");
    assert_eq!(messages(&doc), [(0, Severity::Warning, "Data table not associated with spec or scenario")]);
    // Without access to the files nothing is assumed about the columns.
    let doc = spec("# A\ntable: users.csv\n## S\n* Use <anything> and <file:x>\n");
    assert!(doc.issues.is_empty());
    assert!(doc.dynamic_names(3).is_none());
    // An unknown special prefix is a dynamic parameter with a warning.
    let doc = spec("# A\n## S\n* Use <env:HOME>\n");
    assert_eq!(
        messages(&doc),
        [
            (2, Severity::Warning, "Could not resolve special param type <env:HOME>. Treating it as dynamic param."),
            (2, Severity::Error, "Dynamic parameter <env:HOME> could not be resolved"),
        ]
    );
}

#[test]
fn multiline_string_argument() {
    let text = "# A\n## S\n* Write \"x\" to file\n\"\"\"\nline one\n  line two\n\"\"\"\n* Next\n* Open\n\"\"\"\nnever closed\n";
    let doc = spec(text);
    let step = &doc.spec.scenarios[0].steps[0];
    // The text of such a step is not read for parameters.
    assert_eq!(step.value(), "Write \"x\" to file");
    assert_eq!(step.text.param_count(), 0);
    let block = step.block.as_ref().unwrap();
    assert_eq!((block.open_line, block.close_line, block.content.as_str()), (3, 6, "line one\n  line two"));
    assert_eq!((step.line, step.end_line, step.arity()), (2, 6, 1));
    assert_eq!(doc.step_at(5).unwrap().line, 2);
    assert_eq!(doc.spec.scenarios[0].steps[1].value(), "Next");
    // An unclosed block is not a block.
    assert!(doc.spec.scenarios[0].steps[2].block.is_none());
    assert_eq!(doc.token_at(9).unwrap().1, Role::Comment);
    assert!(doc.issues.is_empty());
}

#[test]
fn multiline_steps_are_opt_in() {
    let text = "# A\n## S\n* Login as \"admin\"\n  and stay <here>\n\n  not part of it\n* Next\n";
    let doc = spec(text);
    assert_eq!(doc.spec.scenarios[0].steps[0].value(), "Login as {}");
    assert_eq!(doc.token_at(3).unwrap().1, Role::Comment);
    let doc = Document::parse(FileKind::Spec, text, Options { multiline_steps: true }, &NoFiles);
    let step = &doc.spec.scenarios[0].steps[0];
    assert_eq!(step.value(), "Login as {}   and stay {}");
    assert_eq!((step.line, step.end_line), (2, 3));
    let here = step.text.params().nth(1).unwrap();
    assert_eq!(&text[here.span.clone()], "<here>");
    assert_eq!(doc.token_at(5).unwrap().1, Role::Comment);
    assert_eq!(errors(&doc), ["Dynamic parameter <here> could not be resolved"]);
    assert_eq!(doc.spec.scenarios[0].steps.len(), 2);
}

#[test]
fn step_errors() {
    let text = "# A\n## S\n*\n* Say \"hi\n* Use {braces}\n* fine\n";
    let doc = spec(text);
    assert_eq!(
        messages(&doc),
        [
            (2, Severity::Error, "Step should not be blank"),
            (3, Severity::Error, "String not terminated"),
            (4, Severity::Error, "'{' is a reserved character and should be escaped"),
        ]
    );
    assert_eq!(&text[doc.issues[1].span.clone().unwrap()], "\"hi");
    assert_eq!(&text[doc.issues[2].span.clone().unwrap()], "{");
    let steps = &doc.spec.scenarios[0].steps;
    assert_eq!(steps.len(), 4);
    assert!(!steps[0].is_valid() && !steps[1].is_valid() && !steps[2].is_valid() && steps[3].is_valid());
    // `**bold**` is not a step.
    let doc = spec("# A\n## S\n* s\n**bold** text\n");
    assert_eq!(doc.token_at(3).unwrap().1, Role::Comment);
}

#[test]
fn teardown() {
    let doc = spec("# A\n## S\n* s\n__\n* t\n");
    assert_eq!(errors(&doc), ["Teardown should have at least three underscore characters"]);
    assert_eq!(doc.spec.teardown.len(), 1);
    let text = "# A\n* ctx\n## S\n* s\n____\nnote\n* t1\n   |a|\n   |1|\n* t2\n";
    let doc = spec(text);
    assert!(doc.issues.is_empty());
    assert_eq!(doc.spec.teardown.len(), 2);
    assert_eq!(doc.spec.teardown[0].value(), "t1 {}");
    assert_eq!(doc.spec.contexts.len(), 1);
    // A scenario after the teardown ends it.
    let doc = spec("# A\n## S\n* s\n___\n* t\n## T\n* u\n");
    assert_eq!(doc.spec.teardown.len(), 1);
    assert_eq!(doc.spec.scenarios[1].steps[0].value(), "u");
}

#[test]
fn crlf_and_unicode() {
    let text = "# Đăng nhập\r\n\r\n## Kịch bản 😀\r\n* Nhập \"mật khẩu\" vào <ô>\r\n";
    let doc = spec(text);
    assert_eq!(doc.spec.heading.as_ref().unwrap().text, "Đăng nhập");
    let step = &doc.spec.scenarios[0].steps[0];
    assert_eq!(step.value(), "Nhập {} vào {}");
    assert_eq!(&text[step.text.parts[1].span.clone()], "\"mật khẩu\"");
    assert_eq!(&text[step.span.clone()], "Nhập \"mật khẩu\" vào <ô>");
    assert_eq!(errors(&doc), ["Dynamic parameter <ô> could not be resolved"]);
}

const CONCEPTS: &str = r#"# Login as <user> with <password>
* Open the login page
* Type <user> into "user"
* Type <password> into "password"
   |key|value|
   |a  |<user>|

Sign in <who>
=============
* Login as <who> with "secret"
"#;

#[test]
fn reads_concepts() {
    let doc = concept(CONCEPTS);
    assert!(doc.issues.is_empty(), "{:?}", doc.issues);
    assert_eq!(doc.concepts.len(), 2);
    let login = &doc.concepts[0];
    assert_eq!(login.text.value, "Login as {} with {}");
    assert_eq!(login.params().collect::<Vec<_>>(), ["user", "password"]);
    assert_eq!(&CONCEPTS[login.text.parts[1].span.clone()], "<user>");
    assert_eq!((login.heading.line, login.end_line), (0, 5));
    assert_eq!(login.steps.len(), 3);
    assert_eq!(login.steps[2].value(), "Type {} into {} {}");
    assert_eq!(login.steps[2].role, StepRole::Concept);
    let sign_in = &doc.concepts[1];
    assert_eq!((sign_in.text.value.as_str(), sign_in.heading.line, sign_in.heading.end_line), ("Sign in {}", 7, 8));
    assert_eq!(doc.concept_at(9).unwrap().heading.text, "Sign in <who>");
    assert_eq!(doc.dynamic_names(3).unwrap(), ["user", "password"]);
    assert_eq!(doc.roles[0], Role::ConceptHeading);
    assert!(doc.spec.heading.is_none());
}

#[test]
fn concept_errors() {
    let doc = concept("* orphan\n# A <x>\n* Use <y>\n## Scenario\n|t|\n# B \"static\"\n* s\n# C\n");
    assert_eq!(
        messages(&doc),
        [
            (0, Severity::Error, "Step is not defined inside a concept heading"),
            (2, Severity::Error, "Dynamic parameter <y> could not be resolved"),
            (3, Severity::Error, "Scenario Heading is not allowed in concept file"),
            (5, Severity::Error, "Concept heading can have only Dynamic Parameters"),
            (6, Severity::Error, "Step is not defined inside a concept heading"),
            (7, Severity::Error, "Concept should have at least one step"),
        ]
    );
    assert!(doc.concepts[0].is_valid() && !doc.concepts[1].is_valid() && doc.concepts[2].is_valid());
    let doc = concept("# A\n* s\n\ncomment\n|t|\n");
    assert_eq!(errors(&doc), ["Table doesn't belong to any step"]);
    // Tags, teardown and data table lines mean nothing in a concept file.
    let doc = concept("# A\ntags: x\n* s\n___\ntable: a.csv\n");
    assert!(doc.issues.is_empty());
    assert_eq!(doc.roles[1], Role::Comment);
}

#[test]
fn file_kind_by_extension() {
    assert_eq!(FileKind::of_path("/p/specs/a.spec"), FileKind::Spec);
    assert_eq!(FileKind::of_path("/p/specs/a.CPT"), FileKind::Concept);
    assert_eq!(FileKind::of_path("readme.md"), FileKind::Spec);
}

/// For a profiler: `valgrind --tool=callgrind <test binary> parses_many --ignored`.
#[test]
#[ignore]
fn parses_many() {
    let mut text = "# Pay the bill 7\ntags: team-7, regression\n\n".to_owned();
    for s in 0..10 {
        text.push_str(&format!("## Case {s} of bill 7\ntags: TC-{}\n", 70 + s));
        for k in 0..6 {
            text.push_str(&format!("* Step number {k} of the shop with \"value 7\" and \"{s}\"\n"));
        }
        text.push('\n');
    }
    for _ in 0..300 {
        std::hint::black_box(Document::parse(FileKind::Spec, &text, Options::default(), &NoFiles));
    }
}
