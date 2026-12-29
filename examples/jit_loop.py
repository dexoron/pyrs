# SPDX-License-Identifier: MIT OR Apache-2.0
def sum_squares(n):
    total = 0
    while n > 0:
        total += n * n
        n = n - 1
    return total


print(sum_squares(1000))
print(sum_squares(1000))
