# SPDX-License-Identifier: GPL-3.0-or-later
def value(i):
    if i % 4 == 0:
        raise ValueError("skip")
    return i


def bench(n):
    total = 0
    for i in range(n):
        try:
            total += value(i)
        except ValueError:
            pass
        finally:
            total += 1
    return total
