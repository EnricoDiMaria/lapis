//! Native Wayland tablet input (`zwp_tablet_v2`).
//!
//! The tablet protocol is independent from `wl_pointer`/`wl_touch`: once a client binds it, the
//! compositor delivers stylus events through it. Winit 0.30 has no dedicated pen event, so the
//! tip contact is translated into [`WindowEvent::Touch`] carrying [`Force::Normalized`] pressure.
//! Applications built on `egui-winit` receive stylus coordinates and pressure that way.
//!
//! # Object lifecycle
//!
//! `wayland-client` keeps the user data of a protocol object alive until the object is destroyed,
//! independently of whether a proxy handle is held, so tablets and pads do not need to be stored.
//! Several interfaces here *create* objects through events (`tablet_added`, `tool_added`,
//! `pad_added`, `group`, `ring`, `strip`, `dial`). For those, `Dispatch::event_created_child` MUST
//! be overridden, otherwise wayland-client panics inside the C callback, which aborts the process.
//!
//! # Cursor
//!
//! A tablet tool does not use the `wl_pointer` cursor: the compositor draws whatever the client
//! sets with `zwp_tablet_tool_v2.set_cursor` (or the `wp_cursor_shape_v1` tablet tool device)
//! using the serial of `proximity_in`, and falls back to a compositor default otherwise (nothing
//! at all on Hyprland, a cross on KWin). Every tool therefore owns a [`TabletToolCursor`], which is
//! registered on the window the tool is in proximity of, so that `Window::set_cursor`,
//! `Window::set_cursor_visible` and custom cursors reach the tool just like they reach pointers.
//!
//! Named icons need `wp_cursor_shape_v1`; custom cursors and hiding work on any compositor.
//!
//! # Buttons
//!
//! Winit 0.30 has no event for stylus or pad buttons, so they are reported as key presses of
//! otherwise unused function keys, through [`WindowEvent::KeyboardInput`]. Applications that
//! bind shortcuts to keys (like egui-based ones) can then bind them without any further support,
//! and regular keyboard input is not affected.
//!
//! | Source                               | Key           |
//! |--------------------------------------|---------------|
//! | Pad button 1–12 (ExpressKeys)        | `F13`–`F24`   |
//! | Stylus button 1 (`BTN_STYLUS`)       | `F25`         |
//! | Stylus button 2 (`BTN_STYLUS2`)      | `F26`         |
//! | Stylus button 3 (`BTN_STYLUS3`)      | `F27`         |
//! | Eraser end in proximity              | `F28`         |
//!
//! Buttons still held when the pad or the tool loses its surface are released, so no key stays
//! stuck.
//!
//! # Event batching
//!
//! The protocol groups the state changes of a tool and terminates them with a `frame` event. The
//! state is accumulated and the winit events are emitted only on `frame`, so that e.g. a motion and
//! a pressure update delivered together produce a single `TouchPhase::Moved`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use ahash::AHashMap;
use sctk::globals::GlobalData;
use sctk::reexports::client::backend::ObjectId;
use sctk::reexports::client::globals::{BindError, GlobalList};
use sctk::reexports::client::protocol::wl_seat::WlSeat;
use sctk::reexports::client::protocol::wl_surface::WlSurface;
use sctk::reexports::client::{
    delegate_dispatch, event_created_child, Connection, Dispatch, Proxy, QueueHandle, WEnum,
};
use sctk::reexports::protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::{
    Shape, WpCursorShapeDeviceV1,
};
use sctk::reexports::protocols::wp::cursor_shape::v1::client::wp_cursor_shape_manager_v1::WpCursorShapeManagerV1;
use sctk::reexports::protocols::wp::tablet::zv2::client::zwp_tablet_manager_v2::ZwpTabletManagerV2;
use sctk::reexports::protocols::wp::tablet::zv2::client::zwp_tablet_pad_dial_v2::ZwpTabletPadDialV2;
use sctk::reexports::protocols::wp::tablet::zv2::client::zwp_tablet_pad_group_v2::{
    self, ZwpTabletPadGroupV2,
};
use sctk::reexports::protocols::wp::tablet::zv2::client::zwp_tablet_pad_ring_v2::ZwpTabletPadRingV2;
use sctk::reexports::protocols::wp::tablet::zv2::client::zwp_tablet_pad_strip_v2::ZwpTabletPadStripV2;
use sctk::reexports::protocols::wp::tablet::zv2::client::zwp_tablet_pad_v2::{
    self, ButtonState as PadButtonState, Event as TabletPadEvent, ZwpTabletPadV2,
};
use sctk::reexports::protocols::wp::tablet::zv2::client::zwp_tablet_seat_v2::{
    self, Event as TabletSeatEvent, ZwpTabletSeatV2,
};
use sctk::reexports::protocols::wp::tablet::zv2::client::zwp_tablet_tool_v2::{
    ButtonState as ToolButtonState, Event as TabletToolEvent, Type as ToolType, ZwpTabletToolV2,
};
use sctk::reexports::protocols::wp::tablet::zv2::client::zwp_tablet_v2::{
    Event as TabletEvent, ZwpTabletV2,
};
use sctk::reexports::protocols::wp::viewporter::client::wp_viewport::WpViewport;

use crate::dpi::{LogicalPosition, PhysicalSize};
use crate::event::{ElementState, Force, KeyEvent, Touch, TouchPhase, WindowEvent};
use crate::keyboard::{Key, KeyCode, KeyLocation, NamedKey, PhysicalKey};
use crate::platform_impl::wayland;
use crate::platform_impl::wayland::state::WinitState;
use crate::platform_impl::wayland::types::cursor::CustomCursor;
use crate::platform_impl::wayland::DeviceId;
use crate::platform_impl::{KeyEventExtra, WindowId};
use crate::window::CursorIcon;

pub use sctk::reexports::protocols::wp::tablet::zv2::client::zwp_tablet_seat_v2::ZwpTabletSeatV2 as TabletSeat;

/// Maximum value of the `pressure` event of the protocol.
const MAX_PRESSURE: f64 = 65_535.0;

/// Touch ids of tablet tools live in their own range, so they can never collide with the (small)
/// ids handed out by `wl_touch`.
static NEXT_TOOL_TOUCH_ID: AtomicU64 = AtomicU64::new(1 << 32);

/// The tablet manager global. A tablet seat is created for each `wl_seat`.
pub struct TabletState {
    manager: ZwpTabletManagerV2,
    /// Used to set named cursors on tablet tools, when the compositor supports it.
    cursor_shape_manager: Option<WpCursorShapeManagerV1>,
    /// State of the pads, by pad object.
    pads: AHashMap<ObjectId, TabletPadState>,
}

impl TabletState {
    pub fn new(
        globals: &GlobalList,
        queue_handle: &QueueHandle<WinitState>,
    ) -> Result<Self, BindError> {
        // Only version 1 is needed: the version 2 additions (dial) are not used.
        let manager = globals.bind(queue_handle, 1..=1, GlobalData)?;
        let cursor_shape_manager = globals.bind(queue_handle, 1..=1, GlobalData).ok();
        Ok(Self { manager, cursor_shape_manager, pads: AHashMap::default() })
    }

    pub fn get_tablet_seat(
        &self,
        seat: &WlSeat,
        queue_handle: &QueueHandle<WinitState>,
    ) -> TabletSeat {
        self.manager.get_tablet_seat(seat, queue_handle, seat.clone())
    }
}

/// The function key reported for button number `n` (`13..=27` for `F13..=F27`).
fn function_key(n: u8) -> Option<(KeyCode, NamedKey)> {
    Some(match n {
        13 => (KeyCode::F13, NamedKey::F13),
        14 => (KeyCode::F14, NamedKey::F14),
        15 => (KeyCode::F15, NamedKey::F15),
        16 => (KeyCode::F16, NamedKey::F16),
        17 => (KeyCode::F17, NamedKey::F17),
        18 => (KeyCode::F18, NamedKey::F18),
        19 => (KeyCode::F19, NamedKey::F19),
        20 => (KeyCode::F20, NamedKey::F20),
        21 => (KeyCode::F21, NamedKey::F21),
        22 => (KeyCode::F22, NamedKey::F22),
        23 => (KeyCode::F23, NamedKey::F23),
        24 => (KeyCode::F24, NamedKey::F24),
        25 => (KeyCode::F25, NamedKey::F25),
        26 => (KeyCode::F26, NamedKey::F26),
        27 => (KeyCode::F27, NamedKey::F27),
        28 => (KeyCode::F28, NamedKey::F28),
        _ => return None,
    })
}

/// Function key for the pad button with the given (zero based) index.
fn pad_button_key(button: u32) -> Option<u8> {
    (button < 12).then(|| 13 + button as u8)
}

/// Function key for the given evdev code of a stylus button.
fn stylus_button_key(code: u32) -> Option<u8> {
    const BTN_STYLUS3: u32 = 0x149;
    const BTN_STYLUS: u32 = 0x14b;
    const BTN_STYLUS2: u32 = 0x14c;
    match code {
        BTN_STYLUS => Some(25),
        BTN_STYLUS2 => Some(26),
        BTN_STYLUS3 => Some(27),
        _ => None,
    }
}

/// Held while the eraser end of a stylus is in proximity.
const ERASER_KEY: u8 = 28;

/// Report a press or release of function key `n` to the window.
fn push_function_key(state: &mut WinitState, window_id: WindowId, n: u8, pressed: bool) {
    if !state.windows.get_mut().contains_key(&window_id) {
        return;
    }
    let Some((code, named)) = function_key(n) else { return };

    let key = Key::Named(named);
    let event = KeyEvent {
        physical_key: PhysicalKey::Code(code),
        logical_key: key.clone(),
        text: None,
        location: KeyLocation::Standard,
        state: if pressed { ElementState::Pressed } else { ElementState::Released },
        repeat: false,
        platform_specific: KeyEventExtra { text_with_all_modifiers: None, key_without_modifiers: key },
    };
    let device_id = crate::event::DeviceId(crate::platform_impl::DeviceId::Wayland(DeviceId));
    // Must not be synthetic: consumers ignore synthetic presses.
    state
        .events_sink
        .push_window_event(WindowEvent::KeyboardInput { device_id, event, is_synthetic: false }, window_id);
}

/// State of a tablet pad.
#[derive(Default)]
struct TabletPadState {
    /// Surface the pad is focused on.
    surface: Option<WlSurface>,
    /// Function keys currently held.
    held: Vec<u8>,
}

/// The window the buttons of a pad are reported to.
fn pad_window(state: &mut WinitState, pad_id: &ObjectId) -> Option<WindowId> {
    let surface = state.tablet_state.as_ref()?.pads.get(pad_id)?.surface.clone();
    match surface {
        Some(surface) => Some(wayland::make_wid(&surface)),
        // Not every compositor reports the focus of the pad; with a single window it is obvious.
        None => {
            let windows = state.windows.get_mut();
            (windows.len() == 1).then(|| *windows.keys().next().unwrap())
        },
    }
}

/// Release all the buttons of a pad that are still held.
fn release_pad(state: &mut WinitState, pad_id: &ObjectId) {
    let Some(window_id) = pad_window(state, pad_id) else { return };
    let held = match state.tablet_state.as_mut().and_then(|tablet| tablet.pads.get_mut(pad_id)) {
        Some(pad) => std::mem::take(&mut pad.held),
        None => return,
    };
    for key in held {
        push_function_key(state, window_id, key, false);
    }
}

/// The cursor of a tablet tool.
///
/// Shared (through [`Arc`]/`Weak`) between the tool state and the window the tool hovers.
pub(crate) struct TabletToolCursor {
    tool: ZwpTabletToolV2,
    /// Sets named cursors, present when `wp_cursor_shape_v1` is supported.
    shape_device: Option<WpCursorShapeDeviceV1>,
    /// Surface used for custom cursors.
    surface: WlSurface,
    viewport: Option<WpViewport>,
    /// Serial of the last `proximity_in`; `None` while the tool is out of proximity.
    serial: Mutex<Option<u32>>,
}

impl TabletToolCursor {
    fn set_serial(&self, serial: Option<u32>) {
        *self.serial.lock().unwrap() = serial;
    }

    fn serial(&self) -> Option<u32> {
        *self.serial.lock().unwrap()
    }

    /// Show a named cursor.
    pub(crate) fn set_named(&self, icon: CursorIcon) {
        let Some(serial) = self.serial() else { return };
        match &self.shape_device {
            Some(device) => device.set_shape(serial, cursor_icon_to_shape(icon)),
            None => tracing::debug!(
                "wp_cursor_shape_v1 is not available, can't show {icon:?} on the tablet tool"
            ),
        }
    }

    /// Show a custom cursor.
    pub(crate) fn set_custom(&self, cursor: &CustomCursor, scale: f64) {
        let Some(serial) = self.serial() else { return };

        let (hotspot_x, hotspot_y) = if let Some(viewport) = &self.viewport {
            let size = PhysicalSize::new(cursor.w, cursor.h).to_logical::<i32>(scale);
            viewport.set_destination(size.width.max(1), size.height.max(1));
            let hotspot = crate::dpi::PhysicalPosition::new(cursor.hotspot_x, cursor.hotspot_y)
                .to_logical::<i32>(scale);
            (hotspot.x, hotspot.y)
        } else {
            let buffer_scale = scale.round().max(1.0) as i32;
            self.surface.set_buffer_scale(buffer_scale);
            (cursor.hotspot_x / buffer_scale, cursor.hotspot_y / buffer_scale)
        };

        self.surface.attach(Some(cursor.buffer.wl_buffer()), 0, 0);
        self.surface.damage_buffer(0, 0, cursor.w, cursor.h);
        self.surface.commit();
        self.tool.set_cursor(serial, Some(&self.surface), hotspot_x, hotspot_y);
    }

    /// Hide the cursor.
    pub(crate) fn hide(&self) {
        let Some(serial) = self.serial() else { return };
        self.tool.set_cursor(serial, None, 0, 0);
    }
}

impl Drop for TabletToolCursor {
    fn drop(&mut self) {
        if let Some(device) = self.shape_device.take() {
            device.destroy();
        }
        if let Some(viewport) = self.viewport.take() {
            viewport.destroy();
        }
        self.surface.destroy();
    }
}

fn cursor_icon_to_shape(icon: CursorIcon) -> Shape {
    match icon {
        CursorIcon::Default => Shape::Default,
        CursorIcon::ContextMenu => Shape::ContextMenu,
        CursorIcon::Help => Shape::Help,
        CursorIcon::Pointer => Shape::Pointer,
        CursorIcon::Progress => Shape::Progress,
        CursorIcon::Wait => Shape::Wait,
        CursorIcon::Cell => Shape::Cell,
        CursorIcon::Crosshair => Shape::Crosshair,
        CursorIcon::Text => Shape::Text,
        CursorIcon::VerticalText => Shape::VerticalText,
        CursorIcon::Alias => Shape::Alias,
        CursorIcon::Copy => Shape::Copy,
        CursorIcon::Move => Shape::Move,
        CursorIcon::NoDrop => Shape::NoDrop,
        CursorIcon::NotAllowed => Shape::NotAllowed,
        CursorIcon::Grab => Shape::Grab,
        CursorIcon::Grabbing => Shape::Grabbing,
        CursorIcon::EResize => Shape::EResize,
        CursorIcon::NResize => Shape::NResize,
        CursorIcon::NeResize => Shape::NeResize,
        CursorIcon::NwResize => Shape::NwResize,
        CursorIcon::SResize => Shape::SResize,
        CursorIcon::SeResize => Shape::SeResize,
        CursorIcon::SwResize => Shape::SwResize,
        CursorIcon::WResize => Shape::WResize,
        CursorIcon::EwResize => Shape::EwResize,
        CursorIcon::NsResize => Shape::NsResize,
        CursorIcon::NeswResize => Shape::NeswResize,
        CursorIcon::NwseResize => Shape::NwseResize,
        CursorIcon::ColResize => Shape::ColResize,
        CursorIcon::RowResize => Shape::RowResize,
        CursorIcon::AllScroll => Shape::AllScroll,
        CursorIcon::ZoomIn => Shape::ZoomIn,
        CursorIcon::ZoomOut => Shape::ZoomOut,
        _ => Shape::Default,
    }
}

/// Current state for one physical tool.
pub(crate) struct TabletToolState {
    pub(super) seat_id: ObjectId,
    /// Surface the tool is currently in proximity of.
    surface: Option<WlSurface>,
    /// Surface-local position in logical pixels.
    location: LogicalPosition<f64>,
    /// Pressure in the `0.0..=1.0` range.
    pressure: f64,
    /// Whether the tip is in contact, as of the last `frame`.
    down: bool,
    /// A `down` was received since the last `frame`.
    pending_down: bool,
    /// An `up` was received since the last `frame`.
    pending_up: bool,
    /// Position or pressure changed since the last `frame`.
    dirty: bool,
    /// A `proximity_in` was received since the last `frame`.
    pending_enter: bool,
    /// Id used for the generated touch events.
    touch_id: u64,
    /// The cursor shown for the tool.
    cursor: Arc<TabletToolCursor>,
    /// Function keys of the stylus buttons currently held.
    held_keys: Vec<u8>,
    /// This tool is the eraser end of a stylus.
    eraser: bool,
}

impl TabletToolState {
    fn new(seat_id: ObjectId, cursor: Arc<TabletToolCursor>) -> Self {
        Self {
            seat_id,
            surface: None,
            location: LogicalPosition::new(0.0, 0.0),
            pressure: 0.0,
            down: false,
            pending_down: false,
            pending_up: false,
            dirty: false,
            pending_enter: false,
            touch_id: NEXT_TOOL_TOUCH_ID.fetch_add(1, Ordering::Relaxed),
            cursor,
            held_keys: Vec::new(),
            eraser: false,
        }
    }
}

impl Dispatch<ZwpTabletManagerV2, GlobalData, WinitState> for TabletState {
    fn event(
        _state: &mut WinitState,
        _proxy: &ZwpTabletManagerV2,
        _event: <ZwpTabletManagerV2 as Proxy>::Event,
        _data: &GlobalData,
        _conn: &Connection,
        _qhandle: &QueueHandle<WinitState>,
    ) {
        // The manager has no events.
    }
}

impl Dispatch<ZwpTabletSeatV2, WlSeat, WinitState> for TabletState {
    fn event(
        state: &mut WinitState,
        _proxy: &ZwpTabletSeatV2,
        event: <ZwpTabletSeatV2 as Proxy>::Event,
        seat: &WlSeat,
        _conn: &Connection,
        qhandle: &QueueHandle<WinitState>,
    ) {
        match event {
            TabletSeatEvent::ToolAdded { id } => {
                let shape_device = state
                    .tablet_state
                    .as_ref()
                    .and_then(|tablet| tablet.cursor_shape_manager.as_ref())
                    .map(|manager| manager.get_tablet_tool_v2(&id, qhandle, GlobalData));
                let surface = state.compositor_state.create_surface(qhandle);
                let viewport = state
                    .viewporter_state
                    .as_ref()
                    .map(|viewporter| viewporter.get_viewport(&surface, qhandle));
                let cursor = Arc::new(TabletToolCursor {
                    tool: id.clone(),
                    shape_device,
                    surface,
                    viewport,
                    serial: Mutex::new(None),
                });
                state.tablet_tools.insert(id.id(), TabletToolState::new(seat.id(), cursor));
            },
            TabletSeatEvent::PadAdded { id } => {
                if let Some(tablet) = state.tablet_state.as_mut() {
                    tablet.pads.insert(id.id(), TabletPadState::default());
                }
            },
            // Tablets are only announced; their user data (`()`) is attached by
            // `event_created_child` below and they are destroyed on their `removed` event.
            TabletSeatEvent::TabletAdded { .. } => (),
            _ => (),
        }
    }

    // Every event of this interface creates an object, so user data must be provided for all.
    event_created_child!(WinitState, ZwpTabletSeatV2, [
        zwp_tablet_seat_v2::EVT_TABLET_ADDED_OPCODE => (ZwpTabletV2, ()),
        zwp_tablet_seat_v2::EVT_TOOL_ADDED_OPCODE => (ZwpTabletToolV2, ()),
        zwp_tablet_seat_v2::EVT_PAD_ADDED_OPCODE => (ZwpTabletPadV2, ()),
    ]);
}

impl Dispatch<ZwpTabletV2, (), WinitState> for TabletState {
    fn event(
        _state: &mut WinitState,
        proxy: &ZwpTabletV2,
        event: <ZwpTabletV2 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qhandle: &QueueHandle<WinitState>,
    ) {
        if let TabletEvent::Removed = event {
            proxy.destroy();
        }
    }
}

impl Dispatch<ZwpTabletPadV2, (), WinitState> for TabletState {
    fn event(
        state: &mut WinitState,
        proxy: &ZwpTabletPadV2,
        event: <ZwpTabletPadV2 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qhandle: &QueueHandle<WinitState>,
    ) {
        let pad_id = proxy.id();
        match event {
            TabletPadEvent::Enter { surface, .. } => {
                if let Some(pad) = state.tablet_state.as_mut().and_then(|t| t.pads.get_mut(&pad_id))
                {
                    pad.surface = Some(surface);
                }
            },
            TabletPadEvent::Leave { .. } => {
                release_pad(state, &pad_id);
                if let Some(pad) = state.tablet_state.as_mut().and_then(|t| t.pads.get_mut(&pad_id))
                {
                    pad.surface = None;
                }
            },
            TabletPadEvent::Button { button, state: button_state, .. } => {
                let Some(key) = pad_button_key(button) else { return };
                let pressed = button_state == WEnum::Value(PadButtonState::Pressed);
                let Some(window_id) = pad_window(state, &pad_id) else { return };
                if let Some(pad) = state.tablet_state.as_mut().and_then(|t| t.pads.get_mut(&pad_id))
                {
                    if pressed {
                        if !pad.held.contains(&key) {
                            pad.held.push(key);
                        }
                    } else {
                        pad.held.retain(|held| *held != key);
                    }
                }
                push_function_key(state, window_id, key, pressed);
            },
            TabletPadEvent::Removed => {
                release_pad(state, &pad_id);
                if let Some(tablet) = state.tablet_state.as_mut() {
                    tablet.pads.remove(&pad_id);
                }
                proxy.destroy();
            },
            _ => (),
        }
    }

    // The pad announces its button groups with the `group` event, which creates an object.
    event_created_child!(WinitState, ZwpTabletPadV2, [
        zwp_tablet_pad_v2::EVT_GROUP_OPCODE => (ZwpTabletPadGroupV2, ()),
    ]);
}

impl Dispatch<ZwpTabletPadGroupV2, (), WinitState> for TabletState {
    fn event(
        _state: &mut WinitState,
        _proxy: &ZwpTabletPadGroupV2,
        _event: <ZwpTabletPadGroupV2 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qhandle: &QueueHandle<WinitState>,
    ) {
        // Pad buttons, rings, strips and dials are not exposed by winit.
    }

    // A group announces its rings, strips and dials with events that create objects.
    event_created_child!(WinitState, ZwpTabletPadGroupV2, [
        zwp_tablet_pad_group_v2::EVT_RING_OPCODE => (ZwpTabletPadRingV2, ()),
        zwp_tablet_pad_group_v2::EVT_STRIP_OPCODE => (ZwpTabletPadStripV2, ()),
        zwp_tablet_pad_group_v2::EVT_DIAL_OPCODE => (ZwpTabletPadDialV2, ()),
    ]);
}

impl Dispatch<ZwpTabletPadRingV2, (), WinitState> for TabletState {
    fn event(
        _state: &mut WinitState,
        _proxy: &ZwpTabletPadRingV2,
        _event: <ZwpTabletPadRingV2 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qhandle: &QueueHandle<WinitState>,
    ) {
    }
}

impl Dispatch<ZwpTabletPadStripV2, (), WinitState> for TabletState {
    fn event(
        _state: &mut WinitState,
        _proxy: &ZwpTabletPadStripV2,
        _event: <ZwpTabletPadStripV2 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qhandle: &QueueHandle<WinitState>,
    ) {
    }
}

impl Dispatch<ZwpTabletPadDialV2, (), WinitState> for TabletState {
    fn event(
        _state: &mut WinitState,
        _proxy: &ZwpTabletPadDialV2,
        _event: <ZwpTabletPadDialV2 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qhandle: &QueueHandle<WinitState>,
    ) {
    }
}

impl Dispatch<ZwpTabletToolV2, (), WinitState> for TabletState {
    fn event(
        state: &mut WinitState,
        proxy: &ZwpTabletToolV2,
        event: <ZwpTabletToolV2 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qhandle: &QueueHandle<WinitState>,
    ) {
        let tool_id = proxy.id();

        // The tool is not tracked (e.g. its seat was removed): only the destruction matters.
        let Some(tool) = state.tablet_tools.get_mut(&tool_id) else {
            if let TabletToolEvent::Removed = event {
                proxy.destroy();
            }
            return;
        };

        match event {
            // Sent once, when the compositor announces the tool.
            TabletToolEvent::Type { tool_type } => {
                tool.eraser = tool_type == WEnum::Value(ToolType::Eraser);
            },
            TabletToolEvent::ProximityIn { serial, surface, .. } => {
                tool.surface = Some(surface.clone());
                tool.down = false;
                tool.pending_down = false;
                tool.pending_up = false;
                tool.pending_enter = true;

                // The cursor can only be set with the serial of this event. Registering the tool
                // on the window also applies the window's current cursor right away.
                tool.cursor.set_serial(Some(serial));
                let cursor = Arc::downgrade(&tool.cursor);
                let window_id = wayland::make_wid(&surface);
                if let Some(window) = state.windows.get_mut().get(&window_id) {
                    window.lock().unwrap().tablet_tool_entered(cursor);
                }
            },
            TabletToolEvent::Motion { x, y } => {
                tool.location = LogicalPosition::new(x, y);
                tool.dirty = true;
            },
            TabletToolEvent::Pressure { pressure } => {
                tool.pressure = (pressure as f64).min(MAX_PRESSURE) / MAX_PRESSURE;
                tool.dirty = true;
            },
            TabletToolEvent::Down { .. } => {
                tool.pending_down = true;
                tool.pending_up = false;
            },
            TabletToolEvent::Up => {
                tool.pending_up = true;
            },
            TabletToolEvent::Button { button, state: button_state, .. } => {
                if let (Some(key), Some(surface)) =
                    (stylus_button_key(button), tool.surface.clone())
                {
                    let pressed = button_state == WEnum::Value(ToolButtonState::Pressed);
                    if pressed {
                        if !tool.held_keys.contains(&key) {
                            tool.held_keys.push(key);
                        }
                    } else {
                        tool.held_keys.retain(|held| *held != key);
                    }
                    push_function_key(state, wayland::make_wid(&surface), key, pressed);
                }
            },
            TabletToolEvent::Frame { .. } => flush_tool(state, &tool_id),
            TabletToolEvent::ProximityOut => leave_surface(state, &tool_id),
            TabletToolEvent::Removed => {
                leave_surface(state, &tool_id);
                // Dropping the state destroys the cursor objects of the tool.
                state.tablet_tools.remove(&tool_id);
                proxy.destroy();
            },
            _ => (),
        }
    }
}

/// What to report to the window for a tool.
enum ToolEvent {
    Touch(TouchPhase),
    CursorEntered,
    CursorMoved,
    CursorLeft,
}

/// Emit the winit events for the state accumulated since the previous `frame`.
///
/// While the tip is in contact the tool is reported as a touch; while it only hovers, it is
/// reported as a cursor, so that applications can react to what is under the pen (for instance by
/// changing the cursor icon).
fn flush_tool(state: &mut WinitState, tool_id: &ObjectId) {
    let Some(tool) = state.tablet_tools.get_mut(tool_id) else { return };

    let entered = std::mem::take(&mut tool.pending_enter);
    let pending_down = std::mem::take(&mut tool.pending_down);
    let pending_up = std::mem::take(&mut tool.pending_up);
    let dirty = std::mem::take(&mut tool.dirty);

    let mut events = Vec::with_capacity(4);
    if entered {
        events.push(ToolEvent::CursorEntered);
    }

    // Phase sequence of this frame: Started, then Moved, then Ended.
    if pending_down {
        tool.down = true;
        events.push(ToolEvent::Touch(TouchPhase::Started));
    } else if tool.down && dirty {
        events.push(ToolEvent::Touch(TouchPhase::Moved));
    }
    let ended = pending_up && tool.down;
    if ended {
        tool.down = false;
        events.push(ToolEvent::Touch(TouchPhase::Ended));
    }

    // Hovering (or just lifted).
    if !tool.down && (entered || dirty || ended) {
        events.push(ToolEvent::CursorMoved);
    }

    // Before the other events, so the first contact already erases. Released with the
    // stylus buttons when the tool leaves.
    if entered && tool.eraser && !tool.held_keys.contains(&ERASER_KEY) {
        if let Some(surface) = tool.surface.clone() {
            tool.held_keys.push(ERASER_KEY);
            push_function_key(state, wayland::make_wid(&surface), ERASER_KEY, true);
        }
    }

    for event in events {
        emit(state, tool_id, event);
    }
}

/// The tool left the surface it was in proximity of (or is going away).
fn leave_surface(state: &mut WinitState, tool_id: &ObjectId) {
    let Some(tool) = state.tablet_tools.get_mut(tool_id) else { return };
    let Some(surface) = tool.surface.clone() else { return };

    // Normally `up` precedes this, but a tool leaving while in contact must not leave the touch
    // dangling.
    let was_down = tool.down || tool.pending_down;
    let held_keys = std::mem::take(&mut tool.held_keys);
    // `cursor_entered` was only reported once the first `frame` after `proximity_in` arrived.
    let reported_enter = !tool.pending_enter;

    // Don't leave stylus buttons stuck.
    for key in held_keys {
        push_function_key(state, wayland::make_wid(&surface), key, false);
    }
    if was_down {
        emit(state, tool_id, ToolEvent::Touch(TouchPhase::Cancelled));
    }
    if reported_enter {
        emit(state, tool_id, ToolEvent::CursorLeft);
    }

    let Some(tool) = state.tablet_tools.get_mut(tool_id) else { return };
    tool.down = false;
    tool.pending_down = false;
    tool.pending_up = false;
    tool.pending_enter = false;
    tool.dirty = false;
    tool.surface = None;
    tool.cursor.set_serial(None);

    let cursor = Arc::downgrade(&tool.cursor);
    let window_id = wayland::make_wid(&surface);
    if let Some(window) = state.windows.get_mut().get(&window_id) {
        window.lock().unwrap().tablet_tool_left(&cursor);
    }
}

fn emit(state: &mut WinitState, tool_id: &ObjectId, event: ToolEvent) {
    let Some(tool) = state.tablet_tools.get(tool_id) else { return };
    let Some(surface) = tool.surface.as_ref() else { return };

    let window_id = wayland::make_wid(surface);
    let scale_factor = match state.windows.get_mut().get(&window_id) {
        Some(window) => window.lock().unwrap().scale_factor(),
        None => return,
    };

    let device_id = crate::event::DeviceId(crate::platform_impl::DeviceId::Wayland(DeviceId));
    let position = tool.location.to_physical(scale_factor);
    let event = match event {
        ToolEvent::Touch(phase) => WindowEvent::Touch(Touch {
            device_id,
            phase,
            location: position,
            force: Some(Force::Normalized(tool.pressure)),
            id: tool.touch_id,
        }),
        ToolEvent::CursorEntered => WindowEvent::CursorEntered { device_id },
        ToolEvent::CursorMoved => WindowEvent::CursorMoved { device_id, position },
        ToolEvent::CursorLeft => WindowEvent::CursorLeft { device_id },
    };

    state.events_sink.push_window_event(event, window_id);
}

delegate_dispatch!(WinitState: [ZwpTabletManagerV2: GlobalData] => TabletState);
delegate_dispatch!(WinitState: [ZwpTabletSeatV2: WlSeat] => TabletState);
delegate_dispatch!(WinitState: [ZwpTabletV2: ()] => TabletState);
delegate_dispatch!(WinitState: [ZwpTabletPadV2: ()] => TabletState);
delegate_dispatch!(WinitState: [ZwpTabletPadGroupV2: ()] => TabletState);
delegate_dispatch!(WinitState: [ZwpTabletPadRingV2: ()] => TabletState);
delegate_dispatch!(WinitState: [ZwpTabletPadStripV2: ()] => TabletState);
delegate_dispatch!(WinitState: [ZwpTabletPadDialV2: ()] => TabletState);
delegate_dispatch!(WinitState: [ZwpTabletToolV2: ()] => TabletState);
