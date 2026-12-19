use crate::domain::ports::output::skipped_row_reporter::{SkippedRow, SkippedRowReporter};

pub struct StderrSkippedRowReporter;

impl SkippedRowReporter for StderrSkippedRowReporter {
    fn report(&mut self, row: SkippedRow) {
        eprintln!("warning: skipped transaction: {row}");
    }
}
