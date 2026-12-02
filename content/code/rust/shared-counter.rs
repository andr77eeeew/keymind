fn count_in_threads(threads: u32) -> u32 {
    let counter = Arc::new(AtomicU32::new(0));
    let workers: Vec<_> = (0..threads)
        .map(|id| {
            let counter = Arc::clone(&counter);
            thread::spawn(move || counter.fetch_add(id * 10, Relaxed))
        })
        .collect();
    for worker in workers {
        let _ = worker.join();
    }
    counter.load(Relaxed)
}
