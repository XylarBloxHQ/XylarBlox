use adw::prelude::*;
use gtk::glib;

pub fn navigation(pages: &adw::ViewStack, state: &crate::state::AppState) -> adw::HeaderBar {
    let header = adw::HeaderBar::new();
    header.add_css_class("app-header");
    let switcher = adw::ViewSwitcher::builder()
        .stack(pages)
        .policy(adw::ViewSwitcherPolicy::Wide)
        .build();
    header.set_title_widget(Some(&crate::components::glass_lens::wrap(
        &switcher, state, 16.0,
    )));
    header.set_show_start_title_buttons(false);
    header.set_show_end_title_buttons(false);
    header.pack_start(&crate::components::window_controls::controls());
    header
}

pub fn settings(stack: &adw::ViewStack) -> gtk::Widget {
    stack.set_hexpand(true);
    stack.set_vexpand(true);
    let sidebar = adw::ViewSwitcherSidebar::builder()
        .stack(stack)
        .width_request(200)
        .build();
    let page = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    page.add_css_class("settings-page");
    sidebar.add_css_class("settings-sidebar");
    page.append(&sidebar);
    page.append(&gtk::Separator::new(gtk::Orientation::Vertical));
    page.append(stack);
    crate::utils::unfocus_on_outside_click(&page);
    page.upcast()
}

pub fn surface(content: &impl IsA<gtk::Widget>, state: &crate::state::AppState) -> gtk::Overlay {
    let backdrop = crate::components::glass::backdrop(state);
    let backgrounds = gtk::Stack::new();
    backgrounds.add_named(
        &crate::components::line_field_backdrop::line_field_backdrop(),
        Some("monochrome"),
    );
    backgrounds.add_named(&backdrop, Some("glass"));
    state.follow_properties(
        &["theme"],
        gtk::glib::clone!(
            #[weak]
            backgrounds,
            move |state| {
                backgrounds.set_visible_child_name(
                    if state.theme() != crate::theme::Theme::Monochrome {
                        "glass"
                    } else {
                        "monochrome"
                    },
                );
            }
        ),
    );
    let overlay = gtk::Overlay::builder().child(&backgrounds).build();
    state.follow_properties(
        &["theme"],
        glib::clone!(
            #[weak]
            overlay,
            move |state| {
                for class in ["monochrome", "mac-tahoe", "noctalia"] {
                    overlay.remove_css_class(class);
                }
                overlay.add_css_class(match state.theme() {
                    crate::theme::Theme::Monochrome => "monochrome",
                    crate::theme::Theme::MacTahoe => "mac-tahoe",
                    crate::theme::Theme::Noctalia => "noctalia",
                });
            }
        ),
    );
    overlay.add_overlay(content);
    overlay.set_measure_overlay(content, true);
    crate::components::glass::track_pointer(&overlay);
    overlay
}

pub fn animate_page(page: &gtk::Widget) {
    if !gtk::Settings::default().is_some_and(|settings| settings.is_gtk_enable_animations()) {
        page.set_opacity(1.0);
        return;
    }
    page.set_opacity(0.0);
    let started = std::time::Instant::now();
    page.add_tick_callback(move |page, _| {
        let t = (started.elapsed().as_secs_f64() / 0.16).min(1.0);
        page.set_opacity(1.0 - (1.0 - t).powi(3));
        if t >= 1.0 {
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    });
}
