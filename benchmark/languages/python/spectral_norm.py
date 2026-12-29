import math
def multiply(v, transposed):
    n = len(v)
    out = [0.0] * n
    for i in range(n):
        s = 0.0
        for j in range(n):
            k = i+j
            d = k*(k+1)//2 + (j if transposed else i) + 1
            s += v[j]/d
        out[i] = s
    return out


def bench(n):
    u = [1.0]*n
    v = [0.0]*n
    for r in range(10):
        v = multiply(multiply(u, False), True)
        u = multiply(multiply(v, False), True)
    a = 0.0
    b = 0.0
    for i in range(n):
        a += u[i]*v[i]
        b += v[i]*v[i]
    return int(1000000000 * math.sqrt(a/b))
