use super::*;

const CARD: Rounded = Rounded {
    edges: [100, 60, 400, 260],
    radius: 20.,
};
const PAGE: Edges = [0, 80, 600, 500];

fn shadow() -> Shadow {
    Shadow {
        down: 15.,
        sigma: 20.,
        spread: 0.,
        color: [0., 0., 0., 0.2],
    }
}

/// The card in a window 600 wide and 500 tall, its shadow drawn on `on`.
fn scene(on: Option<Vec<Edges>>) -> Scene {
    Scene {
        casts: vec![Cast {
            card: CARD,
            shadows: vec![shadow()],
            on,
        }],
        cards: vec![CARD.edges],
        room: (600, 500),
    }
}

/// The alpha of the pixel at `x`, `y`: 0 outside the picture.
fn alpha(picture: &Picture, x: i32, y: i32) -> u8 {
    let (x, y) = (x - picture.left, y - picture.top);
    if x < 0 || y < 0 || x >= picture.width || y >= picture.height {
        return 0;
    }
    picture.pixels[(y * picture.width + x) as usize][3]
}

#[test]
fn a_shadow_falls_on_the_page_and_neither_on_the_card_nor_beside_the_page() {
    let picture = scene(Some(vec![PAGE])).draw().expect("a shadow");
    assert!(alpha(&picture, 250, 261) > 25, "under the card");
    assert!(alpha(&picture, 98, 200) > 15, "beside it");
    assert_eq!(alpha(&picture, 250, 200), 0, "on the card");
    assert_eq!(alpha(&picture, 98, 78), 0, "above the page");
    assert_eq!(picture.pixels.len() as i32, picture.width * picture.height);
}

#[test]
fn a_shadow_fades_away_from_the_card() {
    let picture = scene(Some(vec![PAGE])).draw().expect("a shadow");
    let down: Vec<u8> = (260..345).map(|y| alpha(&picture, 250, y)).collect();
    assert!(down.is_sorted_by(|near, far| near >= far));
    assert_eq!(down.last(), Some(&0));
    // The most it can be, a fifth, is nowhere passed.
    assert!(picture.pixels.iter().all(|pixel| pixel[3] <= 51));
}

#[test]
fn a_card_that_is_a_window_casts_its_shadow_all_round_it() {
    let picture = scene(None).draw().expect("a shadow");
    assert!(alpha(&picture, 250, 59) > 0);
    assert!(alpha(&picture, 250, 261) > alpha(&picture, 250, 59));
    assert_eq!(alpha(&picture, 250, 200), 0);
}

#[test]
fn a_card_keeps_clear_of_the_shadow_of_another() {
    let mut scene = scene(Some(vec![PAGE]));
    let other = [380, 200, 500, 300];
    scene.cards.push(other);
    let picture = scene.draw().expect("a shadow");
    assert_eq!(alpha(&picture, 405, 230), 0);
    assert!(alpha(&picture, 405, 150) > 0);
}

#[test]
fn nothing_is_drawn_where_no_shadow_reaches_the_page() {
    assert!(scene(Some(vec![[0, 400, 600, 500]])).draw().is_none());
    assert!(scene(Some(Vec::new())).draw().is_none());
    assert!(Scene::default().draw().is_none());
}

#[test]
fn nothing_is_drawn_outside_the_window() {
    let mut scene = scene(None);
    scene.room = (380, 250);
    let picture = scene.draw().expect("a shadow");
    assert_eq!(
        (picture.left + picture.width, picture.top + picture.height),
        (380, 250)
    );
    assert!(picture.left >= 0 && picture.top >= 0);
}

/// The sums of a row against the blur worked out pixel by pixel.
#[test]
fn the_blur_is_that_of_the_round_rectangle() {
    let card = Rounded {
        edges: [40, 40, 100, 90],
        radius: 12.,
    };
    let shadow = Shadow {
        down: 3.,
        sigma: 6.,
        ..shadow()
    };
    let blur = Blur::of(card, &shadow);
    let inside = |x: f32, y: f32| {
        let (x, y) = ((x - 70.).abs() - 18., (y - 68.).abs() - 13.);
        let corner = (x.max(0.).powi(2) + y.max(0.).powi(2)).sqrt();
        f32::from(corner + x.max(y).min(0.) <= 12.)
    };
    for (x, y) in [(70, 68), (40, 68), (70, 96), (38, 41), (104, 95), (30, 70)] {
        let mut sum = 0.;
        for down in -100..=100 {
            for right in -100..=100 {
                let (right, down) = (right as f32 / 4., down as f32 / 4.);
                sum += inside(x as f32 + 0.5 + right, y as f32 + 0.5 + down)
                    * gaussian(right, 6.)
                    * gaussian(down, 6.)
                    / 16.;
            }
        }
        let drawn = blur.row(y).at(x, &Bell::new());
        assert!((drawn - sum).abs() < 0.03, "{x}, {y}: {drawn} and {sum}");
    }
}

/// The thin line round a card: a shadow grown by its width, without a blur.
#[test]
fn a_line_goes_round_a_card_evenly() {
    let mut scene = scene(None);
    scene.cards = CARD.rects(crate::region::Curve::Middle, &[]);
    scene.casts[0].shadows[0] = Shadow {
        down: 0.,
        sigma: 0.,
        spread: 1.25,
        color: [0., 0., 0., 1.],
    };
    let picture = scene.draw().expect("a line");
    // The pixel beside the card, and a quarter of the one after it.
    assert_eq!([99, 98, 97].map(|x| alpha(&picture, x, 160)), [255, 64, 0]);
    assert_eq!(
        [260, 261, 262].map(|y| alpha(&picture, 250, y)),
        [255, 64, 0]
    );
    // It goes on round a corner. Its outline is as round as the card's and lies further out, so
    // what is between the two is what is between two squares.
    let corner: f32 = (90..120)
        .flat_map(|x| (50..80).map(move |y| (x, y)))
        .map(|(x, y)| f32::from(alpha(&picture, x, y)) / 255.)
        .sum();
    let line = 21.25_f32.powi(2) - 20_f32.powi(2);
    assert!((corner / line - 1.).abs() < 0.05, "{corner} and {line}");
}
