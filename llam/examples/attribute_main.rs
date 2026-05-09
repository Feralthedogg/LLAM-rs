#[llam::main(profile = "io_latency")]
fn main() -> llam::Result<()> {
    let (tx, rx) = llam::channel::bounded::<u32>(1)?;

    llam::spawn!(move {
        tx.send(42).expect("send failed");
    });

    assert_eq!(rx.recv()?, 42);
    Ok(())
}
