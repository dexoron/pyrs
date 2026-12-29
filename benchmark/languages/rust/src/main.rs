use std::{
    collections::HashMap,
    io::{self, BufRead, Write},
};
fn fib(n: i64) -> i64 {
    if n < 2 { n } else { fib(n - 1) + fib(n - 2) }
}
fn collatz(limit: i64, folded: bool) -> String {
    let (mut best, mut most) = (0, 0);
    for start in 1..limit {
        let (mut n, mut steps) = (start, 0);
        while n != 1 {
            if folded {
                let odd = n & 1;
                n = (if odd != 0 { 3 * n + 1 } else { n }) >> 1;
                steps += 1 + odd
            } else {
                n = if n % 2 == 0 { n / 2 } else { 3 * n + 1 };
                steps += 1
            }
        }
        if steps > most {
            most = steps;
            best = start
        }
    }
    format!("({best}, {most})")
}
fn mandel(n: i64) -> i64 {
    let mut total = 0;
    for j in 0..n {
        for i in 0..n {
            let (cx, cy) = (3072 * i / n - 2048, 2048 * j / n - 1024);
            let (mut x, mut y) = (0, 0);
            for _ in 0..40 {
                if x * x + y * y > 4194304 {
                    break;
                }
                let t = ((x * x - y * y) >> 10) + cx;
                y = ((2 * x * y) >> 10) + cy;
                x = t;
                total += 1;
            }
        }
    }
    total
}
struct Tree(Option<Box<Tree>>, Option<Box<Tree>>);
fn tree(n: usize) -> Option<Box<Tree>> {
    if n == 0 {
        None
    } else {
        Some(Box::new(Tree(tree(n - 1), tree(n - 1))))
    }
}
fn count(t: &Option<Box<Tree>>) -> i64 {
    if let Some(t) = t {
        1 + count(&t.0) + count(&t.1)
    } else {
        0
    }
}
fn nbody(n: usize) -> i64 {
    let mut x = [-1.0f64, 0., 1.];
    let mut y = [0., 1., 0.];
    let mut vx = [0.1, -0.2, 0.1];
    let mut vy = [-0.4, 0., 0.4];
    for _ in 0..n {
        for i in 0..3 {
            for j in i + 1..3 {
                let dx = x[i] - x[j];
                let dy = y[i] - y[j];
                let d = dx * dx + dy * dy + 0.01;
                let f = 0.0001 / (d * d.sqrt());
                vx[i] -= dx * f;
                vx[j] += dx * f;
                vy[i] -= dy * f;
                vy[j] += dy * f;
            }
        }
        for i in 0..3 {
            x[i] += vx[i] * 0.0001;
            y[i] += vy[i] * 0.0001
        }
    }
    (1e6 * (x[0] + y[1] - x[2])) as i64
}
fn mul(v: &[f64], t: bool) -> Vec<f64> {
    let mut out = vec![0.; v.len()];
    for (i, s) in out.iter_mut().enumerate() {
        for (j, x) in v.iter().enumerate() {
            let k = i + j;
            let d = k * (k + 1) / 2 + (if t { j } else { i }) + 1;
            *s += x / d as f64;
        }
    }
    out
}
fn spectral(n: usize) -> i64 {
    let mut u = vec![1.; n];
    let mut v = vec![];
    for _ in 0..10 {
        v = mul(&mul(&u, false), true);
        u = mul(&mul(&v, false), true)
    }
    let (mut a, mut b) = (0., 0.);
    for i in 0..n {
        a += u[i] * v[i];
        b += v[i] * v[i]
    }
    (1e9 * (a / b).sqrt()) as i64
}
fn fannkuch(n: usize) -> i64 {
    let mut p: Vec<_> = (0..n).collect();
    let mut count = vec![0; n];
    let (mut r, mut sign, mut sum) = (n, 1, 0);
    loop {
        while r > 1 {
            count[r - 1] = r;
            r -= 1
        }
        let mut q = p.clone();
        let mut flips = 0;
        while q[0] != 0 {
            let end = q[0];
            for i in 0..(end + 1) / 2 {
                q.swap(i, end - i)
            }
            flips += 1;
        }
        sum += sign * flips;
        sign = -sign;
        loop {
            if r == n {
                return sum;
            }
            let v = p[0];
            for i in 0..r {
                p[i] = p[i + 1]
            }
            p[r] = v;
            count[r] -= 1;
            if count[r] > 0 {
                break;
            }
            r += 1;
        }
    }
}
fn run(name: &str, n: usize) -> String {
    let result = match name {
        "collatz" | "collatz_opt" => return collatz(n as i64, name == "collatz_opt"),
        "fibonacci" => fib(n as i64),
        "mandelbrot" => mandel(n as i64),
        "nbody" => nbody(n),
        "binary_trees" => count(&tree(n)),
        "spectral_norm" => spectral(n),
        "fannkuch" => fannkuch(n),
        "hashmap" => {
            let mut map = HashMap::new();
            let mut total = 0;
            for i in 0..n {
                let v = map.entry(i * 17 % 4093).or_insert(0);
                *v += 1;
                total += *v
            }
            total
        }
        "regex" => regex::Regex::new("[a-z][a-z][0-9]+")
            .unwrap()
            .find_iter(&"ab12 cd3 xy987 Zz77 ".repeat(n))
            .count() as i64,
        "json_parse" => serde_json::from_str::<Vec<i64>>(&format!("[{}0]", "123,45,6,".repeat(n)))
            .unwrap()
            .iter()
            .sum(),
        "strings" => "alpha-Beta-42;"
            .repeat(n)
            .replace("alpha", "A")
            .bytes()
            .map(i64::from)
            .sum(),
        _ => panic!("unknown test"),
    };
    result.to_string()
}
fn main() {
    let name = std::env::args().nth(1).unwrap();
    println!("READY");
    for line in io::stdin().lock().lines() {
        println!("{}", run(&name, line.unwrap().parse().unwrap()));
        io::stdout().flush().unwrap();
    }
}
