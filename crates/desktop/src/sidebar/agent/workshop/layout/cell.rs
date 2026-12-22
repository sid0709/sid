//! Lines that stand under each other: the columns of a page, and in them the runs of close lines that belong together, a
//! paragraph or a cell of a table.

use super::{Place, row::Row};

/// Rows that stand under each other, one below the last.
pub(super) struct Block {
    rows: Vec<Row>,
    place: Place,
}

impl Block {
    pub(super) fn new(row: Row) -> Self {
        Self {
            place: row.place(),
            rows: vec![row],
        }
    }

    pub(super) fn push(&mut self, row: Row) {
        self.place = self.place.with(row.place());
        self.rows.push(row);
    }

    /// Whether the row goes on down this block: under its last one, and beginning within it. One that begins beside it
    /// goes back to the start of a line, as the next row of a table does.
    pub(super) fn goes_on_with(&self, row: &Row) -> bool {
        let last = &self.rows[self.rows.len() - 1];
        let (place, above) = (row.place(), last.place());
        !row.aside
            && !last.aside
            && place.top >= above.bottom - 0.5 * place.height().min(above.height())
            && self.place.gap(&row.begins()) < 0.
    }

    /// The runs of close lines in it. How close is seen from the block itself: the rows of a table may stand no farther
    /// apart than the lines of a letter do.
    pub(super) fn cells(self) -> Vec<Cell> {
        let height = |row: &Row| row.place().height();
        let gap = |pair: &[Row]| (pair[1].place().top - pair[0].place().bottom).max(0.);
        let least = self.rows.windows(2).map(gap).fold(f64::INFINITY, f64::min);
        let gaps: Vec<f64> = self.rows.windows(2).map(gap).collect();
        let mut cells: Vec<Cell> = Vec::new();
        for (at, row) in self.rows.into_iter().enumerate() {
            let near =
                at > 0 && gaps[at - 1] <= (least + 0.2 * height(&row)).min(0.8 * height(&row));
            match cells.last_mut().filter(|_| near) {
                Some(cell) => cell.rows.push(row),
                None => cells.push(Cell { rows: vec![row] }),
            }
        }
        cells
    }
}

/// Lines that stand close under each other.
#[derive(Clone)]
pub(super) struct Cell {
    pub(super) rows: Vec<Row>,
}

impl Cell {
    pub(super) fn place(&self) -> Place {
        let places = self.rows.iter().map(Row::place);
        places.reduce(Place::with).unwrap_or(Place::NOWHERE)
    }

    /// What is known of it once its rows went into those of the page.
    pub(super) fn outline(&self) -> Outline {
        Outline {
            place: self.place(),
            rows: self.rows.iter().map(Row::place).collect(),
            texts: self.texts(),
        }
    }

    /// Where running text stands in it: lines of several words that end at the same edge, and the one that ends their
    /// paragraph. The lines of a list are shorter, or end where they like.
    fn texts(&self) -> Vec<Place> {
        let all = self.place();
        let edge = 0.15 * all.width();
        let filled = |row: &Row| {
            let place = row.place();
            let ends = if row.is_rtl() {
                place.left <= all.left + edge
            } else {
                place.right >= all.right - edge
            };
            row.parts().len() == 1 && row.words() >= 4 && ends
        };
        let filled: Vec<bool> = self.rows.iter().map(filled).collect();
        let mut texts = Vec::new();
        let mut at = 0;
        for run in filled.chunk_by(|one, next| one == next) {
            let end = at + run.len();
            if run[0] && run.len() > 1 && (end < self.rows.len() || run.len() > 2) {
                let lines = self.rows[at..self.rows.len().min(end + 1)]
                    .iter()
                    .map(Row::place);
                texts.extend(lines.reduce(Place::with));
            }
            at = end;
        }
        texts
    }

    /// Whether all of it stands beside a place, before it or behind it.
    fn is_beside(&self, place: &Place) -> bool {
        let parts = self.rows.iter().flat_map(Row::parts);
        parts.into_iter().all(|part| part.place.gap(place) >= 0.)
    }

    /// Whether it stands in the same column as another: some of it is over or under it.
    fn is_in_column_with(&self, other: &Self) -> bool {
        let parts = self.rows.iter().flat_map(Row::parts);
        parts.into_iter().any(|part| !other.is_beside(&part.place))
    }
}

/// Where the lines of a cell stood, and the running text in it.
#[derive(Clone)]
pub(super) struct Outline {
    place: Place,
    rows: Vec<Place>,
    texts: Vec<Place>,
}

/// Whether these cells and those of the page are columns that lie beside each other, and are not the cells of one table:
/// running text in one of them has lines of a list, or of other running text, all along it.
pub(super) fn are_columns(new: &[Outline], page: &[Outline]) -> bool {
    let along = |texts: &[Outline], others: &[Outline]| {
        let mut texts = texts.iter().flat_map(|cell| &cell.texts);
        texts.any(|text| has_along_it(text, others))
    };
    along(new, page) || along(page, new)
}

/// Whether two or more lines of these cells stand beside a text, one over the other. A cell of a table may have several
/// lines as well: it begins where the text does, and is no longer.
fn has_along_it(text: &Place, others: &[Outline]) -> bool {
    let within = |row: &&Place| {
        let middle = (row.top + row.bottom) / 2.;
        row.gap(text) >= 0. && middle > text.top && middle < text.bottom
    };
    let mut seen: Vec<Place> = Vec::new();
    for other in others {
        let beside: Vec<Place> = other.rows.iter().filter(within).copied().collect();
        let Some(all) = beside.iter().copied().reduce(Place::with) else {
            continue;
        };
        let line = beside[0].height();
        let is_cell = other.texts.is_empty()
            && (other.place.top - text.top).abs() <= 0.35 * line
            && other.place.bottom <= text.bottom + 0.5 * line;
        if beside.len() > 1 && !is_cell || seen.iter().any(|one| one.gap(&all) < 0.) {
            return true;
        }
        seen.push(all);
    }
    false
}

/// The blocks as if every cell that stands in the middle beside a longer one stood at its top, as a reader takes the cells
/// of one row of a table. Many tables are drawn so, and nothing else says which line of the long cell the short one is on.
pub(super) fn straightened(blocks: Vec<Block>) -> Vec<Vec<Cell>> {
    let mut blocks: Vec<Vec<Cell>> = blocks.into_iter().map(Block::cells).collect();
    let numbers =
        (0..blocks.len()).flat_map(|block| (0..blocks[block].len()).map(move |cell| (block, cell)));
    let mut cells: Vec<((usize, usize), Place)> = numbers
        .map(|(block, cell)| ((block, cell), blocks[block][cell].place()))
        .collect();
    cells.sort_by(|(_, one), (_, other)| one.top.total_cmp(&other.top));
    let mut tall: Vec<usize> = (0..cells.len())
        .filter(|at| blocks[cells[*at].0.0][cells[*at].0.1].rows.len() > 1)
        .collect();
    // The longest first: the row of a table is as high as that one.
    tall.sort_by(|one, other| cells[*other].1.height().total_cmp(&cells[*one].1.height()));
    let mut raised = vec![false; cells.len()];
    for long in tall {
        let ((block, cell), place) = cells[long];
        let begin = cells.partition_point(|(_, other)| other.top < place.top);
        let end = cells.partition_point(|(_, other)| other.top < place.bottom);
        let near = |at: usize| &blocks[cells[at].0.0][cells[at].0.1];
        let centred = |at: &usize| {
            let (short, line) = (cells[*at].1, near(*at).rows[0].place().height());
            let off = (short.top + short.bottom - place.top - place.bottom).abs() / 2.;
            let alone = |other: usize| {
                other == *at || other == long || !near(*at).is_in_column_with(near(other))
            };
            *at != long
                && !raised[*at]
                && near(*at).rows.len() < blocks[block][cell].rows.len()
                && off <= 0.2 * line
                && near(*at).is_beside(&place)
                && (begin..end).all(alone)
        };
        let found: Vec<usize> = (begin..end).filter(centred).collect();
        for at in found {
            let ((block, cell), short) = cells[at];
            let rows = std::mem::take(&mut blocks[block][cell].rows);
            blocks[block][cell].rows = rows
                .into_iter()
                .map(|row| row.lowered(place.top - short.top))
                .collect();
            raised[at] = true;
        }
    }
    blocks
}
