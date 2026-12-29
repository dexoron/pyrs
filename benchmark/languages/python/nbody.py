import math
def bench(n):
    x = [-1.0, 0.0, 1.0]
    y = [0.0, 1.0, 0.0]
    vx = [0.1, -0.2, 0.1]
    vy = [-0.4, 0.0, 0.4]
    for step in range(n):
        for i in range(3):
            for j in range(i+1, 3):
                dx = x[i] - x[j]
                dy = y[i] - y[j]
                d = dx*dx + dy*dy + 0.01
                f = 0.0001 / (d * math.sqrt(d))
                vx[i] -= dx*f
                vx[j] += dx*f
                vy[i] -= dy*f
                vy[j] += dy*f
        for i in range(3):
            x[i] += vx[i]*0.0001
            y[i] += vy[i]*0.0001
    return int(1000000 * (x[0] + y[1] - x[2]))
