//! A browser's clipboard: written through `navigator.clipboard`, and read
//! only as the page's `paste` event, which carries its text.
//!
//! A page may not read the clipboard on its own (`readText` asks for a
//! permission, or shows a prompt, and answers later), but the player's own
//! Ctrl+V needs neither: the browser fires `paste` at the document with the
//! text in it — unless the key's default was prevented, which winit does to
//! every key on the canvas. So a listener that hears the key first lets the
//! browser have that one alone ([`Store::take_pasted`] puts winit's rule
//! back), and another keeps what is pasted for the loop to type.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{ClipboardEvent, Event, EventTarget, KeyboardEvent};
use winit::event_loop::ActiveEventLoop;
use winit::platform::web::WindowExtWebSys;
use winit::window::Window;

use crate::input::typing::is_letter;

/// The page's clipboard.
pub(super) struct Store {
    window: Arc<Window>,
    /// What was pasted and not yet typed, in order.
    pasted: Rc<RefCell<Vec<String>>>,
    /// Whether winit's `preventDefault` is off for a paste's key.
    let_through: Rc<Cell<bool>>,
    /// Whether it was said that a page cannot read the clipboard.
    said_read: bool,
    said_write: bool,
    said_secret: bool,
    _listeners: Vec<Listener>,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store").finish_non_exhaustive()
    }
}

/// Hears the page's pastes from now on, while `window`'s canvas has the
/// keyboard.
pub(super) fn open(window: &Arc<Window>, _event_loop: &ActiveEventLoop) -> Store {
    let pasted = Rc::new(RefCell::new(Vec::new()));
    let let_through = Rc::new(Cell::new(false));
    let mut listeners = Vec::new();
    match web_sys::window().and_then(|page| page.document()) {
        Some(document) => {
            let keys = {
                let (window, let_through) = (Arc::clone(window), Rc::clone(&let_through));
                move |event: Event| {
                    if pastes(event.unchecked_ref()) && window.prevent_default() {
                        window.set_prevent_default(false);
                        let_through.set(true);
                    }
                }
            };
            let pastes = {
                let (window, pasted) = (Arc::clone(window), Rc::clone(&pasted));
                let document = document.clone();
                move |event: Event| {
                    // One in a text box of the page around the canvas is its own.
                    let canvas = window.canvas().map(web_sys::Element::from);
                    if canvas.is_none() || document.active_element() != canvas {
                        return;
                    }
                    let event: &ClipboardEvent = event.unchecked_ref();
                    if let Some(Ok(text)) = event.clipboard_data().map(|d| d.get_data("text")) {
                        event.prevent_default();
                        pasted.borrow_mut().push(text);
                    }
                }
            };
            listeners.extend(Listener::add(&document, "keydown", keys));
            listeners.extend(Listener::add(&document, "paste", pastes));
        }
        None => log::error!("no document: nothing can be pasted"),
    }
    Store {
        window: Arc::clone(window),
        pasted,
        let_through,
        said_read: false,
        said_write: false,
        said_secret: false,
        _listeners: listeners,
    }
}

/// Whether `key` is one the browser pastes with.
fn pastes(key: &KeyboardEvent) -> bool {
    let (name, command) = (key.key(), key.ctrl_key() || key.meta_key());
    (command && !key.alt_key() && is_letter('v', Some(&name), key.code() == "KeyV"))
        || (key.shift_key() && !command && name == "Insert")
}

impl Store {
    pub(super) fn text(&mut self) -> Option<String> {
        if !std::mem::replace(&mut self.said_read, true) {
            log::warn!(
                "a browser lets no page read the clipboard: tick.clipboard.text() is None here; \
                 a text field takes the player's own paste"
            );
        }
        None
    }

    pub(super) fn set_text(&mut self, text: &str, secret: bool) -> bool {
        if secret && !std::mem::replace(&mut self.said_secret, true) {
            log::warn!("a secret was copied as any text is: a page has no mark for one");
        }
        let clipboard = web_sys::window().map(|page| page.navigator().clipboard());
        // Undefined off a secure context, whatever the binding's type says.
        let Some(clipboard) = clipboard.filter(|clipboard| !clipboard.is_undefined()) else {
            if !std::mem::replace(&mut self.said_write, true) {
                log::warn!("nothing can be copied: a page writes the clipboard only over https");
            }
            return false;
        };
        let asked = JsFuture::from(clipboard.write_text(text));
        wasm_bindgen_futures::spawn_local(async move {
            if let Err(error) = asked.await {
                log::warn!("the browser refused a copy: {error:?}");
            }
        });
        true
    }

    /// What was pasted since the last call. Called at every event winit
    /// hands over, the paste's own key first: winit has read by then whether
    /// to prevent that key's default, so its rule goes back in place.
    pub(super) fn take_pasted(&mut self) -> Vec<String> {
        if self.let_through.replace(false) {
            self.window.set_prevent_default(true);
        }
        self.pasted.take()
    }
}

/// A listener on the page, removed when dropped.
struct Listener {
    target: EventTarget,
    event: &'static str,
    heard: Closure<dyn FnMut(Event)>,
}

impl Listener {
    /// `heard` on every `event` at `target`, before the listeners of what
    /// is inside it.
    fn add(
        target: &EventTarget,
        event: &'static str,
        heard: impl FnMut(Event) + 'static,
    ) -> Option<Self> {
        let heard = Closure::<dyn FnMut(Event)>::new(heard);
        let function = heard.as_ref().unchecked_ref();
        if let Err(error) = target.add_event_listener_with_callback_and_bool(event, function, true)
        {
            log::error!("could not listen to the page's {event} events: {error:?}");
            return None;
        }
        Some(Self {
            target: target.clone(),
            event,
            heard,
        })
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let function = self.heard.as_ref().unchecked_ref();
        // Nothing to do for a page that is going away.
        let _ = self
            .target
            .remove_event_listener_with_callback_and_bool(self.event, function, true);
    }
}
