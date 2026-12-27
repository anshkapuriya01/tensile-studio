//! The editor's page in a WebKit view inside Tensile's own window, and its backend: the Node process in
//! `video-editing/apps/desktop/tensile/host.cjs`, which has no window. The page is `tensile://app/`, media and cuts are
//! `chop://…`; the view asks this process for both, which passes the requests to the backend over a pipe.
//! Everything here lives on the main thread, in `WEB`.
use super::pipe;
use crate::bridge::Bg;
use crate::state::State;
use base64::Engine;
use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{define_class, msg_send, sel, AnyThread, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, Message};
use objc2_app_kit::*;
use objc2_foundation::*;
use objc2_web_kit::*;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

const PAGE: &str = "tensile://app/index.html";
/// Response bytes read from the backend but not yet given to WebKit; the reader waits above this.
const IN_FLIGHT: usize = 16 * 1024 * 1024;

thread_local! { static WEB: RefCell<Option<Rc<Web>>> = const { RefCell::new(None) }; }

type Task = ProtocolObject<dyn WKURLSchemeTask>;

struct Web {
    run: u64,
    view: Retained<View>,
    parent: Retained<NSView>,
    /// Keeps the delegates alive; WebKit doesn't.
    handler: Retained<Handler>,
    /// Frames for the backend. Dropping it closes the backend's stdin, which ends it.
    out: mpsc::Sender<(Value, Vec<u8>)>,
    tasks: RefCell<HashMap<u64, Retained<Task>>>,
    next: Cell<u64>,
    ready: Cell<bool>,
    picked: Cell<Option<usize>>,
    /// The Edit menu while the workspace shows: ⌘C, ⌘V and ⌘Z reach a web view only through a menu.
    edit: RefCell<Option<Retained<NSMenuItem>>>,
    /// Hidden views that take pictures of a cut.
    shots: RefCell<HashMap<u64, Retained<WKWebView>>>,
    bg: Bg,
}

fn web() -> Option<Rc<Web>> { WEB.with(|w| w.borrow().clone()) }
fn web_run(run: u64) -> Option<Rc<Web>> { web().filter(|w| w.run == run) }

/// Where the editor is: its folder and the Node to run it with.
fn parts() -> Result<(PathBuf, PathBuf), String> {
    let exe = std::env::current_exe().and_then(|p| p.canonicalize()).map_err(|e| e.to_string())?;
    let shipped = exe.parent().and_then(Path::parent).map(|c| c.join("Resources/video"));
    if let Some(v) = shipped.filter(|v| v.join("app/tensile/host.cjs").is_file()) { return Ok((v.join("app"), v.join("node"))); }
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().ok().filter(|r| exe.starts_with(r));
    let Some(app) = repo.map(|r| r.join("video-editing/apps/desktop")) else { return Err("This copy of Tensile Studio was made without Video Editing. Install the latest version.".into()) };
    if !app.join("dist/index.html").is_file() { return Err("Video Editing isn't built yet. In the video-editing folder, run bun install, then bun run build.".into()); }
    let node = tensile_core::shell::which("node").ok_or("Video Editing needs Node.js when Tensile Studio runs from its source. Install it, then try again.")?;
    Ok((app, node.into()))
}

/// Starts the backend and loads the page, unseen, over `parent` (the window's content view).
pub fn start(parent: *mut std::ffi::c_void, run: u64, bg: Bg) -> Result<(), String> {
    let mtm = MainThreadMarker::new().ok_or("Not on the main thread")?;
    // SAFETY: the window handle's NSView, alive for as long as the window this runs in; retained from here on.
    let parent = unsafe { Retained::retain(parent.cast::<NSView>()) }.ok_or("The window isn't ready yet")?;
    let (app, node) = parts()?;
    let data = tensile_core::paths::app_support().join("Video Editing");
    let mut child = Command::new(node).arg(app.join("tensile/host.cjs")).current_dir(&app)
        .env("TENSILE_VIDEO_DATA", &data).env("PATH", tensile_core::shell::path())
        .env_remove("NODE_ENV").env_remove("NODE_OPTIONS").env_remove("ELECTRON_RUN_AS_NODE")
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(if cfg!(debug_assertions) { Stdio::inherit() } else { Stdio::null() })
        .spawn().map_err(|e| format!("Video Editing couldn't start: {e}"))?;
    let (Some(mut input), Some(output)) = (child.stdin.take(), child.stdout.take()) else { let _ = child.kill(); return Err("Video Editing couldn't start.".into()) };

    let (out, frames) = mpsc::channel::<(Value, Vec<u8>)>();
    std::thread::spawn(move || while let Ok((head, body)) = frames.recv() { if pipe::write(&mut input, &head, &body).is_err() { break; } });
    std::thread::spawn(move || {
        let held = Arc::new(AtomicUsize::new(0));
        let mut r = BufReader::with_capacity(256 * 1024, output);
        while let Ok(Some((head, body))) = pipe::read(&mut r) {
            let n = body.len();
            held.fetch_add(n, Ordering::AcqRel);
            let h = held.clone();
            DispatchQueue::main().exec_async(move || { if let Some(w) = web_run(run) { w.take(&head, &body); } h.fetch_sub(n, Ordering::AcqRel); });
            while held.load(Ordering::Acquire) > IN_FLIGHT { std::thread::sleep(Duration::from_millis(2)); }
        }
        let _ = child.wait();
        DispatchQueue::main().exec_async(move || if let Some(w) = web_run(run) { w.tell(super::Said::Gone(None)); });
    });

    let handler = Handler::new(mtm, run);
    let config = configuration(mtm, &handler);
    // SAFETY: plain WebKit setup on the main thread, with objects that `Web` keeps alive.
    let view = unsafe {
        config.userContentController().addScriptMessageHandler_name(ProtocolObject::from_ref(&*handler), ns_string!("tensile"));
        let view: Retained<View> = msg_send![View::alloc(mtm), initWithFrame: parent.bounds(), configuration: &*config];
        view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
        view.setNavigationDelegate(Some(ProtocolObject::from_ref(&*handler)));
        view.setUIDelegate(Some(ProtocolObject::from_ref(&*handler)));
        view.setUnderPageBackgroundColor(Some(&NSColor::colorWithSRGBRed_green_blue_alpha(0.055, 0.059, 0.067, 1.0)));
        if cfg!(debug_assertions) && view.respondsToSelector(sel!(setInspectable:)) { view.setInspectable(true); }
        // Pictures are taken behind the user's windows, where WebKit would stop animations and playback.
        if std::env::var_os("TENSILE_SNAPSHOT_DIR").is_some() && view.respondsToSelector(sel!(_setWindowOcclusionDetectionEnabled:)) { let _: () = msg_send![&*view, _setWindowOcclusionDetectionEnabled: false]; }
        view
    };
    // Laid out and drawn but not seen: a hidden view doesn't draw, and would come in blank.
    view.setAlphaValue(0.0);
    parent.addSubview(&view);
    WEB.with(|w| *w.borrow_mut() = Some(Rc::new(Web {
        run, view, parent, handler, out, tasks: Default::default(), next: Cell::new(0), ready: Cell::new(false), picked: Cell::new(None),
        edit: Default::default(), shots: Default::default(), bg,
    })));
    Ok(())
}

fn configuration(mtm: MainThreadMarker, handler: &Handler) -> Retained<WKWebViewConfiguration> {
    // SAFETY: a fresh configuration, on the main thread.
    unsafe {
        let c = WKWebViewConfiguration::new(mtm);
        for scheme in [ns_string!("tensile"), ns_string!("chop")] { c.setURLSchemeHandler_forURLScheme(Some(ProtocolObject::from_ref(handler)), scheme); }
        c.setMediaTypesRequiringUserActionForPlayback(WKAudiovisualMediaTypes::None);
        c
    }
}

pub fn show() {
    let Some(w) = web() else { return };
    w.view.setHidden(false);
    w.view.setAlphaValue(1.0);
    if let Some(win) = w.view.window() { win.makeFirstResponder(Some(&w.view)); }
    w.edit_menu(true);
}

pub fn hide() {
    let Some(w) = web() else { return };
    w.edit_menu(false);
    w.view.setHidden(true);
    if let Some(win) = w.parent.window() { win.makeFirstResponder(Some(&w.parent)); }
}

/// Ends the editor: takes the view out of the window and closes the backend's input.
pub fn quit() {
    let Some(w) = WEB.with(|w| w.borrow_mut().take()) else { return };
    w.edit_menu(false);
    let _ = w.out.send((json!({"t": "quit"}), vec![]));
    // SAFETY: main thread; the view goes with its delegates.
    unsafe {
        w.view.stopLoading();
        w.view.configuration().userContentController().removeScriptMessageHandlerForName(ns_string!("tensile"));
        w.view.setNavigationDelegate(None);
        w.view.setUIDelegate(None);
    }
    for v in w.shots.borrow().values() { v.removeFromSuperview(); }
    w.view.removeFromSuperview();
    if let Some(win) = w.parent.window() { win.makeFirstResponder(Some(&w.parent)); }
}

/// Shows on the Back button that something in Tensile waits for the user; "" takes it away.
pub fn attention(text: &str) { if let Some(w) = web() { w.js(&format!("tensile.attention({})", json!(text))); } }

/// Snapshot checks: see `Video::check`.
pub fn check(js: String, to: PathBuf) {
    let Some(w) = web() else { return };
    let view = w.view.clone();
    let ran = RcBlock::new(move |v: *mut AnyObject, e: *mut NSError| {
        // SAFETY: WebKit's result or error, either may be null.
        let said = unsafe { e.as_ref().map(|e| format!("ERROR {} {:?}", e.localizedDescription(), e.userInfo())).or_else(|| v.as_ref().map(|v| v.downcast_ref::<NSString>().map_or_else(|| format!("{v:?}"), |s| s.to_string()))) };
        let _ = std::fs::write(to.with_extension("txt"), said.unwrap_or_default());
        let to = to.with_extension("png");
        let taken = RcBlock::new(move |image: *mut NSImage, _: *mut NSError| {
            // SAFETY: WebKit's image, or null.
            if let Some(i) = unsafe { image.as_ref() }.and_then(|i| i.TIFFRepresentation()).and_then(|t| image::load_from_memory(&t.to_vec()).ok()) { let _ = i.to_rgb8().save(&to); }
        });
        // SAFETY: main thread; the block is copied by WebKit.
        unsafe { view.takeSnapshotWithConfiguration_completionHandler(None, &taken) }
    });
    // SAFETY: main thread.
    unsafe { w.view.callAsyncJavaScript_arguments_inFrame_inContentWorld_completionHandler(&NSString::from_str(&js), None, None, &WKContentWorld::pageWorld(MainThreadMarker::from(&*w.view)), Some(&ran)) }
}

impl Web {
    fn js(&self, script: &str) {
        // SAFETY: main thread, no completion handler.
        unsafe { self.view.evaluateJavaScript_completionHandler(&NSString::from_str(script), None) }
    }
    fn send(&self, head: Value, body: Vec<u8>) { let _ = self.out.send((head, body)); }
    fn answer(&self, n: u64, value: Value) { self.send(json!({"t": "answer", "n": n, "value": value}), vec![]); }
    fn tell(&self, said: super::Said) { let run = self.run; self.bg.send(Box::new(move |s: &mut State| s.video_said(run, said))); }

    /// A frame of the backend.
    fn take(self: &Rc<Self>, head: &Value, body: &[u8]) {
        let n = head["n"].as_u64().unwrap_or(0);
        match head["t"].as_str().unwrap_or("") {
            "head" => { let task = self.tasks.borrow().get(&n).cloned(); if let Some(t) = task { respond(&t, head); } }
            // SAFETY: a task is in the map only between its start and its stop or end, so WebKit still expects these.
            "data" => { let task = self.tasks.borrow().get(&n).cloned(); if let Some(t) = task { unsafe { t.didReceiveData(&NSData::with_bytes(body)) } } }
            "end" => { let task = self.tasks.borrow_mut().remove(&n); if let Some(t) = task { unsafe { t.didFinish() } } }
            "fail" => { let task = self.tasks.borrow_mut().remove(&n); if let Some(t) = task { unsafe { t.didFailWithError(&failure()) } } }
            "event" => self.js(&format!("window.tensile?.event({}, {})", head["channel"], head["args"])),
            "ask" => self.ask(n, head["kind"].as_str().unwrap_or(""), &head["options"]),
            "busy" => { let busy = head["value"].as_bool().unwrap_or(false); self.tell(super::Said::Busy(busy)); }
            "refused" => self.tell(super::Said::Gone(head["reason"].as_str().map(String::from))),
            "ready" => {
                let url = NSURL::URLWithString(&NSString::from_str(PAGE)).expect("a valid address");
                // SAFETY: main thread.
                unsafe { self.view.loadRequest(&NSURLRequest::requestWithURL(&url)); }
            }
            _ => {}
        }
    }

    /// The page asked for `task`: number it and pass it on.
    fn request(&self, task: &Task) {
        // SAFETY: main thread, inside startURLSchemeTask.
        let req = unsafe { task.request() };
        let n = self.next.get() + 1;
        self.next.set(n);
        let mut headers = serde_json::Map::new();
        if let Some(h) = req.allHTTPHeaderFields() {
            for k in h.allKeys().iter() { if let Some(v) = h.objectForKey(&k) { headers.insert(k.to_string().to_lowercase(), v.to_string().into()); } }
        }
        let body = match (req.HTTPBody(), req.HTTPBodyStream()) { (Some(b), _) => b.to_vec(), (_, Some(s)) => drain(&s), _ => vec![] };
        self.tasks.borrow_mut().insert(n, task.retain());
        let url = req.URL().and_then(|u| u.absoluteString()).map(|s| s.to_string()).unwrap_or_default();
        self.send(json!({"t": "request", "n": n, "method": req.HTTPMethod().map(|m| m.to_string()), "url": url, "headers": headers}), body);
    }
    fn stop(&self, task: &Task) {
        let same = |t: &Retained<Task>| std::ptr::eq(Retained::as_ptr(t).cast::<u8>(), (task as *const Task).cast::<u8>());
        let n = self.tasks.borrow().iter().find(|(_, t)| same(t)).map(|(n, _)| *n);
        if let Some(n) = n { self.tasks.borrow_mut().remove(&n); self.send(json!({"t": "stop", "n": n}), vec![]); }
    }

    /// The page's own messages (tensile/bridge.js).
    fn message(self: &Rc<Self>, what: &str) {
        let mtm = MainThreadMarker::from(&*self.view);
        match what {
            "ready" => { self.ready.set(true); self.tell(super::Said::Ready); }
            "back" => self.tell(super::Said::Back),
            "restart" => self.tell(super::Said::Restart),
            "drag" => if let (Some(win), Some(e)) = (self.view.window(), NSApplication::sharedApplication(mtm).currentEvent()) {
                if matches!(e.r#type(), NSEventType::LeftMouseDown | NSEventType::LeftMouseDragged) { win.performWindowDragWithEvent(&e); }
            },
            "zoom" => if let Some(win) = self.view.window() { win.performZoom(None); },
            _ => {}
        }
    }

    /// Something only this process can do for the backend.
    fn ask(self: &Rc<Self>, n: u64, kind: &str, o: &Value) {
        let mtm = MainThreadMarker::from(&*self.view);
        match kind {
            "trash" => {
                let r = NSFileManager::defaultManager().trashItemAtURL_resultingItemURL_error(&NSURL::fileURLWithPath(&NSString::from_str(o["path"].as_str().unwrap_or(""))), None);
                self.answer(n, r.err().map_or(Value::Null, |e| e.localizedDescription().to_string().into()));
            }
            "open" => {
                let has = |p: &str| o["properties"].as_array().is_some_and(|a| a.iter().any(|x| x == p));
                let panel = NSOpenPanel::openPanel(mtm);
                panel.setCanChooseDirectories(has("openDirectory"));
                panel.setCanChooseFiles(!has("openDirectory"));
                panel.setAllowsMultipleSelection(has("multiSelections"));
                panel.setCanCreateDirectories(has("createDirectory"));
                self.sheet(n, &panel, o, |p| json!(paths(&p.downcast_ref::<NSOpenPanel>().map(|p| p.URLs().to_vec()).unwrap_or_default())));
            }
            "save" => {
                let panel = NSSavePanel::savePanel(mtm);
                if let Some(p) = o["defaultPath"].as_str().map(Path::new) {
                    if let Some(d) = p.parent() { panel.setDirectoryURL(Some(&NSURL::fileURLWithPath(&NSString::from_str(&d.to_string_lossy())))); }
                    if let Some(f) = p.file_name() { panel.setNameFieldStringValue(&NSString::from_str(&f.to_string_lossy())); }
                }
                let ext: Vec<_> = o["filters"][0]["extensions"].as_array().into_iter().flatten().filter_map(|e| e.as_str()).map(NSString::from_str).collect();
                #[allow(deprecated)] // The replacement needs another framework to turn "mp4" into a type.
                if !ext.is_empty() { panel.setAllowedFileTypes(Some(&NSArray::from_retained_slice(&ext))); }
                self.sheet(n, &panel, o, |p| p.URL().and_then(|u| u.path()).map_or(Value::Null, |p| p.to_string().into()));
            }
            // Out of this callback first: while a menu is open, the main queue would not deliver anything else.
            "menu" => {
                let (run, items, at) = (self.run, o["items"].clone(), o["x"].as_f64().zip(o["y"].as_f64()));
                let show = RcBlock::new(move || if let Some(w) = web_run(run) { let v = w.menu(&items, at); w.answer(n, v); });
                // SAFETY: runs on this same thread.
                unsafe { NSRunLoop::mainRunLoop().performBlock(&show) }
            }
            "capture" => self.capture(n, o),
            _ => self.answer(n, Value::Null),
        }
    }

    fn sheet(&self, n: u64, panel: &NSSavePanel, o: &Value, chosen: fn(&NSSavePanel) -> Value) {
        if let Some(t) = o["title"].as_str() { panel.setMessage(Some(&NSString::from_str(t))); }
        if let Some(b) = o["buttonLabel"].as_str() { panel.setPrompt(Some(&NSString::from_str(b))); }
        let Some(win) = self.view.window() else { return self.answer(n, Value::Null) };
        let (run, p) = (self.run, panel.retain());
        let done = RcBlock::new(move |r: NSModalResponse| if let Some(w) = web_run(run) { w.answer(n, if r == NSModalResponseOK { chosen(&p) } else { Value::Null }); });
        panel.beginSheetModalForWindow_completionHandler(&win, &done);
    }

    fn menu(&self, items: &Value, at: Option<(f64, f64)>) -> Value {
        let mtm = MainThreadMarker::from(&*self.view);
        let menu = self.menu_of(items, mtm);
        self.picked.set(None);
        match at {
            Some((x, y)) => menu.popUpMenuPositioningItem_atLocation_inView(None, NSPoint::new(x, y), Some(&self.view)),
            None => menu.popUpMenuPositioningItem_atLocation_inView(None, NSEvent::mouseLocation(), None),
        };
        self.picked.take().map_or(Value::Null, |p| p.into())
    }
    fn menu_of(&self, items: &Value, mtm: MainThreadMarker) -> Retained<NSMenu> {
        let menu = NSMenu::new(mtm);
        menu.setAutoenablesItems(false);
        for i in items.as_array().into_iter().flatten() {
            let title = NSString::from_str(i["label"].as_str().unwrap_or(""));
            let item = match i["type"].as_str() {
                Some("separator") => NSMenuItem::separatorItem(mtm),
                // macOS 14 and later; before it, a greyed line.
                Some("header") if NSMenuItem::class().responds_to(sel!(sectionHeaderWithTitle:)) => NSMenuItem::sectionHeaderWithTitle(&title, mtm),
                // SAFETY: `pick:` is Handler's.
                _ => unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &title, Some(sel!(pick:)), ns_string!("")) },
            };
            item.setEnabled(i["enabled"].as_bool().unwrap_or(true));
            if i["checked"].as_bool() == Some(true) { item.setState(NSControlStateValueOn); }
            if let Some(t) = i["toolTip"].as_str() { item.setToolTip(Some(&NSString::from_str(t))); }
            if let Some(t) = i["sublabel"].as_str() { if item.respondsToSelector(sel!(setSubtitle:)) { item.setSubtitle(Some(&NSString::from_str(t))); } }
            if i["submenu"].is_array() { item.setSubmenu(Some(&self.menu_of(&i["submenu"], mtm))); }
            // SAFETY: the target outlives the menu, which closes before this returns.
            else if let Some(p) = i["pick"].as_u64() { item.setTag(p as isize); unsafe { item.setTarget(Some(&self.handler)) }; }
            menu.addItem(&item);
        }
        menu
    }

    fn edit_menu(&self, on: bool) {
        let mtm = MainThreadMarker::from(&*self.view);
        let Some(bar) = NSApplication::sharedApplication(mtm).mainMenu() else { return };
        if let Some(old) = self.edit.borrow_mut().take() { bar.removeItem(&old); }
        if !on { return; }
        let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Edit"));
        for (title, action, key) in [("Undo", Some(sel!(undo:)), "z"), ("Redo", Some(sel!(redo:)), "Z"), ("", None, ""), ("Cut", Some(sel!(cut:)), "x"), ("Copy", Some(sel!(copy:)), "c"),
            ("Paste", Some(sel!(paste:)), "v"), ("Select All", Some(sel!(selectAll:)), "a")] {
            // SAFETY: standard actions, sent to the first responder.
            menu.addItem(&*if action.is_none() { NSMenuItem::separatorItem(mtm) } else { unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &NSString::from_str(title), action, &NSString::from_str(key)) } });
        }
        let item = NSMenuItem::new(mtm);
        item.setTitle(ns_string!("Edit"));
        item.setSubmenu(Some(&menu));
        bar.insertItem_atIndex(&item, 1.min(bar.numberOfItems()));
        *self.edit.borrow_mut() = Some(item);
    }

    /// A picture of a cut at one moment, taken in a view under the workspace. Null while the workspace isn't showing (a view that can't be
    /// seen doesn't draw).
    fn capture(self: &Rc<Self>, n: u64, o: &Value) {
        let (Some(url), Some(js), Some(width), Some(height)) = (o["url"].as_str(), o["script"].as_str(), o["width"].as_f64(), o["height"].as_f64()) else { return self.answer(n, Value::Null) };
        if self.view.isHidden() || self.view.alphaValue() < 1.0 || !url.starts_with("chop://") { return self.answer(n, Value::Null); }
        let mtm = MainThreadMarker::from(&*self.view);
        let Some(url) = NSURL::URLWithString(&NSString::from_str(url)) else { return self.answer(n, Value::Null) };
        let shot = Handler::new(mtm, self.run);
        shot.ivars().shot.set(Some(n));
        *shot.ivars().script.borrow_mut() = js.to_string();
        // SAFETY: main thread; `shots` keeps the view, and `finish` lets go of it.
        unsafe {
            let config = configuration(mtm, &shot);
            let v: Retained<WKWebView> = msg_send![WKWebView::alloc(mtm), initWithFrame: NSRect::new(NSPoint::ZERO, NSSize::new(width.clamp(1.0, 1920.0), height.clamp(1.0, 1920.0))), configuration: &*config];
            v.setNavigationDelegate(Some(ProtocolObject::from_ref(&*shot)));
            self.parent.addSubview_positioned_relativeTo(&v, NSWindowOrderingMode::Below, Some(&self.view));
            v.loadRequest(&NSURLRequest::requestWithURL(&url));
            self.shots.borrow_mut().insert(n, v);
        }
        self.handler.ivars().kept.borrow_mut().insert(n, shot);
        let run = self.run;
        let _ = DispatchQueue::main().after(dispatch2::DispatchTime::try_from(Duration::from_secs(6)).expect("a short time"), move || if let Some(w) = web_run(run) { w.finish(n, Value::Null); });
    }
    fn captured(self: &Rc<Self>, n: u64) {
        let Some(v) = self.shots.borrow().get(&n).cloned() else { return };
        let (run, script) = (self.run, self.handler.ivars().kept.borrow().get(&n).map(|h| h.ivars().script.borrow().clone()).unwrap_or_default());
        let view = v.clone();
        let sought = RcBlock::new(move |_: *mut AnyObject, e: *mut NSError| {
            if !e.is_null() { if let Some(w) = web_run(run) { w.finish(n, Value::Null); } return; }
            let taken = RcBlock::new(move |image: *mut NSImage, _: *mut NSError| {
                let Some(w) = web_run(run) else { return };
                // SAFETY: WebKit's image, or null.
                w.finish(n, unsafe { image.as_ref() }.and_then(|i| i.TIFFRepresentation()).and_then(|t| picture(&t.to_vec())).unwrap_or(Value::Null));
            });
            // SAFETY: main thread; the block is copied by WebKit.
            unsafe { view.takeSnapshotWithConfiguration_completionHandler(None, &taken) }
        });
        // SAFETY: main thread; runs in the player page, which is ours.
        unsafe { v.callAsyncJavaScript_arguments_inFrame_inContentWorld_completionHandler(&NSString::from_str(&script), None, None, &WKContentWorld::pageWorld(MainThreadMarker::from(&*v)), Some(&sought)) }
    }
    fn finish(&self, n: u64, value: Value) {
        let Some(v) = self.shots.borrow_mut().remove(&n) else { return };
        // SAFETY: main thread.
        unsafe { v.stopLoading(); v.setNavigationDelegate(None); }
        v.removeFromSuperview();
        self.handler.ivars().kept.borrow_mut().remove(&n);
        self.answer(n, value);
    }
}

/// The picture as JPEG, whole and 216 points on its short side, as the backend's shim of Electron's image expects.
fn picture(tiff: &[u8]) -> Option<Value> {
    let i = image::load_from_memory(tiff).ok()?.to_rgb8();
    let (w, h) = i.dimensions();
    let jpeg = |i: &image::RgbImage| {
        let mut out = vec![];
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85).encode_image(i).ok()?;
        Some(base64::engine::general_purpose::STANDARD.encode(out))
    };
    // The narrower side becomes 216, as in library.cjs.
    let (tw, th) = if w > h { (216, (216 * h / w).max(1)) } else { ((216 * w / h.max(1)).max(1), 216) };
    Some(json!({"width": w, "height": h, "full": jpeg(&i)?, "thumb": jpeg(&image::imageops::resize(&i, tw, th, image::imageops::FilterType::Triangle))?}))
}

fn drain(s: &NSInputStream) -> Vec<u8> {
    let (mut out, mut buf) = (vec![], vec![0u8; 256 * 1024]);
    s.open();
    // SAFETY: the pointer and its length are the buffer's.
    loop { let n = unsafe { s.read_maxLength(NonNull::new(buf.as_mut_ptr()).expect("not null"), buf.len()) }; if n <= 0 { break; } out.extend_from_slice(&buf[..n as usize]); }
    s.close();
    out
}

fn respond(task: &Task, head: &Value) {
    // SAFETY: the task was started and not yet answered (see `take`).
    let Some(url) = unsafe { task.request() }.URL() else { return };
    let (k, v): (Vec<_>, Vec<_>) = head["headers"].as_object().into_iter().flatten().filter_map(|(k, v)| Some((NSString::from_str(k), NSString::from_str(v.as_str()?)))).unzip();
    let headers = NSDictionary::from_retained_objects(&k.iter().map(|k| &**k).collect::<Vec<_>>(), &v);
    if let Some(r) = NSHTTPURLResponse::initWithURL_statusCode_HTTPVersion_headerFields(NSHTTPURLResponse::alloc(), &url, head["status"].as_i64().unwrap_or(500) as isize, Some(ns_string!("HTTP/1.1")), Some(&headers)) {
        unsafe { task.didReceiveResponse(&r) }
    }
}
fn failure() -> Retained<NSError> { NSError::new(-1, ns_string!("app.tensile.video")) }

fn paths(urls: &[Retained<NSURL>]) -> Vec<String> { urls.iter().filter_map(|u| u.path()).map(|p| p.to_string()).collect() }

/// Tells the page where files about to arrive are on disk, so it needn't send their bytes back.
fn on_disk(paths: &[String]) {
    let files: Vec<Value> = paths.iter().filter_map(|p| {
        let m = std::fs::metadata(p).ok()?;
        Some(json!({"path": p, "name": Path::new(p).file_name()?.to_string_lossy(), "size": m.len(), "folder": m.is_dir()}))
    }).collect();
    if let Some(w) = web() { w.js(&format!("tensile.files({})", Value::Array(files))); }
}

define_class!(
    /// The page's view: WebKit's, except that it notes where dragged files are and takes the first click of an unfocused window.
    // SAFETY: WKWebView may be subclassed; no Drop.
    #[unsafe(super(WKWebView))]
    #[thread_kind = MainThreadOnly]
    #[name = "TensileVideoView"]
    struct View;

    impl View {
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool { true }

        #[unsafe(method(draggingEntered:))]
        fn dragging_entered(&self, info: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            // SAFETY: an immutable AppKit constant.
            let kind = unsafe { NSPasteboardTypeFileURL };
            let files: Vec<String> = info.draggingPasteboard().pasteboardItems().map(|i| i.to_vec()).unwrap_or_default().iter()
                .filter_map(|i| i.stringForType(kind)).filter_map(|u| NSURL::URLWithString(&u)?.filePathURL()?.path()).map(|p| p.to_string()).collect();
            on_disk(&files);
            unsafe { msg_send![super(self), draggingEntered: info] }
        }
    }
);

#[derive(Default)]
struct Ivars { run: Cell<u64>, shot: Cell<Option<u64>>, script: RefCell<String>, kept: RefCell<HashMap<u64, Retained<Handler>>> }

define_class!(
    /// WebKit's delegate, for the page and for the pictures of cuts.
    // SAFETY: NSObject has no subclassing rules; no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "TensileVideoHandler"]
    #[ivars = Ivars]
    struct Handler;

    unsafe impl NSObjectProtocol for Handler {}

    impl Handler {
        #[unsafe(method(pick:))]
        fn pick(&self, item: &NSMenuItem) { if let Some(w) = web_run(self.ivars().run.get()) { w.picked.set(Some(item.tag() as usize)); } }
    }

    unsafe impl WKURLSchemeHandler for Handler {
        #[unsafe(method(webView:startURLSchemeTask:))]
        fn start(&self, _v: &WKWebView, task: &Task) {
            match web_run(self.ivars().run.get()) { Some(w) => w.request(task), None => unsafe { task.didFailWithError(&failure()) } }
        }
        #[unsafe(method(webView:stopURLSchemeTask:))]
        fn stop(&self, _v: &WKWebView, task: &Task) { if let Some(w) = web_run(self.ivars().run.get()) { w.stop(task); } }
    }

    unsafe impl WKScriptMessageHandler for Handler {
        #[unsafe(method(userContentController:didReceiveScriptMessage:))]
        fn message(&self, _c: &WKUserContentController, m: &WKScriptMessage) {
            // A cut's own scripts run in frames, and have no say here.
            // SAFETY: main thread.
            unsafe {
                if !m.frameInfo().isMainFrame() { return; }
                let body = m.body();
                let Some(what) = body.downcast_ref::<NSDictionary>().and_then(|d| d.objectForKey(ns_string!("do"))) else { return };
                if let (Some(w), Some(what)) = (web_run(self.ivars().run.get()), what.downcast_ref::<NSString>()) { w.message(&what.to_string()); }
            }
        }
    }

    unsafe impl WKNavigationDelegate for Handler {
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        fn decide(&self, _v: &WKWebView, a: &WKNavigationAction, done: &block2::DynBlock<dyn Fn(WKNavigationActionPolicy)>) {
            // SAFETY: main thread.
            let (url, main) = unsafe { (a.request().URL().and_then(|u| u.absoluteString()).map(|s| s.to_string()).unwrap_or_default(), a.targetFrame().is_some_and(|f| f.isMainFrame())) };
            let ok = if main && self.ivars().shot.get().is_none() { url.starts_with(PAGE) } else { url.starts_with("chop://") || (!main && (url.starts_with("about:") || url.starts_with("blob:"))) };
            done.call((if ok { WKNavigationActionPolicy::Allow } else { WKNavigationActionPolicy::Cancel },));
        }
        #[unsafe(method(webView:didFinishNavigation:))]
        fn finished(&self, _v: &WKWebView, _n: Option<&WKNavigation>) {
            if let (Some(n), Some(w)) = (self.ivars().shot.get(), web_run(self.ivars().run.get())) { w.captured(n); }
        }
        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        fn died(&self, v: &WKWebView) {
            // The backend keeps the work; the page restores itself from it.
            if self.ivars().shot.get().is_none() { unsafe { v.reload(); } }
        }
    }

    unsafe impl WKUIDelegate for Handler {
        #[unsafe(method(webView:runOpenPanelWithParameters:initiatedByFrame:completionHandler:))]
        fn open_panel(&self, v: &WKWebView, p: &WKOpenPanelParameters, _f: &WKFrameInfo, done: &block2::DynBlock<dyn Fn(*mut NSArray<NSURL>)>) {
            let panel = NSOpenPanel::openPanel(self.mtm());
            // SAFETY: main thread.
            unsafe { panel.setAllowsMultipleSelection(p.allowsMultipleSelection()); panel.setCanChooseDirectories(p.allowsDirectories()); }
            let Some(win) = v.window() else { return done.call((std::ptr::null_mut(),)) };
            let (chosen, done) = (panel.clone(), done.copy());
            let end = RcBlock::new(move |r: NSModalResponse| {
                if r != NSModalResponseOK { return done.call((std::ptr::null_mut(),)); }
                let urls = chosen.URLs();
                on_disk(&paths(&urls.to_vec()));
                done.call((Retained::as_ptr(&urls).cast_mut(),));
            });
            panel.beginSheetModalForWindow_completionHandler(&win, &end);
        }
    }
);

impl Handler {
    fn new(mtm: MainThreadMarker, run: u64) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars { run: Cell::new(run), ..Default::default() });
        // SAFETY: NSObject's init.
        unsafe { msg_send![super(this), init] }
    }
}
