//! Isolated signed-count workload. Only generated records, no network or external inputs.
use differential_dataflow::input::Input;
use differential_dataflow::operators::count::CountTotal;
use rusqlite::Connection;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

type Counts = [i64; 5];
type Change = (usize, Option<usize>, usize);

fn sql_counts(db: &mut Connection, stream: &[Change]) -> Counts {
    let tx = db.transaction().unwrap();
    {
        let mut update = tx
            .prepare_cached("UPDATE counts SET n=n+?1 WHERE bucket=?2")
            .unwrap();
        for &(_, old, new) in stream {
            if let Some(b) = old {
                update.execute([-1, b as i64]).unwrap();
            }
            update.execute([1, new as i64]).unwrap();
        }
    }
    let mut result = [0; 5];
    {
        let mut q = tx.prepare_cached("SELECT bucket,n FROM counts").unwrap();
        let mut rows = q.query([]).unwrap();
        while let Some(r) = rows.next().unwrap() {
            result[usize::try_from(r.get::<_, i64>(0).unwrap()).unwrap()] = r.get(1).unwrap();
        }
    }
    tx.commit().unwrap();
    result
}

fn main() {
    timely::execute_directly(|worker| {
        println!(
            "n,kind,revision,changes,full_ns,direct_ns,sqlite_ns,dataflow_ns,b0,b1,b2,b3,b4,equal"
        );
        for n in [1000_usize, 10000, 100000] {
            let out = Rc::new(Cell::new([0_i64; 5]));
            let output = out.clone();
            let (mut input, probe) = worker.dataflow::<u32, _, _>(|scope| {
                let (input, events) = scope.new_collection::<(usize, usize), i32>();
                let (probe, _) = events
                    .map(|(_, b)| b)
                    .count_total()
                    .inspect(move |&((b, c), _, weight)| {
                        let mut state = output.get();
                        state[b] += i64::from(c) * weight as i64;
                        output.set(state);
                    })
                    .probe();
                (input, probe)
            });
            let mut db = Connection::open_in_memory().unwrap();
            db.execute_batch(
                "CREATE TABLE counts(bucket INTEGER PRIMARY KEY,n INTEGER NOT NULL);
                INSERT INTO counts VALUES(0,0),(1,0),(2,0),(3,0),(4,0);",
            )
            .unwrap();
            let mut direct = [0_i64; 5];
            let mut data = vec![0_usize; n];
            let mut oracle = vec![0_usize; n];
            for rev in 0_u32..=400 {
                let (kind, num) = match rev {
                    0 => ("load", n),
                    1..=100 => ("one", 1),
                    101..=200 => ("local", n / 100),
                    201..=300 => ("wide", n / 4),
                    _ => ("all", n),
                };
                let mut changes = Vec::with_capacity(num);
                for k in 0..num {
                    let idx = (rev as usize * 11939 + k * 997) % n;
                    let before = oracle[idx];
                    let after = if rev == 0 {
                        (idx * 11 + idx / 7) % 5
                    } else {
                        (before + 1 + (idx + rev as usize) % 4) % 5
                    };
                    changes.push((idx, (rev != 0).then_some(before), after));
                    oracle[idx] = after;
                }
                let mut times = [0_u128; 4];
                let mut observed = [[0; 5]; 4];
                for turn in 0..4 {
                    let method = (turn + rev as usize) % 4;
                    let start = Instant::now();
                    observed[method] = match method {
                        0 => {
                            for &(index, _, b) in &changes {
                                data[index] = b;
                            }
                            let mut count = [0; 5];
                            for b in &data {
                                count[*b] += 1;
                            }
                            count
                        }
                        1 => {
                            for &(_, old, new) in &changes {
                                if let Some(b) = old {
                                    direct[b] -= 1;
                                }
                                direct[new] += 1;
                            }
                            direct
                        }
                        2 => sql_counts(&mut db, &changes),
                        _ => {
                            for &(idx, old, new) in &changes {
                                if let Some(b) = old {
                                    input.update((idx, b), -1);
                                }
                                input.update((idx, new), 1);
                            }
                            input.advance_to(rev + 1);
                            input.flush();
                            worker.step_while(|| probe.less_than(input.time()));
                            out.get()
                        }
                    };
                    times[method] = start.elapsed().as_nanos();
                }
                let expected: Counts = std::array::from_fn(|b| {
                    oracle.iter().filter(|&&value| value == b).count() as i64
                });
                let equal = observed.iter().all(|counts| *counts == expected);
                let [a, b, c, d] = times;
                let [e, f, g, h, i] = expected;
                println!("{n},{kind},{rev},{num},{a},{b},{c},{d},{e},{f},{g},{h},{i},{equal}");
                assert!(
                    equal,
                    "revision {rev}: expected {expected:?}, observed {observed:?}"
                );
            }
        }
    });
}
