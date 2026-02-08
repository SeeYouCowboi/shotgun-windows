use std::io::Result;

fn main() -> Result<()> {
    // Compile protobuf definitions from the protocol repository
    // This assumes the protocol repository is cloned as a submodule at ./protocol
    prost_build::compile_protos(
        &["./protocol/messages.proto"],
        &["./protocol/"],
    )?;

    println!("cargo:rerun-if-changed=./protocol/messages.proto");

    Ok(())
}