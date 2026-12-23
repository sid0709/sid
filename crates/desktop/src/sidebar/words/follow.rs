//! A selection goes with its words while what is round them changes: the card of a run shows other steps as the run
//! goes on, and folds and opens. A block is known by its text alone, so those of two frames are told to be the same by
//! it.

use gpui::SharedString;

use super::{Selection, Spot, Words};

impl Words {
    /// All the words of a frame were asked for: what is selected is looked up among them. Whether it is elsewhere now,
    /// or gone, so that the words are to be made once more with the mark in its place.
    pub(crate) fn follow(&self) -> bool {
        let Some(selection) = self.state.selection.get() else {
            return false;
        };
        let blocks = self.state.blocks.borrow();
        let now: Vec<_> = blocks.iter().map(|block| block.text.clone()).collect();
        let followed = follow(selection, &self.state.before.borrow(), &now);
        self.state.selection.set(followed);
        followed != Some(selection)
    }
}

/// Where a selection over the blocks `before` is among the blocks `now`. An end whose block is gone goes to the nearest
/// one that is left of those selected; with none left nothing is selected.
fn follow(
    selection: Selection,
    before: &[SharedString],
    now: &[SharedString],
) -> Option<Selection> {
    let (start, end) = selection.ordered();
    let places = places(before, now);
    let place = |block| Some((block, places.get(block).copied().flatten()?));
    let mut left = (start.block..=end.block).filter_map(place).peekable();
    let &(first, at) = left.peek()?;
    let start = Spot {
        block: at,
        offset: if first == start.block {
            start.offset
        } else {
            0
        },
    };
    let (last, at) = left.last()?;
    let end = Spot {
        block: at,
        offset: if last == end.block {
            end.offset
        } else {
            before[last].len()
        },
    };
    let forward = selection.anchor <= selection.head;
    let (anchor, head) = if forward { (start, end) } else { (end, start) };
    Some(Selection { anchor, head })
}

/// Where each of the blocks `before` is among those `now`, in the order they have in both. A text that is still being
/// written is the same with more at its end.
fn places(before: &[SharedString], now: &[SharedString]) -> Vec<Option<usize>> {
    let head = same(before.iter(), now.iter());
    let (old, new) = (&before[head..], &now[head..]);
    let tail = same(old.iter().rev(), new.iter().rev());
    let (old, new) = (&old[..old.len() - tail], &new[..new.len() - tail]);

    // Between them, the most blocks that can be in both: `most[i][j]` of those from `old[i]` and from `new[j]` on.
    let mut most = vec![vec![0_u32; new.len() + 1]; old.len() + 1];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            most[i][j] = if old[i] == new[j] {
                most[i + 1][j + 1] + 1
            } else {
                most[i + 1][j].max(most[i][j + 1])
            };
        }
    }
    let mut places: Vec<Option<usize>> = (0..head).map(Some).collect();
    let mut j = 0;
    for i in 0..old.len() {
        while j < new.len() && old[i] != new[j] && most[i][j + 1] > most[i + 1][j] {
            j += 1;
        }
        let there = new.get(j).filter(|new| {
            let grown = !old[i].is_empty() && new.starts_with(old[i].as_ref());
            // It is no other's of those that come after it.
            let free = most[i + 1][j + 1] == most[i + 1][j];
            old[i] == **new || (grown && free)
        });
        places.push(there.map(|_| head + j));
        j += usize::from(there.is_some());
    }
    places.extend((now.len() - tail..now.len()).map(Some));
    places
}

/// How many of the first blocks are the same in both.
fn same<'a>(
    old: impl Iterator<Item = &'a SharedString>,
    new: impl Iterator<Item = &'a SharedString>,
) -> usize {
    old.zip(new).take_while(|(old, new)| old == new).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(words: &[&str]) -> Vec<SharedString> {
        words.iter().map(|text| (*text).to_owned().into()).collect()
    }

    fn found(before: &[&str], now: &[&str]) -> Vec<Option<usize>> {
        places(&texts(before), &texts(now))
    }

    #[test]
    fn a_block_is_found_again_when_others_come_and_go_round_it() {
        let all = ["question", "one", "two", "three", "answer"];
        assert_eq!(found(&all, &all), [0, 1, 2, 3, 4].map(Some));
        // The steps of a run move up by one, and what it does now is something else.
        let now = ["question", "two", "three", "four", "answer"];
        assert_eq!(
            found(&all, &now),
            [Some(0), None, Some(1), Some(2), Some(4)]
        );
        // A card folds, and opens again.
        assert_eq!(
            found(&all, &["question", "answer"])[1..],
            [None, None, None, Some(1)]
        );
        assert_eq!(found(&["question", "answer"], &all), [Some(0), Some(4)]);
        // The same words twice are told apart by what is round them, and nothing is found where nothing is left.
        let twice = ["look", "scroll", "look", "read"];
        assert_eq!(
            found(&twice, &["scroll", "look", "read"]),
            [None, Some(0), Some(1), Some(2)]
        );
        assert_eq!(found(&twice, &[]), [None; 4]);
        assert_eq!(found(&[], &twice), []);
    }

    #[test]
    fn a_text_that_is_still_written_is_the_same_with_more_at_its_end() {
        let now = ["question", "The lamp is cheap.", "It is blue."];
        assert_eq!(found(&["question", "The lamp"], &now), [Some(0), Some(1)]);
        // Not where the longer one is another block's place.
        let steps = ["Open the list", "Open the list of lamps", "Read it"];
        assert_eq!(found(&steps, &steps[1..]), [None, Some(0), Some(1)]);
        assert_eq!(found(&["question", ""], &now), [Some(0), None]);
    }

    fn spot(block: usize, offset: usize) -> Spot {
        Spot { block, offset }
    }

    #[test]
    fn what_is_selected_stays_so_while_the_words_round_it_change() {
        let words = gpui::TestAppContext::single().update(Words::new);
        let frame = |lines: &[&str]| {
            words.begin();
            for line in lines {
                drop(words.text((*line).to_owned()));
            }
            words.follow()
        };
        assert!(!frame(&["one", "two"]));
        words.select_all();
        assert!(!frame(&["one", "two"]));
        // Elsewhere, it is to be drawn there, and is where it is once it was.
        let now = ["question", "one", "two", "three"];
        assert!(frame(&now) && !frame(&now));
        assert_eq!(words.selected().as_deref(), Some("one\ntwo"));
        assert!(frame(&["question", "three"]) && !frame(&now));
        assert_eq!(words.selected(), None);
    }

    #[test]
    fn a_selection_goes_with_its_words_and_ends_with_them() {
        let before = texts(&["question", "one", "two", "three", "answer"]);
        let moved = |from: Spot, to: Spot, now: &[&str]| {
            let selection = |anchor, head| Selection { anchor, head };
            let forward = follow(selection(from, to), &before, &texts(now));
            // Dragged the other way it is the same words, with its ends the other way round.
            let back = follow(selection(to, from), &before, &texts(now));
            assert_eq!(
                forward.map(|found| (found.head, found.anchor)),
                back.map(|found| (found.anchor, found.head))
            );
            forward.map(|found| (found.anchor, found.head))
        };
        let slid = ["question", "two", "three", "four", "answer"];
        assert_eq!(
            moved(spot(2, 1), spot(3, 4), &slid),
            Some((spot(1, 1), spot(2, 4)))
        );
        // What was selected first is gone: it begins with the next that is left, all of it.
        assert_eq!(
            moved(spot(1, 2), spot(3, 4), &slid),
            Some((spot(1, 0), spot(2, 4)))
        );
        assert_eq!(
            moved(spot(0, 3), spot(1, 2), &slid),
            Some((spot(0, 3), spot(0, 8)))
        );
        assert_eq!(moved(spot(1, 0), spot(1, 3), &slid), None);
        // Over a card that folds, from the question to the answer.
        let folded = ["question", "answer"];
        assert_eq!(
            moved(spot(0, 2), spot(4, 3), &folded),
            Some((spot(0, 2), spot(1, 3)))
        );
    }
}
