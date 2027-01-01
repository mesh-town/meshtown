//! The window with the node page: a `tao` window and a `wry` web view.

use std::cell::{OnceCell, RefCell};
use std::io::BufRead;
use std::process::exit;
use std::rc::{Rc, Weak};

use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy};
use tao::window::{Window, WindowBuilder};
use wry::{NewWindowFeatures, NewWindowResponse, WebView, WebViewBuilder};

use crate::command::{self, Command};
use crate::gate::{self, Gate, Page};
use crate::nav::Origin;
use crate::{browser, log, request};

/// Exit code: the web view cannot start (no web view runtime, no display).
pub const EXIT_NO_WEBVIEW: i32 = 3;

const TITLE: &str = "Mesh Town";
#[cfg(all(unix, not(target_os = "macos")))]
const APP_ID: &str = "io.github.mesh_town.MeshTown";
const USER_AGENT_SUFFIX: &str = "MeshTownApp/Desktop";

/// Events from the input reader to the event loop.
enum UserEvent {
    Command(Command),
    InputClosed,
}

/// Builds the event loop. Exits with `EXIT_NO_WEBVIEW` when there is no display.
fn build_event_loop() -> EventLoop<UserEvent> {
    #[cfg(all(unix, not(target_os = "macos")))]
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        log::line("no display");
        exit(EXIT_NO_WEBVIEW);
    }
    let mut builder = EventLoopBuilder::<UserEvent>::with_user_event();
    #[cfg(all(unix, not(target_os = "macos")))]
    tao::platform::unix::EventLoopBuilderExtUnix::with_app_id(&mut builder, APP_ID);
    #[allow(unused_mut)]
    let mut event_loop = builder.build();
    #[cfg(target_os = "macos")]
    tao::platform::macos::EventLoopExtMacOS::set_activation_policy(
        &mut event_loop,
        tao::platform::macos::ActivationPolicy::Regular,
    );
    event_loop
}

/// Shows the window until the user closes it or the input ends. Never returns.
pub fn run(origin: Origin, first_url: String) -> ! {
    let event_loop = build_event_loop();
    #[cfg(target_os = "macos")]
    let _menu = crate::menu::install();
    spawn_reader(event_loop.create_proxy());
    let window = build_window(&event_loop);
    // The permit exists before the web view: it can navigate before `page` holds it.
    let gate = Rc::new(RefCell::new(Gate::default()));
    let first_url = gate.borrow_mut().load(&first_url);
    let page = Rc::new(OnceCell::new());
    let webview = build_webview(&window, origin, &first_url, &gate, Rc::downgrade(&page));
    let _ = page.set(webview);
    event_loop.run(move |event, _, flow| {
        #[cfg(target_os = "macos")]
        let _keep_menu = &_menu;
        *flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *flow = ControlFlow::Exit,
            Event::UserEvent(UserEvent::InputClosed) => *flow = ControlFlow::Exit,
            Event::UserEvent(UserEvent::Command(cmd)) => {
                let shows = page
                    .get()
                    .is_some_and(|view| gate::run_command(&gate, origin, &cmd, view));
                if shows {
                    bring_up(&window);
                }
            }
            _ => {}
        }
    })
}

impl Page for WebView {
    fn url(&self) -> Option<String> {
        WebView::url(self).ok()
    }

    fn load_url(&self, url: &str) -> bool {
        WebView::load_url(self, url).is_ok()
    }

    fn reload(&self) -> bool {
        WebView::reload(self).is_ok()
    }
}

fn bring_up(window: &Window) {
    window.set_visible(true);
    window.set_minimized(false);
    window.set_focus();
}

fn spawn_reader(proxy: EventLoopProxy<UserEvent>) {
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            match command::parse(&line) {
                Ok(cmd) => {
                    if proxy.send_event(UserEvent::Command(cmd)).is_err() {
                        return;
                    }
                }
                Err(reason) => log::line(&format!("bad input line: {reason}")),
            }
        }
        let _ = proxy.send_event(UserEvent::InputClosed);
    });
}

fn build_window(event_loop: &EventLoop<UserEvent>) -> Window {
    let built = WindowBuilder::new()
        .with_title(TITLE)
        .with_inner_size(LogicalSize::new(1100.0, 760.0))
        .with_min_inner_size(LogicalSize::new(420.0, 600.0))
        .build(event_loop);
    built.unwrap_or_else(|_| {
        log::line("cannot create the window");
        exit(EXIT_NO_WEBVIEW)
    })
}

fn build_webview(
    window: &Window,
    origin: Origin,
    first_url: &str,
    gate: &Rc<RefCell<Gate>>,
    page: Weak<OnceCell<WebView>>,
) -> WebView {
    let mut context = web_context();
    let builder = WebViewBuilder::new_with_web_context(&mut context)
        .with_url(first_url)
        .with_user_agent(user_agent())
        .with_clipboard(true)
        .with_devtools(false)
        .with_ipc_handler(move |message| {
            let page = message.uri().to_string();
            let mut out = std::io::stdout().lock();
            request::forward(origin, &page, message.body(), &mut out);
        })
        .with_navigation_handler(navigation(origin, gate.clone(), page))
        .with_new_window_req_handler(new_window(origin, gate.clone()));
    match attach(builder, window) {
        Ok(webview) => webview,
        Err(_) => {
            log::line("cannot create the web view");
            exit(EXIT_NO_WEBVIEW)
        }
    }
}

fn navigation(
    origin: Origin,
    gate: Rc<RefCell<Gate>>,
    page: Weak<OnceCell<WebView>>,
) -> impl Fn(String) -> bool {
    move |url| {
        let current = page
            .upgrade()
            .and_then(|cell| cell.get().and_then(Page::url));
        let mut out = std::io::stdout().lock();
        gate::navigate(&gate, origin, current, &url, &mut out, route_out)
    }
}

fn new_window(
    origin: Origin,
    gate: Rc<RefCell<Gate>>,
) -> impl Fn(String, NewWindowFeatures) -> NewWindowResponse {
    move |url, _| {
        let mut out = std::io::stdout().lock();
        gate::new_window(&gate, origin, &url, &mut out, route_out);
        NewWindowResponse::Deny
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn attach(builder: WebViewBuilder, window: &Window) -> wry::Result<WebView> {
    use tao::platform::unix::WindowExtUnix;
    use wry::WebViewBuilderExtUnix;

    match window.default_vbox() {
        Some(vbox) => builder.build_gtk(vbox),
        None => Err(wry::Error::MessageSender),
    }
}

#[cfg(not(all(unix, not(target_os = "macos"))))]
fn attach(builder: WebViewBuilder, window: &Window) -> wry::Result<WebView> {
    builder.build(window)
}

fn route_out(url: &str) {
    match browser::open(url) {
        Ok(()) => log::about_url("opened in the browser", url),
        Err(reason) => log::about_url(&format!("browser refused ({reason})"), url),
    }
}

fn user_agent() -> String {
    let base = if cfg!(target_os = "macos") {
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15"
    } else if cfg!(windows) {
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36"
    } else {
        "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15"
    };
    format!("{base} {USER_AGENT_SUFFIX}")
}

/// Windows: the web view data lives in `%LOCALAPPDATA%\MeshTown\webview`, never next to the program files.
#[cfg(windows)]
fn web_context() -> wry::WebContext {
    let base = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);
    wry::WebContext::new(base.map(|b| b.join("MeshTown").join("webview")))
}

/// Other systems: the web view keeps its data in its default place.
#[cfg(not(windows))]
fn web_context() -> wry::WebContext {
    wry::WebContext::new(None)
}
