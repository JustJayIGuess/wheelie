fn main() {
    println!("cargo:rustc-link-arg=-Map=target/wheelie.map");
    println!("cargo:rustc-link-arg-bins=-Tdefmt.x");
    println!("cargo:rustc-link-arg-bins=-Tlink.x");
}