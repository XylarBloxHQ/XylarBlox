use adw::prelude::*;
use gtk::glib;

#[derive(Clone, Copy)]
enum Action {
    Close,
    Minimize,
    Maximize,
}

fn button(action: Action, label: &str, class: &str) -> gtk::Button {
    let glyph = gtk::DrawingArea::builder()
        .content_width(10)
        .content_height(10)
        .build();
    glyph.set_draw_func(move |area, context, _, _| {
        let color = area.color();
        context.set_source_rgba(
            f64::from(color.red()),
            f64::from(color.green()),
            f64::from(color.blue()),
            f64::from(color.alpha()),
        );
        context.set_line_width(1.0);
        match action {
            Action::Close => {
                context.move_to(2.5, 2.5);
                context.line_to(7.5, 7.5);
                context.move_to(7.5, 2.5);
                context.line_to(2.5, 7.5);
            }
            Action::Minimize => {
                context.move_to(2.0, 5.0);
                context.line_to(8.0, 5.0);
            }
            Action::Maximize => {
                context.move_to(2.0, 5.5);
                context.line_to(2.0, 2.0);
                context.line_to(5.5, 2.0);
                context.move_to(8.0, 4.5);
                context.line_to(8.0, 8.0);
                context.line_to(4.5, 8.0);
            }
        }
        let _ = context.stroke();
    });
    let button = gtk::Button::builder()
        .child(&glyph)
        .tooltip_text(label)
        .css_classes(["traffic-light", class])
        .build();
    button.update_property(&[gtk::accessible::Property::Label(label)]);
    button.connect_state_flags_changed(glib::clone!(
        #[weak]
        glyph,
        move |_, _| glyph.queue_draw()
    ));
    button.connect_clicked(move |button| {
        if let Some(window) = button.root().and_downcast::<gtk::Window>() {
            match action {
                Action::Close => window.close(),
                Action::Minimize => window.minimize(),
                Action::Maximize => {
                    if window.is_maximized() {
                        window.unmaximize();
                    } else {
                        window.maximize();
                    }
                }
            }
        }
    });
    button
}

pub fn controls() -> gtk::Box {
    let controls = gtk::Box::builder()
        .spacing(8)
        .valign(gtk::Align::Center)
        .margin_start(10)
        .margin_end(10)
        .css_classes(["window-traffic"])
        .build();
    controls.append(&button(Action::Close, "Close", "traffic-close"));
    controls.append(&button(Action::Minimize, "Minimize", "traffic-minimize"));
    controls.append(&button(
        Action::Maximize,
        "Maximize or restore",
        "traffic-maximize",
    ));
    controls
}
