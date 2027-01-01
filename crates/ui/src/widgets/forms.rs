use adw::prelude::*;
use localization::tr;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
pub fn selection_row<F>(
    title: &str,
    option_titles: &[String],
    selected: u32,
    on_selected: F,
) -> adw::ActionRow
where
    F: Fn(u32) + 'static,
{
    let row = adw::ActionRow::builder().title(title).build();
    row.add_suffix(&selection_buttons(
        option_titles,
        option_titles,
        selected,
        on_selected,
    ));
    row
}

pub fn controlled_selection_row(
    title: &str,
    option_titles: &[String],
    selected: u32,
) -> (adw::ActionRow, Vec<gtk::ToggleButton>) {
    let row = adw::ActionRow::builder().title(title).build();
    let (buttons, controls) = selection_buttons_unconnected(option_titles, option_titles, selected);
    row.add_suffix(&buttons);
    (row, controls)
}

pub fn row_action_content(title: &str, icon_name: &str) -> gtk::Box {
    let content = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    content.set_halign(gtk::Align::Center);
    content.set_valign(gtk::Align::Center);
    content.append(&gtk::Image::from_icon_name(icon_name));
    let label = gtk::Label::new(Some(&tr(title)));
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label.set_width_chars(0);
    label.set_max_width_chars(18);
    label.set_wrap(true);
    label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    label.set_lines(2);
    content.append(&label);
    content
}

fn selection_buttons<F>(
    accessible_titles: &[String],
    display_titles: &[String],
    selected: u32,
    on_selected: F,
) -> gtk::Box
where
    F: Fn(u32) + 'static,
{
    let (buttons, controls) =
        selection_buttons_unconnected(accessible_titles, display_titles, selected);
    let on_selected = Rc::new(on_selected);
    for (index, button) in controls.iter().enumerate() {
        let on_selected = Rc::clone(&on_selected);
        button.connect_toggled(move |button| {
            if button.is_active() {
                on_selected(index as u32);
            }
        });
    }
    buttons
}

/// The linked buttons of a choice and each of them, for a row that connects them itself.
pub fn selection_buttons_unconnected(
    accessible_titles: &[String],
    display_titles: &[String],
    selected: u32,
) -> (gtk::Box, Vec<gtk::ToggleButton>) {
    debug_assert_eq!(accessible_titles.len(), display_titles.len());
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    buttons.add_css_class("linked");
    buttons.add_css_class("preference-selection-buttons");
    buttons.set_valign(gtk::Align::Center);
    let mut first_button: Option<gtk::ToggleButton> = None;
    let mut controls = Vec::with_capacity(accessible_titles.len());

    for (index, (accessible_title, display_title)) in
        accessible_titles.iter().zip(display_titles).enumerate()
    {
        let button = gtk::ToggleButton::with_label(display_title);
        button.add_css_class("preference-selection-button");
        button.set_tooltip_text(Some(accessible_title));
        button.update_property(&[gtk::accessible::Property::Label(accessible_title)]);
        if let Some(first) = &first_button {
            button.set_group(Some(first));
        } else {
            first_button = Some(button.clone());
        }
        button.set_active(index as u32 == selected);
        buttons.append(&button);
        controls.push(button);
    }

    (buttons, controls)
}

/// Connect the reset icon embedded in an entry.
pub fn connect_entry_reset(entry: &gtk::Entry, reset: impl Fn(&gtk::Entry) + 'static) {
    entry.connect_icon_release(move |entry, position| {
        if position == gtk::EntryIconPosition::Secondary {
            reset(entry);
        }
    });
}

/// Under a server address row, core's `https://` and `http://` completions while the row has
/// focus and the address no scheme; a click fills it in.
pub fn attach_address_suggestions(row: &adw::EntryRow) {
    attach_suggestions(
        row,
        |text, show| {
            show(
                rufin_core::source::authorization::address_suggestions(text)
                    .into_iter()
                    .map(|text| Suggestion { text, detail: None })
                    .collect(),
            );
        },
        || {},
    );
}

/// A suggestion under an entry: the text a pick fills in and, dimmed beside it, a detail.
pub struct Suggestion {
    pub text: String,
    pub detail: Option<String>,
}

/// Under `entry`, the suggestions `suggest` gives for its text while it has focus; a click fills
/// one in, then calls `picked`. `suggest` hands them over at once or later; those for text that
/// has changed since, or after focus left, are dropped.
pub fn attach_suggestions<E>(
    entry: &E,
    suggest: impl Fn(&str, Box<dyn FnOnce(Vec<Suggestion>)>) + 'static,
    picked: impl Fn() + 'static,
) where
    E: IsA<gtk::Widget> + IsA<gtk::Editable>,
{
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Single);
    list.set_focusable(false);
    list.add_css_class("navigation-sidebar");
    let scroller = gtk::ScrolledWindow::builder()
        .child(&list)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .propagate_natural_width(true)
        .max_content_height(320)
        .build();
    let popover = gtk::Popover::builder()
        .child(&scroller)
        .autohide(false)
        .has_arrow(false)
        .position(gtk::PositionType::Bottom)
        .halign(gtk::Align::Start)
        // Typing stays in the entry: neither the popover nor its rows take focus.
        .can_focus(false)
        .build();
    popover.set_parent(entry);
    let texts = Rc::new(RefCell::new(Vec::<String>::new()));
    // Counts requests, so a later one, a pick or the entry leaving makes earlier answers stale.
    let request = Rc::new(Cell::new(0_u64));
    // The entry owns the popover; it leaves with the entry.
    entry.upcast_ref::<gtk::Widget>().connect_destroy({
        let (popover, request) = (popover.clone(), Rc::clone(&request));
        move |_| {
            request.set(request.get() + 1);
            popover.unparent();
        }
    });
    let filling = Rc::new(Cell::new(false));
    let editable = entry.upcast_ref::<gtk::Editable>().downgrade();
    let pick: Rc<dyn Fn(&gtk::ListBoxRow)> = Rc::new({
        let (texts, request, filling) =
            (Rc::clone(&texts), Rc::clone(&request), Rc::clone(&filling));
        let popover = popover.downgrade();
        move |choice| {
            let (Some(editable), Some(popover)) = (editable.upgrade(), popover.upgrade()) else {
                return;
            };
            let Some(text) = texts.borrow().get(choice.index() as usize).cloned() else {
                return;
            };
            request.set(request.get() + 1);
            filling.set(true);
            editable.set_text(&text);
            editable.set_position(-1);
            filling.set(false);
            popover.popdown();
            picked();
        }
    });
    list.connect_row_activated({
        let pick = Rc::clone(&pick);
        move |_, row| pick(row)
    });
    // Keep focus (and typing) in the editable. Both mouse and keyboard use the
    // same commit path, including the changed signal and the picked callback.
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed({
        let (list, popover, texts, request) = (
            list.clone(), popover.clone(), Rc::clone(&texts), Rc::clone(&request),
        );
        let scroller = scroller.clone();
        move |_, key, _, _| {
            use gtk::gdk::Key;
            use gtk::glib::Propagation;
            if !popover.is_visible() {
                return Propagation::Proceed;
            }
            match key {
                Key::Escape => {
                    request.set(request.get() + 1);
                    popover.popdown();
                }
                Key::Up | Key::KP_Up | Key::Down | Key::KP_Down => {
                    let len = texts.borrow().len() as i32;
                    if len == 0 {
                        return Propagation::Proceed;
                    }
                    let down = matches!(key, Key::Down | Key::KP_Down);
                    let selected = list.selected_row().map(|row| row.index());
                    let next = suggestion_step(selected, len, down);
                    if let Some(row) = list.row_at_index(next) {
                        list.select_row(Some(&row));
                        if let Some(bounds) = row.compute_bounds(&list) {
                            let top = f64::from(bounds.y());
                            scroller.vadjustment().clamp_page(top, top + f64::from(bounds.height()));
                        }
                    }
                }
                Key::Return | Key::KP_Enter => {
                    let Some(row) = list.selected_row().or_else(|| list.row_at_index(0)) else {
                        return Propagation::Proceed;
                    };
                    pick(&row);
                }
                _ => return Propagation::Proceed,
            }
            Propagation::Stop
        }
    });
    entry.add_controller(keys);
    let focus = gtk::EventControllerFocus::new();
    // GTK emits leave while the controller still contains the focus, so leaving closes the list
    // and drops answers still on their way instead of asking show.
    focus.connect_leave({
        let (request, popover) = (Rc::clone(&request), popover.downgrade());
        move |_| {
            request.set(request.get() + 1);
            if let Some(popover) = popover.upgrade() {
                popover.popdown();
            }
        }
    });
    let show = {
        let focus = focus.downgrade();
        let show: Rc<dyn Fn(&gtk::Editable)> = Rc::new(move |editable: &gtk::Editable| {
            let current = request.get() + 1;
            request.set(current);
            if filling.get() || !focus.upgrade().is_some_and(|focus| focus.contains_focus()) {
                popover.popdown();
                return;
            }
            let (list, popover, texts, request) = (
                list.clone(),
                popover.clone(),
                Rc::clone(&texts),
                Rc::clone(&request),
            );
            // Do not allow a previous query's rows to be chosen while its replacement loads.
            list.remove_all();
            texts.borrow_mut().clear();
            popover.popdown();
            suggest(
                &editable.text(),
                Box::new(move |suggestions| {
                    if request.get() != current {
                        return;
                    }
                    list.remove_all();
                    let mut shown = texts.borrow_mut();
                    shown.clear();
                    for suggestion in suggestions {
                        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
                        row.append(
                            &gtk::Label::builder()
                                .label(&suggestion.text)
                                .xalign(0.0)
                                .hexpand(true)
                                .ellipsize(gtk::pango::EllipsizeMode::End)
                                .max_width_chars(40)
                                .build(),
                        );
                        if let Some(detail) = &suggestion.detail {
                            let detail = gtk::Label::new(Some(detail));
                            detail.add_css_class("dim-label");
                            detail.add_css_class("numeric");
                            row.append(&detail);
                        }
                        let choice = gtk::ListBoxRow::new();
                        choice.set_focusable(false);
                        choice.set_child(Some(&row));
                        list.append(&choice);
                        shown.push(suggestion.text);
                    }
                    if shown.is_empty() {
                        popover.popdown();
                    } else {
                        popover.popup();
                    }
                }),
            );
        });
        show
    };
    entry.upcast_ref::<gtk::Editable>().connect_changed({
        let show = Rc::clone(&show);
        move |editable| show(editable)
    });
    let editable = entry.upcast_ref::<gtk::Editable>().downgrade();
    focus.connect_enter(move |_| {
        if let Some(editable) = editable.upgrade() {
            show(&editable);
        }
    });
    entry.add_controller(focus);
}

fn suggestion_step(selected: Option<i32>, len: i32, down: bool) -> i32 {
    match selected {
        Some(index) => (index + if down { 1 } else { -1 }).clamp(0, len - 1),
        None if down => 0,
        None => len - 1,
    }
}

#[cfg(test)]
#[test]
fn freequency_suggestion_keyboard_stays_in_bounds() {
    assert_eq!(suggestion_step(None, 4, true), 0);
    assert_eq!(suggestion_step(None, 4, false), 3);
    assert_eq!(suggestion_step(Some(1), 4, true), 2);
    assert_eq!(suggestion_step(Some(0), 4, false), 0);
    assert_eq!(suggestion_step(Some(3), 4, true), 3);
}
