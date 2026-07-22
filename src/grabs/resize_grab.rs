//! Resize is the state of the compositor when a window is being resized.

use crate::Sonder;
use smithay::{
    desktop::{Space, Window},
    input::pointer::*,
    reexports::{
        wayland_protocols::xdg::shell::server::xdg_toplevel, wayland_server::protocol::wl_surface::WlSurface,
    },
    utils::{Logical, Point, Rectangle, Size},
    wayland::{compositor, shell::xdg::SurfaceCachedState},
};
use std::cell::RefCell;

bitflags::bitflags! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct ResizeEdge: u32 {
        const TOP          = 0b0001;
        const BOTTOM       = 0b0010;
        const LEFT         = 0b0100;
        const RIGHT        = 0b1000;
        const TOP_LEFT     = Self::TOP.bits() | Self::LEFT.bits();
        const BOTTOM_LEFT  = Self::BOTTOM.bits() | Self::LEFT.bits();
        const TOP_RIGHT    = Self::TOP.bits() | Self::RIGHT.bits();
        const BOTTOM_RIGHT = Self::BOTTOM.bits() | Self::RIGHT.bits();
    }
}

impl From<xdg_toplevel::ResizeEdge> for ResizeEdge {
    #[inline]
    fn from(x: xdg_toplevel::ResizeEdge) -> Self {
        Self::from_bits(x as u32).unwrap()
    }
}

/// Data about a resize grab.
pub struct ResizeSurfaceGrab {
    start_data: GrabStartData<Sonder>,
    window: Window,
    edge: ResizeEdge,
    initial_rect: Rectangle<i32, Logical>, //logical means that we're in logical coordinate space,
                                           //whatever that means
    last_window_size: Size<i32, Logical>,
}

impl ResizeSurfaceGrab {
    /// Start a resize grab.
    pub fn start(
        start_data: GrabStartData<Sonder>,
        window: Window,
        edge: ResizeEdge,
        initial_window_rect: Rectangle<i32, Logical>,
    ) -> Self {
        ResizeSurfaceState::with(window.toplevel().unwrap().wl_surface(), |state| {
            *state = ResizeSurfaceState::Resizing { edge, initial_rect: initial_window_rect };
        });

        Self {
            start_data,
            window,
            edge,
            initial_rect: initial_window_rect,
            last_window_size: initial_window_rect.size,
        }
    }
}

impl PointerGrab<Sonder> for ResizeSurfaceGrab {
    fn motion(
            &mut self,
            data: &mut Sonder,
            handle: &mut PointerInnerHandle<'_, Sonder>,
            _focus: Option<(<Sonder as smithay::input::SeatHandler>::PointerFocus, Point<f64, Logical>)>,
            event: &MotionEvent,
        ) {
        handle.motion(data, None, event);

        let mut delta = event.location - self.start_data.location;

        //set new window height and width
        let mut new_win_width = self.initial_rect.size.w;
        let mut new_win_height = self.initial_rect.size.h;
        if self.edge.intersects(ResizeEdge::LEFT| ResizeEdge::RIGHT) {
            //reverse direction if going left
            //if you move the mouse left, the window gets bigger; right and it gets smaller, which
            //is opposite of right motion
            if self.edge.intersects(ResizeEdge::LEFT) {
                delta.x = -delta.x;
            }

            new_win_width = (self.initial_rect.size.w as f64 + delta.x) as i32;
        }
        if self.edge.intersects(ResizeEdge::TOP | ResizeEdge::BOTTOM) {
            //same idea as moving left
            if self.edge.intersects(ResizeEdge::TOP) {
                delta.y = -delta.y;
            }

            new_win_height = (self.initial_rect.size.h as f64 + delta.y) as i32;
        }

        let (min_size, max_size) =
            compositor::with_states(self.window.toplevel().unwrap().wl_surface(), |states| {
                let mut guard = states.cached_state.get::<SurfaceCachedState>();
                let data = guard.current();
                (data.min_size, data.max_size)
            });

        //if min dimension is less than one, set to one
        let min_width = min_size.w.max(1);
        let min_height = min_size.h.max(1);

        //ignore if max dimension is 0
        let max_width = if max_size.w == 0 { i32::MAX } else { max_size.w };
        let max_height = if max_size.h == 0 { i32::MAX } else { max_size.h };

        //ensure dimensions are greater than or equal to min and less than or equal to max
        self.last_window_size = Size::from((
            new_win_width.max(min_width).min(max_width),
            new_win_height.max(min_height).min(max_height),
        ));

        let surface = self.window.toplevel().unwrap();
        surface.with_pending_state(|state| {
            state.states.set(xdg_toplevel::State::Resizing);
            state.size = Some(self.last_window_size); //NOTE: This actually sets the new size of the
                                                      //window. Use this later on for tiling logic
        });

        surface.send_pending_configure();
    }

    fn relative_motion(
            &mut self,
            data: &mut Sonder,
            handle: &mut PointerInnerHandle<'_, Sonder>,
            focus: Option<(<Sonder as smithay::input::SeatHandler>::PointerFocus, Point<f64, Logical>)>,
            event: &RelativeMotionEvent,
        ) {
        handle.relative_motion(data, focus, event);
    }

    fn button(&mut self, data: &mut Sonder, handle: &mut PointerInnerHandle<'_, Sonder>, event: &ButtonEvent) {
        handle.button(data, event);

        const BTN_LEFT: u32 = 0x110;

        //if left button is no longer pressed, end the grab
        if !handle.current_pressed().contains(&BTN_LEFT) {
            handle.unset_grab(self, data, event.serial, event.time, true);

            let surface = self.window.toplevel().unwrap();
            surface.with_pending_state(|state| {
                state.states.unset(xdg_toplevel::State::Resizing);
                state.size = Some(self.last_window_size);
            });
            surface.send_pending_configure();

            ResizeSurfaceState::with(surface.wl_surface(), |state| {
                *state = ResizeSurfaceState::WaitingForLastCommit {
                    edge: self.edge,
                    initial_rect: self.initial_rect,
                };
            });
        }
    }

    fn axis(&mut self, data: &mut Sonder, handle: &mut PointerInnerHandle<'_, Sonder>, details: AxisFrame) {
        handle.axis(data, details);
    }

    fn frame(&mut self, data: &mut Sonder, handle: &mut PointerInnerHandle<'_, Sonder>) {
        handle.frame(data);
    }

    fn gesture_swipe_begin(
            &mut self,
            data: &mut Sonder,
            handle: &mut PointerInnerHandle<'_, Sonder>,
            event: &GestureSwipeBeginEvent,
        ) {
        handle.gesture_swipe_begin(data, event);
    }

    fn gesture_swipe_update(
            &mut self,
            data: &mut Sonder,
            handle: &mut PointerInnerHandle<'_, Sonder>,
            event: &GestureSwipeUpdateEvent,
        ) {
        handle.gesture_swipe_update(data, event);
    }

    fn gesture_swipe_end(
            &mut self,
            data: &mut Sonder,
            handle: &mut PointerInnerHandle<'_, Sonder>,
            event: &GestureSwipeEndEvent,
        ) {
        handle.gesture_swipe_end(data, event);
    }

    fn gesture_pinch_begin(
            &mut self,
            data: &mut Sonder,
            handle: &mut PointerInnerHandle<'_, Sonder>,
            event: &GesturePinchBeginEvent,
        ) {
        handle.gesture_pinch_begin(data, event);
    }

    fn gesture_pinch_update(
            &mut self,
            data: &mut Sonder,
            handle: &mut PointerInnerHandle<'_, Sonder>,
            event: &GesturePinchUpdateEvent,
        ) {
        handle.gesture_pinch_update(data, event);
    }

    fn gesture_pinch_end(
            &mut self,
            data: &mut Sonder,
            handle: &mut PointerInnerHandle<'_, Sonder>,
            event: &GesturePinchEndEvent,
        ) {
        handle.gesture_pinch_end(data, event);
    }

    fn gesture_hold_begin(
            &mut self,
            data: &mut Sonder,
            handle: &mut PointerInnerHandle<'_, Sonder>,
            event: &GestureHoldBeginEvent,
        ) {
        handle.gesture_hold_begin(data, event);
    }

    fn gesture_hold_end(
            &mut self,
            data: &mut Sonder,
            handle: &mut PointerInnerHandle<'_, Sonder>,
            event: &GestureHoldEndEvent,
        ) {
        handle.gesture_hold_end(data, event);
    }

    fn start_data(&self) -> &GrabStartData<Sonder> {
        &self.start_data
    }

    fn unset(&mut self, _data: &mut Sonder) {}
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
enum ResizeSurfaceState {
    #[default] Idle,
    Resizing {
        edge: ResizeEdge,
        initial_rect: Rectangle<i32, Logical>,
    },
    /// Resizing is over, we are now waiting for last commit to do the final move
    WaitingForLastCommit {
        edge: ResizeEdge,
        initial_rect: Rectangle<i32, Logical>,
    },
}

impl ResizeSurfaceState {
    fn with<F, T>(surface: &WlSurface, callback: F) -> T
    where
        F: FnOnce(&mut Self) -> T,
    {
        compositor::with_states(surface, |states| {
            states.data_map.insert_if_missing(RefCell::<Self>::default);
            let state = states.data_map.get::<RefCell<Self>>().unwrap();

            callback(&mut state.borrow_mut())
        })
    }

    fn commit(&mut self) -> Option<(ResizeEdge, Rectangle<i32, Logical>)> {
        match *self {
            Self::Resizing { edge, initial_rect } => Some((edge, initial_rect)),
            Self::WaitingForLastCommit { edge, initial_rect } => {
                *self = Self::Idle;

                Some((edge, initial_rect))
            }
            Self::Idle => None,
        }
    }
}

/// Should be called on WlSurface::commit
pub fn handle_commit(space: &mut Space<Window>, surface: &WlSurface) -> Option<()> {
    //find the window that the surface belongs to
    let window = space
        .elements()
        .find(|w| w.toplevel().unwrap().wl_surface() == surface)
        .cloned()?;
    let mut window_loc = space.element_location(&window)?;
    let geometry = window.geometry();

    let new_loc: Point<Option<i32>, Logical> = ResizeSurfaceState::with(surface, |state| {
        state
            .commit()
            .and_then(|(edge, initial_rect)| {
                //move window location if it's being resized by top or left. Otherwise, it would
                //stay in place and the bottom right corner would move
                edge.intersects(ResizeEdge::TOP_LEFT).then(|| {
                    //if intersection, get amount changed and add to location
                    let new_x = edge
                        .intersects(ResizeEdge::LEFT)
                        .then_some(initial_rect.loc.x + (initial_rect.size.w - geometry.size.w));

                    let new_y = edge
                        .intersects(ResizeEdge::TOP)
                        .then_some(initial_rect.loc.y + (initial_rect.size.h - geometry.size.h));

                    (new_x, new_y).into()
                })
            })
            .unwrap_or_default()
    });

    if let Some(new_x) = new_loc.x {
        window_loc.x = new_x;
    }

    if let Some(new_y) = new_loc.y {
        window_loc.y = new_y;
    }

    if new_loc.x.is_some() || new_loc.y.is_some() {
        space.map_element(window, window_loc, false);
    }

    Some(())
}
