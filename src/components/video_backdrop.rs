use crate::localization::tr;
use crate::state::AppState;
use crate::theme::video_accent::look_of;
use gtk::prelude::*;
use gtk::{gdk, glib, graphene};
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;

const SAMPLE_WIDTH: usize = 64;
const SAMPLE_HEIGHT: usize = 36;
const DIMMED_FOR_READABLE_TEXT: f64 = 0.65;
const GTK_WITHOUT_VIDEO_SUPPORT: &str = "GtkNoMediaFile";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Playback {
    Unloaded,
    Hidden,
    StillPicture,
    Paused,
    Playing,
}

#[derive(Debug, Clone, Copy)]
struct Surroundings {
    chosen: bool,
    roblox_running: bool,
    mapped: bool,
    window_active: bool,
    animations: bool,
}

impl Surroundings {
    fn playback(self) -> Playback {
        match self {
            Self { chosen: false, .. } => Playback::Unloaded,
            Self { mapped: false, .. } => Playback::Hidden,
            Self {
                window_active: true,
                animations: true,
                ..
            } => Playback::Playing,
            Self {
                roblox_running: true,
                window_active: false,
                ..
            } => Playback::StillPicture,
            _ => Playback::Paused,
        }
    }
}

#[derive(Default)]
struct Projector {
    video: RefCell<Option<(String, gtk::MediaFile)>>,
    window_is_drawn: Cell<bool>,
}

impl Projector {
    fn update(&self, backdrop: &gtk::Picture, state: &AppState) {
        if !self.window_is_drawn.get() {
            return;
        }
        let file = state.theme_video();
        let chosen = !file.is_empty();
        let playback = Surroundings {
            chosen,
            roblox_running: state.running(),
            mapped: backdrop.is_mapped(),
            window_active: window_of(backdrop).is_some_and(|window| window.is_active()),
            animations: gtk::Settings::default()
                .is_none_or(|settings| settings.is_gtk_enable_animations()),
        }
        .playback();
        match playback {
            Playback::Unloaded => {
                self.unload();
                backdrop.set_paintable(None::<&gdk::Paintable>);
                state.set_video_theme_problem("");
                state.set_wallpaper_accent("");
                backdrop.set_opacity(DIMMED_FOR_READABLE_TEXT);
            }
            Playback::Hidden => {
                self.unload();
                backdrop.set_paintable(None::<&gdk::Paintable>);
            }
            Playback::StillPicture => {
                if let Some(video) = self.unload() {
                    backdrop.set_paintable(Some(&video.current_image()));
                }
            }
            Playback::Paused => self.loaded(&file, backdrop, state).pause(),
            Playback::Playing => self.loaded(&file, backdrop, state).play(),
        }
    }

    fn loaded(&self, file: &str, backdrop: &gtk::Picture, state: &AppState) -> gtk::MediaFile {
        if let Some((loaded, video)) = &*self.video.borrow()
            && loaded == file
        {
            return video.clone();
        }
        self.unload();
        let video = gtk::MediaFile::for_filename(file);
        video.set_muted(true);
        state.set_video_theme_problem(if Path::new(file).is_file() {
            ""
        } else {
            tr("This video is no longer there. Pick another one.")
        });
        video.connect_error_notify(glib::clone!(
            #[weak]
            state,
            move |video| {
                if let Some(error) = video.error() {
                    eprintln!("The video theme can't be played: {error}");
                    state.set_video_theme_problem(reason_for_failure(video));
                }
            }
        ));
        video.set_loop(true);
        adapt_to_the_first_picture(&video, backdrop, state);
        backdrop.set_paintable(Some(&video));
        self.video.replace(Some((file.to_owned(), video.clone())));
        video
    }

    fn unload(&self) -> Option<gtk::MediaFile> {
        let (_, video) = self.video.take()?;
        video.pause();
        Some(video)
    }
}

fn adapt_to_the_first_picture(video: &gtk::MediaFile, backdrop: &gtk::Picture, state: &AppState) {
    let handler = Rc::new(Cell::new(None));
    let pending = Rc::new(Cell::new(false));
    let attempts = Rc::new(Cell::new(0u8));
    let id = video.connect_invalidate_contents(glib::clone!(
        #[strong]
        handler,
        #[weak]
        backdrop,
        #[weak]
        state,
        move |video| {
            if pending.replace(true) {
                return;
            }
            let source = video.clone();
            let pending = pending.clone();
            let attempts = attempts.clone();
            let handler = handler.clone();
            glib::idle_add_local_once(move || {
                if backdrop.paintable().as_ref() != Some(source.upcast_ref::<gdk::Paintable>()) {
                    pending.set(false);
                    return;
                }
                attempts.set(attempts.get() + 1);
                if let Some(look) = sample(&source.current_image(), &backdrop)
                    .as_deref()
                    .and_then(look_of)
                {
                    backdrop.set_opacity(look.opacity);
                    state.set_wallpaper_accent(look.accent);
                } else if attempts.get() < 12 {
                    glib::timeout_add_local_once(
                        std::time::Duration::from_millis(180),
                        move || pending.set(false),
                    );
                    return;
                }
                if let Some(id) = handler.take() {
                    source.disconnect(id);
                }
            });
        }
    ));
    handler.set(Some(id));
}

fn sample(picture: &gdk::Paintable, backdrop: &gtk::Picture) -> Option<Vec<u8>> {
    let renderer = backdrop.native()?.renderer()?;
    let (width, height) = (SAMPLE_WIDTH as f32, SAMPLE_HEIGHT as f32);
    let snapshot = gtk::Snapshot::new();
    picture.snapshot(&snapshot, width.into(), height.into());
    let small = renderer.render_texture(
        snapshot.to_node()?,
        Some(&graphene::Rect::new(0.0, 0.0, width, height)),
    );
    let mut downloader = gdk::TextureDownloader::new(&small);
    downloader.set_format(gdk::MemoryFormat::R8g8b8a8);
    let (pixels, _) = downloader.download_bytes();
    Some(pixels.to_vec())
}

pub fn video_backdrop(state: &AppState) -> gtk::Picture {
    let backdrop = gtk::Picture::builder()
        .can_shrink(true)
        .content_fit(gtk::ContentFit::Cover)
        .hexpand(true)
        .vexpand(true)
        .can_target(false)
        .opacity(DIMMED_FOR_READABLE_TEXT)
        .build();
    let projector = Rc::new(Projector::default());
    let update = glib::clone!(
        #[weak]
        backdrop,
        #[weak]
        state,
        #[strong]
        projector,
        move || projector.update(&backdrop, &state)
    );

    backdrop.connect_map({
        let update = update.clone();
        move |backdrop| {
            if projector.window_is_drawn.get() {
                update();
                return;
            }
            once_the_window_is_drawn(backdrop, {
                let (projector, update) = (projector.clone(), update.clone());
                move || {
                    projector.window_is_drawn.set(true);
                    update();
                }
            });
        }
    });
    backdrop.connect_unmap({
        let update = update.clone();
        move |_| update()
    });
    backdrop.connect_root_notify({
        let update = update.clone();
        move |backdrop| {
            if let Some(window) = window_of(backdrop) {
                let update = update.clone();
                window.connect_is_active_notify(move |_| update());
            }
            update();
        }
    });
    if let Some(settings) = gtk::Settings::default() {
        let update = update.clone();
        settings.connect_gtk_enable_animations_notify(move |_| update());
    }
    state.follow_properties(&["theme-video", "running"], move |_| update());
    backdrop
}

fn once_the_window_is_drawn(backdrop: &gtk::Picture, act: impl Fn() + 'static) {
    let is_second_frame = Cell::new(false);
    backdrop.add_tick_callback(move |_, _| {
        if is_second_frame.replace(true) {
            act();
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
}

pub(crate) fn reason_for_failure(video: &gtk::MediaFile) -> &'static str {
    if video.type_().name() == GTK_WITHOUT_VIDEO_SUPPORT {
        tr("Your system's GTK can't play videos. The AppImage of XylarBlox can.")
    } else {
        tr(
            "This video can't be played here. Try an MP4 or WebM, or install GStreamer's video plugins (gst-plugins-good and gst-libav).",
        )
    }
}

fn window_of(backdrop: &gtk::Picture) -> Option<gtk::Window> {
    backdrop.root().and_downcast()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVERYTHING_READY: Surroundings = Surroundings {
        chosen: true,
        roblox_running: false,
        mapped: true,
        window_active: true,
        animations: true,
    };

    #[test]
    fn the_video_costs_nothing_while_nobody_watches_it() {
        assert_eq!(EVERYTHING_READY.playback(), Playback::Playing);
        let without_animations = Surroundings {
            animations: false,
            ..EVERYTHING_READY
        };
        assert_eq!(without_animations.playback(), Playback::Paused);
        let behind_another_window = Surroundings {
            window_active: false,
            ..EVERYTHING_READY
        };
        assert_eq!(behind_another_window.playback(), Playback::Paused);
        let playing_roblox = Surroundings {
            roblox_running: true,
            ..EVERYTHING_READY
        };
        assert_eq!(playing_roblox.playback(), Playback::Playing);
        let playing_without_the_launcher = Surroundings {
            window_active: false,
            ..playing_roblox
        };
        assert_eq!(
            playing_without_the_launcher.playback(),
            Playback::StillPicture
        );
        let another_theme = Surroundings {
            chosen: false,
            ..playing_roblox
        };
        assert_eq!(another_theme.playback(), Playback::Unloaded);
        for roblox_running in [false, true] {
            let hidden = Surroundings {
                mapped: false,
                roblox_running,
                ..EVERYTHING_READY
            };
            assert_eq!(hidden.playback(), Playback::Hidden);
        }
    }
}
