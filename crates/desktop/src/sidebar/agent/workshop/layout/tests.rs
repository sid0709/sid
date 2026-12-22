use super::*;

/// A page put together by hand: lines as a PDF's reader gives them, each word with its box.
#[derive(Default)]
struct Page {
    words: Vec<Word>,
    lines: usize,
}

/// How high the letters are, in points; a letter is half as wide, and a space a quarter.
const SIZE: f64 = 10.;

impl Page {
    /// A line whose words begin at `left`, `down` points under the top of the page.
    fn line(mut self, left: f64, down: f64, words: &str) -> Self {
        self = self.goes_on(left, down, words);
        self.lines += 1;
        self
    }

    /// Words of the line that is written next, which may stand far from its others.
    fn goes_on(mut self, mut left: f64, down: f64, words: &str) -> Self {
        for word in words.split(' ') {
            let right = left + word.chars().count() as f64 * SIZE / 2.;
            self.words.push(Word {
                text: word.into(),
                left,
                right,
                top: 800. - down,
                bottom: 800. - down - SIZE,
                line: self.lines,
            });
            left = right + SIZE / 4.;
        }
        self
    }

    fn read(&self) -> String {
        lines(&self.words, &[], 0)
    }

    /// The same page, turned by quarters.
    fn turned(&self, quarters: usize) -> Self {
        let turn = |word: &Word| {
            let mut word = word.clone();
            for _ in 0..quarters {
                (word.left, word.right, word.bottom, word.top) =
                    (-word.top, -word.bottom, word.left, word.right);
            }
            word
        };
        Self {
            words: self.words.iter().map(turn).collect(),
            lines: self.lines,
        }
    }
}

/// Two jobs with what was done there, and their years at the right edge, which come after everything at the left.
fn jobs() -> Page {
    Page::default()
        .line(50., 0., "Keeper, Lake House")
        .line(50., 14., "Kept the lamps and the boats.")
        .line(50., 42., "Hand, River Mill")
        .line(50., 56., "Carried sacks.")
        .line(500., 0., "2019 - 2023")
        .line(500., 42., "2015 - 2019")
}

const JOBS: &str = "Keeper, Lake House\t2019 - 2023\nKept the lamps and the boats.\n\n\
                    Hand, River Mill\t2015 - 2019\nCarried sacks.";

#[test]
fn what_stands_at_the_right_edge_is_on_the_line_it_belongs_to() {
    assert_eq!(jobs().read(), JOBS);
    // Also when the PDF's reader has put both ends into one line of its own.
    let one = Page::default()
        .goes_on(50., 0., "Keeper, Lake House")
        .line(500., 0., "2019 - 2023")
        .line(50., 14., "Kept the lamps.");
    assert_eq!(
        one.read(),
        "Keeper, Lake House\t2019 - 2023\nKept the lamps."
    );
    // And when the dates come first, or their letters are smaller and stand on the same foot.
    let mut small = Page::default()
        .line(500., 3., "2019")
        .line(50., 0., "Keeper");
    small.words[0].top -= 3.;
    small.words[0].bottom = small.words[1].bottom;
    assert_eq!(small.read(), "Keeper\t2019");
}

#[test]
fn a_table_that_is_given_down_its_columns_is_read_along_its_rows() {
    let table = Page::default()
        .line(50., 0., "Item")
        .line(50., 14., "Rope")
        .line(50., 28., "Lamp oil")
        .line(250., 0., "Count")
        .line(250., 14., "2")
        .line(250., 28., "12")
        .line(400., 0., "Price")
        .line(400., 14., "4.50")
        .line(400., 28., "31.00");
    assert_eq!(
        table.read(),
        "Item\tCount\tPrice\nRope\t2\t4.50\nLamp oil\t12\t31.00"
    );
}

#[test]
fn a_cell_of_several_lines_stays_beside_the_first_one_of_its_row() {
    let table = Page::default()
        .line(50., 0., "Rope")
        .line(50., 42., "Lamp oil")
        .line(200., 0., "Ten metres, for")
        .line(200., 14., "the small boat")
        .line(200., 42., "Two cans")
        .line(400., 0., "4.50")
        .line(400., 42., "31.00");
    assert_eq!(
        table.read(),
        "Rope\tTen metres, for\t4.50\nthe small boat\n\nLamp oil\tTwo cans\t31.00"
    );
}

#[test]
fn a_cell_that_stands_in_the_middle_beside_a_longer_one_is_on_its_first_line() {
    // Two lines beside it, so that it stands between them, and four; the sum stands under them all, and beside nothing.
    let table = Page::default()
        .line(50., 0., "Item")
        .goes_on(100., 0., "What it is")
        .line(300., 0., "Price")
        .line(50., 27., "1")
        .line(100., 20., "Rowing a boat over")
        .line(100., 34., "a lake")
        .line(300., 27., "12.00")
        .line(50., 81., "2")
        .line(100., 60., "A net of the finest")
        .line(100., 74., "thread there is, which")
        .line(100., 88., "is dried in the attic")
        .line(100., 102., "of the mill")
        .goes_on(260., 81., "10")
        .line(300., 81., "30.50")
        .line(300., 122., "42.50");
    assert_eq!(
        table.read(),
        "Item\tWhat it is\tPrice\n\n1\tRowing a boat over\t12.00\na lake\n\n\
         2\tA net of the finest\t10\t30.50\nthread there is, which\nis dried in the attic\nof the mill\n\n42.50"
    );
}

#[test]
fn the_values_of_narrow_cells_are_apart_and_the_words_of_a_spread_line_are_not() {
    // Seven points between two cells whose letters are ten high; between the words of a line there are two and a half.
    let cells = Page::default()
        .goes_on(50., 0., "2")
        .goes_on(62., 0., "Oar")
        .goes_on(84., 0., "4")
        .line(200., 0., "3.00");
    assert_eq!(cells.read(), "2\tOar\t4\t3.00");
    let mut spread = Page::default();
    for (at, word) in ["wheel", "away,", "and", "nobody", "had"]
        .into_iter()
        .enumerate()
    {
        let before = [0., 25., 50., 65., 95.][at];
        spread = spread.goes_on(50. + before + 9. * at as f64, 0., word);
    }
    assert_eq!(spread.read(), "wheel away, and nobody had");
}

#[test]
fn a_list_beside_running_text_is_a_column_of_its_own_though_its_lines_are_level() {
    let page = Page::default()
        .line(50., 0., "Skills")
        .line(50., 14., "Rowing")
        .line(50., 28., "Mending")
        .line(50., 42., "Reading")
        .line(200., 0., "Work")
        .line(200., 14., "The mill stood at the river for")
        .line(200., 28., "many years before the flood took")
        .line(200., 42., "its wheel away.");
    assert_eq!(
        page.read(),
        "Skills\nRowing\nMending\nReading\n\n\
         Work\nThe mill stood at the river for\nmany years before the flood took\nits wheel away."
    );
    // A cell of a table may have several lines beside a longer one: it begins where that one does.
    let table = Page::default()
        .line(50., 0., "The mill stood at the river for")
        .line(50., 14., "many years before the flood took")
        .line(50., 28., "its wheel away.")
        .line(300., 0., "12.00")
        .line(300., 14., "a year");
    assert_eq!(
        table.read(),
        "The mill stood at the river for\t12.00\nmany years before the flood took\ta year\nits wheel away."
    );
}

#[test]
fn a_cell_the_first_column_has_nothing_for_stands_between_its_neighbours() {
    let table = Page::default()
        .line(50., 0., "North")
        .line(50., 40., "South")
        .line(200., 0., "Rope")
        .line(200., 20., "Lamp")
        .line(200., 40., "Net");
    assert_eq!(table.read(), "North\tRope\nLamp\nSouth\tNet");
}

#[test]
fn letters_written_downwards_are_read_down_their_lines_from_the_right() {
    let mut page = Page::default().line(50., 0., "Title");
    for (at, letter) in "川は水車小屋のそばを流れ、".chars().enumerate() {
        page = page.line(
            200. - 20. * (at / 5) as f64,
            40. + 12. * (at % 5) as f64,
            &letter.to_string(),
        );
    }
    assert_eq!(page.read(), "Title\n川は水車小\n屋のそばを\n流れ、");
    // A few letters under each other are the cells of a table.
    let mut days = Page::default();
    for (at, letter) in "月火水木金".chars().enumerate() {
        days = days.line(50., 12. * at as f64, &letter.to_string());
        days = days.line(90., 12. * at as f64, &format!("{at}"));
    }
    assert_eq!(days.read(), "月\t0\n火\t1\n水\t2\n木\t3\n金\t4");
}

#[test]
fn two_columns_of_running_text_are_read_one_after_the_other() {
    let page = Page::default()
        .line(50., 0., "The mill stood at the river for")
        .line(50., 14., "many years before the flood took")
        .line(50., 28., "its wheel away.")
        .line(300., 0., "Nobody had thought of rain in a")
        .line(300., 14., "month as dry as that one was, so")
        .line(300., 28., "the gates were open.");
    assert_eq!(
        page.read(),
        "The mill stood at the river for\nmany years before the flood took\nits wheel away.\n\n\
         Nobody had thought of rain in a\nmonth as dry as that one was, so\nthe gates were open."
    );
}

#[test]
fn a_word_the_reader_broke_in_two_is_one_word_again() {
    // The second piece touches the first, and the third stands a space away.
    let page = Page::default()
        .line(50., 0., "강가의 언덕")
        .line(50. + 5. * 5. + 2.5, 0., "을")
        .line(50. + 6. * 5. + 5., 0., "넘었다.");
    assert_eq!(page.read(), "강가의 언덕을 넘었다.");
}

#[test]
fn a_raised_sign_stays_in_its_line_and_a_mark_of_a_list_before_its_words() {
    let mut raised = Page::default()
        .goes_on(50., 0., "The mill")
        .line(92.5, 0., "3 stood");
    raised.words[2].bottom = raised.words[2].top - 5.;
    raised.words[2].top += 2.;
    assert_eq!(raised.read(), "The mill 3 stood");
    let list = Page::default()
        .line(50., 0., "1.")
        .line(50., 14., "2.")
        .line(80., 0., "Rope")
        .line(80., 14., "Lamp oil");
    assert_eq!(list.read(), "1. Rope\n2. Lamp oil");
    let years = Page::default()
        .line(50., 0., "2019")
        .line(200., 0., "Keeper");
    assert_eq!(
        years.read(),
        "2019\tKeeper",
        "a number that says something is no mark"
    );
}

#[test]
fn a_page_that_lies_on_its_side_or_on_its_head_reads_the_same() {
    for quarters in 0..4 {
        assert_eq!(jobs().turned(quarters).read(), JOBS, "{quarters} quarters");
    }
    // Words alone on their lines show no direction: the page's own is taken, and it is shown turned by so many quarters.
    let single = Page::default()
        .line(50., 0., "Rope")
        .line(50., 14., "Lamps")
        .line(50., 28., "Oil");
    for quarters in 0..4 {
        let page = single.turned(quarters);
        assert_eq!(
            lines(&page.words, &[], quarters),
            "Rope\nLamps\nOil",
            "{quarters} quarters"
        );
    }
}

#[test]
fn words_along_the_edge_of_the_page_go_into_no_line() {
    let mut page = jobs();
    let edge = Page::default()
        .line(-790., 20., "A note along the edge")
        .turned(3);
    page.words
        .extend(edge.words.into_iter().map(|word| Word { line: 90, ..word }));
    let mut stamp = Page::default()
        .line(-750., 700., "received")
        .turned(3)
        .words;
    stamp[0].line = 91;
    page.words.extend(stamp);
    let read = page.read();
    assert!(read.starts_with(JOBS), "{read}");
    assert!(read.contains("\nA note along the edge"), "{read}");
    assert!(read.contains("\nreceived"), "{read}");
}

#[test]
fn letters_written_from_right_to_left_keep_their_order_and_so_do_the_parts_of_their_lines() {
    // Such a line comes in the order it is said: its first word stands at the right.
    let page = Page::default()
        .goes_on(480., 0., "שומר")
        .goes_on(462.5, 0., "בית")
        .line(440., 0., "האגם")
        .goes_on(480., 14., "טחנת")
        .line(457.5, 14., "הנהר")
        .line(50., 0., "2019")
        .line(50., 14., "2015");
    assert_eq!(page.read(), "שומר בית האגם\t2019\nטחנת הנהר\t2015");
}

#[test]
fn more_room_than_there_mostly_is_makes_an_empty_line() {
    let page = Page::default()
        .line(50., 0., "Notes")
        .line(50., 30., "One line of it")
        .line(50., 44., "and one more.")
        .line(50., 72., "Another paragraph.");
    assert_eq!(
        page.read(),
        "Notes\n\nOne line of it\nand one more.\n\nAnother paragraph."
    );
    // A page set with much room between all its lines has no empty ones.
    let wide = Page::default()
        .line(50., 0., "One")
        .line(50., 26., "two")
        .line(50., 52., "three");
    assert_eq!(wide.read(), "One\ntwo\nthree");
}

#[test]
fn what_was_put_onto_the_page_stands_where_it_was_put() {
    let form = Page::default()
        .line(50., 0., "Name:")
        .line(50., 20., "Street:")
        .line(80., 40., "I agree");
    let mark = |left: f64, down: f64, text: &str| Word {
        text: text.into(),
        left,
        right: left + 60.,
        top: 800. - down,
        bottom: 800. - down - SIZE,
        line: 0,
    };
    let mut tick = mark(50., 40., "[x]");
    tick.right = tick.left + 10.;
    let marks = [
        tick,
        mark(120., 20., "River Lane 4"),
        mark(120., 0., "Ada River"),
        mark(50., 90., "Signed"),
    ];
    assert_eq!(
        lines(&form.words, &marks, 0),
        "Name:\tAda River\nStreet:\tRiver Lane 4\n[x] I agree\n\nSigned"
    );
    assert_eq!(
        lines(&[], &marks[1..2], 0),
        "River Lane 4",
        "a page that holds nothing else"
    );
}

#[test]
fn words_a_broken_page_puts_nowhere_are_kept() {
    let mut page = jobs();
    page.words[1].left = f64::NAN;
    page.words[2].top = f64::INFINITY;
    page.words[4].bottom = -1e300;
    let read = page.read();
    for word in &page.words {
        assert!(
            read.contains(&word.text),
            "{} is gone from {read}",
            word.text
        );
    }
}

#[test]
fn a_page_of_very_many_pieces_is_put_together_quickly() {
    // As a large drawing has them: every piece a line of its own, in no order.
    let mut page = Page::default();
    for at in 0..20_000_usize {
        let place = (at * 7_919) % 20_000;
        page = page.line(
            (place % 100) as f64 * 40.,
            (place / 100) as f64 * 12.,
            &format!("a{place}"),
        );
    }
    let begun = std::time::Instant::now();
    let read = page.read();
    assert!(
        begun.elapsed() < std::time::Duration::from_secs(20),
        "{:?}",
        begun.elapsed()
    );
    assert_eq!(read.split_whitespace().count(), 20_000);
}
