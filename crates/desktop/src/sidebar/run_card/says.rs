//! What the card of a run says, in the language of the screens. The run's own words are as it told them.

use agent_home::run_card::{Act, Says, Stands};

use crate::locale::{phrase, t};

/// `count`: how long the run that is on has been at work.
pub(super) fn says(says: Says<'_>, count: Option<&str>) -> String {
    match says {
        Says::Stands(stands) => {
            let words = t(match stands {
                Stands::Working => "Working",
                Stands::Answer => "Needs your answer",
                Stands::Leave => "Needs your permission",
                Stands::Hand => "Your turn",
                Stands::Taken => "You have the tab",
                Stands::Done => "Done",
                Stands::Stopped => "Stopped",
                Stands::Failed => "Couldn’t finish",
                // The card says nothing of a run when nobody knows how it ended.
                Stands::Over => "",
            });
            match count.filter(|_| stands == Stands::Working) {
                Some(count) => format!("{words} · {count}"),
                None => words.to_owned(),
            }
        }
        Says::Stage(stage, of) => phrase("Working · step {} of {}", &[&stage, &of]),
        Says::Act(act) => t(match act {
            Act::TakeOver => "Take over",
            Act::GiveBack => "Give back to Sid",
            Act::Continue => "Continue",
            Act::Stop => "Stop",
            Act::ShowTab => "Show its tab",
            Act::Watch => "Watch in Full Agent",
        })
        .to_owned(),
        Says::ShowSteps(1) => t("Show the step").to_owned(),
        Says::ShowSteps(count) => phrase("Show all {} steps", &[&count]),
        Says::HideSteps => t("Hide the steps").to_owned(),
        Says::EarlierSteps(count) => phrase(
            if count == 1 {
                "{} earlier step"
            } else {
                "{} earlier steps"
            },
            &[&count],
        ),
        Says::ShowRecord => t("Show the record").to_owned(),
        Says::HideRecord => t("Hide the record").to_owned(),
        Says::EarlierLines(count) => phrase(
            if count == 1 {
                "{} earlier line"
            } else {
                "{} earlier lines"
            },
            &[&count],
        ),
        Says::Failed(title) => format!("{title} · {}", t("Failed")),
        Says::You(said) => phrase("You said {}", &[&said]),
    }
}
