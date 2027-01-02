use super::icon::app_icon_texture;
use crate::localization::{tr, tr_format};
use crate::state::{AppState, Client};
use adw::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk};
use std::cell::{Cell, OnceCell, RefCell};
use std::ops::Range;

const BANNER: &[u8] = include_bytes!("../../assets/launch/banner.jpg");
const WIDTH: f32 = 800.0;
const HEIGHT: f32 = 450.0;

const LOGO_SIZE: f32 = 116.0;
const LOGO_LEFT: f32 = 28.0;
const LOGO_TOP: f32 = (HEIGHT - LOGO_SIZE) / 2.0;
const LOGO_TILT: f32 = 14.5;
const LOGO_BODY_SHARE: f32 = 0.711;
const LOGO_CORNER_SHARE: f32 = 0.109;
const LOGO_CENTER_SHARE: f32 = 0.492;
const OUTLINE_WIDTH: f32 = 2.0;
const OUTLINE_PIECES: f32 = 4.0;

const NAME_PARTS: [&str; 2] = ["Xylar", "Blox"];
const NAME_FONT: &str = "Archivo Extra-Bold 29 @wdth=125";
const NAME_LEFT: f32 = LOGO_LEFT + LOGO_SIZE + 2.0;
const STATUS_FONT: &str = "Archivo 11";
const STATUS_MARGIN: f32 = 20.0;
const LINE_HEIGHT: f32 = 4.0;
const SHADE_HEIGHT: f32 = 90.0;

const DURATION: f64 = 2200.0;
const LOADING: Range<f64> = 100.0..400.0;
const BANNER_LIGHTS_UP: Range<f64> = 50.0..450.0;
const STATUS_APPEARS: Range<f64> = 400.0..650.0;
const OUTLINE_IS_DRAWN: Range<f64> = 400.0..900.0;
const LOGO_SLIDES_IN: Range<f64> = 850.0..1150.0;
const NAME_SLIDES_OUT: [Range<f64>; 2] = [1120.0..1420.0, 1370.0..1670.0];
const DOTS_APPEAR_AT: [f64; 3] = [650.0, 1150.0, 1650.0];
const WINDOW_FADES: Range<f64> = 2000.0..2200.0;

fn should_show_splash(state: &AppState) -> bool {
    state.is_running(Client::Player)
        && !(state.runtime() == crate::state::Runtime::Android && state.android_skip_splash())
}

pub fn show_splash_when_roblox_starts(app: &adw::Application, state: &AppState) {
    let app = app.downgrade();
    let shown = RefCell::new(glib::WeakRef::<gtk::Window>::new());
    state.connect_player_running_notify(move |state| {
        if let Some(splash) = shown.take().upgrade() {
            splash.destroy();
        }
        if let Some(app) = app.upgrade().filter(|_| should_show_splash(state)) {
            let splash = show_splash(&app);
            #[cfg(target_env = "gnu")]
            if reclaim_after_splash(state) {
                splash.connect_destroy(|_| {
                    glib::idle_add_local_once(|| unsafe {
                        nix::libc::malloc_trim(0);
                    });
                });
            }
            shown.replace(splash.downgrade());
        }
    });
}

#[cfg(target_env = "gnu")]
fn reclaim_after_splash(state: &AppState) -> bool {
    use crate::state::Runtime;
    state.is_running(Client::Player) && matches!(state.runtime(), Runtime::Android | Runtime::Yx)
}

fn show_splash(app: &adw::Application) -> gtk::Window {
    let splash: RobloxSplash = glib::Object::builder()
        .property("width-request", WIDTH as i32)
        .property("height-request", HEIGHT as i32)
        .build();
    let window = gtk::Window::builder()
        .application(app)
        .title(crate::APP_TITLE)
        .decorated(false)
        .resizable(false)
        .css_classes(["roblox-splash"])
        .child(&splash)
        .build();
    window.present();

    let animation = adw::TimedAnimation::builder()
        .widget(&splash)
        .value_to(DURATION)
        .duration(DURATION as u32)
        .easing(adw::Easing::Linear)
        .follow_enable_animations_setting(false)
        .target(&adw::CallbackAnimationTarget::new(glib::clone!(
            #[weak]
            window,
            #[weak]
            splash,
            move |time| {
                splash.imp().time.set(time);
                splash.queue_draw();
                window.set_opacity(1.0 - share_of(&WINDOW_FADES, time));
            }
        )))
        .build();
    animation.connect_done(glib::clone!(
        #[weak]
        window,
        move |_| {
            glib::idle_add_local_once(glib::clone!(
                #[weak]
                window,
                move || window.destroy()
            ));
        }
    ));
    animation.play();
    window
}

fn share_of(range: &Range<f64>, time: f64) -> f64 {
    ((time - range.start) / (range.end - range.start)).clamp(0.0, 1.0)
}

fn slide(range: &Range<f64>, time: f64) -> f32 {
    adw::Easing::EaseOutCubic.ease(share_of(range, time)) as f32
}

fn status_text(time: f64) -> String {
    if time < LOADING.end {
        let percent = (share_of(&LOADING, time) * 100.0).round();
        return tr_format!("LOADING {percent}%", percent = percent);
    }
    let dots = DOTS_APPEAR_AT.iter().filter(|at| time >= **at).count();
    format!("{} {}", tr("INITIALIZING"), ".".repeat(dots))
}

fn white(alpha: f64) -> gdk::RGBA {
    gdk::RGBA::WHITE.with_alpha(alpha as f32)
}

fn logo_body() -> gsk::RoundedRect {
    let side = LOGO_SIZE * LOGO_BODY_SHARE;
    gsk::RoundedRect::from_rect(
        graphene::Rect::new(-side / 2.0, -side / 2.0, side, side),
        LOGO_SIZE * LOGO_CORNER_SHARE,
    )
}

fn move_to_logo_body(snapshot: &gtk::Snapshot) {
    let center = LOGO_SIZE * LOGO_CENTER_SHARE;
    snapshot.translate(&graphene::Point::new(LOGO_LEFT + center, LOGO_TOP + center));
    snapshot.rotate(LOGO_TILT);
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct RobloxSplash {
        pub(super) time: Cell<f64>,
        banner: OnceCell<gdk::Texture>,
        logo: OnceCell<gdk::Texture>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for RobloxSplash {
        const NAME: &'static str = "XylarBloxRobloxSplash";
        type Type = super::RobloxSplash;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for RobloxSplash {
        fn constructed(&self) {
            self.parent_constructed();
            let banner = gdk::Texture::from_bytes(&glib::Bytes::from_static(BANNER));
            for (place, texture) in [
                (&self.banner, banner),
                (&self.logo, app_icon_texture(Client::Player)),
            ] {
                match texture {
                    Ok(texture) => place.set(texture).expect("textures are set only here"),
                    Err(error) => eprintln!("Failed to load the launch screen: {error}"),
                }
            }
        }
    }

    impl WidgetImpl for RobloxSplash {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let time = self.time.get();
            self.draw_banner(snapshot, time);
            self.draw_logo(snapshot, time);
            self.draw_name(snapshot, time);
            self.draw_status(snapshot, time);
            snapshot.append_color(
                &gdk::RGBA::WHITE,
                &graphene::Rect::new(
                    0.0,
                    HEIGHT - LINE_HEIGHT,
                    WIDTH * share_of(&LOADING, time) as f32,
                    LINE_HEIGHT,
                ),
            );
        }
    }

    impl RobloxSplash {
        fn draw_banner(&self, snapshot: &gtk::Snapshot, time: f64) {
            let area = graphene::Rect::new(0.0, 0.0, WIDTH, HEIGHT);
            snapshot.append_color(&gdk::RGBA::BLACK, &area);
            if let Some(banner) = self.banner.get() {
                snapshot.push_opacity(share_of(&BANNER_LIGHTS_UP, time));
                snapshot.append_texture(banner, &area);
                snapshot.pop();
            }
            snapshot.append_linear_gradient(
                &graphene::Rect::new(0.0, HEIGHT - SHADE_HEIGHT, WIDTH, SHADE_HEIGHT),
                &graphene::Point::new(0.0, HEIGHT - SHADE_HEIGHT),
                &graphene::Point::new(0.0, HEIGHT),
                &[
                    gsk::ColorStop::new(0.0, gdk::RGBA::BLACK.with_alpha(0.0)),
                    gsk::ColorStop::new(1.0, gdk::RGBA::BLACK.with_alpha(0.9)),
                ],
            );
        }

        fn draw_logo(&self, snapshot: &gtk::Snapshot, time: f64) {
            let drawn = share_of(&OUTLINE_IS_DRAWN, time) as f32;
            let filled = slide(&LOGO_SLIDES_IN, time);
            if drawn > 0.0 && filled < 1.0 {
                snapshot.save();
                move_to_logo_body(snapshot);
                draw_outline(snapshot, drawn);
                snapshot.restore();
            }
            let Some(logo) = self.logo.get().filter(|_| filled > 0.0) else {
                return;
            };
            snapshot.save();
            move_to_logo_body(snapshot);
            snapshot.push_rounded_clip(&logo_body());
            snapshot.rotate(-LOGO_TILT);
            let corner = -LOGO_SIZE * LOGO_CENTER_SHARE;
            snapshot.append_scaled_texture(
                logo,
                gsk::ScalingFilter::Trilinear,
                &graphene::Rect::new(
                    corner + LOGO_SIZE * (1.0 - filled),
                    corner,
                    LOGO_SIZE,
                    LOGO_SIZE,
                ),
            );
            snapshot.pop();
            snapshot.restore();
        }

        fn draw_name(&self, snapshot: &gtk::Snapshot, time: f64) {
            let mut left = NAME_LEFT;
            for (part, range) in NAME_PARTS.iter().zip(&NAME_SLIDES_OUT) {
                let layout = self.text(part, NAME_FONT);
                let (width, height) = layout.pixel_size();
                let (width, height) = (width as f32, height as f32);
                let top = (HEIGHT - height) / 2.0;
                snapshot.push_clip(&graphene::Rect::new(left, top, width, height));
                snapshot.save();
                snapshot.translate(&graphene::Point::new(
                    left - width * (1.0 - slide(range, time)),
                    top,
                ));
                snapshot.append_layout(&layout, &gdk::RGBA::WHITE);
                snapshot.restore();
                snapshot.pop();
                left += width;
            }
        }

        fn draw_status(&self, snapshot: &gtk::Snapshot, time: f64) {
            let is_loading = time < LOADING.end;
            let shown = share_of(
                if is_loading {
                    &LOADING
                } else {
                    &STATUS_APPEARS
                },
                time,
            );
            let widest = self.text(&status_text(DURATION), STATUS_FONT);
            let layout = self.text(&status_text(time), STATUS_FONT);
            let (width, height) = widest.pixel_size();
            snapshot.save();
            snapshot.translate(&graphene::Point::new(
                WIDTH - STATUS_MARGIN - width as f32,
                HEIGHT - STATUS_MARGIN - height as f32,
            ));
            snapshot.append_layout(&layout, &white(shown));
            snapshot.restore();
        }

        fn text(&self, text: &str, font: &str) -> pango::Layout {
            let layout = self.obj().create_pango_layout(Some(text));
            layout.set_font_description(Some(&pango::FontDescription::from_string(font)));
            layout
        }
    }

    fn draw_outline(snapshot: &gtk::Snapshot, drawn: f32) {
        let builder = gsk::PathBuilder::new();
        builder.add_rounded_rect(&logo_body());
        let path = builder.to_path();
        let stroke = gsk::Stroke::new(OUTLINE_WIDTH);
        if drawn < 1.0 {
            let piece = gsk::PathMeasure::new(&path).length() / OUTLINE_PIECES;
            stroke.set_dash(&[piece * drawn, piece * (1.0 - drawn)]);
        }
        snapshot.append_stroke(&path, &stroke, &gdk::RGBA::WHITE);
    }
}

glib::wrapper! {
    pub struct RobloxSplash(ObjectSubclass<imp::RobloxSplash>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skipping_the_animation_only_affects_the_android_player() {
        let state: AppState = glib::Object::new();
        state.set_runtime(crate::state::Runtime::Android);
        assert!(!should_show_splash(&state));
        state.set_client_running(Client::Player, true);
        assert!(should_show_splash(&state));
        state.set_android_skip_splash(true);
        assert!(!should_show_splash(&state));
        state.set_runtime(crate::state::Runtime::Rosemary);
        assert!(should_show_splash(&state));
        state.set_client_running(Client::Player, false);
        state.set_client_running(Client::Studio, true);
        assert!(!should_show_splash(&state));
    }

    #[cfg(target_env = "gnu")]
    #[test]
    fn android_and_yx_players_reclaim_the_splash_memory() {
        use crate::state::Runtime;
        for runtime in [Runtime::Android, Runtime::Yx, Runtime::Rosemary] {
            let state: AppState = glib::Object::new();
            state.set_runtime(runtime);
            assert!(!reclaim_after_splash(&state));
            state.set_client_running(Client::Player, true);
            assert_eq!(reclaim_after_splash(&state), runtime != Runtime::Rosemary);
            state.set_client_running(Client::Player, false);
            state.set_client_running(Client::Studio, true);
            assert!(!reclaim_after_splash(&state));
        }
    }

    #[test]
    fn the_logo_and_its_name_are_complete_before_the_window_fades() {
        for range in [&BANNER_LIGHTS_UP, &OUTLINE_IS_DRAWN, &LOGO_SLIDES_IN]
            .into_iter()
            .chain(&NAME_SLIDES_OUT)
        {
            assert_eq!(share_of(range, 0.0), 0.0);
            assert_eq!(share_of(range, WINDOW_FADES.start), 1.0);
        }
        assert_eq!(WINDOW_FADES.end, DURATION);
    }

    #[test]
    fn the_status_counts_up_and_then_adds_dots() {
        assert!(status_text(LOADING.start).contains(" 0%"));
        assert!(!status_text(LOADING.end).contains('%'));
        assert!(status_text(DURATION).ends_with("..."));
    }
}
