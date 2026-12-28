//! Windows only: the entry in the right-click menu, and the small window with the answer.
//! The entry is for the present user, so it needs no administrator. It is one key: HKEY_CURRENT_USER\Software\Classes\*\shell\KnownFile

#![allow(non_snake_case, clippy::upper_case_acronyms)]

use std::ffi::{OsStr, OsString, c_void};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::Path;
use std::ptr::null_mut;

type HKEY = *mut c_void;
type HANDLE = *mut c_void;
const HKEY_CURRENT_USER: HKEY = 0x8000_0001_u32 as i32 as isize as HKEY;
const REG_SZ: u32 = 1;
const KEY_READ: u32 = 0x20019;
const NOT_THERE: u32 = 2;

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegSetKeyValueW(key: HKEY, sub: *const u16, name: *const u16, kind: u32, data: *const c_void, bytes: u32) -> u32;
    fn RegDeleteTreeW(key: HKEY, sub: *const u16) -> u32;
    fn RegDeleteKeyW(key: HKEY, sub: *const u16) -> u32;
    fn RegOpenKeyExW(key: HKEY, sub: *const u16, options: u32, rights: u32, out: *mut HKEY) -> u32;
    fn RegCloseKey(key: HKEY) -> u32;
    fn RegQueryInfoKeyW(
        key: HKEY,
        class: *mut u16,
        class_len: *mut u32,
        reserved: *mut u32,
        keys: *mut u32,
        longest_key: *mut u32,
        longest_class: *mut u32,
        values: *mut u32,
        longest_name: *mut u32,
        longest_value: *mut u32,
        security: *mut u32,
        time: *mut c_void,
    ) -> u32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(owner: HANDLE, text: *const u16, title: *const u16, kind: u32) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn FreeConsole() -> i32;
    fn GetStdHandle(which: u32) -> HANDLE;
    fn GetConsoleMode(handle: HANDLE, mode: *mut u32) -> i32;
    fn SetConsoleMode(handle: HANDLE, mode: u32) -> i32;
    fn GetUserDefaultUILanguage() -> u16;
    fn GetConsoleProcessList(list: *mut u32, len: u32) -> u32;
}

fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().filter(|&c| c != 0).chain([0]).collect()
}

const CLASSES: &str = r"Software\Classes\*";
const SHELL: &str = r"Software\Classes\*\shell";
const ENTRY: &str = r"Software\Classes\*\shell\KnownFile";
const COMMAND: &str = r"Software\Classes\*\shell\KnownFile\command";

fn set(key: &str, name: &str, value: &OsStr) -> Result<(), u32> {
    let (key, name, value) = (wide(key), wide(name), wide(value));
    match unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, value.as_ptr().cast(), value.len() as u32 * 2) } {
        0 => Ok(()),
        e => Err(e),
    }
}

/// `label` is what the menu shows, `exe` the full path of this program.
pub fn add(label: &str, exe: &Path, arabic: bool) -> Result<(), u32> {
    let mut command = OsString::from_wide(&[u16::from(b'"')]);
    command.push(exe);
    command.push(if arabic { "\" --lang ar" } else { "\" --lang en" });
    command.push(" --window -- \"%1\"");
    let done = set(ENTRY, "", label.as_ref())
        .and_then(|()| set(ENTRY, "MultiSelectModel", "Single".as_ref())) // ten chosen files would open ten windows
        .and_then(|()| set(COMMAND, "", &command));
    if done.is_err() {
        let _ = remove(); // never half an entry
    }
    done
}

/// Takes the entry away again. `Ok(false)`: there was none.
pub fn remove() -> Result<bool, u32> {
    let there = match unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(ENTRY).as_ptr()) } {
        0 => true,
        NOT_THERE => false,
        e => return Err(e),
    };
    if there {
        // On a new Windows these two did not exist before. Only if nothing at all is left in them, they go too.
        for key in [SHELL, CLASSES] {
            if empty(key) {
                unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, wide(key).as_ptr()) };
            }
        }
    }
    Ok(there)
}

fn empty(key: &str) -> bool {
    let (mut open, mut keys, mut values) = (null_mut(), 1, 1);
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, wide(key).as_ptr(), 0, KEY_READ, &mut open) != 0 {
            return false;
        }
        let n = null_mut();
        let told = RegQueryInfoKeyW(open, null_mut(), n, n, &mut keys, n, n, &mut values, n, n, n, null_mut());
        RegCloseKey(open);
        told == 0 && keys == 0 && values == 0
    }
}

/// The answer after a right click: a plain window of Windows. It writes Arabic correctly, which the black console window does not.
/// `sign`: 0 none, 1 look closer, 2 do not open.
pub fn window(title: &str, text: &str, arabic: bool, sign: u8) {
    const FRONT: u32 = 0x1_0000;
    const FROM_THE_RIGHT: u32 = 0x8_0000 | 0x10_0000;
    let kind = FRONT | if arabic { FROM_THE_RIGHT } else { 0 } | [0, 0x30, 0x10][sign.min(2) as usize];
    unsafe {
        FreeConsole();
        MessageBoxW(null_mut(), wide(text).as_ptr(), wide(title).as_ptr(), kind);
    }
}

/// Switches colours on in the old console window. `false`: it knows none.
pub fn colours() -> bool {
    let (mut mode, out) = (0, unsafe { GetStdHandle(-11_i32 as u32) });
    unsafe { GetConsoleMode(out, &mut mode) != 0 && (mode & 4 != 0 || SetConsoleMode(out, mode | 4) != 0) }
}

pub fn windows_is_arabic() -> bool {
    unsafe { GetUserDefaultUILanguage() & 0x3ff == 1 }
}

/// Was the console window opened only for this program? So it is after a double click or a right click, but not in a terminal.
pub fn own_console() -> bool {
    let mut list = [0; 2];
    unsafe { GetConsoleProcessList(list.as_mut_ptr(), 2) == 1 }
}
