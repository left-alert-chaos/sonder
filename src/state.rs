use std::{
    ffi::OsString,
    sync::Arc,
    cell::RefCell,
    fs::OpenOptions,
    error,
    os::fd::OwnedFd,
};

use smithay::{
    desktop::{PopupManager, Space, Window, WindowSurfaceType},
    input::{Seat, SeatState},
    reexports::{
        calloop::{EventLoop, Interest, LoopSignal, Mode, PostAction, generic::Generic},
        wayland_server::{
            Display, DisplayHandle,
            backend::{ClientData, ClientId, DisconnectReason},
            protocol::wl_surface::WlSurface,
        },
        drm::control::{
            Device,
            connector::State as ConnectorState,
        },
        gbm::AsRaw,
    },
    utils::{Logical, Point, DeviceFd, Size},
    wayland::{
        compositor::{CompositorClientState, CompositorState},
        output::OutputManagerState,
        selection::data_device::DataDeviceState,
        shell::xdg::XdgShellState,
        shm::ShmState,
        socket::ListeningSocketSource,
    },
    backend::{
        renderer::gles::GlesRenderer,
        allocator::{
            gbm::{
                self as gbm_mod,
                GbmAllocator,
            },
            Swapchain,
        },
        egl::{
            EGLDisplay,
            EGLContext,
            EGLSurface,
            native::EGLSurfacelessDisplay,
        },
        drm::{
            DrmDevice,
            DrmDeviceNotifier,
            DrmDeviceFd,
            DrmSurface,
        },
    },
    output::{
        Output,
        PhysicalProperties,
        Subpixel,
    },
};
use drm_fourcc::DrmFourcc;

use crate::utils::gpu_path;

pub struct Sonder {
    pub start_time: std::time::Instant,
    pub socket_name: OsString,
    pub display_handle: DisplayHandle,
    pub space: Space<Window>,
    pub loop_signal: LoopSignal,

    //smithay state
    pub compositor_state: CompositorState,
    pub xdg_shell_state: XdgShellState,
    pub shm_state: ShmState,
    pub output_manager_state: OutputManagerState,
    pub seat_state: SeatState<Self>,
    pub data_device_state: DataDeviceState,
    pub popups: PopupManager,
    pub seat: Seat<Self>,
    pub renderer: Arc<RefCell<GlesRenderer>>,
    pub screens: Vec<Screen>,
}

impl Sonder {
    pub fn new(event_loop: &mut EventLoop<Self>, display: Display<Self>) -> Result<Self, Box<dyn error::Error>> {
        let start_time = std::time::Instant::now();

        let dh = display.handle();
        
        //initialize implementations of wayland protocols
        let compositor_state = CompositorState::new::<Self>(&dh);
        let xdg_shell_state = XdgShellState::new::<Self>(&dh);
        let shm_state = ShmState::new::<Self>(&dh, vec![]);
        let popups = PopupManager::default();
        let output_manager_state = OutputManagerState::new_with_xdg_output::<Self>(&dh);

        //responsible for clipboard and drag-and-drop
        let data_device_state = DataDeviceState::new::<Self>(&dh);

        let mut seat_state = SeatState::new();
        let mut seat: Seat<Self> = seat_state.new_wl_seat(&dh, "Sonder");

        //FIXME this shouldn't assume that there is always a keyboard and mouse
        seat.add_keyboard(Default::default(), 200, 25).unwrap();
        seat.add_pointer();

        let space = Space::default();

        //setup the wayland socket
        let socket_name = Self::init_wayland_listener(display, event_loop);
        
        let loop_signal = event_loop.get_signal();

        //build the GlesRenderer and DrmDevice used by the compositor
        let gpu_file = OpenOptions::new().read(true).write(true).open(gpu_path()?)?;
        let gbm = gbm_mod::GbmDevice::new(gpu_file.try_clone()?)?;
        let egl_disp = unsafe {
            EGLDisplay::new(
                gbm_mod::GbmDevice::new(
                    gbm.try_clone()?
                )?
            )?
        };
        let egl = EGLContext::new(&egl_disp)?;
        let renderer = unsafe {
            GlesRenderer::new(egl)?
        };

        //get monitors
        let (mut drm, drm_event) = DrmDevice::new( //I hate this
            DrmDeviceFd::new(
                DeviceFd::from(
                    OwnedFd::from(gpu_file)
                )
            ),
            false
        )?;
        let mut screens: Vec<Screen> = Vec::new();
        for con_handle in drm.resource_handles()?.connectors {
            let con = drm.get_connector(con_handle, true)?;

            //if it's connected, continue and build the screen
            if con.state() == ConnectorState::Connected {
                //get connector info
                let handle = con.current_encoder().or_else(|| con.encoders().first().copied());

                if let Some(handle) = handle {
                    let encoder = drm.get_encoder(handle)?;

                    //make sure there is a crtc and get the first mode if there is one
                    if let Some(crtc) = encoder.crtc() && let Some(mode) = con.modes().first() {
                        //actually create the surface, which represents a screen
                        let drm = drm.create_surface(
                            crtc,
                            *mode,
                            &[con.handle()],
                        )?;

                        let (w, h) = mode.size();
                        let w = w as u32;
                        let h = h as u32;

                        let g_alloc = GbmAllocator::new(
                            gbm_mod::GbmDevice::new(
                                gbm.try_clone()?
                            )?,
                            gbm_mod::GbmBufferFlags::SCANOUT | gbm_mod::GbmBufferFlags::RENDERING,
                        );

                        let swap = Swapchain::new(
                            g_alloc,
                            w,
                            h,
                            DrmFourcc::Xrgb8888,
                            Vec::new(),
                        );

                        //this is mostly bullshit because I don't know how to detect specs
                        let out = Output::new(
                            String::from("I guess this has a name"),
                            PhysicalProperties {
                                size: Size::new(w as i32, h as i32),
                                subpixel: Subpixel::Unknown,
                                make: String::from("BigTech Inc"),
                                model: String::from("SuperScreen v6.7"), //siiiiix seeeeeven
                                serial_number: String::from("67676767676767"),
                            },
                        );

                        screens.push(Screen {
                            drm,
                            swap,
                            out,
                        });
                    }
                }
            }
        }

        Ok(Self {
            start_time,
            display_handle: dh,
            space,
            loop_signal,
            socket_name,
            compositor_state,
            xdg_shell_state,
            shm_state,
            output_manager_state,
            seat_state,
            data_device_state,
            popups,
            seat,
            renderer: Arc::new(RefCell::new(renderer)),
            screens,
        })
    }

    pub fn surface_under(&self, pos: Point<f64, Logical>) -> Option<(WlSurface, Point<f64, Logical>)> {
        //if there is a window under the mouse, which of its surfaces is under the mouse
        self.space.element_under(pos).and_then(|(window, location)| {
            window
                .surface_under(pos - location.to_f64(), WindowSurfaceType::ALL)
                .map(|(surface, point)| (surface, (point + location).to_f64()))
        })
    }

    fn init_wayland_listener(display: Display<Sonder>, event_loop: &mut EventLoop<Self>) -> OsString {
        let listening_socket = ListeningSocketSource::new_auto().expect("Couldln't create wayland socket!");
        let socket_name = listening_socket.socket_name().to_os_string();
        let loop_handle = event_loop.handle();

        loop_handle
            .insert_source(listening_socket, move |client_stream, _, state| {
                state
                    .display_handle
                    .insert_client(client_stream, Arc::new(ClientState::default()))
                    .unwrap();
            })
            .unwrap(); 

        loop_handle
            .insert_source(
                Generic::new(display, Interest::READ, Mode::Level),
                |_, display, state| {
                    unsafe {
                        display.get_mut().dispatch_clients(state).unwrap();
                    }
                    Ok(PostAction::Continue)
                }
            )
            .unwrap();

        socket_name
    }
}

/// Data associated with a client that connects to Sonder; one instance per client.
#[derive(Default)]
pub struct ClientState {
    pub compositor_state: CompositorClientState,
}

impl ClientData for ClientState {
    fn initialized(&self, _client_id: ClientId) {}
    fn disconnected(&self, _client_id: ClientId, _reason: DisconnectReason) {}
}

///A poorly-named struct holding everything needed to represent a hardware screen
pub struct Screen {
    pub drm: DrmSurface,
    pub swap: Swapchain<GbmAllocator<std::fs::File>>,
    pub out: Output,
}
