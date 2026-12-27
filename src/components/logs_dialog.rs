use crate::backend;
use crate::state::{AppState, LONGEST_LOG};
use adw::prelude::*;
use gtk::glib;

const EMPTY_PAGE: &str = "empty";
const LOG_PAGE: &str = "log";
const FIND_SHORTCUT: &str = "<Control>f";
const NOTHING_FOUND_STYLE: &str = "error";
const DISTANCE_THAT_STILL_COUNTS_AS_BOTTOM: f64 = 32.0;

#[derive(Clone, Copy)]
enum SearchFrom {
    Selection,
    AfterSelection,
    BeforeSelection,
}

#[derive(Clone)]
struct LiveLog {
    pages: gtk::Stack,
    scrolled_window: gtk::ScrolledWindow,
    text_view: gtk::TextView,
    buffer: gtk::TextBuffer,
    end: gtk::TextMark,
}

impl LiveLog {
    fn new() -> Self {
        let buffer = gtk::TextBuffer::new(None);
        let end = buffer.create_mark(None, &buffer.end_iter(), false);

        let text_view = gtk::TextView::builder()
            .buffer(&buffer)
            .editable(false)
            .cursor_visible(false)
            .monospace(true)
            .wrap_mode(gtk::WrapMode::WordChar)
            .top_margin(12)
            .bottom_margin(12)
            .left_margin(12)
            .right_margin(12)
            .build();

        let scrolled_window = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&text_view)
            .vexpand(true)
            .build();

        let empty_page = adw::StatusPage::builder()
            .icon_name("utilities-terminal-symbolic")
            .title("Nothing Here Yet")
            .description("Start Roblox and its output appears here.")
            .build();

        let pages = gtk::Stack::new();
        pages.add_named(&empty_page, Some(EMPTY_PAGE));
        pages.add_named(&scrolled_window, Some(LOG_PAGE));

        Self {
            pages,
            scrolled_window,
            text_view,
            buffer,
            end,
        }
    }

    fn replace(&self, text: &str) {
        self.buffer.set_text(text);
        self.show_matching_page();
        self.scroll_to_end();
    }

    fn append(&self, text: &str) {
        let was_following_output = self.is_scrolled_to_bottom();
        self.buffer.insert(&mut self.buffer.end_iter(), text);
        self.drop_oldest_lines();
        self.show_matching_page();
        if was_following_output {
            self.scroll_to_end();
        }
    }

    fn drop_oldest_lines(&self) {
        let length = self.buffer.char_count();
        if length as usize <= LONGEST_LOG {
            return;
        }
        let mut first_kept_line = self.buffer.iter_at_offset(length - LONGEST_LOG as i32 / 2);
        first_kept_line.forward_line();
        self.buffer
            .delete(&mut self.buffer.start_iter(), &mut first_kept_line);
    }

    fn is_scrolled_to_bottom(&self) -> bool {
        let adjustment = self.scrolled_window.vadjustment();
        let distance_from_bottom =
            adjustment.upper() - (adjustment.value() + adjustment.page_size());
        distance_from_bottom <= DISTANCE_THAT_STILL_COUNTS_AS_BOTTOM
    }

    fn scroll_to_end(&self) {
        self.text_view
            .scroll_to_mark(&self.end, 0.0, false, 0.0, 1.0);
    }

    fn only_with_output(&self, widget: &impl IsA<gtk::Widget>) {
        self.pages
            .bind_property("visible-child-name", widget, "sensitive")
            .transform_to(|_, page: Option<String>| Some(page.as_deref() == Some(LOG_PAGE)))
            .sync_create()
            .build();
    }

    fn find(&self, entry: &gtk::SearchEntry, from: SearchFrom) {
        let wanted = entry.text();
        let (start, end) = self.buffer.selection_bounds().unwrap_or_else(|| {
            let cursor = self.buffer.iter_at_mark(&self.buffer.get_insert());
            (cursor, cursor)
        });
        let flags = gtk::TextSearchFlags::CASE_INSENSITIVE;
        let found = match from {
            _ if wanted.is_empty() => None,
            SearchFrom::Selection => start.forward_search(&wanted, flags, None).or_else(|| {
                self.buffer
                    .start_iter()
                    .forward_search(&wanted, flags, None)
            }),
            SearchFrom::AfterSelection => end.forward_search(&wanted, flags, None).or_else(|| {
                self.buffer
                    .start_iter()
                    .forward_search(&wanted, flags, None)
            }),
            SearchFrom::BeforeSelection => start
                .backward_search(&wanted, flags, None)
                .or_else(|| self.buffer.end_iter().backward_search(&wanted, flags, None)),
        };

        if found.is_none() && !wanted.is_empty() {
            entry.add_css_class(NOTHING_FOUND_STYLE);
        } else {
            entry.remove_css_class(NOTHING_FOUND_STYLE);
        }
        match found {
            Some((mut match_start, match_end)) => {
                self.buffer.select_range(&match_start, &match_end);
                self.text_view
                    .scroll_to_iter(&mut match_start, 0.1, false, 0.0, 0.0);
            }
            None => self.buffer.select_range(&start, &start),
        }
    }

    fn show_matching_page(&self) {
        let page = if self.buffer.char_count() == 0 {
            EMPTY_PAGE
        } else {
            LOG_PAGE
        };
        self.pages.set_visible_child_name(page);
    }
}

fn copy_button(state: &AppState, live_log: &LiveLog, toasts: &adw::ToastOverlay) -> gtk::Button {
    let button = gtk::Button::builder()
        .icon_name("edit-copy-symbolic")
        .tooltip_text("Copy everything, without cookies and join tickets")
        .build();
    button.connect_clicked(glib::clone!(
        #[weak]
        state,
        #[weak]
        toasts,
        move |button| {
            button
                .clipboard()
                .set_text(&backend::log_without_secrets(&state));
            toasts.add_toast(adw::Toast::new("Logs copied"));
        }
    ));
    live_log.only_with_output(&button);
    button
}

fn search_bar(live_log: &LiveLog, dialog: &adw::Dialog) -> gtk::SearchBar {
    let entry = gtk::SearchEntry::builder()
        .placeholder_text("Find in the logs")
        .hexpand(true)
        .build();
    let search_bar = gtk::SearchBar::builder().child(&entry).build();
    search_bar.connect_entry(&entry);
    search_bar.set_key_capture_widget(Some(dialog));

    entry.connect_search_changed(glib::clone!(
        #[strong]
        live_log,
        move |entry| live_log.find(entry, SearchFrom::Selection)
    ));
    entry.connect_activate(glib::clone!(
        #[strong]
        live_log,
        move |entry| live_log.find(entry, SearchFrom::AfterSelection)
    ));
    entry.connect_next_match(glib::clone!(
        #[strong]
        live_log,
        move |entry| live_log.find(entry, SearchFrom::AfterSelection)
    ));
    entry.connect_previous_match(glib::clone!(
        #[strong]
        live_log,
        move |entry| live_log.find(entry, SearchFrom::BeforeSelection)
    ));
    search_bar
}

fn find_shortcut(live_log: &LiveLog, search_bar: &gtk::SearchBar) -> gtk::ShortcutController {
    let open_search = gtk::CallbackAction::new(glib::clone!(
        #[weak(rename_to = pages)]
        live_log.pages,
        #[weak]
        search_bar,
        #[upgrade_or]
        glib::Propagation::Proceed,
        move |_, _| {
            if pages.visible_child_name().as_deref() == Some(LOG_PAGE) {
                search_bar.set_search_mode(true);
            }
            glib::Propagation::Stop
        }
    ));
    let shortcuts = gtk::ShortcutController::new();
    shortcuts.add_shortcut(gtk::Shortcut::new(
        gtk::ShortcutTrigger::parse_string(FIND_SHORTCUT),
        Some(open_search),
    ));
    shortcuts
}

fn search_button(live_log: &LiveLog, search_bar: &gtk::SearchBar) -> gtk::ToggleButton {
    let button = gtk::ToggleButton::builder()
        .icon_name("edit-find-symbolic")
        .tooltip_text("Find (Ctrl+F)")
        .build();
    button
        .bind_property("active", search_bar, "search-mode-enabled")
        .bidirectional()
        .build();
    live_log.only_with_output(&button);
    button
}

pub fn logs_dialog(state: &AppState) -> adw::Dialog {
    let live_log = LiveLog::new();
    live_log.replace(&state.log());

    let appended = state.connect_log_appended(glib::clone!(
        #[strong]
        live_log,
        move |_, text| live_log.append(text)
    ));
    let cleared = state.connect_log_cleared(glib::clone!(
        #[strong]
        live_log,
        move |_| live_log.replace("")
    ));

    let toolbar_view = adw::ToolbarView::new();
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&live_log.pages));
    toolbar_view.set_content(Some(&toasts));

    let dialog = adw::Dialog::builder()
        .title("Logs")
        .content_width(720)
        .content_height(480)
        .child(&toolbar_view)
        .build();

    let search_bar = search_bar(&live_log, &dialog);
    dialog.add_controller(find_shortcut(&live_log, &search_bar));
    let header = adw::HeaderBar::new();
    header.pack_start(&copy_button(state, &live_log, &toasts));
    header.pack_start(&search_button(&live_log, &search_bar));
    toolbar_view.add_top_bar(&header);
    toolbar_view.add_top_bar(&search_bar);

    let handlers = std::cell::Cell::new(Some([appended, cleared]));
    dialog.connect_closed(glib::clone!(
        #[strong]
        state,
        move |_| {
            for handler in handlers.take().into_iter().flatten() {
                state.disconnect(handler);
            }
        }
    ));

    dialog
}
