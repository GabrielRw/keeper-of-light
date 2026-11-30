//! Spike-only helper (feature `snapshot`): walks a few routes in light and dark mode and
//! writes WKWebView snapshots as PNG into `$S3_SNAPSHOT_DIR`. Used because the agent shell
//! has no Screen Recording permission for `screencapture`.
use std::{path::PathBuf, sync::mpsc, thread, time::Duration};

use block2::RcBlock;
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage};
use objc2_foundation::{NSDictionary, NSError, NSString};
use objc2_web_kit::WKWebView;
use tauri::{Manager, WebviewWindow};

const SHOTS: &[(&str, &str, &str)] = &[
    ("light", "/welcome", "01-welcome-light.png"),
    ("light", "/today", "02-today-light.png"),
    ("dark", "/today", "03-today-dark.png"),
    ("dark", "/library", "04-library-dark.png"),
    ("light", "/settings", "05-settings-app-info-light.png"),
    ("dark", "/kit", "06-kit-ai-chat1-dark.png"),
    ("light", "/kit", "07-kit-ai-chat1-light.png"),
    ("dark", "/welcome", "08-welcome-dark.png"),
];

pub fn start(app: &tauri::AppHandle) {
    let Ok(dir) = std::env::var("S3_SNAPSHOT_DIR") else { return };
    let dir = PathBuf::from(dir);
    let win = app.get_webview_window("main").expect("main window");
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(2));
        for (theme, route, file) in SHOTS {
            let js = format!(
                "localStorage.setItem('personal-ai.onboarded','1');\
                 localStorage.setItem('personal-ai.theme','{theme}');\
                 location.hash='#{route}'; location.reload();"
            );
            win.eval(&js).unwrap();
            thread::sleep(Duration::from_millis(2500));
            snap(&win, dir.join(file));
        }
        eprintln!("[snapshot] done");
    });
}

fn snap(win: &WebviewWindow, path: PathBuf) {
    let (tx, rx) = mpsc::channel::<bool>();
    win.with_webview(move |wv| {
        let wk: &WKWebView = unsafe { &*(wv.inner() as *const WKWebView) };
        let path = path.clone();
        let block = RcBlock::new(move |img: *mut NSImage, _err: *mut NSError| {
            let ok = unsafe { img.as_ref() }
                .and_then(|img| img.TIFFRepresentation())
                .and_then(|tiff| NSBitmapImageRep::imageRepWithData(&tiff))
                .and_then(|rep| unsafe {
                    rep.representationUsingType_properties(
                        NSBitmapImageFileType::PNG,
                        &NSDictionary::new(),
                    )
                })
                .map(|png| png.writeToFile_atomically(&NSString::from_str(&path.to_string_lossy()), true))
                .unwrap_or(false);
            eprintln!("[snapshot] {} -> {ok}", path.display());
            let _ = tx.send(ok);
        });
        unsafe { wk.takeSnapshotWithConfiguration_completionHandler(None, &block) };
    })
    .unwrap();
    let _ = rx.recv_timeout(Duration::from_secs(10));
}
