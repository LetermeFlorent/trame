use gtk::gdk;
use gtk::prelude::*;

const WHOLE_TOLERANCE: f32 = 0.001;
const MAX_STEP: i32 = 20;

pub fn whole_step(scale: f32) -> i32 {
    (1..=MAX_STEP)
        .find(|step| {
            let device = *step as f32 * scale;
            (device - device.round()).abs() < WHOLE_TOLERANCE
        })
        .unwrap_or(1)
}

fn snap_by(value: i32, step: i32) -> i32 {
    if value <= 0 || step == 1 {
        return value;
    }
    let nearest = (value as f32 / step as f32).round() as i32 * step;
    nearest.max(step)
}

pub fn snap_to_all(value: i32, scales: &[f32]) -> i32 {
    let step = scales
        .iter()
        .fold(1, |step, scale| lcm(step, whole_step(*scale)))
        .min(MAX_STEP);
    snap_by(value, step)
}

pub fn snap_up_to_all(value: i32, scales: &[f32]) -> i32 {
    let step = scales
        .iter()
        .fold(1, |step, scale| lcm(step, whole_step(*scale)))
        .min(MAX_STEP);
    (value + step - 1) / step * step
}

pub fn device_scale(widget: &impl IsA<gtk::Widget>) -> f32 {
    let whole = widget.scale_factor().max(1) as f32;
    widget
        .native()
        .and_then(|native| native.surface())
        .map_or(whole, |surface| surface.scale() as f32)
        .max(1.0)
}

pub fn display_scales(display: &gdk::Display) -> Vec<f32> {
    let monitors = display.monitors();
    let scales: Vec<f32> = monitors
        .iter::<gdk::Monitor>()
        .flatten()
        .map(|monitor| monitor.scale() as f32)
        .collect();
    if scales.is_empty() {
        return vec![1.0];
    }
    scales
}

pub fn css_px(value: i32, scales: &[f32]) -> String {
    format!("{}px", snap_to_all(value, scales))
}

fn lcm(a: i32, b: i32) -> i32 {
    fn gcd(a: i32, b: i32) -> i32 {
        if b == 0 { a } else { gcd(b, a % b) }
    }
    a / gcd(a, b) * b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_step_is_the_smallest_logical_multiple_giving_whole_device_pixels() {
        assert_eq!(whole_step(1.0), 1);
        assert_eq!(whole_step(2.0), 1);
        assert_eq!(whole_step(1.5), 2);
        assert_eq!(whole_step(1.25), 4);
        assert_eq!(whole_step(1.75), 4);
        assert_eq!(whole_step(1.2), 5);
    }

    #[test]
    fn snap_gives_sizes_whose_device_size_is_whole() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 2.5] {
            for value in 1..400 {
                let device = snap_to_all(value, &[scale]) as f32 * scale;
                assert!((device - device.round()).abs() < 0.01, "{value} at {scale}");
            }
        }
    }

    #[test]
    fn snap_keeps_whole_scales_and_never_reaches_zero() {
        assert_eq!(snap_to_all(741, &[1.0]), 741);
        assert_eq!(snap_to_all(741, &[2.0]), 741);
        assert_eq!(snap_to_all(741, &[1.25]), 740);
        assert_eq!(snap_to_all(1, &[1.25]), 4);
        assert_eq!(snap_to_all(0, &[1.25]), 0);
    }

    #[test]
    fn snap_up_never_goes_below_the_value() {
        assert_eq!(snap_up_to_all(30, &[1.25]), 32);
        assert_eq!(snap_up_to_all(30, &[1.5]), 30);
        assert_eq!(snap_up_to_all(30, &[1.0]), 30);
    }

    #[test]
    fn snap_to_all_fits_every_monitor() {
        assert_eq!(snap_to_all(741, &[1.25, 1.5]), 740);
        assert_eq!(snap_to_all(741, &[1.0, 2.0]), 741);
        assert_eq!(css_px(7, &[1.25]), "8px");
        assert_eq!(css_px(7, &[1.0]), "7px");
    }
}
