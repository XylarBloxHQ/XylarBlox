use crate::{state::AppState, theme::Theme};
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

fn texture(geometry: [i32; 6], strength: f64) -> gdk::MemoryTexture {
    let [left, top, width, height, scene_width, scene_height] = geometry;
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let (dx, dy) = displacement(
                f64::from(x) + 0.5,
                f64::from(y) + 0.5,
                f64::from(width),
                f64::from(height),
                strength,
            );
            let mut channels = [0.0; 3];
            for (sx, sy) in [(-0.3, -0.3), (0.3, -0.3), (-0.3, 0.3), (0.3, 0.3)] {
                let color = super::glass::sample_tahoe(
                    f64::from(left + x) + dx + sx,
                    f64::from(top + y) + dy + sy,
                    f64::from(scene_width),
                    f64::from(scene_height),
                    true,
                );
                for channel in 0..3 {
                    channels[channel] += f64::from(color[channel]) / 4.0;
                }
            }
            pixels.extend_from_slice(&[
                channels[0] as u8,
                channels[1] as u8,
                channels[2] as u8,
                255,
            ]);
        }
    }
    gdk::MemoryTexture::new(
        width,
        height,
        gdk::MemoryFormat::R8g8b8a8,
        &glib::Bytes::from_owned(pixels),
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
}
