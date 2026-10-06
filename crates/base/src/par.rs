//! Parallel loops over fixed partitions (ADR 0021). The caller cuts the work into jobs whose number and contents
//! depend only on the data, never on how many threads there are; jobs run in any order on any thread, and every
//! reduction is folded in job order afterwards. So a result is the same bits on one thread or many, with the
//! `threads` feature or without it.
//!
//! Without the feature every loop runs its jobs in order on the calling thread.

use core::marker::PhantomData;

/// Runs `f(job)` for every job in `0..jobs`.
pub fn for_each<F: Fn(usize) + Sync + Send>(jobs: usize, f: F) {
    #[cfg(feature = "threads")]
    {
        use rayon::prelude::*;
        if jobs > 1 {
            (0..jobs).into_par_iter().for_each(f);
            return;
        }
    }
    (0..jobs).for_each(f);
}

/// Runs `f` on a worker thread, so the loops inside it are pushed to that worker's own queue and stolen by idle
/// workers, rather than each injected from outside the pool and waited for.
pub fn install<R: Send, F: FnOnce() -> R + Send>(f: F) -> R {
    #[cfg(feature = "threads")]
    {
        if rayon::current_thread_index().is_none() {
            return rayon::scope(|_| f());
        }
    }
    f()
}

/// `f(job)` for every job, folded with `+` in job order; on one thread when `items` is under `min`, as
/// `for_each_over`.
pub fn sum_f64<F: Fn(usize) -> f64 + Sync + Send>(jobs: usize, items: usize, min: usize, f: F) -> f64 {
    #[cfg(feature = "threads")]
    {
        use rayon::prelude::*;
        if jobs > 1 && items >= min {
            let parts: Vec<f64> = (0..jobs).into_par_iter().map(f).collect();
            return parts.iter().fold(0.0, |s, x| s + x);
        }
    }
    #[cfg(not(feature = "threads"))]
    let _ = (items, min);
    (0..jobs).map(f).fold(0.0, |s, x| s + x)
}

/// Runs `step(b)` for every band b in `0..bands`, `sweeps` times, as a Gauss-Seidel wavefront: band b's sweep t
/// starts once band b - 1 has done sweep t and band b + 1 sweep t - 1. When `step(b)` touches only its own band and
/// its two neighbours' borders, the result is the serial order's (every band, sweep after sweep), bit for bit,
/// however the tasks fall on threads. `parallel` false runs exactly that serial order.
pub fn wavefront<F: Fn(usize) + Sync + Send>(bands: usize, sweeps: usize, parallel: bool, step: F) {
    #[cfg(feature = "threads")]
    {
        let workers = threads().min(bands.div_ceil(2));
        if parallel && workers > 1 && sweeps > 0 {
            use core::sync::atomic::{AtomicUsize, Ordering};
            // Tasks claimed in wave order 2t + b: every task's two waits were claimed before it, by a worker that
            // is running, so the earliest unfinished task can always go.
            let mut order: Vec<(usize, usize)> = (0..sweeps).flat_map(|t| (0..bands).map(move |b| (t, b))).collect();
            order.sort_by_key(|&(t, b)| (2 * t + b, b));
            let next = AtomicUsize::new(0);
            let done: Vec<AtomicUsize> = (0..bands).map(|_| AtomicUsize::new(0)).collect();
            let wait = |b: usize, n: usize| {
                let mut spins = 0u32;
                while done[b].load(Ordering::Acquire) < n {
                    spins += 1;
                    if spins < 1 << 12 {
                        core::hint::spin_loop();
                    } else {
                        std::thread::yield_now();
                    }
                }
            };
            for_each(workers, |_| {
                loop {
                    let k = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&(t, b)) = order.get(k) else { break };
                    wait(b, t);
                    if b > 0 {
                        wait(b - 1, t + 1);
                    }
                    if b + 1 < bands {
                        wait(b + 1, t);
                    }
                    step(b);
                    done[b].store(t + 1, Ordering::Release);
                }
            });
            return;
        }
    }
    let _ = parallel;
    for _ in 0..sweeps {
        (0..bands).for_each(&step);
    }
}

/// Like `for_each`, but on one thread when `items`, the work the jobs cover, is under `min`: below that the
/// threads cost more than they save. The bits are the same either way.
pub fn for_each_over<F: Fn(usize) + Sync + Send>(jobs: usize, items: usize, min: usize, f: F) {
    if items < min {
        (0..jobs).for_each(f);
    } else {
        for_each(jobs, f);
    }
}

/// The number of jobs of at most `size` items that cover `len` items.
pub fn jobs(len: usize, size: usize) -> usize {
    len.div_ceil(size.max(1))
}

/// The worker threads the loops above can use: 1 without the feature.
pub fn threads() -> usize {
    #[cfg(feature = "threads")]
    {
        rayon::current_num_threads()
    }
    #[cfg(not(feature = "threads"))]
    {
        1
    }
}

/// A slice that jobs may write at disjoint indices. Each caller proves the indices disjoint by its partition; the
/// methods are unsafe because the compiler cannot.
pub struct Shared<'a, T> {
    ptr: *mut T,
    len: usize,
    _life: PhantomData<&'a mut [T]>,
}

// SAFETY: access goes through the unsafe methods, whose callers guarantee no two jobs touch the same index.
unsafe impl<T: Send> Send for Shared<'_, T> {}
unsafe impl<T: Send> Sync for Shared<'_, T> {}

impl<'a, T> Shared<'a, T> {
    pub fn new(s: &'a mut [T]) -> Self {
        Shared { ptr: s.as_mut_ptr(), len: s.len(), _life: PhantomData }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// # Safety
    /// No other job reads or writes index `i` while the reference lives.
    #[allow(clippy::mut_from_ref)]
    pub unsafe fn at(&self, i: usize) -> &mut T {
        assert!(i < self.len, "shared index {i} of {}", self.len);
        // SAFETY: in bounds by the assert; exclusive by the caller's partition.
        unsafe { &mut *self.ptr.add(i) }
    }

    /// The first element, for loops whose indices were checked when they were built: reads and writes through it
    /// carry no bounds check. Each access is the caller's to prove in bounds and exclusive, as `at`.
    pub fn ptr(&self) -> *mut T {
        self.ptr
    }

    /// # Safety
    /// No other job reads or writes `a..e` while the slice lives.
    #[allow(clippy::mut_from_ref)]
    pub unsafe fn slice(&self, a: usize, e: usize) -> &mut [T] {
        assert!(a <= e && e <= self.len, "shared range {a}..{e} of {}", self.len);
        // SAFETY: in bounds by the assert; exclusive by the caller's partition.
        unsafe { core::slice::from_raw_parts_mut(self.ptr.add(a), e - a) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sum_folds_in_job_order() {
        let x: Vec<f64> = (0..10_000).map(|i| 1.0 / (1.0 + i as f64)).collect();
        let s = |n: usize| sum_f64(jobs(x.len(), n), x.len(), 0, |j| x[j * n..((j + 1) * n).min(x.len())].iter().sum());
        assert_eq!(s(256).to_bits(), s(256).to_bits());
        let mut out = vec![0usize; 1000];
        let sh = Shared::new(&mut out);
        for_each(jobs(1000, 64), |j| {
            for i in j * 64..((j + 1) * 64).min(1000) {
                // SAFETY: job j owns its 64 indices.
                unsafe { *sh.at(i) = i * 2 };
            }
        });
        assert!(out.iter().enumerate().all(|(i, &v)| v == i * 2));
    }
}
