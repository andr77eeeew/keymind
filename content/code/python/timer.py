@contextmanager
def timer(label):
    start = time.perf_counter()
    try:
        yield
    finally:
        elapsed = (time.perf_counter() - start) * 1000
        print(f"{label}: {elapsed:.1f} ms")


with timer("sort"):
    sorted(range(100_000), key=lambda n: -n)
