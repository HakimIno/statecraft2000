//! Borders by chance: countries spread over the land from where they began, and
//! meet at mountains, rivers and straits, which are slow to cross.
use crate::{
    carve::{Coasts, Ground},
    tools::{AROUND, N, V2},
};
use std::{cmp::Reverse, collections::BinaryHeap};

/// How much longer a cell takes for each metre up, in a river and at sea.
const UPHILL: f32 = 0.22;
const RIVER: f32 = 11.0;
const SEA: f32 = 5.0;
/// A country keeps no piece of land smaller than this among another's, in cells.
const LEAST: usize = 700;

/// Every point's country, on a grid that takes every `step`th point. Countries
/// with a greater `pace` get farther.
fn spread(
    coasts: &Coasts,
    ground: &Ground,
    cores: &[(u8, V2)],
    pace: &[f32],
    step: usize,
) -> Vec<u8> {
    let side = (N - 1) / step + 1;
    let point = |i: usize| (i / side) * step * N + (i % side) * step;
    let mut owner = vec![0_u8; side * side];
    let mut open = BinaryHeap::new();
    let key = |cost: f32, i: usize, own: u8| Reverse(((cost * 64.0) as u64, i as u32, own));
    for &(own, at) in cores {
        let [x, z] = at.map(|v| ((v / step as f32).round() as usize).min(side - 1));
        open.push(key(0.0, z * side + x, own));
    }
    let n = side as i32;
    while let Some(Reverse((cost, i, own))) = open.pop() {
        let i = i as usize;
        if owner[i] != 0 {
            continue;
        }
        owner[i] = own;
        let (from, x, z) = (point(i), i as i32 % n, i as i32 / n);
        for (dx, dz, far) in AROUND {
            let (a, b) = (x + dx, z + dz);
            if !(0..n).contains(&a) || !(0..n).contains(&b) {
                continue;
            }
            let k = (b * n + a) as usize;
            if owner[k] != 0 {
                continue;
            }
            let to = point(k);
            let far = far * step as f32;
            let toil = if !coasts.land[to] {
                SEA * far
            } else {
                let up = (ground.heights[to] - ground.heights[from]).max(0.0);
                let wade = if ground.bank[to] < 0.0 { RIVER } else { 0.0 };
                far * (1.0 + wade) + UPHILL * up
            };
            let paid = cost as f32 / 64.0 + toil / pace[usize::from(own) - 1];
            open.push(key(paid, k, own));
        }
    }
    owner
}

/// Give the land to countries from 1 on, each about its share.
pub fn divide(coasts: &Coasts, ground: &Ground, cores: &[(u8, V2)], shares: &[f32]) -> Vec<u8> {
    const COARSE: usize = 5;
    let mut pace = vec![1.0_f32; shares.len()];
    let whole: f32 = shares.iter().sum();
    // A few rounds on a coarse grid find how fast each has to spread.
    for _ in 0..if shares.len() > 1 { 9 } else { 0 } {
        let owner = spread(coasts, ground, cores, &pace, COARSE);
        let side = (N - 1) / COARSE + 1;
        let mut held = vec![1.0_f32; shares.len()];
        for (i, &own) in owner.iter().enumerate() {
            let on_land = coasts.land[(i / side) * COARSE * N + (i % side) * COARSE];
            held[usize::from(own) - 1] += f32::from(u8::from(on_land));
        }
        let all: f32 = held.iter().sum();
        for ((own, held), share) in pace.iter_mut().zip(&held).zip(shares) {
            *own *= ((share / whole) / (held / all)).powf(0.45).clamp(0.6, 1.6);
        }
    }
    let mut owner = spread(coasts, ground, cores, &pace, 1);
    for (own, &land) in owner.iter_mut().zip(&coasts.land) {
        *own *= u8::from(land);
    }
    tidy(&mut owner);
    owner
}

/// Small pieces among another's land go to that country.
fn tidy(owner: &mut [u8]) {
    let mut seen = vec![false; owner.len()];
    for start in 0..owner.len() {
        if seen[start] || owner[start] == 0 {
            continue;
        }
        let own = owner[start];
        let (mut piece, mut beside) = (vec![start], [0_usize; 256]);
        seen[start] = true;
        let mut next = 0;
        while let Some(&i) = piece.get(next) {
            next += 1;
            let (x, z) = (i % N, i / N);
            let near = [
                (x > 0).then(|| i - 1),
                (x < N - 1).then(|| i + 1),
                (z > 0).then(|| i - N),
                (z < N - 1).then(|| i + N),
            ];
            for k in near.into_iter().flatten() {
                if owner[k] != own {
                    beside[usize::from(owner[k])] += 1;
                } else if !seen[k] {
                    seen[k] = true;
                    piece.push(k);
                }
            }
        }
        let most = (1..256).max_by_key(|&k| beside[k]).expect("some country");
        if piece.len() < LEAST && beside[most] > 0 {
            for i in piece {
                owner[i] = most as u8;
            }
        }
    }
}
