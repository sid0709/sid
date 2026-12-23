//! One entry of the record, as the chat shows it.

use agent_home::files::Press;
use design_tokens::{Tokens, agent, radius};
use gpui::{Context, Div, FontWeight, Window, div, prelude::*, px, relative, rgb};
use sid_harness::{mission::MadeFile, work::Handed};

use super::{
    super::{
        Entry, Sidebar, copy::copy_button, files, key_card::key_card, timer::took_row, words::Words,
    },
    parts::activity,
};
use crate::{chrome::KeepsPress, icons::site_tone, lively::Palette, window::BrowserWindow};

/// The tile that stands for the site an address is of: the first letter of its name.
pub(in crate::sidebar) fn site_tile(address: &str, dark: bool) -> Div {
    let (letter, tile) = site_tone(address, dark);
    div()
        .flex_none()
        .size(px(15.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .bg(tile.tray)
        .text_color(tile.ink)
        .text_size(px(9.))
        .line_height(px(9.))
        .font_weight(FontWeight::BOLD)
        .child(letter.to_string())
}

impl Sidebar {
    /// The entry at `index`. `vault`: whether the vault can keep an answer; `inner`: how wide the words and buttons of a
    /// card can be. Its words are counted as they are drawn (`Words::begin`), so the entries are asked for in the order
    /// of the record.
    pub(in crate::sidebar) fn entry(
        &self,
        index: usize,
        entry: &Entry,
        vault: bool,
        inner: f32,
        palette: Palette,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        let tokens = Tokens::of(palette.dark);
        match entry {
            // What the person said: a bubble at the right, which takes as much of the width as
            // its words need, up to most of it.
            Entry::User(message) => div()
                .flex()
                .flex_col()
                .items_end()
                .gap(px(2.))
                .child(
                    div()
                        .keeps_press()
                        .max_w(relative(agent::BUBBLE_MAX))
                        .px(px(14.))
                        .py(px(9.))
                        .rounded(agent::BUBBLE_RADIUS)
                        .bg(tokens.fill_track)
                        .text_size(px(14.))
                        .line_height(px(20.))
                        .child(self.words.text(message.clone())),
                )
                .child(copy_button(index, self.copied(index), palette, cx)),
            // What the agent said: its mark, and the words as it wrote them.
            Entry::Reply(message) => div()
                .flex()
                .gap(agent::REPLY_GAP)
                .child(
                    div()
                        .flex_none()
                        .mt(px(1.))
                        .child(design_ui::agent_mark(agent::REPLY_MARK)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(self.words.answer(message, palette, Words::opener(cx)))
                        .child(div().flex().child(copy_button(
                            index,
                            self.copied(index),
                            palette,
                            cx,
                        ))),
                ),
            Entry::Took {
                millis, how, cost, ..
            } => took_row(
                palette,
                std::time::Duration::from_millis(*millis),
                *how,
                *cost,
            ),
            // The pages an answer drew on, as small buttons with the first letter of each site.
            Entry::Sources(sources) => {
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .children(sources.iter().enumerate().map(|(index, (label, address))| {
                        let tile = site_tile(address, palette.dark);
                        let address = address.clone();
                        div()
                            .id(("answer-source", index))
                            .keeps_press()
                            .max_w_full()
                            .h(px(26.))
                            .pl(px(5.))
                            .pr(px(10.))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .rounded(radius::button(26.))
                            .border_1()
                            .border_color(tokens.hairline_control)
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .cursor_pointer()
                            .hover(move |style| style.bg(tokens.hover_ghost))
                            .child(tile)
                            .child(div().min_w_0().truncate().child(label.clone()))
                            .on_click(cx.listener(move |view, _, window, cx| {
                                view.open_url(address.clone(), true, window, cx)
                            }))
                    }))
            }
            Entry::Picture(picture) => {
                let (path, chat) = (picture.path.clone(), self.serial());
                div().child(
                    div()
                        .id(gpui::SharedString::from(picture.path.display().to_string()))
                        .keeps_press()
                        .child(
                            gpui::img(picture.image.clone())
                                .w_full()
                                .max_h(px(300.))
                                .object_fit(gpui::ObjectFit::Contain),
                        )
                        .cursor_pointer()
                        .on_click(cx.listener(move |browser, _, window, cx| {
                            let picture = Handed::File(path.clone());
                            browser.view_picture(picture, None, chat, window, cx);
                        })),
                )
            }
            Entry::Given { files, .. } => {
                files::given(index, files, palette.dark, cx, press_in(self.serial()))
            }
            Entry::File(file) => {
                let told = self.told_of_file(file);
                let press = press_in(self.serial());
                files::made(index, file, told, palette.dark, cx, press)
            }
            Entry::Activity(message) | Entry::Worked { text: message, .. } => {
                activity(palette, self.words.text(message.clone()))
            }
            Entry::Note { text, detail } => div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(activity(palette, self.words.text(text.clone())))
                .when(!detail.is_empty(), |note| {
                    note.child(
                        div()
                            .pl(px(14.))
                            .text_size(px(12.))
                            .line_height(px(17.))
                            .text_color(rgb(palette.muted))
                            .children(
                                detail
                                    .lines()
                                    .map(|line| div().child(self.words.text(line.to_owned()))),
                            ),
                    )
                }),
            Entry::Draft(draft) => draft.card(
                index,
                palette,
                !self.has_run(),
                &self.words,
                self.copied(index),
                cx,
            ),
            Entry::NeedsKey { task } => {
                key_card(index, task, self.has_key, self.has_run(), palette, cx)
            }
            Entry::Ask(ask) => ask.render(palette, vault, self.run.is_some(), inner, cx),
            Entry::Offer(offer) => offer.render(palette, cx),
            Entry::Fact(fact) => fact.render(palette, vault, self.working(), cx),
            Entry::Crew { crew, open } => self.crew(index, crew, *open, palette, cx),
            Entry::Remembered(memories) => {
                super::super::ask::remembered(memories, index, palette, cx)
            }
        }
    }
}

/// What a press on a file of the chat numbered `chat` does.
fn press_in(
    chat: u64,
) -> impl Fn(&mut BrowserWindow, &MadeFile, Press, &mut Window, &mut Context<BrowserWindow>) + Clone
{
    move |browser, file, press, window, cx| browser.press_file(chat, file, press, window, cx)
}
