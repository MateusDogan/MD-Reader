//! Windows 11 com a barra de título própria (#19): cantos arredondados, sombra e o menu de
//! Snap Layouts no botão de maximizar.
//!
//! - Cantos e sombra: `DwmSetWindowAttribute(DWMWA_WINDOW_CORNER_PREFERENCE)` e
//!   `DwmExtendFrameIntoClientArea` (1 px de "moldura" dentro da área do cliente basta para
//!   o DWM desenhar a sombra de janela).
//! - Snap Layouts: o Windows só mostra o menu quando o teste de clique (`WM_NCHITTEST`) responde
//!   `HTMAXBUTTON`. Um *subclass* da janela responde isso sobre o botão de maximizar que o egui
//!   desenha (`definir_botao_maximizar`). Com isso o clique nesse botão chega como mensagem de
//!   área não-cliente: o próprio subclass maximiza/restaura e avisa quando o mouse está em cima,
//!   para o egui pintar o realce.

use eframe::egui;
use std::sync::{
    atomic::{AtomicBool, AtomicI32, Ordering},
    OnceLock,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
    Graphics::{
        Dwm::{DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND},
        Gdi::ScreenToClient,
    },
    UI::{
        Controls::MARGINS,
        Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT},
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::{
            IsZoomed, ShowWindow, HTMAXBUTTON, SW_MAXIMIZE, SW_RESTORE, WM_NCHITTEST, WM_NCLBUTTONDBLCLK,
            WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE,
        },
    },
};

/// Retângulo do botão de maximizar, em pixels físicos da área do cliente (x0, y0, x1, y1).
static BOTAO: [AtomicI32; 4] = [AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0)];
/// O mouse está sobre o botão (visto pela janela, como área não-cliente).
static SOBRE: AtomicBool = AtomicBool::new(false);
/// O botão foi apertado (e ainda não solto).
static APERTADO: AtomicBool = AtomicBool::new(false);
static CONTEXTO: OnceLock<egui::Context> = OnceLock::new();

/// Prepara a janela: cantos, sombra e o subclass do botão de maximizar.
pub fn preparar(janela: &impl raw_window_handle::HasWindowHandle, ctx: &egui::Context) {
    let Ok(h) = janela.window_handle() else { return };
    let raw_window_handle::RawWindowHandle::Win32(w) = h.as_raw() else { return };
    let hwnd = w.hwnd.get() as HWND;
    let _ = CONTEXTO.set(ctx.clone());
    unsafe {
        let canto = DWMWCP_ROUND;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            &canto as *const _ as *const _,
            std::mem::size_of_val(&canto) as u32,
        );
        let margens = MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 1, cyBottomHeight: 0 };
        DwmExtendFrameIntoClientArea(hwnd, &margens);
        SetWindowSubclass(hwnd, Some(subclass), 0x4C4D44, 0);
    }
}

/// Onde está o botão de maximizar neste quadro (`None`: não há botão, como no modo foco).
pub fn definir_botao_maximizar(ctx: &egui::Context, rect: Option<egui::Rect>) {
    let ppp = ctx.pixels_per_point();
    let r = rect.map_or([0; 4], |r| {
        [(r.min.x * ppp) as i32, (r.min.y * ppp) as i32, (r.max.x * ppp) as i32, (r.max.y * ppp) as i32]
    });
    for (a, v) in BOTAO.iter().zip(r) {
        a.store(v, Ordering::Relaxed);
    }
}

/// O mouse está sobre o botão de maximizar (a janela não repassa esse movimento ao egui).
pub fn sobre_maximizar() -> bool {
    SOBRE.load(Ordering::Relaxed)
}

fn dentro_do_botao(hwnd: HWND, lparam: LPARAM) -> bool {
    let mut p = POINT { x: (lparam & 0xFFFF) as i16 as i32, y: ((lparam >> 16) & 0xFFFF) as i16 as i32 };
    unsafe { ScreenToClient(hwnd, &mut p) };
    let [x0, y0, x1, y1] = BOTAO.each_ref().map(|a| a.load(Ordering::Relaxed));
    x1 > x0 && p.x >= x0 && p.x < x1 && p.y >= y0 && p.y < y1
}

fn marcar_sobre(v: bool) {
    if SOBRE.swap(v, Ordering::Relaxed) != v {
        if let Some(ctx) = CONTEXTO.get() {
            ctx.request_repaint();
        }
    }
}

unsafe extern "system" fn subclass(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _dados: usize,
) -> LRESULT {
    match msg {
        WM_NCHITTEST if dentro_do_botao(hwnd, lparam) => return HTMAXBUTTON as LRESULT,
        WM_NCMOUSEMOVE => {
            let sobre = wparam == HTMAXBUTTON as usize;
            if sobre && !SOBRE.load(Ordering::Relaxed) {
                let mut t = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE | TME_NONCLIENT,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut t);
            }
            marcar_sobre(sobre);
        }
        WM_NCMOUSELEAVE => {
            marcar_sobre(false);
            APERTADO.store(false, Ordering::Relaxed);
        }
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if wparam == HTMAXBUTTON as usize => {
            APERTADO.store(true, Ordering::Relaxed);
            return 0;
        }
        WM_NCLBUTTONUP if wparam == HTMAXBUTTON as usize => {
            if APERTADO.swap(false, Ordering::Relaxed) {
                ShowWindow(hwnd, if IsZoomed(hwnd) != 0 { SW_RESTORE } else { SW_MAXIMIZE });
            }
            return 0;
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}
