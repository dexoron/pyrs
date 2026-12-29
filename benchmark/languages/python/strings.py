def bench(n):
    text = "alpha-Beta-42;" * n
    text = text.replace("alpha", "A")
    total = 0
    for c in text:
        total += ord(c)
    return total
