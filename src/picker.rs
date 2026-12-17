use gpui::{
    ClickEvent, Context, EventEmitter, FocusHandle, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, Render, ScrollStrategy, StatefulInteractiveElement as _,
    Styled as _, UniformListScrollHandle, Window, div, prelude::FluentBuilder as _, px,
    uniform_list,
};

use crate::shell::Colors;

const WIDTH: f32 = 260.0;
const PAGE: isize = 10;

pub enum PickerEvent {
    Preview(Option<String>), // None is the "Default" row
    Keep(Option<String>),
    Cancel,
}

pub struct Picker {
    names: Vec<String>,
    filter: String,
    rows: Vec<Option<String>>,
    selected: usize,
    scroll: UniformListScrollHandle,
    focus: FocusHandle,
    colors: Colors,
}

impl EventEmitter<PickerEvent> for Picker {}

impl Picker {
    pub fn new(
        names: Vec<String>,
        current: Option<&str>,
        colors: Colors,
        cx: &mut Context<Self>,
    ) -> Self {
        let rows = matching(&names, "");
        let selected = rows
            .iter()
            .position(|row| row.as_deref() == current)
            .unwrap_or(0);
        let scroll = UniformListScrollHandle::new();
        scroll.scroll_to_item(selected, ScrollStrategy::Center);
        Self {
            names,
            filter: String::new(),
            rows,
            selected,
            scroll,
            focus: cx.focus_handle(),
            colors,
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
    }

    pub fn set_colors(&mut self, colors: Colors, cx: &mut Context<Self>) {
        self.colors = colors;
        cx.notify();
    }

    fn select(&mut self, row: usize, cx: &mut Context<Self>) {
        let Some(name) = self.rows.get(row) else {
            return;
        };
        self.selected = row;
        self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
        cx.emit(PickerEvent::Preview(name.clone()));
        cx.notify();
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let last = self.rows.len().saturating_sub(1);
        self.select(self.selected.saturating_add_signed(by).min(last), cx);
    }

    fn keep(&mut self, cx: &mut Context<Self>) {
        if let Some(name) = self.rows.get(self.selected) {
            cx.emit(PickerEvent::Keep(name.clone()));
        }
    }

    fn set_filter(&mut self, filter: String, cx: &mut Context<Self>) {
        self.rows = matching(&self.names, &filter);
        self.filter = filter;
        self.selected = 0;
        self.select(0, cx);
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        match keystroke.key.as_str() {
            "up" => self.step(-1, cx),
            "down" => self.step(1, cx),
            "pageup" => self.step(-PAGE, cx),
            "pagedown" => self.step(PAGE, cx),
            "enter" => self.keep(cx),
            "escape" => cx.emit(PickerEvent::Cancel),
            "backspace" if modifiers.platform => self.set_filter(String::new(), cx),
            "backspace" => {
                let mut filter = self.filter.clone();
                if filter.pop().is_some() {
                    self.set_filter(filter, cx);
                }
            }
            _ if modifiers.platform || modifiers.control => return,
            _ => {
                let Some(text) = &keystroke.key_char else {
                    return;
                };
                self.set_filter(format!("{}{text}", self.filter), cx);
            }
        }
        cx.stop_propagation();
    }

    fn row(&self, row: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let label = match &self.rows[row] {
            Some(name) => name.clone(),
            None => "Default".into(),
        };
        div()
            .id(row)
            .w_full()
            .px_3()
            .py_1()
            .truncate()
            .cursor_pointer()
            .when(row == self.selected, |item| item.bg(self.colors.selected))
            .on_click(cx.listener(move |picker, event: &ClickEvent, _, cx| {
                picker.select(row, cx);
                if event.click_count() > 1 {
                    picker.keep(cx);
                }
            }))
            .child(label)
    }
}

fn matching(names: &[String], filter: &str) -> Vec<Option<String>> {
    let filter = filter.to_lowercase();
    let words: Vec<_> = filter.split_whitespace().collect();
    let default = words.is_empty().then_some(None);
    let themes = names
        .iter()
        .filter(|name| {
            let name = name.to_lowercase();
            words.iter().all(|word| name.contains(word))
        })
        .cloned()
        .map(Some);
    default.into_iter().chain(themes).collect()
}

impl Render for Picker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = self.colors;
        let filter = if self.filter.is_empty() {
            div().text_color(colors.muted).child("Filter themes")
        } else {
            div().child(self.filter.clone())
        };
        let list = if self.rows.is_empty() {
            div()
                .flex_1()
                .p_3()
                .text_color(colors.muted)
                .child("No matching themes")
                .into_any_element()
        } else {
            let rows = cx.processor(|picker, range: std::ops::Range<usize>, _, cx| {
                range.map(|row| picker.row(row, cx)).collect()
            });
            uniform_list("themes", self.rows.len(), rows)
                .track_scroll(&self.scroll)
                .flex_1()
                .into_any_element()
        };
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
            .w(px(WIDTH))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .border_l_1()
            .border_color(colors.border)
            .bg(colors.background)
            .text_color(colors.foreground)
            .text_size(px(13.0))
            .child(
                filter
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(colors.border),
            )
            .child(list)
            .child(
                div()
                    .px_3()
                    .py_2()
                    .border_t_1()
                    .border_color(colors.border)
                    .text_color(colors.muted)
                    .child("Return to keep, Esc to cancel"),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_filter_matches_words_in_any_order() {
        let names: Vec<String> = ["Nord", "One Half Dark", "One Half Light"]
            .map(String::from)
            .into();
        assert_eq!(matching(&names, "").len(), 4);
        assert_eq!(matching(&names, "")[0], None);
        assert_eq!(
            matching(&names, "dark ONE"),
            [Some("One Half Dark".to_owned())]
        );
        assert!(matching(&names, "zzz").is_empty());
    }
}
