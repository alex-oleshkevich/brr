use std::io::{self, Write};

fn main() -> io::Result<()> {
    io::stdout().write_all(b"cargo:rerun-if-changed=../../web/build\n")
}
