use super::command;
use brr_daemon::ops;
use clap::Command;

const EXAMPLE_LINE: &str = "  brr ";
// Two spaces separate a command from the remark after it.
const REMARK: &str = "  ";

fn walk(command: &Command, path: &str, visit: &mut impl FnMut(&Command, &str)) {
    visit(command, path);

    for child in command.get_subcommands() {
        walk(child, &format!("{path} {}", child.get_name()), visit);
    }
}

// Enough of a shell: words split on blanks, single quotes group.
fn words(line: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut quoted = false;
    for ch in line.chars() {
        match ch {
            '\'' => quoted = !quoted,
            ' ' if !quoted => words.push(String::new()),
            _ => words.last_mut().expect("a word").push(ch),
        }
    }

    words
}

#[test]
fn every_command_and_argument_has_help() {
    let mut missing = Vec::new();
    walk(&command(), "brr", &mut |command, path| {
        if command
            .get_about()
            .is_none_or(|about| about.to_string().is_empty())
        {
            missing.push(path.to_string());
        }
        for arg in command
            .get_arguments()
            .filter(|arg| arg.get_help().is_none())
        {
            missing.push(format!("{path}: {}", arg.get_id()));
        }
    });

    assert!(missing.is_empty(), "no help for {missing:#?}");
}

#[test]
fn every_example_parses() {
    let mut examples = Vec::new();
    walk(&command(), "brr", &mut |command, path| {
        let help = command.get_after_help().map(ToString::to_string);
        for line in help.iter().flat_map(|help| help.lines()) {
            if let Some(rest) = line.strip_prefix(EXAMPLE_LINE) {
                let example = rest.split(REMARK).next().unwrap_or(rest);
                examples.push((path.to_string(), example.to_string()));
            }
        }
    });
    assert!(!examples.is_empty());

    for (path, example) in examples {
        let argv = std::iter::once("brr".to_string()).chain(words(&example));
        if let Err(error) = command().try_get_matches_from(argv) {
            panic!("{path} --help shows `brr {example}`: {error}");
        }
    }
}

#[test]
fn tree_covers_registry() {
    let root = command();

    for op in ops::all().into_iter().filter(|op| !op.spec.cli.is_empty()) {
        let leaf = op
            .spec
            .cli
            .iter()
            .try_fold(&root, |parent, word| parent.find_subcommand(word))
            .unwrap_or_else(|| panic!("{} has no command {:?}", op.spec.name, op.spec.cli));

        let positionals: Vec<&str> = leaf
            .get_positionals()
            .map(|arg| arg.get_id().as_str())
            .collect();
        // A map-shaped input adds its key/value positionals after the named ones.
        assert!(
            positionals.starts_with(op.spec.cli_positional),
            "{}: {positionals:?}",
            op.spec.name
        );

        let required: Vec<bool> = leaf
            .get_positionals()
            .map(|arg| arg.is_required_set())
            .collect();
        assert!(
            required.is_sorted_by(|before, after| before >= after),
            "{}: optional positionals must follow required ones",
            op.spec.name
        );
    }
}
