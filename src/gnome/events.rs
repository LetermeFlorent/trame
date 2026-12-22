use async_channel::Sender;
use gtk::glib;

pub fn unbounded_listen<T: 'static>(mut handle: impl FnMut(T) -> bool + 'static) -> Sender<T> {
    let (sender, receiver) = async_channel::unbounded();
    glib::spawn_future_local(async move {
        while let Ok(item) = receiver.recv().await {
            if !handle(item) {
                break;
            }
        }
    });
    sender
}
