import re


def bench(n):
    text = "ab12 cd3 xy987 Zz77 " * n
    total = 0
    for match in re.finditer("[a-z][a-z][0-9]+", text):
        total += 1
    return total
