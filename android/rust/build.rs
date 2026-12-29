fn main() {
    println!("cargo:rustc-cfg=phone");
    slint_build::compile("../../rust/ui/island.slint").expect("the interface in rust/ui must compile");
}
