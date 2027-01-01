use std::{env, process::Command};

fn main() {
    if env::var("PROFILE").as_deref() != Ok("release") {
        return;
    }

    // The root release command has already built the dashboard. Keep the same
    // files for the binary and its release test, even when Cargo runs twice.
    println!("cargo::rerun-if-env-changed=npm_lifecycle_event");
    println!("cargo::rerun-if-env-changed=npm_package_name");
    if env::var("npm_lifecycle_event").as_deref() == Ok("release")
        && env::var("npm_package_name").as_deref() == Ok("davandi-workspace")
    {
        println!("cargo::rerun-if-changed=../ui/build");
        return;
    }

    // Direct Cargo releases must also notice changes outside the Rust crate.
    for input in [
        "../ui/src",
        "../ui/static",
        "../ui/package.json",
        "../ui/tsconfig.json",
        "../ui/vite.config.ts",
        "../../libs/ui/src",
        "../../libs/ui/package.json",
        "../../package.json",
        "../../package-lock.json",
    ] {
        println!("cargo::rerun-if-changed={input}");
    }
    let status = Command::new("npm")
        .args(["run", "build"])
        .current_dir("../..")
        .status()
        .expect("Install Node and npm to build the dashboard");
    assert!(
        status.success(),
        "Dashboard build failed. Run npm ci first."
    );
}
