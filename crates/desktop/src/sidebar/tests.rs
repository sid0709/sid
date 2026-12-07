use super::first_line;

#[test]
fn a_task_of_many_lines_shows_its_first_where_one_fits() {
    assert_eq!(first_line("Open the docs"), "Open the docs");
    assert_eq!(
        first_line("Open the docs \nthen sum them up"),
        "Open the docs…"
    );
}
