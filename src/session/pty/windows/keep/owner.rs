use std::ffi::c_void;
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{HANDLE, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
    SDDL_REVISION_1, SE_KERNEL_OBJECT,
};
use windows_sys::Win32::Security::{
    EqualSid, GetTokenInformation, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    SECURITY_ATTRIBUTES, TOKEN_INFORMATION_CLASS, TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TOKEN_USER,
    TokenIntegrityLevel, TokenUser,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

use crate::utf16::wide;

pub(super) struct OnlyMe(Local);

struct Local(*mut c_void);

impl Drop for Local {
    fn drop(&mut self) {
        unsafe { LocalFree(self.0) };
    }
}

impl OnlyMe {
    pub(super) fn new() -> io::Result<Self> {
        let token = own_token()?;
        let (user, level) = (user_of(&token)?, level_of(&token)?);
        let rule = wide(rule(&text_of(user.sid())?, &text_of(level.sid())?).as_ref());
        let mut descriptor: PSECURITY_DESCRIPTOR = null_mut();
        done(unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                rule.as_ptr(),
                SDDL_REVISION_1,
                &mut descriptor,
                null_mut(),
            )
        })?;
        Ok(Self(Local(descriptor)))
    }

    pub(super) fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.0.0,
            bInheritHandle: 0,
        }
    }
}

pub(super) fn is_mine(object: &impl AsRawHandle) -> io::Result<bool> {
    let user = user_of(&own_token()?)?;
    let mut owner: PSID = null_mut();
    let mut descriptor: PSECURITY_DESCRIPTOR = null_mut();
    let error = unsafe {
        GetSecurityInfo(
            object.as_raw_handle(),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut descriptor,
        )
    };
    if error != 0 {
        return Err(io::Error::from_raw_os_error(error.cast_signed()));
    }
    let _descriptor = Local(descriptor);
    Ok(!owner.is_null() && unsafe { EqualSid(owner, user.sid()) } != 0)
}

fn rule(user: &str, level: &str) -> String {
    format!("O:{user}D:P(A;;GA;;;{user})S:(ML;;NWNR;;;{level})")
}

struct Told {
    bytes: Vec<u64>,
    sid: fn(*const c_void) -> PSID,
}

impl Told {
    fn sid(&self) -> PSID {
        (self.sid)(self.bytes.as_ptr().cast())
    }
}

fn user_of(token: &OwnedHandle) -> io::Result<Told> {
    ask(token, TokenUser, |told| unsafe {
        (*told.cast::<TOKEN_USER>()).User.Sid
    })
}

fn level_of(token: &OwnedHandle) -> io::Result<Told> {
    ask(token, TokenIntegrityLevel, |told| unsafe {
        (*told.cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid
    })
}

fn ask(
    token: &OwnedHandle,
    what: TOKEN_INFORMATION_CLASS,
    sid: fn(*const c_void) -> PSID,
) -> io::Result<Told> {
    let token = token.as_raw_handle();
    let mut length = 0;
    unsafe { GetTokenInformation(token, what, null_mut(), 0, &mut length) };
    let mut bytes = vec![0u64; (length as usize).div_ceil(8)];
    done(unsafe {
        GetTokenInformation(token, what, bytes.as_mut_ptr().cast(), length, &mut length)
    })?;
    Ok(Told { bytes, sid })
}

fn own_token() -> io::Result<OwnedHandle> {
    let mut token: HANDLE = null_mut();
    done(unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) })?;
    Ok(unsafe { OwnedHandle::from_raw_handle(token) })
}

fn text_of(sid: PSID) -> io::Result<String> {
    let mut text = null_mut();
    done(unsafe { ConvertSidToStringSidW(sid, &mut text) })?;
    let held = Local(text.cast());
    let length = (0..)
        .take_while(|&index| unsafe { *text.add(index) } != 0)
        .count();
    let units = unsafe { std::slice::from_raw_parts(text, length) };
    let told = String::from_utf16_lossy(units);
    drop(held);
    Ok(told)
}

fn done(result: i32) -> io::Result<()> {
    if result == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
