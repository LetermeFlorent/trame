use std::cell::RefCell;

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{glib, graphene};

const GAUGE_CLASS: &str = "trame-gauge";
const THIN: i32 = 3;
const TALL: i32 = 12;
const GAP: f32 = 2.0;
const TRACK: f32 = 0.18;
const STEPS: f32 = 200.0;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Gauge {
        pub levels: RefCell<Vec<f32>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Gauge {
        const NAME: &'static str = "TrameGauge";
        type Type = super::Gauge;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Gauge {}

    impl WidgetImpl for Gauge {
        fn measure(&self, orientation: gtk::Orientation, _: i32) -> (i32, i32, i32, i32) {
            let height = if self.levels.borrow().len() > 1 {
                TALL
            } else {
                THIN
            };
            match orientation {
                gtk::Orientation::Vertical => (height, height, -1, -1),
                _ => (0, 0, -1, -1),
            }
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let widget = self.obj();
            let (width, height) = (widget.width() as f32, widget.height() as f32);
            let color = widget.color();
            let faint = color.with_alpha(color.alpha() * TRACK);
            for (track, fill) in bars(&self.levels.borrow(), width, height) {
                snapshot.append_color(&faint, &track);
                snapshot.append_color(&color, &fill);
            }
        }
    }
}

glib::wrapper! {
    pub struct Gauge(ObjectSubclass<imp::Gauge>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Gauge {
    pub fn new() -> Self {
        let gauge: Self = glib::Object::new();
        gauge.add_css_class(GAUGE_CLASS);
        gauge.set_visible(false);
        gauge
    }

    pub fn fill(&self, levels: &[f32]) {
        let rounded = |level: &f32| (level.clamp(0.0, 1.0) * STEPS).round() / STEPS;
        let levels: Vec<f32> = levels.iter().map(rounded).collect();
        let before = self.imp().levels.replace(levels.clone());
        if before == levels {
            return;
        }
        self.set_visible(!levels.is_empty());
        match (before.len() > 1) == (levels.len() > 1) {
            true => self.queue_draw(),
            false => self.queue_resize(),
        }
    }
}

pub fn bars(levels: &[f32], width: f32, height: f32) -> Vec<(graphene::Rect, graphene::Rect)> {
    let rect = graphene::Rect::new;
    if let [level] = levels {
        let track = rect(0.0, 0.0, width, height);
        return vec![(track, rect(0.0, 0.0, width * level, height))];
    }
    let step = (width + GAP) / levels.len().max(1) as f32;
    let thick = (step - GAP).max(1.0);
    let bar = |(index, level): (usize, &f32)| {
        let (x, tall) = (index as f32 * step, height * level);
        let track = rect(x, 0.0, thick, height);
        (track, rect(x, height - tall, thick, tall))
    };
    levels.iter().enumerate().map(bar).collect()
}
