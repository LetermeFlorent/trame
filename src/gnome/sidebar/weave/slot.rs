use std::cell::Cell;

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{glib, graphene};

use super::woven;

const ICON: &str = "icon";
const WEAVE: &str = "weave";

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Cloth {
        pub side: Cell<i32>,
        pub step: Cell<u32>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Cloth {
        const NAME: &'static str = "TrameCloth";
        type Type = super::Cloth;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Cloth {}

    impl WidgetImpl for Cloth {
        fn measure(&self, _: gtk::Orientation, _: i32) -> (i32, i32, i32, i32) {
            (self.side.get(), self.side.get(), -1, -1)
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let widget = self.obj();
            let side = self.side.get();
            let pixels = side * widget.scale_factor();
            if let Some(texture) = woven(pixels, &widget.color(), self.step.get()) {
                let side = side as f32;
                snapshot.append_texture(&texture, &graphene::Rect::new(0.0, 0.0, side, side));
            }
        }
    }
}

glib::wrapper! {
    pub struct Cloth(ObjectSubclass<imp::Cloth>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

pub struct Slot {
    stack: gtk::Stack,
    cloth: Cloth,
}

impl Slot {
    pub fn new(icon: &impl IsA<gtk::Widget>, side: i32) -> Self {
        let cloth: Cloth = glib::Object::new();
        cloth.imp().side.set(side);
        cloth.set_halign(gtk::Align::Center);
        cloth.set_valign(gtk::Align::Center);
        let stack = gtk::Stack::new();
        let always = adw::Bin::builder().child(icon).build();
        stack.add_named(&always, Some(ICON));
        stack.add_named(&cloth, Some(WEAVE));
        Self { stack, cloth }
    }

    pub fn widget(&self) -> &gtk::Stack {
        &self.stack
    }

    pub fn set_working(&self, working: bool) {
        let name = if working { WEAVE } else { ICON };
        if self.stack.visible_child_name().as_deref() != Some(name) {
            self.stack.set_visible_child_name(name);
        }
    }

    pub fn is_working(&self) -> bool {
        self.stack.visible_child_name().as_deref() == Some(WEAVE)
    }

    pub fn weave(&self, step: u32) {
        if self.cloth.is_mapped() && self.cloth.imp().step.replace(step) != step {
            self.cloth.queue_draw();
        }
    }
}
