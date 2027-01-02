use super::glass::{TahoeAxis, tahoe_color};
#[cfg(not(target_os = "linux"))]
use crate::state::AppState;
#[cfg(not(target_os = "linux"))]
use crate::theme::Theme;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{gdk, glib, graphene, gsk};
use std::cell::{Cell, RefCell};

pub struct CachedSurface {
    geometry: [i32; 6],
    texture: gdk::MemoryTexture,
}

fn displacement(x: f64, y: f64, width: f64, height: f64, strength: f64) -> (f64, f64) {
    let radius = width.min(height) / 2.0;
    let px = x - width / 2.0;
    let py = y - height / 2.0;
    let qx = px.abs() - (width / 2.0 - radius);
    let qy = py.abs() - (height / 2.0 - radius);
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    let length = ox.hypot(oy);
    let depth = -(length + qx.max(qy).min(0.0) - radius);
    let (nx, ny) = if length > 0.0 {
        (ox / length * px.signum(), oy / length * py.signum())
    } else if qx > qy {
        (px.signum(), 0.0)
    } else {
        (0.0, py.signum())
    };
    let t = (depth / (height / 2.0).min(strength * 1.7)).clamp(0.0, 1.0);
    let magnitude = 1.0 - (1.0 - (1.0 - t).powi(2)).sqrt();
    (
        -nx * magnitude * strength * 1.1,
        -ny * magnitude * strength * 1.1,
    )
}

const SAMPLE_OFFSETS: [f64; 2] = [-0.3, 0.3];

fn pixels(geometry: [i32; 6], strength: f64) -> Vec<u8> {
    let [left, top, width, height, scene_width, scene_height] = geometry;
    let [lens_width, lens_height] = [width, height].map(f64::from);
    let across = |x: i32, shift: f64| {
        SAMPLE_OFFSETS.map(|offset| {
            TahoeAxis::horizontal(f64::from(left + x) + shift + offset, f64::from(scene_width))
        })
    };
    let down = |y: i32, shift: f64| {
        SAMPLE_OFFSETS.map(|offset| {
            TahoeAxis::vertical(f64::from(top + y) + shift + offset, f64::from(scene_height))
        })
    };

    let straight_half = lens_width / 2.0 - lens_width.min(lens_height) / 2.0;
    let straight_columns: Vec<Option<[TahoeAxis; 2]>> = (0..width)
        .map(|x| {
            let from_center = f64::from(x) + 0.5 - lens_width / 2.0;
            (from_center.abs() <= straight_half).then(|| across(x, 0.0))
        })
        .collect();

    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        let center_y = f64::from(y) + 0.5;
        let (_, straight_shift) = displacement(
            lens_width / 2.0,
            center_y,
            lens_width,
            lens_height,
            strength,
        );
        let straight_down = down(y, straight_shift);
        for (x, straight_column) in (0..width).zip(&straight_columns) {
            let (across, down) = match straight_column {
                Some(straight_across) => (*straight_across, straight_down),
                None => {
                    let center_x = f64::from(x) + 0.5;
                    let (dx, dy) =
                        displacement(center_x, center_y, lens_width, lens_height, strength);
                    (across(x, dx), down(y, dy))
                }
            };
            pixels.extend_from_slice(&averaged_color(across, down));
        }
    }
    pixels
}

fn averaged_color(across: [TahoeAxis; 2], down: [TahoeAxis; 2]) -> [u8; 4] {
    let mut sums = [0; 4];
    for vertical in down {
        for horizontal in across {
            let color = tahoe_color(horizontal, vertical, true);
            for (sum, channel) in sums.iter_mut().zip(color) {
                *sum += u16::from(channel);
            }
        }
    }
    sums.map(|sum| (sum / 4) as u8)
}

fn texture(geometry: [i32; 6], strength: f64) -> gdk::MemoryTexture {
    let [_, _, width, height, _, _] = geometry;
    gdk::MemoryTexture::new(
        width,
        height,
        gdk::MemoryFormat::R8g8b8a8,
        &glib::Bytes::from_owned(pixels(geometry, strength)),
        width as usize * 4,
    )
}

mod imp {
    use super::*;
    #[derive(Default)]
    pub struct GlassLens {
        pub child: RefCell<Option<gtk::Widget>>,
        pub active: Cell<bool>,
        pub strength: Cell<f64>,
        pub cache: RefCell<Option<CachedSurface>>,
    }
    #[glib::object_subclass]
    impl ObjectSubclass for GlassLens {
        const NAME: &'static str = "XylarBloxGlassLens";
        type Type = super::GlassLens;
        type ParentType = gtk::Widget;
    }
    impl ObjectImpl for GlassLens {
        fn dispose(&self) {
            if let Some(child) = self.child.take() {
                child.unparent();
            }
        }
    }
    impl WidgetImpl for GlassLens {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let widget = self.obj();
            if self.active.get() {
                let mut ancestor = widget.parent();
                while let Some(scene) = ancestor {
                    if scene.has_css_class("mac-tahoe") {
                        if let Some(bounds) = widget.compute_bounds(&scene) {
                            let geometry = [
                                bounds.x().round() as i32,
                                bounds.y().round() as i32,
                                widget.width(),
                                widget.height(),
                                scene.width(),
                                scene.height(),
                            ];
                            if geometry[2] > 0
                                && geometry[3] > 0
                                && geometry[4] > 0
                                && geometry[5] > 0
                            {
                                if self
                                    .cache
                                    .borrow()
                                    .as_ref()
                                    .is_none_or(|cache| cache.geometry != geometry)
                                {
                                    self.cache.replace(Some(CachedSurface {
                                        geometry,
                                        texture: texture(geometry, self.strength.get()),
                                    }));
                                }
                                let local = graphene::Rect::new(
                                    0.0,
                                    0.0,
                                    geometry[2] as f32,
                                    geometry[3] as f32,
                                );
                                snapshot.push_rounded_clip(&gsk::RoundedRect::from_rect(
                                    local,
                                    geometry[2].min(geometry[3]) as f32 / 2.0,
                                ));
                                snapshot.append_texture(
                                    &self.cache.borrow().as_ref().unwrap().texture,
                                    &local,
                                );
                                snapshot.pop();
                            }
                        }
                        break;
                    }
                    ancestor = scene.parent();
                }
            }
            if let Some(child) = self.child.borrow().as_ref() {
                widget.snapshot_child(child, snapshot);
            }
        }
    }
}
glib::wrapper! {
    pub struct GlassLens(ObjectSubclass<imp::GlassLens>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

#[cfg(not(target_os = "linux"))]
pub fn wrap(child: &impl IsA<gtk::Widget>, state: &AppState, strength: f64) -> GlassLens {
    let lens: GlassLens = glib::Object::new();
    lens.set_layout_manager(Some(gtk::BinLayout::new()));
    lens.imp().strength.set(strength);
    child.set_parent(&lens);
    lens.imp().child.replace(Some(child.clone().upcast()));
    state.follow_properties(
        &["theme"],
        glib::clone!(
            #[weak]
            lens,
            move |state| {
                lens.imp().active.set(state.theme() == Theme::MacTahoe);
                lens.imp().cache.take();
                lens.queue_draw();
            }
        ),
    );
    lens
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lens_keeps_the_center_stable_and_refracts_edges_inward() {
        let center = displacement(225.0, 24.0, 450.0, 48.0, 16.0);
        assert!(center.0.abs() < 0.2 && center.1.abs() < 0.2);
        let left = displacement(0.5, 24.0, 450.0, 48.0, 16.0);
        let right = displacement(449.5, 24.0, 450.0, 48.0, 16.0);
        assert!(left.0 > 0.0 && right.0 < 0.0);
        assert!((left.0 + right.0).abs() < 0.0001);
    }

    fn directly_sampled(x: f64, y: f64, width: f64, height: f64) -> [f64; 3] {
        let u = (x / width).clamp(0.0, 1.0);
        let v = (y / height).clamp(0.0, 1.0);
        let light = 12.0 * (-8.0 * (u * u + v * v)).exp();
        let gray = 236.0 - 82.0 * (u * 0.55 + v * 0.45) + light;
        let on_grid = (x - 22.0).rem_euclid(74.0) < 1.0 || (y - 16.0).rem_euclid(74.0) < 1.0;
        let opacity = if on_grid { f64::from(0.13f32) } else { 0.0 };
        [(gray, 25.0), (gray + 2.0, 27.0), (gray + 6.0, 34.0)]
            .map(|(light, dark)| (light * (1.0 - opacity) + dark * opacity).floor())
    }

    #[test]
    fn reused_axis_samples_match_sampling_every_pixel() {
        for geometry in [
            [170, 4, 450, 48, 800, 600],
            [31, 90, 201, 35, 1280, 717],
            [5, 5, 30, 64, 400, 300],
        ] {
            let [left, top, width, height, scene_width, scene_height] = geometry;
            let pixels = pixels(geometry, 16.0);
            assert_eq!(pixels.len(), (width * height * 4) as usize);
            for (index, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
                let (x, y) = (index as i32 % width, index as i32 / width);
                let (dx, dy) = displacement(
                    f64::from(x) + 0.5,
                    f64::from(y) + 0.5,
                    f64::from(width),
                    f64::from(height),
                    16.0,
                );
                let mut expected = [0.0; 3];
                for (sx, sy) in [(-0.3, -0.3), (0.3, -0.3), (-0.3, 0.3), (0.3, 0.3)] {
                    let color = directly_sampled(
                        f64::from(left + x) + dx + sx,
                        f64::from(top + y) + dy + sy,
                        f64::from(scene_width),
                        f64::from(scene_height),
                    );
                    for (sum, channel) in expected.iter_mut().zip(color) {
                        *sum += channel / 4.0;
                    }
                }
                for (actual, expected) in pixel.iter().zip(expected) {
                    assert!((f64::from(*actual) - expected).abs() <= 1.0, "{x},{y}");
                }
                assert_eq!(pixel[3], 255);
            }
        }
    }
}
