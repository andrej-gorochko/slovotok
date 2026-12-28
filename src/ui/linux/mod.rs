use std::cell::RefCell;
use std::rc::Rc;

pub mod import;
pub mod overlay;
pub mod settings;
pub mod tray;

thread_local! {
    static WAKE_CB: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
}

pub fn install_wake_callback(cb: impl Fn() + 'static) {
    WAKE_CB.with(|slot| {
        *slot.borrow_mut() = Some(Rc::new(cb));
    });
}

pub fn clear_wake_callback() {
    WAKE_CB.with(|slot| {
        *slot.borrow_mut() = None;
    });
}

/// Thread-safe handle that schedules the coordinator wake callback on the GLib main loop.
#[derive(Clone, Copy, Debug, Default)]
pub struct WakeHandle;

impl WakeHandle {
    pub fn post(self) {
        gtk4::glib::MainContext::default().invoke(|| {
            let cb = WAKE_CB.with(|slot| slot.borrow().clone());
            if let Some(cb) = cb {
                cb();
            }
        });
    }
}
