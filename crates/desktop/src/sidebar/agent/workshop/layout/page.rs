//! The rows of a whole page as they are put together, and how the columns that lie side by side on it are read: as the parts
//! of the same lines, or one after the other.

use std::collections::HashMap;

use super::{
    Place,
    cell::{Cell, Outline, are_columns},
    row::{LEVEL_ALONE, Row},
};

/// How far off the same height the rows of two columns may be. A row alone may be farther off: it is less likely to be there
/// by chance.
const LEVEL: f64 = 0.2;
/// How high a stripe of the page is, in points: about a line.
const STRIPE: f64 = 16.;

/// A row that has its place on the page.
struct Placed {
    row: Row,
    /// The number of the block it came with, or was put between the rows of.
    block: usize,
    /// The number of the cell it came with.
    cell: usize,
}

/// The rows of a page: each keeps its number, and the order they are read in is a list of those.
#[derive(Default)]
pub(super) struct Page {
    rows: Vec<Placed>,
    order: Vec<usize>,
    /// The numbers of the rows by the stripes of the page they stand in, so that one is found by its height.
    stripes: HashMap<i64, Vec<usize>>,
    outlines: Vec<Outline>,
    /// The numbers of the rows each cell came with.
    cells: Vec<Vec<usize>>,
    blocks: usize,
}

/// Where a cell goes: for each of its rows the one that is there and level with it, the block whose rows it stands among,
/// and whether nothing stands beside it at all.
struct Found {
    beside: Vec<Option<usize>>,
    among: Option<usize>,
    alone: bool,
}

impl Page {
    pub(super) fn in_order(self) -> Vec<Row> {
        let Self { rows, order, .. } = self;
        let mut rows: Vec<Option<Row>> = rows.into_iter().map(|placed| Some(placed.row)).collect();
        order.into_iter().filter_map(|at| rows[at].take()).collect()
    }

    /// Takes in a column of cells: beside the rows that are there when they are one table or the two ends of the same
    /// lines, else after them, as another column.
    pub(super) fn take(&mut self, cells: Vec<Cell>) {
        let within = if matches!(&cells[..], [cell] if cell.rows.len() == 1) {
            LEVEL_ALONE
        } else {
            LEVEL
        };
        let outlines: Vec<Outline> = cells.iter().map(Cell::outline).collect();
        let found: Vec<Found> = cells.iter().map(|cell| self.find(cell, within)).collect();
        let among = found.iter().filter(|found| found.among.is_some()).count();
        let counted = found.iter().filter(|found| !found.alone).count();
        let own = self.blocks;
        self.blocks += 1;
        // Rows of two columns stand level by chance, but not most of them.
        let one_table = among * 10 >= counted * 6 && !are_columns(&outlines, &self.outlines);
        let table = found.iter().rev().find_map(|found| found.among);
        for ((cell, outline), found) in cells.into_iter().zip(outlines).zip(found) {
            let number = self.outlines.len();
            self.outlines.push(outline);
            self.cells.push(Vec::new());
            for (row, beside) in cell.rows.into_iter().zip(found.beside) {
                match (beside, table.filter(|_| one_table)) {
                    (Some(at), Some(_)) => self.rows[at].row.join_all(row),
                    (None, Some(table)) => self.put(row, found.among.unwrap_or(table), number),
                    (_, None) => {
                        let at = self.add(row, own, number);
                        self.order.push(at);
                    }
                }
            }
        }
    }

    /// Takes in what stands alone on the page: beside the row it is level with, else under what stands above it. They are
    /// given from the top of the page down.
    pub(super) fn stand(&mut self, row: Row) {
        if let Some(at) = self.level(&row, LEVEL_ALONE) {
            return self.rows[at].row.put_beside(row);
        }
        let place = row.place();
        let above = |at: &usize| self.rows[*at].row.place().top <= place.top;
        let over = |at: &usize| {
            let parts = self.rows[*at].row.parts();
            above(at) && parts.iter().any(|part| part.place.gap(&place) < 0.)
        };
        let after = self
            .order
            .iter()
            .rposition(over)
            .or(self.order.iter().rposition(above));
        let mut to = after.map_or(0, |after| after + 1);
        // What was put there before stands higher than this does.
        while self
            .order
            .get(to)
            .is_some_and(|at| self.rows[*at].block == ALONE)
        {
            to += 1;
        }
        let at = self.add(row, ALONE, ALONE);
        self.order.insert(to, at);
    }

    /// Where on the page a cell belongs: among the rows of another block when its first line is level with one of them, or
    /// when it stands along all the lines of another cell, as the longest cell of a row does with the short ones.
    fn find(&self, cell: &Cell, within: f64) -> Found {
        let beside: Vec<Option<usize>> = cell
            .rows
            .iter()
            .map(|row| self.level(row, within))
            .collect();
        let along = |at: &usize| {
            let own = self.cells.get(self.rows[*at].cell);
            own.is_some_and(|own| own.iter().all(|at| beside.contains(&Some(*at))))
        };
        let first = beside.first().copied().flatten();
        let among = first.or_else(|| beside.iter().flatten().copied().find(along));
        let shared = |row: &Row| {
            let place = row.place();
            self.near(&place)
                .any(|at| self.rows[at].row.place().on_line_with(&place))
        };
        Found {
            among: among.map(|at| self.rows[at].block),
            alone: !cell.rows.iter().any(shared),
            beside,
        }
    }

    /// Puts a row of a table that is level with none between the rows of that block it stands between.
    fn put(&mut self, row: Row, block: usize, cell: usize) {
        let top = row.place().top;
        let of_it = |at: &usize| self.rows[*at].block == block;
        let above = |at: &usize| of_it(at) && self.rows[*at].row.place().top <= top;
        let after = self.order.iter().rposition(above).map(|last| last + 1);
        let to = after
            .or(self.order.iter().position(of_it))
            .unwrap_or(self.order.len());
        let at = self.add(row, block, cell);
        self.order.insert(to, at);
    }

    /// The row the new one stands level with and beside, the nearest one when there are several.
    fn level(&self, row: &Row, within: f64) -> Option<usize> {
        let place = row.place();
        let gap = |at: &usize| self.rows[*at].row.place().gap(&place);
        let level = self
            .near(&place)
            .filter(|at| self.rows[*at].row.is_level_with(row, within));
        level.min_by(|one, other| gap(one).total_cmp(&gap(other)).then(one.cmp(other)))
    }

    /// The rows that stand in the same stripes of the page as this place; one may come twice.
    fn near(&self, place: &Place) -> impl Iterator<Item = usize> {
        stripes(place)
            .filter_map(|stripe| self.stripes.get(&stripe))
            .flatten()
            .copied()
    }

    fn add(&mut self, row: Row, block: usize, cell: usize) -> usize {
        let at = self.rows.len();
        for stripe in stripes(&row.place()) {
            self.stripes.entry(stripe).or_default().push(at);
        }
        self.rows.push(Placed { row, block, cell });
        if let Some(own) = self.cells.get_mut(cell) {
            own.push(at);
        }
        at
    }
}

/// The number of what came with no block.
const ALONE: usize = usize::MAX;

/// The stripes of the page a box stands in.
fn stripes(place: &Place) -> std::ops::RangeInclusive<i64> {
    let stripe = |height: f64| (height / STRIPE).floor() as i64;
    stripe(place.top)..=stripe(place.bottom)
}
