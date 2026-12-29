# SPDX-License-Identifier: MIT OR Apache-2.0
def fib(n):
    if n < 2:
        return n
    return fib(n - 1) + fib(n - 2)


for i in range(10):
    print(i, fib(i))
