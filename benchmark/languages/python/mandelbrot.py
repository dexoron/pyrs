def bench(n):
    total = 0
    for j in range(n):
        cy = 2048 * j // n - 1024
        for i in range(n):
            cx = 3072 * i // n - 2048
            x = 0
            y = 0
            k = 0
            while k < 40:
                if x*x + y*y > 4194304:
                    k = 40
                else:
                    t = ((x*x - y*y) >> 10) + cx
                    y = ((2*x*y) >> 10) + cy
                    x = t
                    total += 1
                    k += 1
    return total
