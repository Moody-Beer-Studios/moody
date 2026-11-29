//! Compiles `goose/saturator.goose` to C with the Goose compiler, then that C to a static
//! library with the system's C compiler. `GOOSE` names the compiler (else `goose` on the
//! PATH), `CC` the C compiler (else `cc`), `GOOSE_CFLAGS` replaces the optimisation flags.

use std::path::PathBuf;
use std::process::Command;

fn run(cmd: &mut Command) {
    let status = cmd.status().unwrap_or_else(|e| panic!("could not run {cmd:?}: {e}"));
    assert!(status.success(), "{cmd:?} failed");
}

fn main() {
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let src = "goose/saturator.goose";
    println!("cargo:rerun-if-changed={src}");
    println!("cargo:rerun-if-changed=goose/size.c");
    for var in ["GOOSE", "CC", "GOOSE_CFLAGS"] {
        println!("cargo:rerun-if-env-changed={var}");
    }
    let goose = std::env::var("GOOSE").unwrap_or_else(|_| "goose".into());
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".into());
    let flags = std::env::var("GOOSE_CFLAGS").unwrap_or_else(|_| "-O2".into());

    let (c, h) = (out.join("saturator.c"), out.join("saturator.h"));
    run(Command::new(&goose).arg("--standalone").arg("--header").arg(&h).arg("-o").arg(&c).arg(src));

    let mut objs = Vec::new();
    for (name, file) in [("saturator.o", c.clone()), ("size.o", PathBuf::from("goose/size.c"))] {
        let obj = out.join(name);
        run(Command::new(&cc)
            .args(flags.split_whitespace())
            .arg("-fPIC")
            .arg("-I")
            .arg(&out)
            .arg("-c")
            .arg(&file)
            .arg("-o")
            .arg(&obj));
        objs.push(obj);
    }
    let lib = out.join("libgoose_saturator.a");
    let _ = std::fs::remove_file(&lib);
    run(Command::new("ar").arg("rcs").arg(&lib).args(&objs));
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=goose_saturator");
    println!("cargo:rustc-link-lib=m");
}
