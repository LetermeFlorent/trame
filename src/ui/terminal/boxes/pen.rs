use crate::geometry::{Point, Rect};
use crate::render::Scene;
use crate::theme::Rgba;

pub trait Pen {
    fn fill(&mut self, rect: Rect, color: Rgba);
    fn border(&mut self, rect: Rect, color: Rgba, radius: f32, width: f32);
    fn line(&mut self, from: Point, to: Point, width: f32, color: Rgba);
    fn push_clip(&mut self, rect: Rect);
    fn pop_clip(&mut self);
}

impl Pen for Scene {
    fn fill(&mut self, rect: Rect, color: Rgba) {
        Scene::fill(self, rect, color, 0.0);
    }

    fn border(&mut self, rect: Rect, color: Rgba, radius: f32, width: f32) {
        Scene::border(self, rect, color, radius, width);
    }

    fn line(&mut self, from: Point, to: Point, width: f32, color: Rgba) {
        Scene::line(self, from, to, width, color);
    }

    fn push_clip(&mut self, rect: Rect) {
        Scene::push_clip(self, rect);
    }

    fn pop_clip(&mut self) {
        Scene::pop_clip(self);
    }
}
