// Warp's persistence writer inserts tabs in UI order. Read only layout metadata.
use std::{
    ffi::{c_char, c_void, CStr},
    path::Path,
};
use windows::{
    core::{s, w},
    Win32::{
        Foundation::FreeLibrary,
        System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
    },
};

type Db = *mut c_void;
type Statement = *mut c_void;
type Open = unsafe extern "C" fn(*const c_char, *mut Db, i32, *const c_char) -> i32;
type Close = unsafe extern "C" fn(Db) -> i32;
type Prepare =
    unsafe extern "C" fn(Db, *const c_char, i32, *mut Statement, *mut *const c_char) -> i32;
type Step = unsafe extern "C" fn(Statement) -> i32;
type Text = unsafe extern "C" fn(Statement, i32) -> *const c_char;
type Decimal = unsafe extern "C" fn(Statement, i32) -> f64;
type Number = unsafe extern "C" fn(Statement, i32) -> i32;
type Finalize = unsafe extern "C" fn(Statement) -> i32;

#[derive(Debug)]
pub struct Tab {
    pub window: i32,
    pub active: bool,
    pub title: String,
    pub identity: String,
    pub slot: u8,
    pub bounds: [f64; 4],
}

pub fn read(path: &Path) -> Option<Vec<Tab>> {
    let path = std::ffi::CString::new(path.to_str()?).ok()?;
    unsafe {
        let dll = LoadLibraryExW(w!("winsqlite3.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let result = (|| {
            macro_rules! symbol {
                ($name:literal, $kind:ty) => {{
                    let function = GetProcAddress(dll, s!($name))?;
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, $kind>(function)
                }};
            }
            let open = symbol!("sqlite3_open_v2", Open);
            let close = symbol!("sqlite3_close", Close);
            let prepare = symbol!("sqlite3_prepare_v2", Prepare);
            let step = symbol!("sqlite3_step", Step);
            let text = symbol!("sqlite3_column_text", Text);
            let number = symbol!("sqlite3_column_int", Number);
            let decimal = symbol!("sqlite3_column_double", Decimal);
            let finalize = symbol!("sqlite3_finalize", Finalize);
            let mut db = std::ptr::null_mut();
            let opened = open(path.as_ptr(), &mut db, 1, std::ptr::null()); // SQLITE_OPEN_READONLY
            let result = (|| {
                if opened != 0 {
                    return None;
                }
                let sql = c"SELECT t.window_id, COALESCE(t.custom_title, ''), w.active_tab_index,
                    (SELECT MIN(hex(p.uuid)) FROM pane_nodes n JOIN terminal_panes p ON p.id = n.id
                        WHERE n.tab_id = t.id),
                    w.origin_x, w.origin_y, w.window_width, w.window_height
                    FROM tabs t JOIN windows w ON w.id = t.window_id
                    ORDER BY t.window_id, t.id";
                let mut statement = std::ptr::null_mut();
                let status = prepare(db, sql.as_ptr(), -1, &mut statement, std::ptr::null_mut());
                if status != 0 {
                    return None;
                }
                let mut rows = Vec::new();
                let mut previous = None;
                let mut slot = 0_u8;
                let last = loop {
                    let code = step(statement);
                    if code != 100 || rows.len() == 2048 {
                        break code;
                    } // SQLITE_ROW
                    let window = number(statement, 0);
                    if previous != Some(window) {
                        slot = 0;
                        previous = Some(window);
                    }
                    slot = slot.saturating_add(1);
                    let string = |index| {
                        let value = text(statement, index);
                        if value.is_null() {
                            String::new()
                        } else {
                            CStr::from_ptr(value).to_string_lossy().into_owned()
                        }
                    };
                    rows.push(Tab {
                        window,
                        active: number(statement, 2) == i32::from(slot) - 1,
                        title: string(1),
                        identity: string(3),
                        slot,
                        bounds: [
                            decimal(statement, 4),
                            decimal(statement, 5),
                            decimal(statement, 6),
                            decimal(statement, 7),
                        ],
                    });
                };
                finalize(statement);
                if last == 101 {
                    Some(rows)
                } else {
                    None
                } // SQLITE_DONE
            })();
            if !db.is_null() {
                close(db);
            }
            result
        })();
        let _ = FreeLibrary(dll);
        result
    }
}
