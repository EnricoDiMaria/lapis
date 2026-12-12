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
//! # Event batching
//!
//! The protocol groups the state changes of a tool and terminates them with a `frame` event. The
//! state is accumulated and the winit events are emitted only on `frame`, so that e.g. a motion and
//! a pressure update delivered together produce a single `TouchPhase::Moved`.

use std::sync::atomic::{AtomicU64, Ordering};

use sctk::globals::GlobalData;
use sctk::reexports::client::backend::ObjectId;
use sctk::reexports::client::globals::{BindError, GlobalList};
use sctk::reexports::client::protocol::wl_seat::WlSeat;
use sctk::reexports::client::protocol::wl_surface::WlSurface;
use sctk::reexports::client::{
    delegate_dispatch, event_created_child, Connection, Dispatch, Proxy, QueueHandle,
};
use sctk::reexports::protocols::wp::tablet::zv2::client::zwp_tablet_manager_v2::ZwpTabletManagerV2;
use sctk::reexports::protocols::wp::tablet::zv2::client::zwp_tablet_pad_dial_v2::ZwpTabletPadDialV2;
use sctk::reexports::protocols::wp::tablet::zv2::client::zwp_tablet_pad_group_v2::{
    self, ZwpTabletPadGroupV2,
};
use sctk::reexports::protocols::wp::tablet::zv2::client::zwp_tablet_pad_ring_v2::ZwpTabletPadRingV2;
use sctk::reexports::protocols::wp::tablet::zv2::client::zwp_tablet_pad_strip_v2::ZwpTabletPadStripV2;
use sctk::reexports::protocols::wp::tablet::zv2::client::zwp_tablet_pad_v2::{
    self, Event as TabletPadEvent, ZwpTabletPadV2,
};
use sctk::reexports::protocols::wp::tablet::zv2::client::zwp_tablet_seat_v2::{
    self, Event as TabletSeatEvent, ZwpTabletSeatV2,
};
use sctk::reexports::protocols::wp::tablet::zv2::client::zwp_tablet_tool_v2::{
    Event as TabletToolEvent, ZwpTabletToolV2,
};
use sctk::reexports::protocols::wp::tablet::zv2::client::zwp_tablet_v2::{
    Event as TabletEvent, ZwpTabletV2,
};

use crate::dpi::LogicalPosition;
use crate::event::{Force, Touch, TouchPhase, WindowEvent};
use crate::platform_impl::wayland;
use crate::platform_impl::wayland::state::WinitState;
use crate::platform_impl::wayland::DeviceId;

pub use sctk::reexports::protocols::wp::tablet::zv2::client::zwp_tablet_seat_v2::ZwpTabletSeatV2 as TabletSeat;

/// Maximum value of the `pressure` event of the protocol.
const MAX_PRESSURE: f64 = 65_535.0;

/// Touch ids of tablet tools live in their own range, so they can never collide with the (small)
/// ids handed out by `wl_touch`.
static NEXT_TOOL_TOUCH_ID: AtomicU64 = AtomicU64::new(1 << 32);

/// The tablet manager global. A tablet seat is created for each `wl_seat`.
pub struct TabletState {
    manager: ZwpTabletManagerV2,
}

impl TabletState {
    pub fn new(
        globals: &GlobalList,
        queue_handle: &QueueHandle<WinitState>,
    ) -> Result<Self, BindError> {
        // Only version 1 is needed: the version 2 additions (dial) are not used.
        let manager = globals.bind(queue_handle, 1..=1, GlobalData)?;
        Ok(Self { manager })
    }

    pub fn get_tablet_seat(
        &self,
        seat: &WlSeat,
        queue_handle: &QueueHandle<WinitState>,
    ) -> TabletSeat {
        self.manager.get_tablet_seat(seat, queue_handle, seat.clone())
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
    /// Id used for the generated touch events.
    touch_id: u64,
}

impl TabletToolState {
    fn new(seat_id: ObjectId) -> Self {
        Self {
            seat_id,
            surface: None,
            location: LogicalPosition::new(0.0, 0.0),
            pressure: 0.0,
            down: false,
            pending_down: false,
            pending_up: false,
            dirty: false,
            touch_id: NEXT_TOOL_TOUCH_ID.fetch_add(1, Ordering::Relaxed),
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
        _qhandle: &QueueHandle<WinitState>,
    ) {
        match event {
            TabletSeatEvent::ToolAdded { id } => {
                state.tablet_tools.insert(id.id(), TabletToolState::new(seat.id()));
            },
            // Tablets and pads are only announced; their user data (`()`) is attached by
            // `event_created_child` below and they are destroyed on their `removed` event.
            TabletSeatEvent::TabletAdded { .. } | TabletSeatEvent::PadAdded { .. } => (),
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
        _state: &mut WinitState,
        proxy: &ZwpTabletPadV2,
        event: <ZwpTabletPadV2 as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qhandle: &QueueHandle<WinitState>,
    ) {
        if let TabletPadEvent::Removed = event {
            proxy.destroy();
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
            TabletToolEvent::ProximityIn { surface, .. } => {
                tool.surface = Some(surface);
                tool.down = false;
                tool.pending_down = false;
                tool.pending_up = false;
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
            TabletToolEvent::Frame { .. } => flush_tool(state, &tool_id),
            TabletToolEvent::ProximityOut => {
                // Normally `up` precedes this, but a tool leaving while in contact must not
                // leave the touch dangling.
                if tool.down || tool.pending_down {
                    emit_touch(state, &tool_id, TouchPhase::Cancelled);
                }
                if let Some(tool) = state.tablet_tools.get_mut(&tool_id) {
                    tool.down = false;
                    tool.pending_down = false;
                    tool.pending_up = false;
                    tool.dirty = false;
                    tool.surface = None;
                }
            },
            TabletToolEvent::Removed => {
                if tool.down {
                    emit_touch(state, &tool_id, TouchPhase::Cancelled);
                }
                state.tablet_tools.remove(&tool_id);
                proxy.destroy();
            },
            _ => (),
        }
    }
}

/// Emit the winit events for the state accumulated since the previous `frame`.
fn flush_tool(state: &mut WinitState, tool_id: &ObjectId) {
    let Some(tool) = state.tablet_tools.get_mut(tool_id) else { return };

    let pending_down = std::mem::take(&mut tool.pending_down);
    let pending_up = std::mem::take(&mut tool.pending_up);
    let dirty = std::mem::take(&mut tool.dirty);

    // Phase sequence of this frame: Started, then Moved, then Ended.
    let mut phases = [None; 3];
    if pending_down {
        tool.down = true;
        phases[0] = Some(TouchPhase::Started);
    } else if tool.down && dirty {
        phases[1] = Some(TouchPhase::Moved);
    }
    if pending_up && tool.down {
        tool.down = false;
        phases[2] = Some(TouchPhase::Ended);
    }

    for phase in phases.into_iter().flatten() {
        emit_touch(state, tool_id, phase);
    }
}

fn emit_touch(state: &mut WinitState, tool_id: &ObjectId, phase: TouchPhase) {
    let Some(tool) = state.tablet_tools.get(tool_id) else { return };
    let Some(surface) = tool.surface.as_ref() else { return };

    let window_id = wayland::make_wid(surface);
    let scale_factor = match state.windows.get_mut().get(&window_id) {
        Some(window) => window.lock().unwrap().scale_factor(),
        None => return,
    };

    let touch = Touch {
        device_id: crate::event::DeviceId(crate::platform_impl::DeviceId::Wayland(DeviceId)),
        phase,
        location: tool.location.to_physical(scale_factor),
        force: Some(Force::Normalized(tool.pressure)),
        id: tool.touch_id,
    };

    state.events_sink.push_window_event(WindowEvent::Touch(touch), window_id);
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
