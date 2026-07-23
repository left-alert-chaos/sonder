mod grabs;
mod state;
mod handlers;
mod input;
mod winit;

use smithay::{
    reexports::{calloop::EventLoop, wayland_server::Display},
    backend::libinput::{LibinputInputBackend},
};
pub use state::Sonder;

use std::env;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    init_logging();

    for arg in env::args() {
        match arg.as_str() {
            "-l" | "--license" | "license" => license(),
            _ => {}
        }
    }

    start()
}

fn license() {
    println!("Below is the license for Smithay, and the Smallvil compositor Sonder is built on:\n");
    println!("MIT License

Copyright (c) 2017 Victor Berger and Victoria Brekenfeld

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the \"Software\"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.");
}

//build a Sonder object and start the event loop
fn start() -> Result<(), Box<dyn std::error::Error>> {
    let mut event_loop: EventLoop<Sonder> = EventLoop::try_new()?;
    let display: Display<Sonder> = Display::new()?;
    let mut state = Sonder::new(&mut event_loop, display);
    crate::winit::init_winit(&mut event_loop, &mut state)?;

    //set WAYLAND_DISPLAY to Sonder's socket
    unsafe {
        std::env::set_var("WAYLAND_DISPLAY", &state.socket_name);
    };

    spawn_client();

    event_loop.run(None, &mut state, move |_| {

    })?;

    Ok(())
}

fn init_logging() {
    if let Ok(env_filter) = tracing_subscriber::EnvFilter::try_from_default_env() {
        tracing_subscriber::fmt().with_env_filter(env_filter).init();
    } else {
        tracing_subscriber::fmt().init();
    }
}

fn spawn_client() {
    let mut args = std::env::args().skip(1);
    let flag = args.next();
    let arg = args.next();

    match (flag.as_deref(), arg) {
        (Some("-c") | Some("--command"), Some(command)) => {
            std::process::Command::new(command).spawn().ok();
        }
        _ => {
            std::process::Command::new("weston-terminal").spawn().ok();
        }
    }
}
