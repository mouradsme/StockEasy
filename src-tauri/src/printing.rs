//! Printing without the browser's print preview: the page is loaded in a hidden window and sent
//! straight to a printer with WebView2's print API. The app shows its own simple preview first
//! unless direct printing is turned on in the settings.
use crate::error::{AppError, Result};
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Printer { pub name: String, pub is_default: bool }

#[cfg(windows)]
fn printers() -> Result<Vec<Printer>> {
    use windows::{core::PWSTR, Win32::Graphics::Printing::{EnumPrintersW, GetDefaultPrinterW, PRINTER_ENUM_CONNECTIONS, PRINTER_ENUM_LOCAL, PRINTER_INFO_4W}};
    let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
    let (mut needed, mut count) = (0u32, 0u32);
    unsafe {
        let _ = EnumPrintersW(flags, None, 4, None, &mut needed, &mut count);
        let mut buffer = vec![0u8; needed as usize];
        if needed > 0 { EnumPrintersW(flags, None, 4, Some(&mut buffer), &mut needed, &mut count).map_err(|_| AppError::conflict("errors.printFailed"))?; } else { count = 0; }
        let mut size = 0u32;
        let _ = GetDefaultPrinterW(None, &mut size);
        let mut name = vec![0u16; size as usize];
        let default = if size > 0 && GetDefaultPrinterW(Some(PWSTR(name.as_mut_ptr())), &mut size).as_bool() { String::from_utf16_lossy(&name[..size.saturating_sub(1) as usize]) } else { String::new() };
        let items = std::slice::from_raw_parts(buffer.as_ptr() as *const PRINTER_INFO_4W, count as usize);
        Ok(items.iter().filter_map(|item| item.pPrinterName.to_string().ok()).map(|name| Printer { is_default: name == default, name }).collect())
    }
}

#[cfg(not(windows))]
fn printers() -> Result<Vec<Printer>> { Ok(Vec::new()) }

#[tauri::command]
pub async fn list_printers() -> Result<Vec<Printer>> {
    tauri::async_runtime::spawn_blocking(printers).await.map_err(|_| AppError::internal())?
}

#[cfg(windows)]
#[tauri::command]
pub async fn print_silent(app: tauri::AppHandle, html: String, printer: Option<String>, copies: Option<i32>) -> Result<()> {
    use std::{sync::mpsc, time::Duration};
    use tauri::{WebviewUrl, WebviewWindowBuilder};
    use webview2_com::{Microsoft::Web::WebView2::Win32::*, NavigationCompletedEventHandler, PrintCompletedHandler};
    use windows::core::{Interface, HSTRING};

    if html.len() > 50_000_000 { return Err(AppError::invalid("errors.invalid")); }
    let copies = copies.unwrap_or(1);
    if !(1..=99).contains(&copies) { return Err(AppError::invalid("errors.invalid")); }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|time| time.as_nanos()).unwrap_or(0);
    let path = std::env::temp_dir().join(format!("stockeasy-print-{stamp}.html"));
    std::fs::write(&path, html.as_bytes()).map_err(|_| AppError::conflict("errors.printFailed"))?;
    let url = tauri::Url::from_file_path(&path).map_err(|_| AppError::conflict("errors.printFailed"))?;
    let blank = "about:blank".parse().map_err(|_| AppError::internal())?;
    let window = WebviewWindowBuilder::new(&app, format!("print-{stamp}"), WebviewUrl::External(blank))
        .visible(false).skip_taskbar(true).focused(false).inner_size(800.0, 1100.0)
        .build().map_err(|_| AppError::conflict("errors.printFailed"))?;
    let (sender, receiver) = mpsc::channel::<std::result::Result<(), &'static str>>();
    let target = url.to_string();
    let started = window.with_webview(move |webview| unsafe {
        let fail = sender.clone();
        let run = move || -> windows::core::Result<()> {
            let core = webview.controller().CoreWebView2()?;
            let mut token = 0i64;
            let done = sender.clone();
            let printer = printer.clone();
            let mut printed = false;
            core.add_NavigationCompleted(&NavigationCompletedEventHandler::create(Box::new(move |view: Option<ICoreWebView2>, args: Option<ICoreWebView2NavigationCompletedEventArgs>| {
                let (Some(view), Some(args)) = (view, args) else { return Ok(()) };
                let mut source = windows::core::PWSTR::null();
                view.Source(&mut source)?;
                let source = webview2_com::take_pwstr(source);
                if printed || !source.starts_with("file:") { return Ok(()); }
                printed = true;
                let mut success = windows::core::BOOL::default();
                args.IsSuccess(&mut success)?;
                if !success.as_bool() { let _ = done.send(Err("errors.printFailed")); return Ok(()); }
                let environment: ICoreWebView2Environment6 = view.cast::<ICoreWebView2_2>()?.Environment()?.cast()?;
                let settings = environment.CreatePrintSettings()?;
                settings.SetShouldPrintBackgrounds(true)?;
                settings.SetShouldPrintHeaderAndFooter(false)?;
                for setter in [ICoreWebView2PrintSettings::SetMarginTop, ICoreWebView2PrintSettings::SetMarginBottom, ICoreWebView2PrintSettings::SetMarginLeft, ICoreWebView2PrintSettings::SetMarginRight] { setter(&settings, 0.0)?; }
                let extra: ICoreWebView2PrintSettings2 = settings.cast()?;
                extra.SetCopies(copies)?;
                if let Some(name) = printer.as_deref().filter(|name| !name.is_empty()) { extra.SetPrinterName(&HSTRING::from(name))?; }
                let finished = done.clone();
                view.cast::<ICoreWebView2_16>()?.Print(&settings, &PrintCompletedHandler::create(Box::new(move |result: windows::core::Result<()>, status: COREWEBVIEW2_PRINT_STATUS| {
                    let _ = finished.send(match (result, status) {
                        (Ok(()), COREWEBVIEW2_PRINT_STATUS_SUCCEEDED) => Ok(()),
                        (_, COREWEBVIEW2_PRINT_STATUS_PRINTER_UNAVAILABLE) => Err("errors.printerUnavailable"),
                        _ => Err("errors.printFailed"),
                    });
                    Ok(())
                })))?;
                Ok(())
            })), &mut token)?;
            core.Navigate(&HSTRING::from(target.as_str()))?;
            Ok(())
        };
        if run().is_err() { let _ = fail.send(Err("errors.printFailed")); }
    });
    let outcome = match started {
        Err(_) => Err("errors.printFailed"),
        Ok(()) => tauri::async_runtime::spawn_blocking(move || receiver.recv_timeout(Duration::from_secs(120)).unwrap_or(Err("errors.printTimeout"))).await.unwrap_or(Err("errors.printFailed")),
    };
    let _ = window.destroy();
    let _ = std::fs::remove_file(&path);
    outcome.map_err(AppError::conflict)
}

#[cfg(not(windows))]
#[tauri::command]
pub async fn print_silent(_html: String, _printer: Option<String>, _copies: Option<i32>) -> Result<()> { Err(AppError::conflict("errors.printFailed")) }
