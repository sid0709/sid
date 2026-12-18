//! A size of memory as the task manager's page and popup and a tab's card tell it. A megabyte is
//! 1,048,576 bytes here, as in Chrome's task manager, so one task reads the same everywhere.

/// A size as the task manager shows it: whole megabytes below a gigabyte, one decimal above.
pub(crate) fn megabytes(bytes: i64) -> String {
    let megabytes = bytes.max(0) as f64 / 1_048_576.0;
    if megabytes >= 1024.0 {
        format!("{:.1} GB", megabytes / 1024.0)
    } else {
        format!("{megabytes:.0} MB")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_in_megabytes_and_then_gigabytes() {
        assert_eq!(megabytes(0), "0 MB");
        assert_eq!(megabytes(-5), "0 MB");
        assert_eq!(megabytes(150 * 1_048_576), "150 MB");
        assert_eq!(megabytes(1024 * 1_048_576), "1.0 GB");
        assert_eq!(megabytes(1536 * 1_048_576), "1.5 GB");
    }
}
