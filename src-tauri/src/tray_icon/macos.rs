//! The menu bar item is one template image: logo plus the two speed rows.
//!
//! It must stay an image. Any subview inside the status button makes AppKit
//! redraw the item in an endless loop (it snapshots the button for each
//! display's menu bar, and the snapshot invalidates the subview again), which
//! cost about 20-40% of a CPU core even when the numbers didn't change.
//!
//! A template image also gives the right colour in light, dark and highlighted
//! menu bars, and the drawing handler keeps text sharp at any display scale.

use super::TrafficLabels;
use block2::RcBlock;
use objc2::{
    rc::Retained,
    runtime::{AnyObject, Bool},
    AnyThread, MainThreadMarker,
};
use objc2_app_kit::{
    NSAccessibility, NSColor, NSFont, NSFontAttributeName, NSFontWeightRegular,
    NSForegroundColorAttributeName, NSImage, NSMutableParagraphStyle,
    NSParagraphStyleAttributeName, NSStatusItem, NSStringDrawing, NSTextAlignment,
};
use objc2_foundation::{
    NSAttributedStringKey, NSData, NSDictionary, NSPoint, NSRect, NSSize, NSString,
};
use std::cell::RefCell;
use tauri::AppHandle;

const WIDTH: f64 = 66.0;
const HEIGHT: f64 = 22.0;

struct TrayImage {
    item: Retained<NSStatusItem>,
    logo: Retained<NSImage>,
    download: String,
    upload: String,
}

thread_local! {
    static TRAY: RefCell<Option<TrayImage>> = const { RefCell::new(None) };
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

type TextAttributes = Retained<NSDictionary<NSAttributedStringKey, AnyObject>>;

fn text_attributes(font: &NSFont, alignment: NSTextAlignment) -> TextAttributes {
    let paragraph = NSMutableParagraphStyle::new();
    paragraph.setAlignment(alignment);
    // Only the alpha of a template image is used, so any opaque colour works.
    let color = NSColor::blackColor();
    // SAFETY: immutable AppKit attribute-name constants from the linked framework.
    let keys = unsafe {
        [
            NSFontAttributeName,
            NSForegroundColorAttributeName,
            NSParagraphStyleAttributeName,
        ]
    };
    let values: [&AnyObject; 3] = [font, &color, &paragraph];
    NSDictionary::from_slices(&keys, &values)
}

fn draw(logo: &Retained<NSImage>, download: &str, upload: &str) -> Retained<NSImage> {
    // SAFETY: immutable AppKit font-weight constant from the linked framework.
    let regular = unsafe { NSFontWeightRegular };
    let speed = text_attributes(
        &NSFont::monospacedDigitSystemFontOfSize_weight(8.5, regular),
        NSTextAlignment::Right,
    );
    let arrow = text_attributes(
        &NSFont::systemFontOfSize_weight(9.0, regular),
        NSTextAlignment::Left,
    );
    let rows = [("↓", download, 10.0), ("↑", upload, 1.0)]
        .map(|(sign, value, y)| (NSString::from_str(sign), NSString::from_str(value), y));
    let logo = logo.clone();
    let handler = RcBlock::new(move |_: NSRect| -> Bool {
        logo.drawInRect(rect(0.0, 2.0, 18.0, 18.0));
        for (sign, value, y) in &rows {
            // SAFETY: AppKit calls the handler with a current graphics context,
            // and every attribute value has the type its key requires.
            unsafe {
                sign.drawInRect_withAttributes(rect(22.0, *y, 12.0, 11.0), Some(&arrow));
                value.drawInRect_withAttributes(rect(30.0, *y, 36.0, 11.0), Some(&speed));
            }
        }
        Bool::YES
    });
    let image =
        NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(WIDTH, HEIGHT), false, &handler);
    image.setTemplate(true);
    image
}

pub(super) fn install(app: &AppHandle) -> tauri::Result<()> {
    let tray = app
        .tray_by_id(crate::tray::TRAY_ID)
        .ok_or_else(|| tauri::Error::AssetNotFound("tray icon".into()))?;
    tray.with_inner_tray_icon(|inner| -> tauri::Result<()> {
        let mtm = MainThreadMarker::new()
            .ok_or_else(|| tauri::Error::AssetNotFound("AppKit main thread".into()))?;
        let item = inner
            .ns_status_item()
            .ok_or_else(|| tauri::Error::AssetNotFound("native status item".into()))?;
        let button = item
            .button(mtm)
            .ok_or_else(|| tauri::Error::AssetNotFound("native status button".into()))?;
        button.setAccessibilityLabel(Some(&NSString::from_str("Zeytun")));
        let data = NSData::with_bytes(include_bytes!("../../icons/tray.png"));
        let logo = NSImage::initWithData(NSImage::alloc(), &data)
            .ok_or_else(|| tauri::Error::AssetNotFound("tray.png".into()))?;
        TRAY.with(|slot| {
            *slot.borrow_mut() = Some(TrayImage {
                item,
                logo,
                download: String::new(),
                upload: String::new(),
            });
        });
        update(&TrafficLabels::from_rates(0, 0));
        Ok(())
    })?
}

pub(super) fn update(labels: &TrafficLabels) {
    let Some(mtm) = MainThreadMarker::new() else {
        debug_assert!(false, "the tray is only updated on the main thread");
        return;
    };
    TRAY.with(|slot| {
        let mut slot = slot.borrow_mut();
        let Some(tray) = slot.as_mut() else { return };
        if tray.download == labels.download && tray.upload == labels.upload {
            return;
        }
        if let Some(button) = tray.item.button(mtm) {
            button.setImage(Some(&draw(&tray.logo, &labels.download, &labels.upload)));
        }
        tray.download.clone_from(&labels.download);
        tray.upload.clone_from(&labels.upload);
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn status_button_has_no_subviews() {
        // See the module comment: a subview here is a permanent CPU loop.
        let code = include_str!("macos.rs");
        let code = code.split("#[cfg(test)]").next().unwrap();
        assert!(!code.contains("addSubview"));
    }
}
