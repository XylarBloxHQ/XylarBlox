use crate::state::AppState;
use crate::theme::Theme;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk};
use std::cell::{Cell, RefCell};

const SIZE: usize = 256;
const GRID_OPACITY: f32 = 0.13;

fn background(x: f64, y: f64) -> [u8; 4] {
    let blue = (-((x - 0.15).powi(2) + (y - 0.2).powi(2)) * 5.0).exp();
    let violet = (-((x - 0.9).powi(2) + (y - 0.85).powi(2)) * 6.0).exp();
    [
        (14.0 + 30.0 * violet + 9.0 * blue) as u8,
        (18.0 + 24.0 * blue + 13.0 * violet) as u8,
        (25.0 + 46.0 * blue + 35.0 * violet) as u8,
        255,
    ]
}

pub fn sample_tahoe(x: f64, y: f64, width: f64, height: f64, grid: bool) -> [u8; 4] {
    let u = (x / width).clamp(0.0, 1.0);
    let v = (y / height).clamp(0.0, 1.0);
    let t = (u * 0.55 + v * 0.45).clamp(0.0, 1.0);
    let light = 12.0 * (-8.0 * (u * u + v * v)).exp();
    let gray = 236.0 - 82.0 * t + light;
    let mut color = [gray, gray + 2.0, gray + 6.0];
    if grid && ((x - 22.0).rem_euclid(74.0) < 1.0 || (y - 16.0).rem_euclid(74.0) < 1.0) {
        for (channel, dark) in color.iter_mut().zip([25.0, 27.0, 34.0]) {
            let opacity = f64::from(GRID_OPACITY);
            *channel = *channel * (1.0 - opacity) + dark * opacity;
        }
    }
    [color[0] as u8, color[1] as u8, color[2] as u8, 255]
}

fn material(theme: Theme) -> gdk::MemoryTexture {
    let mut pixels = Vec::with_capacity(SIZE * SIZE * 4);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let u = x as f64 / (SIZE - 1) as f64;
            let v = y as f64 / (SIZE - 1) as f64;
            let edge_x = (u * 2.0 - 1.0).powi(9);
            let edge_y = (v * 2.0 - 1.0).powi(9);
            let pixel = if theme == Theme::MacTahoe {
                sample_tahoe(u, v, 1.0, 1.0, false)
            } else {
                background(u - edge_x * 0.06, v - edge_y * 0.06)
            };
            pixels.extend_from_slice(&pixel);
        }
    }
    gdk::MemoryTexture::new(
        SIZE as i32,
        SIZE as i32,
        gdk::MemoryFormat::R8g8b8a8,
        &glib::Bytes::from_owned(pixels),
        SIZE * 4,
    )
}

mod imp {
    use super::*;
    #[derive(Default)]
    pub struct Glass {
        pub theme: Cell<Theme>,
        pub texture: RefCell<Option<gdk::MemoryTexture>>,
        pub pointer: Cell<Option<(f32, f32)>>,
    }
    #[glib::object_subclass]
    impl ObjectSubclass for Glass {
        const NAME: &'static str = "XylarBloxGlass";
        type Type = super::Glass;
        type ParentType = gtk::Widget;
    }
    impl ObjectImpl for Glass {}
    impl WidgetImpl for Glass {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let object = self.obj();
            let width = object.width() as f32;
            let height = object.height() as f32;
            if width <= 0.0 || height <= 0.0 {
                return;
            }
            let bounds = graphene::Rect::new(0.0, 0.0, width, height);
            snapshot.append_color(&gdk::RGBA::new(0.02, 0.02, 0.025, 1.0), &bounds);
            if self.theme.get() == Theme::Monochrome {
                return;
            }
            if self.texture.borrow().is_none() {
                self.texture.replace(Some(material(self.theme.get())));
            }
            let texture = self.texture.borrow();
            let rounded = gsk::RoundedRect::from_rect(bounds, 18.0);
            snapshot.push_rounded_clip(&rounded);
            snapshot.append_texture(texture.as_ref().unwrap(), &bounds);
            if self.theme.get() == Theme::MacTahoe {
                let grid = gdk::RGBA::new(25.0 / 255.0, 27.0 / 255.0, 34.0 / 255.0, GRID_OPACITY);
                let mut x = 22.0;
                while x < width {
                    snapshot.append_color(&grid, &graphene::Rect::new(x, 0.0, 1.0, height));
                    x += 74.0;
                }
                let mut y = 16.0;
                while y < height {
                    snapshot.append_color(&grid, &graphene::Rect::new(0.0, y, width, 1.0));
                    y += 74.0;
                }
            }
            if let Some((x, y)) = self.pointer.get() {
                snapshot.push_blur(36.0);
                snapshot.append_color(
                    &gdk::RGBA::new(0.8, 0.89, 1.0, 0.09),
                    &graphene::Rect::new(x - 70.0, y - 70.0, 140.0, 140.0),
                );
                snapshot.pop();
            }
            snapshot.append_border(
                &rounded,
                &[1.0; 4],
                &[gdk::RGBA::new(0.92, 0.96, 1.0, 0.14); 4],
            );
            snapshot.pop();
        }
    }
}

glib::wrapper! {
    pub struct Glass(ObjectSubclass<imp::Glass>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

pub fn backdrop(state: &AppState) -> Glass {
    let backdrop: Glass = glib::Object::builder()
        .property("hexpand", true)
        .property("vexpand", true)
        .build();
    state.follow_properties(
        &["theme"],
        glib::clone!(
            #[weak]
            backdrop,
            move |state| {
                if backdrop.imp().theme.replace(state.theme()) != state.theme() {
                    backdrop.imp().texture.take();
                }
                backdrop.queue_draw();
            }
        ),
    );
    backdrop.set_can_target(false);
    backdrop
}

pub fn track_pointer(overlay: &gtk::Overlay) {
    let motion = gtk::EventControllerMotion::new();
    motion.set_propagation_phase(gtk::PropagationPhase::Capture);
    motion.connect_motion(glib::clone!(
        #[weak]
        overlay,
        move |_, x, y| {
            if let Some(glass) = overlay
                .child()
                .and_downcast::<gtk::Stack>()
                .and_then(|stack| stack.visible_child())
                .and_downcast::<Glass>()
                && glass.imp().theme.get() == Theme::MacTahoe
                && gtk::Settings::default().is_some_and(|s| s.is_gtk_enable_animations())
            {
                glass.imp().pointer.set(Some((x as f32, y as f32)));
                glass.queue_draw();
            }
        }
    ));
    motion.connect_leave(glib::clone!(
        #[weak]
        overlay,
        move |_| {
            if let Some(glass) = overlay
                .child()
                .and_downcast::<gtk::Stack>()
                .and_then(|stack| stack.visible_child())
                .and_downcast::<Glass>()
            {
                glass.imp().pointer.set(None);
                glass.queue_draw();
            }
        }
    ));
    overlay.add_controller(motion);
}
