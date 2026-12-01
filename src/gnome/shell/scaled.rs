use std::cell::{Cell, OnceCell};

use adw::prelude::*;
use gtk::glib;
use gtk::subclass::prelude::*;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Scaled {
        pub scale: Cell<f32>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Scaled {
        const NAME: &'static str = "TrameScaled";
        type Type = super::Scaled;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Scaled {
        fn constructed(&self) {
            self.parent_constructed();
            self.scale.set(1.0);
            self.obj().set_overflow(gtk::Overflow::Hidden);
        }

        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for Scaled {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            self.obj()
                .first_child()
                .map_or(gtk::SizeRequestMode::ConstantSize, |c| c.request_mode())
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let Some(child) = self.obj().first_child() else {
                return (0, 0, -1, -1);
            };
            let scale = self.scale.get();
            let for_size = if for_size < 0 {
                for_size
            } else {
                inner(for_size, scale)
            };
            let (min, nat, _, _) = child.measure(orientation, for_size);
            (outer(min, scale), outer(nat, scale), -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, _baseline: i32) {
            let Some(child) = self.obj().first_child() else {
                return;
            };
            let scale = self.scale.get();
            let transform = gtk::gsk::Transform::new().scale(scale, scale);
            child.allocate(
                inner(width, scale),
                inner(height, scale),
                -1,
                Some(transform),
            );
        }
    }
}

glib::wrapper! {
    pub struct Scaled(ObjectSubclass<imp::Scaled>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Scaled {
    pub fn new(child: &impl IsA<gtk::Widget>) -> Self {
        let scaled: Self = glib::Object::new();
        child.set_parent(&scaled);
        scaled
    }

    pub fn set_scale(&self, scale: f32) {
        let imp = self.imp();
        if (imp.scale.get() - scale).abs() > f32::EPSILON {
            imp.scale.set(scale);
            self.queue_resize();
            restyle_surfaces(scale);
        }
    }
}

const ICON_PIXELS: f32 = 16.0;
const FALLBACK_POINTS: f32 = 11.0;

fn restyle_surfaces(scale: f32) {
    thread_local! {
        static PROVIDER: OnceCell<gtk::CssProvider> = const { OnceCell::new() };
    }
    let Some(display) = gtk::gdk::Display::default() else {
        return;
    };
    let points = gtk::Settings::default()
        .and_then(|settings| settings.gtk_font_name())
        .map(|name| gtk::pango::FontDescription::from_string(&name))
        .filter(|font| font.size() > 0 && !font.is_size_absolute())
        .map_or(FALLBACK_POINTS, |font| {
            font.size() as f32 / gtk::pango::SCALE as f32
        });
    PROVIDER.with(|cell| {
        let provider = cell.get_or_init(|| {
            let provider = gtk::CssProvider::new();
            gtk::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
            provider
        });
        provider.load_from_string(&surface_css(scale, points));
    });
}

pub fn surface_css(scale: f32, points: f32) -> String {
    if (scale - 1.0).abs() < f32::EPSILON {
        return String::new();
    }
    format!(
        "popover, tooltip, dialog {{ font-size: {:.2}pt; -gtk-icon-size: {:.0}px; }}",
        points * scale,
        (ICON_PIXELS * scale).round()
    )
}

pub fn zoom_of(widget: &impl IsA<gtk::Widget>) -> f32 {
    widget
        .ancestor(Scaled::static_type())
        .and_downcast::<Scaled>()
        .map_or(1.0, |scaled| scaled.imp().scale.get())
}

pub fn inner(outer: i32, scale: f32) -> i32 {
    (outer as f32 / scale).ceil() as i32
}

pub fn outer(inner: i32, scale: f32) -> i32 {
    (inner as f32 * scale).ceil() as i32
}

#[cfg(test)]
mod tests {
    use super::{inner, outer, surface_css};

    #[test]
    fn surfaces_outside_the_window_content_follow_the_scale() {
        assert_eq!(surface_css(1.0, 11.0), "");
        let css = surface_css(1.5, 11.0);
        assert!(css.contains("font-size: 16.50pt"), "{css}");
        assert!(css.contains("-gtk-icon-size: 24px"), "{css}");
        assert!(surface_css(0.8, 11.0).contains("font-size: 8.80pt"));
    }

    #[test]
    fn child_space_shrinks_by_the_scale_and_covers_the_whole_box() {
        assert_eq!(inner(1500, 1.5), 1000);
        assert_eq!(outer(1000, 1.5), 1500);
        assert_eq!(inner(801, 0.8), 1002);
        assert!(outer(inner(801, 0.8), 0.8) >= 801);
    }
}
