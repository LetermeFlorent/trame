use std::cell::RefCell;
use std::ptr::null;

use trame::desk::Alert;
use trame::utf16::wide;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_USER, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NIN_BALLOONUSERCLICK, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetWindowLongPtrW, HICON,
    HWND_MESSAGE, ICON_BIG, IDI_APPLICATION, LoadIconW, RegisterClassW, SendMessageW,
    SetWindowLongPtrW, WM_APP, WM_GETICON, WM_LBUTTONUP, WNDCLASSW,
};
use winit::event_loop::EventLoopProxy;
use winit::window::Window;

use crate::app::window::hwnd;
use crate::app::{AppEvent, UserEvent};

const TOUCHED: u32 = WM_APP + 1;
const CLASS: &str = "TrameNotice";

struct Asking {
    proxy: EventLoopProxy<AppEvent>,
    tabs: RefCell<Vec<String>>,
}

pub struct Tray {
    window: HWND,
    icon: HICON,
    asking: Box<Asking>,
}

impl Tray {
    pub fn open(proxy: &EventLoopProxy<AppEvent>, window: &Window) -> Option<Self> {
        let icon = icon_of(hwnd(window)?);
        let asking = Box::new(Asking {
            proxy: proxy.clone(),
            tabs: RefCell::default(),
        });
        let window = listener(&asking)?;
        Some(Self {
            window,
            icon,
            asking,
        })
    }

    pub fn show(&self, alert: Alert) {
        let mut tabs = self.asking.tabs.borrow_mut();
        let known = tabs.iter().position(|tab| *tab == alert.tab);
        let index = known.unwrap_or(tabs.len());
        if known.is_none() {
            tabs.push(alert.tab);
        }
        drop(tabs);
        let mut data = self.data(index);
        data.uFlags = NIF_ICON | NIF_TIP | NIF_INFO | NIF_MESSAGE;
        data.uCallbackMessage = TOUCHED;
        data.hIcon = self.icon;
        data.dwInfoFlags = NIIF_USER;
        copy(&mut data.szTip, &alert.title);
        copy(&mut data.szInfoTitle, &alert.title);
        copy(&mut data.szInfo, &alert.body);
        let message = match known {
            Some(_) => NIM_MODIFY,
            None => NIM_ADD,
        };
        unsafe { Shell_NotifyIconW(message, &data) };
    }

    fn data(&self, index: usize) -> NOTIFYICONDATAW {
        let mut data: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        data.hWnd = self.window;
        data.uID = index as u32;
        data
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        for index in 0..self.asking.tabs.borrow().len() {
            unsafe { Shell_NotifyIconW(NIM_DELETE, &self.data(index)) };
        }
        unsafe {
            SetWindowLongPtrW(self.window, GWLP_USERDATA, 0);
            DestroyWindow(self.window);
        }
    }
}

fn listener(asking: &Asking) -> Option<HWND> {
    let class = wide(CLASS.as_ref());
    let mut described: WNDCLASSW = unsafe { std::mem::zeroed() };
    described.lpfnWndProc = Some(touched);
    described.lpszClassName = class.as_ptr();
    let window = unsafe {
        RegisterClassW(&described);
        CreateWindowExW(
            0,
            class.as_ptr(),
            null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            null(),
        )
    };
    if window.is_null() {
        return None;
    }
    let asking: *const Asking = asking;
    unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, asking as isize) };
    Some(window)
}

unsafe extern "system" fn touched(
    window: HWND,
    message: u32,
    index: WPARAM,
    what: LPARAM,
) -> LRESULT {
    if message != TOUCHED {
        return unsafe { DefWindowProcW(window, message, index, what) };
    }
    let asking = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const Asking;
    let clicked = matches!(what as u32, NIN_BALLOONUSERCLICK | WM_LBUTTONUP);
    if let Some(asking) = unsafe { asking.as_ref() }.filter(|_| clicked)
        && let Some(tab) = asking.tabs.borrow().get(index).cloned()
    {
        let _ = asking.proxy.send_event(UserEvent::ShowTab(tab));
    }
    0
}

fn icon_of(window: HWND) -> HICON {
    let own = unsafe { SendMessageW(window, WM_GETICON, ICON_BIG as usize, 0) };
    match own {
        0 => unsafe { LoadIconW(std::ptr::null_mut(), IDI_APPLICATION) },
        handle => handle as _,
    }
}

fn copy<const N: usize>(target: &mut [u16; N], text: &str) {
    let units = text.encode_utf16().take(N - 1);
    for (slot, unit) in target.iter_mut().zip(units) {
        *slot = unit;
    }
}
