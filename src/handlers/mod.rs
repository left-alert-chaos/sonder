mod compositor;
mod xdg_shell;

use crate::Sonder;

use smithay::{
    input::{
        dnd::{DnDGrab, DndGrabHandler, GrabType, Source},
        pointer::Focus,
        Seat,
        SeatHandler,
        SeatState,
    },
    reexports::wayland_server::{
        Resource,
        protocol::wl_surface::WlSurface,
    },
    utils::Serial,
    wayland::{
        output::OutputHandler,
        selection::{
            SelectionHandler,
            data_device::{
                DataDeviceHandler, DataDeviceState, WaylandDndGrabHandler, set_data_device_focus
            },
        },
    },
};

impl SeatHandler for Sonder {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seat_state
    }

    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&Self::KeyboardFocus>) {
        let dh = &self.display_handle;
        let client = focused.and_then(|s| dh.get_client(s.id()).ok());
        set_data_device_focus(dh, seat, client);
    }
}

impl SelectionHandler for Sonder {
    type SelectionUserData = ();
}

impl DataDeviceHandler for Sonder {
    fn data_device_state(&mut self) -> &mut DataDeviceState {
        &mut self.data_device_state
    }
}

impl DndGrabHandler for Sonder {}

impl WaylandDndGrabHandler for Sonder {
    fn dnd_requested<S: Source>(
            &mut self,
            source: S,
            _icon: Option<WlSurface>,
            seat: Seat<Self>,
            serial: Serial,
            type_: GrabType,
        ) {
        match type_ {
            GrabType::Pointer => {
                let ptr = seat.get_pointer().unwrap();
                let start_data = ptr.grab_start_data().unwrap();

                //create new grab to new location
                let grab = DnDGrab::new_pointer(&self.display_handle, start_data, source, seat);
                ptr.set_grab(self, grab, serial, Focus::Keep);
            }
            GrabType::Touch => source.cancel(), //if you're not on a mouse you're out of luck
        }
    }
}

impl OutputHandler for Sonder {}

smithay::delegate_dispatch2!(Sonder);
