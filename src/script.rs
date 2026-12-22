//! Batch script generation.

/// Prefix that opens a separate Command Prompt window per drive. `/K` keeps it open afterwards.
const PARALLEL_PREFIX: &str = "START CMD /K ";

/// When to delete the existing data on the destination drives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClearMode {
    /// Clear every drive first, then start copying.
    #[default]
    AllFirst,
    /// Clear one drive, copy to it, then go on to the next.
    OneByOne,
}

/// How to copy to the destination drives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Copy to all drives at the same time instead of one after another.
    pub parallel: bool,
    /// Delete existing data before copying, or `None` to leave it.
    pub clear: Option<ClearMode>,
}

/// Generates the script that copies `source` to every drive.
pub fn generate(drives: &[char], source: &str, options: Options) -> String {
    let prefix = if options.parallel {
        PARALLEL_PREFIX
    } else {
        ""
    };
    let clear = |drive: &char| format!("RMDIR /S /Q {drive}:\nECHO {drive} DRIVE DELETED\n");
    let copy = |drive: &char| format!("{prefix}ROBOCOPY \"{source}\" {drive}:\\ /MIR\n");

    match options.clear {
        None => drives.iter().map(copy).collect(),
        Some(ClearMode::AllFirst) => drives
            .iter()
            .map(clear)
            .chain(drives.iter().map(copy))
            .collect(),
        Some(ClearMode::OneByOne) => drives
            .iter()
            .map(|drive| clear(drive) + &copy(drive))
            .collect(),
    }
}

/// Puts the commands that create the batch number file in front of `script`.
///
/// The header uses plain `\n` even though the script comes from the preview box with `\r\n`,
/// exactly like the Java version.
pub fn with_batch_number(script: &str, batch_file: Option<&str>) -> String {
    match batch_file {
        Some(path) => format!(
            "ECHO %date% %time% > \"{path}\"\nECHO \"Batch number generated successfully.\"\n\n{script}"
        ),
        None => script.to_owned(),
    }
}

/// Converts `\n` line endings to the `\r\n` that Windows text boxes need.
pub fn to_crlf(text: &str) -> String {
    text.replace('\n', "\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::rows;

    #[test]
    fn scripts_match_java() {
        let rows = rows(include_str!("../tests/fixtures/scripts.tsv"));
        assert_eq!(rows.len(), 160);
        for row in rows {
            let drives: Vec<char> = row[0].chars().filter(|c| *c != ',').collect();
            let mode = if row[4] == "1" {
                ClearMode::OneByOne
            } else {
                ClearMode::AllFirst
            };
            let options = Options {
                parallel: row[2] == "1",
                clear: (row[3] == "1").then_some(mode),
            };
            assert_eq!(generate(&drives, &row[1], options), row[5], "{row:?}");
        }
    }

    #[test]
    fn batch_number_header_keeps_mixed_line_endings() {
        // Same bytes as a file saved by the Java app.
        let script = to_crlf("START CMD /K ROBOCOPY \"D:\\My Media\" E:\\ /MIR\n");
        assert_eq!(
            with_batch_number(&script, Some("D:\\My Media\\BATCHNO.GVA")),
            "ECHO %date% %time% > \"D:\\My Media\\BATCHNO.GVA\"\nECHO \"Batch number generated successfully.\"\n\nSTART CMD /K ROBOCOPY \"D:\\My Media\" E:\\ /MIR\r\n"
        );
    }

    #[test]
    fn no_header_without_batch_number() {
        assert_eq!(with_batch_number("X", None), "X");
    }
}
