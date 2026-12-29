def bench(n):
    p = list(range(n))
    count = [0]*n
    r = n
    checksum = 0
    sign = 1
    while True:
        while r > 1:
            count[r-1] = r
            r -= 1
        q = p[:]
        flips = 0
        while q[0] != 0:
            end = q[0]
            for i in range((end+1)//2):
                q[i], q[end-i] = q[end-i], q[i]
            flips += 1
        checksum += sign * flips
        sign = -sign
        while True:
            if r == n:
                return checksum
            v = p[0]
            for i in range(r):
                p[i] = p[i+1]
            p[r] = v
            count[r] -= 1
            if count[r] > 0:
                break
            r += 1
