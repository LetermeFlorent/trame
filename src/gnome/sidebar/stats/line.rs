use gtk::prelude::*;
use trame::host::system::{Reading, Stat, Strain};

use super::gauge::Gauge;

const LINE_CLASS: &str = "trame-stat";
const HIGH_CLASS: &str = "trame-high";
const FULL_CLASS: &str = "trame-full";
const NAME_GAP: i32 = 8;

pub struct Line {
    pub widget: gtk::Box,
    pub stat: Stat,
    value: gtk::Label,
    gauge: Gauge,
}

impl Line {
    pub fn new(stat: Stat, name: &str) -> Self {
        let label = gtk::Label::builder().label(name).xalign(0.0).build();
        label.add_css_class("dim-label");
        let value = gtk::Label::builder()
            .xalign(1.0)
            .hexpand(true)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .build();
        value.add_css_class("numeric");
        let words = gtk::Box::new(gtk::Orientation::Horizontal, NAME_GAP);
        words.append(&label);
        words.append(&value);
        let gauge = Gauge::new();
        let widget = gtk::Box::new(gtk::Orientation::Vertical, 0);
        widget.add_css_class(LINE_CLASS);
        widget.append(&words);
        widget.append(&gauge);
        Self {
            widget,
            stat,
            value,
            gauge,
        }
    }

    pub fn show(&self, reading: Option<&Reading>) {
        self.widget.set_visible(reading.is_some());
        let Some(reading) = reading else {
            return;
        };
        if self.value.text() != reading.text {
            self.value.set_text(&reading.text);
        }
        self.gauge.fill(&reading.levels);
        for (class, strain) in [(HIGH_CLASS, Strain::High), (FULL_CLASS, Strain::Full)] {
            match reading.strain == strain {
                true => self.widget.add_css_class(class),
                false => self.widget.remove_css_class(class),
            }
        }
    }
}
