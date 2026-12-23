//! How large a file is, as a person reads it.

/// A thousand of one unit is one of the next, as Finder counts.
const UNITS: [(&str, usize); 4] = [("KB", 0), ("MB", 1), ("GB", 1), ("TB", 1)];

/// "512 B", "12 KB", "1.2 MB".
pub(super) fn size(bytes: u64) -> String {
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut count = bytes as f64;
    let mut said = String::new();
    for (unit, places) in UNITS {
        count /= 1000.;
        let figures = format!("{count:.places$}");
        // What rounds up to a thousand of a unit is one of the next.
        let whole = figures.parse().is_ok_and(|figures: f64| figures < 1000.);
        said = format!("{} {unit}", figures.trim_end_matches(".0"));
        if whole {
            break;
        }
    }
    said
}

#[cfg(test)]
mod tests {
    use super::size;

    #[test]
    fn a_size_is_told_in_the_unit_it_is_short_in() {
        for (bytes, said) in [
            (0, "0 B"),
            (999, "999 B"),
            (1_000, "1 KB"),
            (1_499, "1 KB"),
            (84_231, "84 KB"),
            (999_499, "999 KB"),
            // It rounds up to a thousand KB, which is one MB.
            (999_500, "1 MB"),
            (1_234_567, "1.2 MB"),
            (24_000_000, "24 MB"),
            (999_960_000, "1 GB"),
            (3_250_000_000, "3.2 GB"),
            (7_000_000_000_000_000, "7000 TB"),
        ] {
            assert_eq!(size(bytes), said, "{bytes}");
        }
    }
}
