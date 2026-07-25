//! This module is dedicated to small pieces of logic that are needed elsewhere but didn't have a
//! home.

use std::{
    fs,
    path::Path,
};

//dumbest shit i've ever written
//searches upwards from 0 to find the first GPU in /dev/dri/
//this took me way too long to write
pub fn gpu_path() -> std::io::Result<String> {
    let contents: Vec<_> = fs::read_dir(Path::new("/dev/dri/"))
        .expect("Couldn't read /dev/dri/, so couldn't find GPU!")
        .collect();

    let mut file_names = Vec::new();
    for entry in contents {
        if let Ok(name) = entry?
            .file_name()
            .into_string()
        {
            file_names.push(name);
        }
    }

    let mut card_num = 0;
    let mut name;
    loop {
        name = format!("/dev/dri/card{card_num}");
        if file_names.contains(&name) {
            eprintln!("utils::gpu_path(): Returning Ok({name})");
            return Ok(name)
        }

        card_num += 1;
    }
}
