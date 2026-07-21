//! Move grab is the state of the compositor when a client window is being moved around by the
//! mouse.

use crate::Sonder;
use smithay::{
    desktop::Window,
    input::pointer::*,
    utils::{Logical, Point},
};

pub struct MoveSurfaceGrab {
    pub start_data: GrabStartData<Sonder>,
    pub window: Window,
    pub intitial_window_loc: Point<i32, Logical>,
}

impl PointerGrab<Sonder> for MoveSurfaceGrab {
    fn motion(
            &mut self,
            data: &mut Sonder,
            handle: &mut PointerInnerHandle<'_, Sonder>,
            focus: Option<(<Sonder as smithay::input::SeatHandler>::PointerFocus, Point<f64, Logical>)>,
            event: &MotionEvent,
        ) {
        //no clients have pointer focus during the grab
        handle.motion(data, None, event);

        //how far has the mouse moved since the grab started?
        let delta = event.location - self.start_data.location;
        
        let new_loc = self.intitial_window_loc.to_f64() + delta;

        //move grabbed window to top of stacked windows and set it to focused.
        data.space
            .map_element(self.window.clone(), new_loc.to_i32_round(), true);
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

        //the button is a button code as defined in the Linux kernel's linux/input-event-codes.h
        //header file, e.g. BTN_LEFT.
        const BTN_LEFT: u32 = 0x110;

        if !handle.current_pressed().contains(&BTN_LEFT) {
            // no more buttons pressed, so RELEASE THE PRISONERS.
            handle.unset_grab(self, data, event.serial, event.time, true);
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

    fn unset(&mut self, data: &mut Sonder) {}
}
