//! Deterministic graph experiment. The product does not import this example.
#[path = "../../benchmarks/ccb/graph.rs"]
mod graph;

use graph::{Fact, Graph, Summary};
use serde_json::json;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    #[repr(C)]
    #[derive(Default)]
    struct Counters {
        bytes: u32,
        faults: u32,
        peak: usize,
        rest: [usize; 7],
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn QueryUnbiasedInterruptTime(time: *mut u64) -> i32;
        fn GetCurrentProcess() -> *mut c_void;
        fn K32GetProcessMemoryInfo(handle: *mut c_void, info: *mut Counters, size: u32) -> i32;
    }

    pub fn active_ms() -> u64 {
        let mut ticks = 0;
        // SAFETY: Windows writes a single ULONGLONG to the supplied local.
        assert_ne!(unsafe { QueryUnbiasedInterruptTime(&mut ticks) }, 0);
        ticks / 10_000
    }

    pub fn peak() -> usize {
        let size = std::mem::size_of::<Counters>() as u32;
        let mut stats = Counters {
            bytes: size,
            ..Default::default()
        };
        // SAFETY: the pseudo handle belongs to this process. The structure
        // matches PROCESS_MEMORY_COUNTERS and has the requested byte size.
        assert_ne!(
            unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut stats, size) },
            0
        );
        assert!(stats.peak > 0);
        stats.peak
    }
}
#[cfg(windows)]
use windows::*;
#[cfg(not(windows))]
fn active_ms() -> u64 {
    panic!("Windows x64 only")
}
#[cfg(not(windows))]
fn peak() -> usize {
    panic!("Windows x64 only")
}

fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis()
}

// Full oracle, separate encoding and topological traversal with no cache or dirty index.
fn full(inputs: &[Fact], rule: u64) -> (Vec<Summary>, [usize; 5]) {
    let mut tally = [0; 5];
    let mut results: Vec<Summary> = Vec::with_capacity(inputs.len());
    let mut bytes = Vec::with_capacity(192);
    for input in inputs {
        bytes.clear();
        bytes.extend_from_slice(b"compoto/priority/v1\0");
        bytes.extend_from_slice(&rule.to_le_bytes());
        bytes.extend_from_slice(&input.file);
        bytes.extend_from_slice(&input.symbol);
        bytes.extend_from_slice(&input.evidence);
        bytes.push(input.severity);
        let highest = if let Some(n) = input.parent {
            let dep = results[n];
            bytes.extend_from_slice(&(n as u64).to_le_bytes());
            bytes.extend_from_slice(&dep.digest);
            input.severity.max(dep.highest)
        } else {
            input.severity
        };
        tally[usize::from(highest)] += 1;
        results.push(Summary {
            digest: *blake3::hash(&bytes).as_bytes(),
            highest,
        });
    }
    (results, tally)
}

fn key(owner: usize, rev: usize, kind: u8) -> [u8; 32] {
    let mut data = [0u8; 17];
    data[..8].copy_from_slice(&(owner as u64).to_le_bytes());
    data[8..16].copy_from_slice(&(rev as u64).to_le_bytes());
    data[16] = kind;
    *blake3::hash(&data).as_bytes()
}

fn generate(n: usize) -> Vec<Fact> {
    (0..n)
        .map(|i| Fact {
            file: key(i / 32, 0, 1),
            symbol: key(i / 4, 0, 2),
            evidence: key(i % 1021, 0, 3),
            parent: if i % 16 == 0 {
                None
            } else {
                Some(i / 16 * 16 + (i % 16 - 1) / 2)
            },
            severity: (i % 5) as u8,
        })
        .collect()
}

fn changes(source: &mut [Fact], rev: usize, total: usize) -> Vec<(usize, Fact)> {
    (0..total)
        .map(|j| {
            let i = (rev * 137 + j * 31) % source.len();
            let f = &mut source[i];
            match (j + rev) % 4 {
                0 => f.file = key(i, rev, 1),
                1 => f.symbol = key(i, rev, 2),
                2 => f.evidence = key(i, rev, 3),
                _ => f.severity = (f.severity + 1) % 5,
            }
            (i, *f)
        })
        .collect()
}

fn roundtrip(folder: &Path, g: &mut Graph, source: &[Fact], rule: u64) -> u64 {
    let path = folder.join("snapshot.bin");
    let data = g.snapshot();
    fs::write(&path, &data).unwrap();
    let len = fs::metadata(&path).unwrap().len();
    let (clean, invalid) =
        Graph::recover(source.to_vec(), rule, &fs::read(&path).unwrap()).unwrap();
    assert!(!invalid && clean.values() == g.values());
    let mut broken = data.clone();
    let last = broken.len() - 1;
    broken[last] ^= 1;
    fs::write(&path, broken).unwrap();
    let (restored, detected) =
        Graph::recover(source.to_vec(), rule, &fs::read(&path).unwrap()).unwrap();
    assert!(detected && restored.values() == g.values() && restored.counts() == g.counts());
    fs::write(&path, restored.snapshot()).unwrap();
    assert_eq!(fs::read(&path).unwrap(), data);
    *g = restored;
    len
}

fn run(folder: &Path, n: usize, mode: &str) {
    let mut output = File::create_new(folder.join(format!("{mode}-{n}.jsonl"))).unwrap();
    let mut source = generate(n);
    let mut graph = Graph::build(source.clone(), 0).unwrap();
    let mut disk = roundtrip(folder, &mut graph, &source, 0);
    let begin = active_ms();
    let mut rule = 0;
    let mut count = 0;
    let soak = mode == "soak";
    let trials = if mode == "quick" { 2 } else { 100 };
    loop {
        let rev = count + 1;
        let (label, edited) = if soak {
            if rev % 480 == 0 {
                ("rule", 0)
            } else if rev % 120 == 0 {
                ("quarter", n / 4)
            } else if rev % 12 == 0 {
                ("percent", n / 100)
            } else {
                ("one", 1)
            }
        } else {
            [
                ("cold", 0),
                ("one", 1),
                ("percent", n / 100),
                ("quarter", n / 4),
                ("full", n),
                ("rule", 0),
            ][count / trials]
        };
        if label == "rule" {
            rule += 1
        }
        let delta = changes(&mut source, rev, edited);
        let start = Instant::now();
        let computed = if label == "cold" {
            graph = Graph::build(source.clone(), rule).unwrap();
            n
        } else {
            graph.update(rule, &delta).unwrap()
        };
        let incremental = start.elapsed().as_nanos();
        let start = Instant::now();
        let (expected, tally) = full(&source, rule);
        let oracle = start.elapsed().as_nanos();
        let equal = graph.values() == expected && graph.counts() == tally;
        let check = rev == 1 || rev % 120 == 0 || (!soak && rev == 6 * trials);
        if check && equal {
            disk = roundtrip(folder, &mut graph, &source, rule)
        }
        let elapsed = active_ms() - begin;
        let row = json!({"epochMs":stamp(),"mode":mode,"n":n,"revision":rev,"label":label,"rule":rule,
            "elapsedActiveMs":elapsed,"changed":edited,"recomputed":computed,"reused":n-computed,
            "graphNs":incremental,"oracleNs":oracle,"peakWorkingSet":peak(),"diskBytes":disk,
            "snapshotChecked":check && equal,"equal":equal});
        writeln!(output, "{row}").unwrap();
        output.flush().unwrap();
        assert!(equal, "mismatch at {rev}");
        count = rev;
        if !soak && count == 6 * trials {
            break;
        }
        if soak {
            if check {
                output.sync_data().unwrap()
            }
            if elapsed >= 86_400_000 && count >= 16_000 {
                break;
            }
            std::thread::sleep(Duration::from_millis(5000));
        }
    }
    output.sync_all().unwrap();
    println!(
        "mode={mode} n={n} revisions={count} active_ms={} peak={}",
        active_ms() - begin,
        peak()
    );
}

fn main() {
    assert_eq!(std::env::consts::OS, "windows");
    assert_eq!(std::env::consts::ARCH, "x86_64");
    let args = std::env::args().collect::<Vec<_>>();
    assert_eq!(args.len(), 3);
    let dir = Path::new(&args[2]);
    let mode = args[1].as_str();
    assert!(matches!(mode, "quick" | "matrix" | "soak"));
    fs::create_dir(dir).unwrap();
    if mode == "soak" {
        run(dir, 10_000, mode)
    } else {
        for n in [1_000, 10_000, 100_000] {
            run(dir, n, mode)
        }
    }
}
