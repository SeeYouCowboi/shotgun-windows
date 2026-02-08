use std::io::Result;

fn main() -> Result<()> {
    // Compile protobuf definitions from the protocol submodule
    prost_build::compile_protos(
        &["./protocol/messages.proto"],
        &["./protocol/"],
    )?;

    println!("cargo:rerun-if-changed=./protocol/messages.proto");

    Ok(())
}