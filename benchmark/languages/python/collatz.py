def longest_collatz_sequence(limit):
    best = 0
    most = 0
    for start in range(1, limit):
        n = start
        steps = 0
        while n != 1:
            if n % 2 == 0:
                n = n // 2
            else:
                n = 3 * n + 1
            steps += 1
        if steps > most:
            best = start
            most = steps
    return best, most
