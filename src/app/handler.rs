use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::window::WindowId;

use super::running::Running;
use super::{App, AppEvent, UserEvent};

impl ApplicationHandler<AppEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.windows.is_empty() {
            self.open_saved(event_loop);
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: AppEvent) {
        match event {
            UserEvent::Update(status) => self.updated(event_loop, status),
            UserEvent::Open(folder) => self.open_another(event_loop, folder),
            UserEvent::Session(id, event) => {
                self.on(event_loop, id, |running| {
                    running.session_event(event_loop.exiting(), event)
                });
            }
            UserEvent::Folder(id, target, folder) => {
                self.on(event_loop, id, |running| {
                    running.folder_picked(target, folder)
                });
            }
            UserEvent::Icon(id, tab, image) => {
                self.on(event_loop, id, |running| running.icon_picked(tab, image));
            }
            UserEvent::Picture(id) => {
                self.on(event_loop, id, Running::picture_ready);
            }
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let DeviceEvent::Button { button, state } = event {
            self.wheel.button(button, state);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if matches!(event, WindowEvent::MouseWheel { .. }) && self.wheel.echo() {
            return;
        }
        self.on(event_loop, id, |running| {
            running.window_event(event_loop, event)
        });
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let wake = self
            .windows
            .iter_mut()
            .filter_map(Running::about_to_wait)
            .min();
        self.settle(event_loop);
        event_loop.set_control_flow(wake.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.windows.iter_mut().for_each(Running::save_on_exit);
        self.windows.clear();
    }
}

#[derive(Default)]
pub(super) struct WheelEcho {
    released: bool,
}

impl WheelEcho {
    fn button(&mut self, button: u32, state: ElementState) {
        if cfg!(all(unix, not(target_os = "macos"))) && (4..=7).contains(&button) {
            self.released = state == ElementState::Released;
        }
    }

    fn echo(&mut self) -> bool {
        std::mem::take(&mut self.released)
    }
}

#[cfg(test)]
mod tests {
    use winit::event::ElementState::{self, Pressed, Released};

    use super::WheelEcho;

    fn kept(wheel: &mut WheelEcho, raw: Option<(u32, ElementState)>) -> usize {
        if let Some((button, state)) = raw {
            wheel.button(button, state);
        }
        usize::from(!wheel.echo())
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn x11_wheel_button_release_does_not_scroll_twice() {
        let mut wheel = WheelEcho::default();
        let notches = (0..3)
            .map(|_| kept(&mut wheel, Some((4, Pressed))) + kept(&mut wheel, Some((4, Released))))
            .sum::<usize>();
        assert_eq!(notches, 3);
    }

    #[test]
    fn wheel_without_raw_buttons_always_scrolls() {
        let mut wheel = WheelEcho::default();
        wheel.button(1, Released);
        assert_eq!((0..3).map(|_| kept(&mut wheel, None)).sum::<usize>(), 3);
    }
}
