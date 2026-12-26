//! Stream pre-generated Boolean AST records. No labels, host expression or solver access.
#[path = "../../benchmarks/cqb/boolean.rs"]
mod boolean;

use std::io::{self, BufRead, Read, Write};

fn main() -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    loop {
        let mut line = Vec::new();
        let read = (&mut input)
            .take((boolean::MAX_INPUT + 2) as u64)
            .read_until(b'\n', &mut line)?;
        if read == 0 {
            break;
        }
        if line.last() == Some(&b'\n') {
            line.pop();
        }
        writeln!(output, "{}", boolean::analyze(&line))?;
        if line.len() > boolean::MAX_INPUT {
            break;
        }
    }
    Ok(())
}
