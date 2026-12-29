def bench(n):
    counts = {}
    total = 0
    for i in range(n):
        key = (i * 17) % 4093
        v = counts.get(key, 0) + 1
        counts[key] = v
        total += v
    return total
