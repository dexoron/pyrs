def bench(n: int) -> int:
    if n < 2:
        return n
    return bench(n - 1) + bench(n - 2)
