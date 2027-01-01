//! Reads and operates controls through UI Automation, the interface screen readers use.
//! It works on covered windows and never needs the mouse.

use crate::win::{family, Rect, Win};
use windows::core::{Interface, BSTR};
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::{VARIANT, VT_BSTR};
use windows::Win32::UI::Accessibility::*;

pub struct Node {
    pub el: IUIAutomationElement,
    pub kind: &'static str,
    pub name: String,
    pub value: String,
    /// In desktop coordinates.
    pub rect: Rect,
    pub state: Vec<&'static str>,
    pub acts: bool,
    pub editable: bool,
    pub has_value: bool,
    pub scrolls: bool,
    pub handle: isize,
    /// A control from the Windows 95 family. These get window messages, because UI Automation drives some of them with the real mouse.
    pub classic: bool,
}

pub struct Uia {
    auto: IUIAutomation,
    cache: IUIAutomationCacheRequest,
    shown: IUIAutomationCondition,
    every: IUIAutomationCondition,
}

/// UI Automation objects may be used from any thread of the multithreaded apartment.
struct Across<T>(T);
unsafe impl<T> Send for Across<T> {}

const PROPS: &[UIA_PROPERTY_ID] = &[
    UIA_NamePropertyId,
    UIA_ControlTypePropertyId,
    UIA_BoundingRectanglePropertyId,
    UIA_IsEnabledPropertyId,
    UIA_HasKeyboardFocusPropertyId,
    UIA_IsPasswordPropertyId,
    UIA_NativeWindowHandlePropertyId,
    UIA_FrameworkIdPropertyId,
    UIA_ValueValuePropertyId,
    UIA_ValueIsReadOnlyPropertyId,
    UIA_ToggleToggleStatePropertyId,
    UIA_SelectionItemIsSelectedPropertyId,
    UIA_ExpandCollapseExpandCollapseStatePropertyId,
    UIA_IsInvokePatternAvailablePropertyId,
    UIA_IsValuePatternAvailablePropertyId,
    UIA_IsTogglePatternAvailablePropertyId,
    UIA_IsSelectionItemPatternAvailablePropertyId,
    UIA_IsExpandCollapsePatternAvailablePropertyId,
    UIA_IsScrollPatternAvailablePropertyId,
];

#[allow(non_upper_case_globals)]
fn kind(id: i32) -> &'static str {
    match UIA_CONTROLTYPE_ID(id) {
        UIA_ButtonControlTypeId => "button",
        UIA_CheckBoxControlTypeId => "checkbox",
        UIA_ComboBoxControlTypeId => "dropdown",
        UIA_EditControlTypeId => "field",
        UIA_HyperlinkControlTypeId => "link",
        UIA_ImageControlTypeId => "image",
        UIA_ListItemControlTypeId => "item",
        UIA_MenuItemControlTypeId => "menu item",
        UIA_ProgressBarControlTypeId => "progress",
        UIA_RadioButtonControlTypeId => "radio",
        UIA_SliderControlTypeId => "slider",
        UIA_SpinnerControlTypeId => "spinner",
        UIA_StatusBarControlTypeId => "status bar",
        UIA_TabItemControlTypeId => "tab",
        UIA_TextControlTypeId => "text",
        UIA_TreeItemControlTypeId => "tree item",
        UIA_DataItemControlTypeId => "row",
        UIA_DocumentControlTypeId => "document",
        UIA_SplitButtonControlTypeId => "split button",
        UIA_HeaderItemControlTypeId => "column header",
        UIA_WindowControlTypeId => "window",
        UIA_ListControlTypeId => "list",
        UIA_TreeControlTypeId => "tree",
        UIA_DataGridControlTypeId | UIA_TableControlTypeId => "table",
        UIA_GroupControlTypeId => "group",
        UIA_CustomControlTypeId => "custom",
        UIA_PaneControlTypeId => "pane",
        _ => "",
    }
}

impl Uia {
    pub fn new() -> windows::core::Result<Self> {
        unsafe {
            let auto: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            // An app that hangs must not hang the agent with it.
            if let Ok(a) = auto.cast::<IUIAutomation2>() {
                let _ = a.SetAutoSetFocus(false);
                let _ = a.SetConnectionTimeout(2500);
                let _ = a.SetTransactionTimeout(4000);
            }
            let cache = auto.CreateCacheRequest()?;
            for p in PROPS {
                cache.AddProperty(*p)?;
            }
            let shown = auto.CreateAndCondition(&auto.ControlViewCondition()?, &auto.CreatePropertyCondition(UIA_IsOffscreenPropertyId, &VARIANT::from(false))?)?;
            let every = auto.ControlViewCondition()?;
            Ok(Self { auto, cache, shown, every })
        }
    }

    /// Everything visible in the window and its open menus and dialogs, in reading order.
    pub fn nodes(&self, main: Win) -> Vec<Node> {
        let mut out = vec![];
        for w in family(main) {
            unsafe {
                let Ok(root) = self.auto.ElementFromHandle(w.h()) else { continue };
                let list = |which: &IUIAutomationCondition| -> Vec<Node> {
                    let Ok(all) = root.FindAllBuildCache(TreeScope_Subtree, which, &self.cache) else { return vec![] };
                    (0..all.Length().unwrap_or(0).min(4000)).filter_map(|i| all.GetElement(i).ok()).filter_map(read).collect()
                };
                let mut seen = list(&self.shown);
                // Firefox and its relatives call everything off screen once another window covers them, and only the frame's
                // own buttons are left. Then whatever lies within the window counts.
                if seen.iter().filter(|n| n.acts || n.editable).count() < 9 {
                    let area = crate::win::frame(w);
                    let all: Vec<Node> = list(&self.every).into_iter().filter(|n| { let c = n.rect.center(); area.has(c.0, c.1) }).collect();
                    if all.len() > seen.len() + 8 {
                        seen = all;
                    }
                }
                out.extend(seen);
            }
        }
        out
    }

    /// Does what a click would do, without one. Returns false when the control offers nothing suitable.
    pub fn press(&self, n: &Node) -> bool {
        if n.classic {
            // A covered button ignores mouse messages but always obeys its own click message.
            if n.handle != 0 && matches!(n.kind, "button" | "checkbox" | "radio") && crate::win::class(Win(n.handle)).to_lowercase().contains("button") {
                return crate::input::press_button(Win(n.handle));
            }
            if matches!(n.kind, "dropdown" | "item" | "button") {
                return false;
            }
        }
        let shield = crate::shield::Shield::up();
        let el = Across(n.el.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        // Some apps only return from the call once the dialog it opened is closed, so it gets its own thread.
        std::thread::spawn(move || unsafe {
            let el = el;
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let e = &el.0;
            let tried = (|| {
                if let Ok(p) = e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
                    return p.Invoke().is_ok();
                }
                if let Ok(p) = e.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) {
                    return p.Toggle().is_ok();
                }
                if let Ok(p) = e.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId) {
                    let state = p.CurrentExpandCollapseState().unwrap_or(ExpandCollapseState_LeafNode);
                    if state != ExpandCollapseState_LeafNode {
                        return if state == ExpandCollapseState_Expanded { p.Collapse() } else { p.Expand() }.is_ok();
                    }
                }
                if let Ok(p) = e.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId) {
                    return p.Select().is_ok();
                }
                false
            })();
            let _ = tx.send(tried);
        });
        // No answer in time means the call is still running, which means it was accepted.
        let accepted = rx.recv_timeout(std::time::Duration::from_millis(1500)).unwrap_or(true);
        accepted && !shield.hit()
    }

    pub fn set_value(&self, n: &Node, text: &str) -> bool {
        if n.classic && n.kind == "dropdown" && n.handle != 0 {
            return crate::input::choose(Win(n.handle), text);
        }
        unsafe {
            if let Ok(p) = n.el.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) {
                if !p.CurrentIsReadOnly().map(|b| b.as_bool()).unwrap_or(true) && p.SetValue(&BSTR::from(text)).is_ok() {
                    return true;
                }
            }
            if let (Ok(p), Ok(v)) = (n.el.GetCurrentPatternAs::<IUIAutomationRangeValuePattern>(UIA_RangeValuePatternId), text.trim().parse::<f64>()) {
                return p.SetValue(v).is_ok();
            }
            false
        }
    }

    pub fn scroll(&self, n: &Node, dx: i32, dy: i32) -> bool {
        if n.classic {
            return false;
        }
        let amount = |d: i32| match d {
            0 => ScrollAmount_NoAmount,
            d if d <= -5 => ScrollAmount_LargeDecrement,
            d if d < 0 => ScrollAmount_SmallDecrement,
            d if d < 5 => ScrollAmount_SmallIncrement,
            _ => ScrollAmount_LargeIncrement,
        };
        unsafe {
            let Ok(p) = n.el.GetCurrentPatternAs::<IUIAutomationScrollPattern>(UIA_ScrollPatternId) else { return false };
            let times = if dx.abs().max(dy.abs()) < 5 { dx.abs().max(dy.abs()) } else { (dx.abs().max(dy.abs()) + 4) / 8 + 1 };
            (0..times).all(|_| p.Scroll(amount(dx), amount(dy)).is_ok())
        }
    }

    pub fn reveal(&self, n: &Node) {
        unsafe {
            if let Ok(p) = n.el.GetCurrentPatternAs::<IUIAutomationScrollItemPattern>(UIA_ScrollItemPatternId) {
                let _ = p.ScrollIntoView();
            }
        }
    }
}

fn read(el: IUIAutomationElement) -> Option<Node> {
    unsafe {
        let get = |p| el.GetCachedPropertyValue(p).unwrap_or_default();
        let yes = |p| bool::try_from(&get(p)).unwrap_or(false);
        let num = |p| i32::try_from(&get(p)).ok();
        let string = |p| {
            let v = get(p);
            let inner = &v.Anonymous.Anonymous;
            if inner.vt == VT_BSTR { inner.Anonymous.bstrVal.to_string() } else { String::new() }
        };

        let kind = kind(el.CachedControlType().map(|c| c.0).unwrap_or(0));
        let rect: Rect = el.CachedBoundingRectangle().ok()?.into();
        if kind.is_empty() || rect.w < 3 || rect.h < 3 {
            return None;
        }
        let name = el.CachedName().map(|b| b.to_string()).unwrap_or_default();
        let (invoke, value, toggle, select, expand) = (
            yes(UIA_IsInvokePatternAvailablePropertyId),
            yes(UIA_IsValuePatternAvailablePropertyId),
            yes(UIA_IsTogglePatternAvailablePropertyId),
            yes(UIA_IsSelectionItemPatternAvailablePropertyId),
            yes(UIA_IsExpandCollapsePatternAvailablePropertyId),
        );
        let secret = yes(UIA_IsPasswordPropertyId);
        let editable = matches!(kind, "field" | "document" | "spinner") && !(value && yes(UIA_ValueIsReadOnlyPropertyId));
        let mut state = vec![];
        if !yes(UIA_IsEnabledPropertyId) {
            state.push("disabled");
        }
        if yes(UIA_HasKeyboardFocusPropertyId) {
            state.push("focused");
        }
        if toggle && num(UIA_ToggleToggleStatePropertyId) == Some(1) {
            state.push("on");
        }
        if select && yes(UIA_SelectionItemIsSelectedPropertyId) {
            state.push("selected");
        }
        if expand {
            match num(UIA_ExpandCollapseExpandCollapseStatePropertyId) {
                Some(0) => state.push("collapsed"),
                Some(1) => state.push("expanded"),
                _ => {}
            }
        }
        if secret {
            state.push("password");
        }
        Some(Node {
            kind,
            name,
            value: if value && !secret { string(UIA_ValueValuePropertyId) } else { String::new() },
            rect,
            state,
            acts: invoke || toggle || select || expand,
            editable,
            has_value: value,
            classic: matches!(string(UIA_FrameworkIdPropertyId).as_str(), "Win32" | "WinForm"),
            scrolls: yes(UIA_IsScrollPatternAvailablePropertyId),
            handle: el.CachedNativeWindowHandle().map(|h| h.0 as isize).unwrap_or(0),
            el,
        })
    }
}

/// What the controls say, without where the focus is: it moves with every click.
pub fn sense(nodes: &[Node]) -> Vec<(String, String, String)> {
    nodes.iter().map(|n| (n.name.clone(), n.value.clone(), n.state.iter().filter(|s| **s != "focused").copied().collect::<Vec<_>>().join(","))).collect()
}

/// Numbers the useful controls and writes them as text. Returns the text and which node each number means.
pub fn describe(nodes: &[Node], place: impl Fn(i32, i32) -> (i32, i32)) -> (String, Vec<usize>) {
    let (mut out, mut numbered, mut last, mut skipped) = (String::new(), vec![], String::new(), 0);
    for (i, n) in nodes.iter().enumerate() {
        let name = n.name.split_whitespace().collect::<Vec<_>>().join(" ");
        let useful = n.acts || n.editable || n.scrolls || matches!(n.kind, "button" | "dropdown" | "slider" | "link" | "tab" | "menu item");
        let container = matches!(n.kind, "pane" | "group" | "custom" | "window" | "list" | "tree" | "table" | "document");
        if (!useful && (name.is_empty() || container || name == last)) || (name.is_empty() && container && !n.editable) {
            continue;
        }
        if out.len() > 14_000 {
            skipped += 1;
            continue;
        }
        last = name.clone();
        let (x, y) = { let c = n.rect.center(); place(c.0, c.1) };
        let short: String = name.chars().take(110).collect();
        if useful {
            numbered.push(i);
            out.push_str(&format!("[{}] {}", numbered.len(), n.kind));
        } else {
            out.push_str(n.kind);
        }
        if !short.is_empty() {
            out.push_str(&format!(" \"{short}\""));
        }
        let value: String = n.value.chars().take(160).collect();
        if !value.trim().is_empty() && value != name {
            out.push_str(&format!(" = \"{}\"", value.replace(['\r', '\n'], " ")));
        }
        if !n.state.is_empty() {
            out.push_str(&format!(" ({})", n.state.join(", ")));
        }
        out.push_str(&format!(" @{x},{y}\n"));
    }
    if skipped > 0 {
        out.push_str(&format!("({skipped} more not listed)\n"));
    }
    (out, numbered)
}
