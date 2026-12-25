// Orbital para Windows: ventana propia de Orbital con icono en la bandeja, arranque con Windows,
// atajo Ctrl+Espacio, avisos de Windows, número de pendientes sobre el icono y actualización automática.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::time::Duration;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::ShortcutState;
use tauri_plugin_notification::NotificationExt;

const VERSION_URL: &str = "https://api.github.com/repos/wwwpazosvichenzon-prog/orbital-escritorio/releases/latest";
const INSTALADOR_URL: &str = "https://github.com/wwwpazosvichenzon-prog/orbital-escritorio/releases/latest/download/Orbital-Setup.exe";

fn mostrar(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Trae Orbital al frente; con `encima` queda por encima de todas las ventanas (llamada entrante).
#[tauri::command]
fn traer_al_frente(app: AppHandle, encima: bool) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_always_on_top(encima);
        let _ = w.set_focus();
    }
}

/// Hace parpadear el icono de la barra de tareas.
#[tauri::command]
fn llamar_atencion(app: AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.request_user_attention(Some(tauri::UserAttentionType::Informational));
    }
}

/// Aviso de Windows.
#[tauri::command]
fn notificar(app: AppHandle, titulo: String, texto: String) {
    let _ = app.notification().builder().title(titulo).body(texto).show();
}

/// Número de alertas y mensajes sobre el icono de la barra de tareas.
#[tauri::command]
fn set_badge(app: AppHandle, n: u32) {
    let bytes: Option<&[u8]> = match n {
        0 => None,
        1 => Some(include_bytes!("badge1.png")),
        2 => Some(include_bytes!("badge2.png")),
        3 => Some(include_bytes!("badge3.png")),
        4 => Some(include_bytes!("badge4.png")),
        5 => Some(include_bytes!("badge5.png")),
        6 => Some(include_bytes!("badge6.png")),
        7 => Some(include_bytes!("badge7.png")),
        8 => Some(include_bytes!("badge8.png")),
        9 => Some(include_bytes!("badge9.png")),
        _ => Some(include_bytes!("badge10.png")),
    };
    if let Some(w) = app.get_webview_window("main") {
        let img = bytes.and_then(|b| Image::from_bytes(b).ok());
        let _ = w.set_overlay_icon(img);
    }
    if let Some(t) = app.tray_by_id("orbital") {
        let txt = if n == 0 { "Orbital".to_string() } else { format!("Orbital · {} pendiente(s)", n) };
        let _ = t.set_tooltip(Some(txt));
    }
}

/// Abre el tablero en una ventana aparte, en la segunda pantalla si hay una, a pantalla completa.
#[tauri::command]
fn abrir_tv(app: AppHandle, url: String) {
    if let Some(w) = app.get_webview_window("tv") {
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let u = match url.parse() { Ok(u) => u, Err(_) => return };
    let mut b = WebviewWindowBuilder::new(&app, "tv", WebviewUrl::External(u))
        .title("Orbital · Tablero")
        .inner_size(1280.0, 800.0);
    if let (Ok(mons), Ok(Some(pri))) = (app.available_monitors(), app.primary_monitor()) {
        if let Some(m) = mons.iter().find(|m| m.position() != pri.position()) {
            let p = m.position();
            let s = m.scale_factor();
            b = b.position(p.x as f64 / s + 40.0, p.y as f64 / s + 40.0);
        }
    }
    if let Ok(w) = b.build() {
        let _ = w.set_fullscreen(true);
    }
}

/// Abre un enlace fuera de Orbital (WhatsApp de escritorio, WhatsApp Web, etc.) con el programa que corresponde en Windows.
#[tauri::command]
fn abrir_externo(url: String) -> bool {
    let u = url.trim();
    let ok = u.starts_with("https://") || u.starts_with("http://") || u.starts_with("whatsapp://");
    if !ok || u.len() > 8000 { return false; }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        return std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", u]).creation_flags(0x0800_0000).spawn().is_ok();
    }
    #[allow(unreachable_code)]
    false
}

/// En la ventana de Orbital, los enlaces externos (como WhatsApp) se mandan a Windows en vez de quedarse sin abrir.
const ENLACES_FUERA: &str = r#"(function(){ if (window.__orbFuera) return; window.__orbFuera = 1;
  var T = window.__TAURI__ && window.__TAURI__.core; if (!T || !T.invoke) return;
  var propio = function (u) { return /^https?:\/\/orbital-(mesa|prueba)\.pages\.dev/i.test(u) || /^(blob|data|about|javascript):/i.test(u); };
  var fuera = function (u) { u = String(u || ''); return /^(https?:|whatsapp:)/i.test(u) && !propio(u); };
  var abrir = window.open;
  window.open = function (u) { if (fuera(u)) { T.invoke('abrir_externo', { url: String(u) }); return null; } return abrir.apply(window, arguments); };
  document.addEventListener('click', function (e) {
    var a = e.target && e.target.closest ? e.target.closest('a[href]') : null; if (!a) return;
    var h = a.href; if (fuera(h) && (a.target === '_blank' || /^whatsapp:/i.test(h))) { e.preventDefault(); T.invoke('abrir_externo', { url: h }); }
  }, true);
})();"#;

#[tauri::command]
fn version_app() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

fn mayor(a: &str, b: &str) -> bool {
    let p = |s: &str| s.split('.').map(|x| x.trim().parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    p(a) > p(b)
}

/// Al abrir, revisa si hay una versión nueva del programa; si la hay, la instala sola y vuelve a abrir Orbital.
fn revisar_actualizacion(app: AppHandle) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(4));
        let cliente = match reqwest::blocking::Client::builder().user_agent("Orbital-Escritorio").timeout(Duration::from_secs(180)).build() { Ok(c) => c, Err(_) => return };
        let v: serde_json::Value = match cliente.get(VERSION_URL).send().and_then(|r| r.json()) { Ok(v) => v, Err(_) => return };
        let nueva = v["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string();
        let url = INSTALADOR_URL;
        if nueva.is_empty() || !mayor(&nueva, env!("CARGO_PKG_VERSION")) { return; }
        let bytes = match cliente.get(url).send().and_then(|r| r.bytes()) { Ok(b) => b, Err(_) => return };
        if bytes.len() < 500_000 { return; }
        let ruta = std::env::temp_dir().join("Orbital-Setup.exe");
        if std::fs::write(&ruta, &bytes).is_err() { return; }
        let exe = match std::env::current_exe() { Ok(e) => e, Err(_) => return };
        let _ = app.notification().builder().title("Orbital").body(format!("Instalando la versión {}…", nueva)).show();
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let orden = format!("/C \"timeout /t 2 /nobreak >nul & \"{}\" /S & start \"\" \"{}\"\"", ruta.display(), exe.display());
            let _ = std::process::Command::new("cmd").raw_arg(orden).creation_flags(0x0800_0000).spawn();
        }
        app.exit(0);
    });
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| mostrar(app)))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--minimizado"])))
        .plugin(tauri_plugin_notification::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_shortcuts(["ctrl+space"])
                .expect("atajo")
                .with_handler(|app, _atajo, ev| {
                    if ev.state == ShortcutState::Pressed { mostrar(app); }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![traer_al_frente, llamar_atencion, notificar, set_badge, abrir_tv, abrir_externo, version_app])
        .on_page_load(|webview, payload| {
            if payload.event() == tauri::webview::PageLoadEvent::Finished { let _ = webview.eval(ENLACES_FUERA); }
        })
        .setup(|app| {
            let h = app.handle().clone();
            // Arranca con Windows (la primera vez queda activado).
            let al = app.autolaunch();
            if !al.is_enabled().unwrap_or(false) { let _ = al.enable(); }
            // Icono junto al reloj.
            let abrir = MenuItem::with_id(app, "abrir", "Abrir Orbital", true, None::<&str>)?;
            let salir = MenuItem::with_id(app, "salir", "Cerrar Orbital", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&abrir, &salir])?;
            TrayIconBuilder::with_id("orbital")
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Orbital")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, ev| match ev.id.as_ref() {
                    "abrir" => mostrar(app),
                    "salir" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, ev| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                        mostrar(tray.app_handle());
                    }
                })
                .build(app)?;
            // Al cerrar con la X, Orbital sigue en la bandeja (para no perder llamadas ni mensajes).
            if let Some(w) = app.get_webview_window("main") {
                let w2 = w.clone();
                w.on_window_event(move |e| {
                    if let WindowEvent::CloseRequested { api, .. } = e {
                        api.prevent_close();
                        let _ = w2.set_always_on_top(false);
                        let _ = w2.hide();
                    }
                });
                let minimizado = std::env::args().any(|a| a == "--minimizado");
                if !minimizado { let _ = w.show(); let _ = w.set_focus(); }
            }
            revisar_actualizacion(h);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar Orbital");
}
