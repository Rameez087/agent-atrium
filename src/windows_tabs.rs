use std::ffi::c_void;
use windows::Win32::{
    Foundation::HWND,
    System::{
        Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
            COINIT_MULTITHREADED,
        },
        Ole::{SafeArrayDestroy, SafeArrayGetElement, SafeArrayGetLBound, SafeArrayGetUBound},
        Variant::VARIANT,
    },
    UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationSelectionItemPattern,
        TreeScope_Descendants, UIA_ControlTypePropertyId, UIA_SelectionItemPatternId,
        UIA_TabItemControlTypeId,
    },
};

use crate::tab_title::{matches, unique};

struct ComScope;
impl Drop for ComScope {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

fn with_tabs<R>(
    window: *mut c_void,
    action: impl FnOnce(Vec<(String, IUIAutomationElement)>) -> R,
) -> Option<R> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()?;
        let _com = ComScope;
        let automation: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let root = automation.ElementFromHandle(HWND(window)).ok()?;
        let condition = automation
            .CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_TabItemControlTypeId.0),
            )
            .ok()?;
        let elements = root.FindAll(TreeScope_Descendants, &condition).ok()?;
        let tabs = (0..elements.Length().ok()?.min(256))
            .filter_map(|index| {
                let element = elements.GetElement(index).ok()?;
                let label = element.CurrentName().ok()?.to_string();
                Some((label, element))
            })
            .collect();
        Some(action(tabs))
    }
}

fn runtime_id(element: &IUIAutomationElement) -> Option<Vec<i32>> {
    unsafe {
        let array = element.GetRuntimeId().ok()?;
        if array.is_null() {
            return None;
        }
        let result = (|| {
            let start = SafeArrayGetLBound(array, 1).ok()?;
            let end = SafeArrayGetUBound(array, 1).ok()?;
            if !(0..32).contains(&end.checked_sub(start)?) {
                return None;
            }
            (start..=end)
                .map(|index| {
                    let mut part = 0_i32;
                    SafeArrayGetElement(array, &index, (&mut part as *mut i32).cast()).ok()?;
                    Some(part)
                })
                .collect()
        })();
        let _ = SafeArrayDestroy(array);
        result
    }
}

#[derive(Clone, Copy)]
pub enum Match<'a> {
    Title(&'a str),
    Runtime(&'a [i32]),
}

impl Match<'_> {
    fn item(self, name: &str, element: &IUIAutomationElement) -> bool {
        match self {
            Self::Title(label) => matches(name, label),
            Self::Runtime(id) => runtime_id(element).as_deref() == Some(id),
        }
    }
}

pub fn count(window: *mut c_void, matched: Match<'_>) -> usize {
    with_tabs(window, |tabs| {
        tabs.iter()
            .filter(|(name, element)| matched.item(name, element))
            .take(2)
            .count()
    })
    .unwrap_or_default()
}

pub fn active_id(window: *mut c_void) -> Option<Vec<i32>> {
    with_tabs(window, |tabs| {
        let selected = unique(tabs.into_iter().filter_map(|(_, element)| {
            let pattern: IUIAutomationSelectionItemPattern = unsafe {
                element
                    .GetCurrentPatternAs(UIA_SelectionItemPatternId)
                    .ok()?
            };
            unsafe { pattern.CurrentIsSelected().ok()?.as_bool() }.then_some(element)
        }))?;
        runtime_id(&selected)
    })
    .flatten()
}

pub fn select(window: *mut c_void, matched: Match<'_>) -> bool {
    with_tabs(window, |tabs| {
        let Some((_, element)) = unique(
            tabs.into_iter()
                .filter(|(name, element)| matched.item(name, element)),
        ) else {
            return false;
        };
        unsafe {
            let Ok(pattern) = element.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(
                UIA_SelectionItemPatternId,
            ) else {
                return false;
            };
            pattern.Select().is_ok()
        }
    })
    .unwrap_or(false)
}

pub fn inventory(window: *mut c_void) -> Option<Vec<(String, Vec<i32>)>> {
    with_tabs(window, |tabs| {
        tabs.into_iter()
            .map(|(title, element)| Some((title, runtime_id(&element)?)))
            .collect()
    })?
}
