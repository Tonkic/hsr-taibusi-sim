#![windows_subsystem = "windows"]

mod server;

use std::{env, ffi::OsStr, fs, os::windows::ffi::OsStrExt, path::PathBuf, ptr};
use tauri::{
    menu::{MenuBuilder, SubmenuBuilder},
    webview::NewWindowResponse,
    Manager, Url, WebviewUrl, WebviewWindowBuilder,
};
use windows_sys::Win32::UI::{
    Shell::ShellExecuteW,
    WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, SW_SHOWNORMAL},
};

const TITLE: &str = "太卜司 · HSR Taibusi Sim";
const DEMO: &str = "http://tauri.localhost/";

fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(Some(0)).collect()
}
fn error(message: &str) {
    // Both strings are NUL-terminated and live until the modal dialog returns.
    unsafe {
        MessageBoxW(
            ptr::null_mut(),
            wide(message).as_ptr(),
            wide(TITLE).as_ptr(),
            MB_ICONERROR,
        )
    };
}
fn open(target: &OsStr) {
    // Only our own numeric loopback address or the configured data directory.
    let result = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            wide("open").as_ptr(),
            wide(target).as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize <= 32 {
        error("未能打开默认浏览器或文件夹。请检查 Windows 的默认应用设置。");
    }
}

fn main() {
    let result = tauri::Builder::default()
        .setup(|app| {
            let resources = app.path().resource_dir()?.join("runtime");
            let default_data = app.path().local_data_dir()?.join("Taibusi").join("data");
            let configured = env::var_os("STAR_DATA_DIR").map(PathBuf::from);
            let data = configured.clone().unwrap_or(default_data);
            if !data.is_absolute() {
                return Err("请将 STAR_DATA_DIR 设为绝对路径。".into());
            }
            if configured.is_none() {
                fs::create_dir_all(&data)?;
            }
            if !data.is_dir() {
                return Err("请检查 STAR_DATA_DIR 是否指向有效目录。".into());
            }
            let first_run = configured.is_none() && fs::read_dir(&data)?.next().is_none();
            let (job, port) = server::start(&resources, &data)?;
            app.manage(job);
            let local = Url::parse(&format!("http://127.0.0.1:{port}/"))?;
            let demo = Url::parse(DEMO)?;
            let initial = if first_run {
                demo.clone()
            } else {
                local.clone()
            };
            let allowed = [demo.clone(), local.clone()];
            let workspace = SubmenuBuilder::new(app, "工作台")
                .text("live", "本机演算")
                .text("demo", "合成演示（仅首步）")
                .separator()
                .text("browser", "在浏览器打开本机演算")
                .text("data", "打开数据目录")
                .separator()
                .text("quit", "退出")
                .build()?;
            let menu = MenuBuilder::new(app).item(&workspace).build()?;
            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(initial))
                .title(TITLE)
                .inner_size(1280., 820.)
                .min_inner_size(760., 560.)
                .center()
                .disable_drag_drop_handler()
                .menu(menu)
                .on_navigation(move |url| allowed.contains(url))
                .on_new_window(|_, _| NewWindowResponse::Deny)
                .on_menu_event(move |window, event| {
                    let Some(view) = window.get_webview_window("main") else {
                        return;
                    };
                    let next = match event.id().as_ref() {
                        "live" => &local,
                        "demo" => &demo,
                        "browser" => return open(OsStr::new(local.as_str())),
                        "data" => return open(data.as_os_str()),
                        "quit" => {
                            let _ = view.close();
                            return;
                        }
                        _ => return,
                    };
                    if view.url().ok().as_ref() != Some(next)
                        && view.navigate(next.clone()).is_err()
                    {
                        error("切换工作台失败，请重新打开太卜司。");
                    }
                })
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!());
    if let Err(e) = result {
        error(&format!(
            "启动失败：{e}\n请检查 WebView2、数据目录和安装文件。"
        ));
        std::process::exit(1);
    }
}
