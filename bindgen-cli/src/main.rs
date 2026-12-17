//! Generate a python package binding for deserializing SD card data to
//! dataclasses.

#![deny(missing_docs)]

use std::path::Path;

use postcard_bindgen::{
    PackageInfo, generate_bindings,
    python::{GenerationSettings, build_package},
};
use protocol::{data_entry::DataEntry, imu_frame::ImuFrame};

fn main() {
    let path = Path::new("../bindgen");

    build_package(
        path,
        PackageInfo {
            name: "wheelie_serde".into(),
            version: "0.1.2".try_into().unwrap(),
        },
        GenerationSettings::enable_all(),
        generate_bindings!(DataEntry, ImuFrame),
    )
    .unwrap();
}
