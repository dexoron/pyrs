def tree(n):
    if n == 0:
        return None
    return tree(n-1), tree(n-1)


def count(t):
    if t:
        return 1 + count(t[0]) + count(t[1])
    return 0


def bench(n):
    return count(tree(n))
