//! Checks the safety rules of the generated scripts with random sources, drives and options.
//!
//! If a test fails, proptest saves the input in `proptest-regressions` and tries it first in every
//! later run. Commit that file together with the fix.

use proptest::{prelude::*, sample::subsequence};
use usb_duplicator::{
    script::{ClearMode, Job, Options},
    source::Source,
};

use crate::{test_file, test_folder};

/// Names that are allowed in Windows and contain characters that are special in scripts. Some look
/// like the commands and options that delete data.
fn name() -> impl Strategy<Value = String> {
    prop_oneof![
        "[a-zA-Z0-9ü音 %&()^!,;=+'~.-]{0,12}[a-z0-9%&)^!]",
        "(%TEMP%|RMDIR|-MIR|ROBOCOPY|100%)",
    ]
}

/// A folder, whole drive or file on `D:` or on a network share.
fn source() -> impl Strategy<Value = Source> {
    let root = prop_oneof![Just("D:"), Just("\\\\server\\share")];
    (root, prop::collection::vec(name(), 0..4), any::<bool>()).prop_map(|(root, names, file)| {
        let path = [vec![root.to_owned()], names.clone()].concat().join("\\");
        if file && !names.is_empty() {
            test_file(&path)
        } else {
            test_folder(&path)
        }
    })
}

prop_compose! {
    fn job()(
        source in source(),
        drives in subsequence(('A'..='Z').filter(|c| *c != 'D').collect::<Vec<_>>(), 1..=25),
        parallel in any::<bool>(),
        clear in prop_oneof![
            Just(None),
            Just(Some(ClearMode::AllFirst)),
            Just(Some(ClearMode::OneByOne)),
        ],
    ) -> Job {
        Job { source, drives, options: Options { parallel, clear } }
    }
}

/// A job together with a batch number file that it accepts, or none.
fn job_and_batch_name() -> impl Strategy<Value = (Job, Option<String>)> {
    (job(), prop::option::of(name())).prop_map(|(job, name)| {
        let name = name.filter(|name| job.accepts_batch_name(name));
        (job, name)
    })
}

/// The parts of a line outside of quotes. Names between quotes may look like commands.
fn unquoted(line: &str) -> String {
    line.split('"').step_by(2).collect()
}

/// The drives that commands containing `command` work on, in the order of the script.
fn targets(script: &str, command: &str) -> Vec<char> {
    script
        .lines()
        .map(unquoted)
        .filter(|line| line.contains(command))
        .map(|line| {
            let (before, _) = line.split_once(":\\").expect("the command has a drive");
            before.chars().last().unwrap()
        })
        .collect()
}

/// The number of the first line with a command that contains `command`.
fn position(script: &str, command: &str) -> Option<usize> {
    script
        .lines()
        .position(|line| unquoted(line).contains(command))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    fn nothing_is_deleted_without_clearing((mut job, name) in job_and_batch_name()) {
        job.options.clear = None;
        let script = job.script(name.as_deref());
        for line in script.lines().map(unquoted) {
            for deletes in ["RMDIR", "/MIR", "/PURGE"] {
                prop_assert!(!line.contains(deletes), "{}", script);
            }
        }
    }

    #[test]
    fn only_the_chosen_drives_are_used((job, name) in job_and_batch_name()) {
        let script = job.script(name.as_deref());
        prop_assert_eq!(targets(&script, "ROBOCOPY"), &job.drives[..]);
        let cleared = if job.options.clear.is_some() { &job.drives[..] } else { &[] };
        prop_assert_eq!(targets(&script, "RMDIR"), cleared);
        // No other command mentions a drive outside of quotes.
        let mentions: usize = script.lines().map(|line| unquoted(line).matches(":\\").count()).sum();
        prop_assert_eq!(mentions, job.drives.len() + cleared.len());
    }

    #[test]
    fn source_is_checked_before_anything_happens((job, name) in job_and_batch_name()) {
        let script = job.script(name.as_deref());
        let check = position(&script, "IF NOT EXIST").unwrap();
        let stop = position(&script, "EXIT /B 1").unwrap();
        prop_assert!(check < stop);
        for command in ["RMDIR", "ROBOCOPY", "%date%"] {
            if let Some(position) = position(&script, command) {
                prop_assert!(stop < position, "{}", script);
            }
        }
    }

    #[test]
    fn drives_are_cleared_before_they_are_copied_to((job, name) in job_and_batch_name()) {
        let script = job.script(name.as_deref());
        for drive in job.drives.iter().filter(|_| job.options.clear.is_some()) {
            let clear = position(&script, &format!("RMDIR /S /Q {drive}:\\"));
            let copy = position(&script, &format!(" {drive}:\\ ")); // only ROBOCOPY has options after it
            prop_assert!(clear.is_some() && clear < copy, "{}", script);
        }
    }

    #[test]
    fn names_cannot_change_the_commands((job, name) in job_and_batch_name()) {
        let script = job.script(name.as_deref());
        prop_assert!(script.ends_with("\r\n"));
        for line in script.split_terminator("\r\n") {
            prop_assert!(!line.contains(['\r', '\n']), "{:?}", line);
            prop_assert_eq!(line.matches('"').count() % 2, 0, "{}", line);
            for quoted in line.split('"').skip(1).step_by(2) {
                // Command Prompt turns %% into %. A single one could start a variable.
                prop_assert!(!quoted.replace("%%", "").contains('%'), "{}", line);
            }
        }
    }
}
